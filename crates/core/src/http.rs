//! A tiny HTTP layer the store adapters talk through.
//!
//! Adapters build a [`Request`] and hand it to a [`Transport`]. The real
//! transport uses `ureq` (blocking, rustls); tests use [`MockTransport`] so
//! every adapter can be checked against recorded, redacted responses
//! without network access or real credentials.

use std::sync::Mutex;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Get,
    Post,
    Put,
    Patch,
    Head,
    Delete,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Body {
    None,
    Form(Vec<(String, String)>),
    Json(serde_json::Value),
    Bytes(Vec<u8>),
    /// multipart/form-data; file parts are streamed from disk.
    Multipart(Vec<Part>),
    /// The raw bytes of a file, streamed from disk (e.g. a PUT upload).
    File(std::path::PathBuf),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Part {
    Text { name: String, value: String },
    File { name: String, path: std::path::PathBuf, file_name: String, content_type: String },
}

impl Part {
    pub fn text(name: &str, value: impl Into<String>) -> Self {
        Part::Text { name: name.into(), value: value.into() }
    }
    pub fn file(name: &str, path: &std::path::Path, content_type: &str) -> Self {
        Part::File {
            name: name.into(),
            path: path.to_path_buf(),
            file_name: path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "file".into()),
            content_type: content_type.into(),
        }
    }
}

const BOUNDARY: &str = "----AppRecchFormBoundary7MA4YWxkTrZu0gW";

/// A reader over a multipart body, plus its total length.
fn multipart_reader(parts: &[Part]) -> Result<(Box<dyn std::io::Read + Send>, u64), String> {
    use std::io::Read;
    let mut chain: Box<dyn Read + Send> = Box::new(std::io::empty());
    let mut len = 0u64;
    for p in parts {
        match p {
            Part::Text { name, value } => {
                let s = format!("--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n");
                len += s.len() as u64;
                chain = Box::new(chain.chain(std::io::Cursor::new(s.into_bytes())));
            }
            Part::File { name, path, file_name, content_type } => {
                let head = format!(
                    "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"{name}\"; filename=\"{file_name}\"\r\nContent-Type: {content_type}\r\n\r\n"
                );
                let f = std::fs::File::open(path).map_err(|e| format!("{file_name}: {e}"))?;
                len += head.len() as u64 + f.metadata().map_err(|e| e.to_string())?.len() + 2;
                chain = Box::new(chain.chain(std::io::Cursor::new(head.into_bytes())).chain(f).chain(std::io::Cursor::new(b"\r\n".to_vec())));
            }
        }
    }
    let tail = format!("--{BOUNDARY}--\r\n");
    len += tail.len() as u64;
    Ok((Box::new(chain.chain(std::io::Cursor::new(tail.into_bytes()))), len))
}

#[derive(Debug, Clone)]
pub struct Request {
    pub method: Method,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub query: Vec<(String, String)>,
    pub body: Body,
}

impl Request {
    pub fn get(url: impl Into<String>) -> Self {
        Request {
            method: Method::Get,
            url: url.into(),
            headers: vec![],
            query: vec![],
            body: Body::None,
        }
    }

    pub fn with_method(method: Method, url: impl Into<String>) -> Self {
        Request {
            method,
            ..Request::get(url)
        }
    }

    pub fn post(url: impl Into<String>) -> Self {
        Request {
            method: Method::Post,
            ..Request::get(url)
        }
    }

    pub fn header(mut self, k: &str, v: &str) -> Self {
        self.headers.push((k.to_string(), v.to_string()));
        self
    }

    pub fn headers(mut self, h: &[(String, String)]) -> Self {
        self.headers.extend_from_slice(h);
        self
    }

    pub fn query(mut self, k: &str, v: &str) -> Self {
        self.query.push((k.to_string(), v.to_string()));
        self
    }

    pub fn query_all(mut self, q: Vec<(String, String)>) -> Self {
        self.query.extend(q);
        self
    }

    pub fn form(mut self, f: Vec<(String, String)>) -> Self {
        self.body = Body::Form(f);
        self
    }

