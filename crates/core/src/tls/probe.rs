//! TLS only. Never send an HTTP request, follow redirects or present client credentials.
//! A rejected chain is useful for diagnosis. Observe it, but always propagate rejection.
use super::{Certificate, Observation, Target};
use base64::{engine::general_purpose::STANDARD, Engine};
use rustls::{
    client::{
        danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
        verify_server_name, WebPkiServerVerifier,
    },
    pki_types::{CertificateDer, ServerName, UnixTime},
    server::ParsedCertificate,
    ClientConfig, ClientConnection, DigitallySignedStruct, Error, RootCertStore, SignatureScheme,
};
use sha2::{Digest, Sha256};
use std::{
    io::{Read, Write},
    net::{IpAddr, SocketAddr, TcpStream, ToSocketAddrs},
    path::Path,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};
use x509_parser::{extensions::GeneralName, parse_x509_certificate};

const LIMIT: u64 = 1024 * 1024;

fn leaf(bytes: &[u8]) -> Result<Certificate, String> {
    let (tail, cert) = parse_x509_certificate(bytes).map_err(|_| "tls.invalidFile")?;
    if !tail.is_empty() {
        return Err("tls.invalidFile".into());
    }
    let mut names = Vec::new();
    if let Some(ext) = cert
        .subject_alternative_name()
        .map_err(|_| "tls.invalidFile")?
    {
        for n in &ext.value.general_names {
            let value = match n {
                GeneralName::DNSName(s)
                    if s.is_ascii() && s.len() <= 254 && !s.chars().any(char::is_control) =>
                {
                    s.to_string()
                }
                GeneralName::IPAddress(ip) if ip.len() == 4 => {
                    std::net::Ipv4Addr::from(<[u8; 4]>::try_from(*ip).unwrap()).to_string()
                }
                GeneralName::IPAddress(ip) if ip.len() == 16 => {
                    std::net::Ipv6Addr::from(<[u8; 16]>::try_from(*ip).unwrap()).to_string()
                }
                _ => continue,
            };
            names.push(value);
        }
    }
    Ok(Certificate {
        names,
        issuer: cert
            .issuer()
            .to_string()
            .chars()
            .filter(|c| !c.is_control())
            .take(512)
            .collect(),
        start: cert.validity().not_before.timestamp(),
        end: cert.validity().not_after.timestamp(),
        fingerprint: hex::encode(Sha256::digest(bytes)),
    })
}

/// Accept only complete DER or certificate-only PEM bundles. The first leaf is
/// the comparison target. Reject keys, arbitrary headers and trailing content.
fn parse_public(bytes: &[u8]) -> Result<Certificate, String> {
    if bytes.len() as u64 > LIMIT || bytes.is_empty() {
        return Err("tls.invalidFile".into());
    }
    if bytes[0] == 0x30 {
        return leaf(bytes);
    }
    let mut src = std::str::from_utf8(bytes)
        .map_err(|_| "tls.invalidFile")?
        .trim();
    let mut first = None;
    while !src.is_empty() {
        let (body, rest) = src
            .strip_prefix("-----BEGIN CERTIFICATE-----")
            .and_then(|s| s.split_once("-----END CERTIFICATE-----"))
            .ok_or("tls.invalidFile")?;
        let der = STANDARD
            .decode(body.split_ascii_whitespace().collect::<String>())
            .map_err(|_| "tls.invalidFile")?;
        first.get_or_insert(leaf(&der)?);
        src = rest.trim_start();
    }
    first.ok_or_else(|| "tls.invalidFile".into())
}