    pub fn json(mut self, v: serde_json::Value) -> Self {
        self.body = Body::Json(v);
        self
    }

    /// Value of a query or form parameter, for tests.
    pub fn param(&self, k: &str) -> Option<&str> {
        let form = match &self.body {
            Body::Form(f) => f.as_slice(),
            _ => &[],
        };
        let part = match &self.body {
            Body::Multipart(p) => p.iter().find_map(|p| match p {
                Part::Text { name, value } if name == k => Some(value.as_str()),
                _ => None,
            }),
            _ => None,
        };
        self.query
            .iter()
            .chain(form.iter())
            .find(|(key, _)| key == k)
            .map(|(_, v)| v.as_str())
            .or(part)
    }

    pub fn multipart(mut self, parts: Vec<Part>) -> Self {
        self.body = Body::Multipart(parts);
        self
    }
}

#[derive(Debug, Clone)]
pub struct Response {
    pub status: u16,
    pub text: String,
    pub headers: Vec<(String, String)>,
}

impl Response {
    pub fn json(&self) -> Option<serde_json::Value> {
        serde_json::from_str(&self.text).ok()
    }

    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

pub trait Transport: Sync {
    /// Send a request. `Err` only for network-level failures; HTTP error
    /// statuses come back as a normal [`Response`].
    fn send(&self, req: &Request) -> Result<Response, String>;
}

/// Progress callback: `(chunk_sent_bytes, chunk_total_bytes, chunk_finished)`.
pub type ProgressFn = std::sync::Arc<dyn Fn(u64, u64, bool) + Send + Sync>;

struct ProgressReader<R> {
    inner: R,
    sent: u64,
    total: u64,
    last_emit: std::time::Instant,
    finished: bool,
    cb: ProgressFn,
}

impl<R: std::io::Read> ProgressReader<R> {
    fn new(inner: R, total: u64, cb: ProgressFn) -> Self {
        cb(0, total, false);
        ProgressReader {
            inner,
            sent: 0,
            total,
            last_emit: std::time::Instant::now(),
            finished: false,
            cb,
        }
    }
}

impl<R: std::io::Read> std::io::Read for ProgressReader<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self.inner.read(buf)?;
        if n == 0 {
            if !self.finished {
                self.finished = true;
                (self.cb)(self.total, self.total, true);
            }
            return Ok(0);
        }
        self.sent = (self.sent + n as u64).min(self.total);
        if self.sent >= self.total || self.last_emit.elapsed() >= Duration::from_millis(80) {
            self.last_emit = std::time::Instant::now();
            (self.cb)(self.sent, self.total, false);
        }
        Ok(n)
    }
}

/// The real transport.
pub struct UreqTransport {
    agent: ureq::Agent,
    progress: Option<ProgressFn>,
}

impl Default for UreqTransport {
    fn default() -> Self {
        let agent = ureq::AgentBuilder::new()
            .https_only(true)
            .redirects(0)
            .timeout_connect(Duration::from_secs(15))
            .timeout(Duration::from_secs(60))
            .user_agent(concat!("AppRecch/", env!("CARGO_PKG_VERSION")))
            .try_proxy_from_env(true)
            .build();
        UreqTransport { agent, progress: None }
    }
}

impl UreqTransport {
    /// Short timeouts, for checks a person is waiting on.
    pub fn quick() -> Self {
        let agent = ureq::AgentBuilder::new()
            .https_only(true)
            .redirects(0)
            .timeout_connect(Duration::from_secs(8))
            .timeout(Duration::from_secs(12))
            .user_agent(concat!("AppRecch/", env!("CARGO_PKG_VERSION")))
            .try_proxy_from_env(true)
            .build();
        UreqTransport { agent, progress: None }
    }

    /// Standard transport that reports byte-level upload progress for large bodies.
    pub fn with_progress(cb: impl Fn(u64, u64, bool) + Send + Sync + 'static) -> Self {
        UreqTransport {
            progress: Some(std::sync::Arc::new(cb)),
            ..Self::default()
        }
    }
}

impl Transport for UreqTransport {
    fn send(&self, req: &Request) -> Result<Response, String> {
        crate::network::current().allow(true)?;
        if !req.url.starts_with("https://") {
            return Err("HTTPS required".into());
        }
        let method = match req.method {
            Method::Get => "GET",
            Method::Post => "POST",
            Method::Put => "PUT",
            Method::Patch => "PATCH",
            Method::Head => "HEAD",
            Method::Delete => "DELETE",
        };
        let epoch = crate::protection::epoch()?;
        let client = crate::clients::active();
        let response = self.send_once(method, req);
        crate::network::record(client, epoch, &req.url, method, response.as_ref().ok().map(|r| r.status));
        response
    }
}

impl UreqTransport {
    fn send_once(&self, method: &'static str, req: &Request) -> Result<Response, String> {
        let mut r = self.agent.request(method, &req.url);
        for (k, v) in &req.query {
            r = r.query(k, v);
        }
        for (k, v) in &req.headers {
            r = r.set(k, v);
        }
        // Uploads can take a while on a slow line.
        if matches!(req.body, Body::Multipart(_) | Body::File(_))
            || matches!(&req.body, Body::Bytes(b) if b.len() > 256 * 1024)
        {
            r = r.timeout(Duration::from_secs(30 * 60));
        }
        let result = match &req.body {
            Body::None => r.call(),
            Body::Multipart(parts) => {
                let (reader, len) = multipart_reader(parts)?;
                let req_m = r
                    .set("Content-Type", &format!("multipart/form-data; boundary={BOUNDARY}"))
                    .set("Content-Length", &len.to_string());
                if let Some(cb) = self.progress.clone().filter(|_| len >= 256 * 1024) {
                    req_m.send(ProgressReader::new(reader, len, cb))
                } else {
                    req_m.send(reader)
                }
            }
            Body::File(path) => {
                let f = std::fs::File::open(path).map_err(|e| e.to_string())?;
                let len = f.metadata().map_err(|e| e.to_string())?.len();
                let req_f = r.set("Content-Length", &len.to_string());
                if let Some(cb) = self.progress.clone() {
                    req_f.send(ProgressReader::new(f, len, cb))
                } else {
                    req_f.send(f)
                }
            }
            Body::Form(f) => {
                let pairs: Vec<(&str, &str)> =
                    f.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
                r.send_form(&pairs)
            }
            Body::Json(v) => r.send_json(v.clone()),
            Body::Bytes(b) => {
                if let Some(cb) = self.progress.clone().filter(|_| b.len() >= 256 * 1024) {
                    let len = b.len() as u64;
                    r.set("Content-Length", &len.to_string())
                        .send(ProgressReader::new(std::io::Cursor::new(b.clone()), len, cb))
                } else {
                    r.send_bytes(b)
                }
            }
        };
        let resp = match result {
            Ok(resp) => resp,
            Err(ureq::Error::Status(_, resp)) => resp,
            // Signed URLs and private bucket hostnames stay out of diagnostics.
            Err(ureq::Error::Transport(t)) => return Err(t.kind().to_string()),
        };
        let status = resp.status();
        // An API redirect cannot authorize forwarding a custom header, a
        // package or a signed request to a second endpoint.
        if (300..400).contains(&status) {
            return Err(format!("Unexpected HTTP redirect ({status})"));
        }
        let headers: Vec<(String, String)> = resp
            .headers_names()
            .into_iter()
            .filter_map(|k| resp.header(&k).map(|v| (k, v.to_string())))
            .collect();
        let text = resp.into_string().map_err(|e| e.to_string())?;
        Ok(Response { status, text, headers })
    }
}

type Handler = Box<dyn Fn(&Request) -> Response + Send + Sync>;

/// Test transport: answers every request with `handler` and records it.
pub struct MockTransport {
    handler: Handler,
    pub requests: Mutex<Vec<Request>>,
    #[cfg(test)]
    replies: Mutex<Vec<Response>>,
}