pub(super) fn read_public(path: &Path) -> Result<Certificate, String> {
    if path.is_symlink()
        || !path.is_file()
        || !matches!(
            path.extension()
                .and_then(|s| s.to_str())
                .unwrap_or_default()
                .to_ascii_lowercase()
                .as_str(),
            "pem" | "crt" | "cer" | "der"
        )
    {
        return Err("tls.invalidFile".into());
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .and_then(|file| file.take(LIMIT + 1).read_to_end(&mut bytes))
        .map_err(|_| "tls.invalidFile")?;
    parse_public(&bytes)
}

#[derive(Debug)]
struct Capture {
    validator: Arc<WebPkiServerVerifier>,
    seen: Mutex<Option<Observation>>,
}

impl ServerCertVerifier for Capture {
    fn verify_server_cert(
        &self,
        end: &CertificateDer<'_>,
        chain: &[CertificateDer<'_>],
        name: &ServerName<'_>,
        ocsp: &[u8],
        now: UnixTime,
    ) -> Result<ServerCertVerified, Error> {
        let verdict = self
            .validator
            .verify_server_cert(end, chain, name, ocsp, now);
        if let (Ok(cert), Ok(mut seen)) = (leaf(end.as_ref()), self.seen.lock()) {
            let matches = ParsedCertificate::try_from(end)
                .and_then(|c| verify_server_name(&c, name))
                .is_ok();
            let chain_ok = matches!(
                verdict,
                Ok(_)
                    | Err(Error::InvalidCertificate(
                        rustls::CertificateError::NotValidForName
                            | rustls::CertificateError::NotValidForNameContext { .. }
                    ))
            );
            *seen = Some(Observation {
                cert,
                name_ok: matches,
                chain_ok,
                at: now.as_secs() as i64,
                verified: false,
            });
        }
        verdict
    }
    fn verify_tls12_signature(
        &self,
        msg: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        self.validator.verify_tls12_signature(msg, cert, dss)
    }
    fn verify_tls13_signature(
        &self,
        msg: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        self.validator.verify_tls13_signature(msg, cert, dss)
    }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.validator.supported_verify_schemes()
    }
}

// Reuse the workspace's existing cross-platform ring provider. This diagnostic
// connection has no application payload or client secrets.
#[allow(deprecated)]
fn handshake(
    stream: TcpStream,
    name: ServerName<'static>,
    roots: RootCertStore,
    deadline: Instant,
) -> Result<Observation, String> {
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let validator = WebPkiServerVerifier::builder_with_provider(Arc::new(roots), provider.clone())
        .build()
        .map_err(|_| "tls.trust")?;
    let capture = Arc::new(Capture {
        validator,
        seen: Mutex::new(None),
    });
    let mut cfg = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|_| "tls.handshake")?
        .dangerous()
        .with_custom_certificate_verifier(capture.clone())
        .with_no_client_auth();
    cfg.alpn_protocols = vec![b"h2".to_vec(), b"http/1.1".to_vec()];
    let mut client = ClientConnection::new(Arc::new(cfg), name).map_err(|_| "tls.handshake")?;
    let mut socket = Bounded(stream, deadline);
    let outcome = client.complete_io(&mut socket);
    let mut result = capture
        .seen
        .lock()
        .map_err(|_| "tls.handshake")?
        .take()
        .ok_or("tls.handshake")?;
    result.verified = outcome.is_ok() && !client.is_handshaking();
    Ok(result)
}

// A wall-clock deadline also covers peers that send one byte at a time.
struct Bounded(TcpStream, Instant);
impl Bounded {
    fn remaining(&self) -> std::io::Result<Duration> {
        self.1
            .checked_duration_since(Instant::now())
            .filter(|x| !x.is_zero())
            .ok_or(std::io::ErrorKind::TimedOut.into())
    }
}
impl Read for Bounded {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.0.set_read_timeout(Some(self.remaining()?))?;
        self.0.read(buf)
    }
}
impl Write for Bounded {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.set_write_timeout(Some(self.remaining()?))?;
        self.0.write(buf)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.0.flush()
    }
}

fn permitted(ip: IpAddr, explicit: bool) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(a) => {
            !a.is_unspecified()
                && !a.is_loopback()
                && !a.is_link_local()
                && !a.is_broadcast()
                && !a.is_multicast()
                && a.octets()[0] != 0
                && (explicit || !a.is_private())
        }
        IpAddr::V6(a) => {
            !a.is_unspecified()
                && !a.is_loopback()
                && !a.is_unicast_link_local()
                && !a.is_multicast()
                && (explicit || !a.is_unique_local())
        }
    }
}

fn resolve(host: &str, port: u16) -> Result<Vec<SocketAddr>, String> {
    if let Ok(ip) = host.parse::<IpAddr>() {
        return if permitted(ip, true) {
            Ok(vec![SocketAddr::new(ip, port)])
        } else {
            Err("tls.address".into())
        };
    }
    static DNS: AtomicUsize = AtomicUsize::new(0);
    #[allow(deprecated)] // try_update is newer than the workspace MSRV
    if DNS
        .fetch_update(Ordering::SeqCst, Ordering::SeqCst, |n| {
            (n < 8).then_some(n + 1)
        })
        .is_err()
    {
        return Err("tls.network".into());
    }
    let (send, recv) = std::sync::mpsc::sync_channel(1);
    let host = host.to_owned();
    std::thread::spawn(move || {
        let addrs = (host.as_str(), port)
            .to_socket_addrs()
            .map(|it| it.take(16).collect::<Vec<_>>());
        DNS.fetch_sub(1, Ordering::SeqCst);
        let _ = send.send(addrs);
    });
    let mut addrs = recv
        .recv_timeout(Duration::from_secs(4))
        .ok()
        .and_then(Result::ok)
        .filter(|v| !v.is_empty())
        .ok_or("tls.network")?;
    addrs.retain(|a| permitted(a.ip(), false));
    if addrs.is_empty() {
        return Err("tls.address".into());
    }
    Ok(addrs)
}