impl MockTransport {
    pub fn new(handler: impl Fn(&Request) -> Response + Send + Sync + 'static) -> Self {
        MockTransport {
            handler: Box::new(handler),
            requests: Mutex::new(vec![]),
            #[cfg(test)]
            replies: Mutex::new(vec![]),
        }
    }

    /// Replay only hand-written mock replies. Drop the final response after
    /// the write and reject any extra call, including a silent retry.
    #[cfg(test)]
    pub(crate) fn lose_final_reply(&self, submit:impl FnOnce(&dyn Transport, &mut Vec<String>)->std::result::Result<Option<String>,(String,crate::adapters::StoreError)>) {
        self.lose_reply_at(None, "submit", submit)
    }

    #[cfg(test)]
    pub(crate) fn lose_reply_at(
        &self,
        suffix: Option<&str>,
        expected_step: &str,
        submit: impl FnOnce(&dyn Transport, &mut Vec<String>) -> std::result::Result<Option<String>, (String, crate::adapters::StoreError)>,
    ) {
        let mut replay:std::collections::VecDeque<_>=self.requests.lock().unwrap().iter()
            .map(|r|(r.method,r.url.clone())).zip(self.replies.lock().unwrap().clone()).collect();
        if let Some(suffix) = suffix {
            let index = replay.iter().rposition(|((_, url), _)| url.ends_with(suffix))
                .expect("expected write missing from successful mock");
            replay.truncate(index + 1);
        }
        let (_,last)=replay.back_mut().expect("successful mock submission");
        last.status=0;
        last.text="connection closed after write".into();
        let pending=std::sync::Arc::new(Mutex::new(replay));
        let queue=pending.clone();
        let t=MockTransport::new(move |r|{
            let mut rem=queue.lock().unwrap();
            // Already-authenticated adapters can skip an earlier token request.
            while let Some(((method,url),answer))=rem.pop_front(){
                if r.method==method && r.url==url {return answer}
            }
            panic!("unexpected request after simulated response loss");
        });
        let mut done=vec![];
        let (step,_)=submit(&t,&mut done).expect_err("lost reply must not report success");
        assert_eq!(step, expected_step);
        assert_eq!(done.iter().any(|s| s == "submit"), expected_step == "wait");
        assert!(pending.lock().unwrap().is_empty());
    }

    pub fn ok(text: &str) -> Response {
        Response {
            status: 200,
            text: text.to_string(),
            headers: vec![],
        }
    }

    pub fn ok_headers(text: &str, headers: Vec<(&str, &str)>) -> Response {
        Response {
            status: 200,
            text: text.to_string(),
            headers: headers
                .into_iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
        }
    }
}

impl Transport for MockTransport {
    fn send(&self, req: &Request) -> Result<Response, String> {
        self.requests.lock().unwrap().push(req.clone());
        let r = (self.handler)(req);
        #[cfg(test)]
        self.replies.lock().unwrap().push(r.clone());
        // Status 0 stands for a store that can't be reached.
        if r.status == 0 {
            return Err(r.text);
        }
        Ok(r)
    }
}

#[cfg(test)]
mod multipart_tests {
    use super::*;
    use std::io::Read;

    #[test]
    fn multipart_body_and_length_match() {
        let dir = std::env::temp_dir().join(format!("apprecch-mp-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("a.apk");
        std::fs::write(&f, b"APKDATA").unwrap();
        let (mut r, len) = multipart_reader(&[Part::text("type", "apk"), Part::file("file", &f, "application/vnd.android.package-archive")]).unwrap();
        let mut out = vec![];
        r.read_to_end(&mut out).unwrap();
        assert_eq!(out.len() as u64, len);
        let s = String::from_utf8(out).unwrap();
        assert!(s.contains("name=\"type\"\r\n\r\napk\r\n"));
        assert!(s.contains("filename=\"a.apk\""));
        assert!(s.contains("APKDATA\r\n"));
        assert!(s.ends_with(&format!("--{BOUNDARY}--\r\n")));
        std::fs::remove_dir_all(&dir).ok();
    }
}