pub(super) fn run(
    target: &Target,
    allowed: impl Fn() -> Result<(), String>,
) -> Result<Observation, String> {
    allowed()?;
    let name = ServerName::try_from(target.host.clone()).map_err(|_| "tls.invalid")?;
    let addr = if target.origin.is_empty() {
        &target.host
    } else {
        &target.origin
    };
    let addrs = resolve(addr, target.port)?;
    let deadline = Instant::now() + Duration::from_secs(10);
    for addr in addrs {
        allowed()?;
        let Some(left) = deadline.checked_duration_since(Instant::now()) else {
            break;
        };
        // Use only the resolved address. SNI and hostname checks still use the public host.
        if let Ok(stream) = TcpStream::connect_timeout(&addr, left.min(Duration::from_secs(3))) {
            allowed()?;
            let mut roots = RootCertStore::empty();
            roots.add_parsable_certificates(rustls_native_certs::load_native_certs().certs);
            return handshake(stream, name, roots, deadline);
        }
    }
    Err("tls.network".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rcgen::{CertificateParams, KeyPair};
    use rustls::{pki_types::PrivatePkcs8KeyDer, ServerConfig, ServerConnection};
    use std::net::TcpListener;
    #[test]
    fn pem_der_and_mixed_bundles() {
        let c =
            rcgen::generate_simple_self_signed(vec!["site.example".into(), "::1".into()]).unwrap();
        let cert = parse_public(c.cert.der()).unwrap();
        assert_eq!(cert.names, ["site.example", "::1"]);
        let pem = c.cert.pem();
        assert_eq!(
            cert,
            parse_public(format!("{pem}\n{pem}").as_bytes()).unwrap()
        );
        for invalid in [
            format!("{pem}\n-----BEGIN PRIVATE KEY-----\n"),
            "unrelated input".into(),
            format!("{pem}trailing"),
        ] {
            assert!(parse_public(invalid.as_bytes()).is_err())
        }
        assert!(parse_public(&[c.cert.der().as_ref(), b"trailing"].concat()).is_err());
        assert!(parse_public(&vec![0; LIMIT as usize + 1]).is_err());
        let d = tempfile::tempdir().unwrap();
        let file = d.path().join("public.CER");
        std::fs::write(&file, c.cert.der()).unwrap();
        assert_eq!(read_public(&file).unwrap(), cert);
    }
    #[test]
    fn resolved_private_addresses_require_explicit_targets() {
        for ip in [
            "0.0.0.0",
            "127.0.0.1",
            "169.254.169.254",
            "::1",
            "::ffff:127.0.0.1",
            "fe80::1",
        ] {
            assert!(!permitted(ip.parse().unwrap(), true));
        }
        for ip in ["192.168.0.1", "10.0.0.1", "fd00::42"] {
            assert!(!permitted(ip.parse().unwrap(), false));
            assert!(permitted(ip.parse().unwrap(), true));
        }
    }
    // All credentials are generated in memory. Only the test server gets its key.
    #[allow(deprecated)]
    fn check_local(name: &str, trusted: bool, offset: i64) -> Observation {
        let mut p = CertificateParams::new(vec!["origin.example".into()]).unwrap();
        let t = time::OffsetDateTime::now_utc() + time::Duration::days(offset);
        p.not_before = t - time::Duration::days(2);
        p.not_after = t + time::Duration::days(2);
        let key = KeyPair::generate().unwrap();
        let cert = p.self_signed(&key).unwrap();
        let mut roots = RootCertStore::empty();
        if trusted {
            roots.add(cert.der().clone()).unwrap()
        } else {
            roots
                .add(
                    rcgen::generate_simple_self_signed(vec!["second.example".into()])
                        .unwrap()
                        .cert
                        .der()
                        .clone(),
                )
                .unwrap()
        }
        let cfg =
            ServerConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
                .with_safe_default_protocol_versions()
                .unwrap()
                .with_no_client_auth()
                .with_single_cert(
                    vec![cert.der().clone()],
                    PrivatePkcs8KeyDer::from(key.serialize_der()).into(),
                )
                .unwrap();
        let server = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let addr = server.local_addr().unwrap();
        let task = std::thread::spawn(move || {
            let (mut socket, _) = server.accept().unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut s = ServerConnection::new(Arc::new(cfg)).unwrap();
            let _ = s.complete_io(&mut socket);
            s.server_name().map(str::to_string)
        });
        let r = handshake(
            TcpStream::connect(addr).unwrap(),
            ServerName::try_from(name.to_string()).unwrap(),
            roots,
            Instant::now() + Duration::from_secs(5),
        )
        .unwrap();
        assert_eq!(task.join().unwrap().as_deref(), Some(name));
        r
    }
    #[test]
    fn native_tls_checks_sni_name_chain_time_and_complete_handshake() {
        let ok = check_local("origin.example", true, 0);
        assert!(ok.verified && ok.chain_ok && ok.name_ok);
        let bad = check_local("wrong.example", true, 0);
        assert!(!bad.verified && !bad.name_ok && bad.chain_ok);
        for (root, days) in [(false, 0), (true, 10), (true, -10)] {
            let bad = check_local("origin.example", root, days);
            assert!(!bad.verified && bad.name_ok && !bad.chain_ok);
        }
    }
}
