use super::*;
fn entry() -> Entry {
    Entry::new(Target {
        host: "api.example".into(),
        port: 443,
        role: "service".into(),
        purpose: "api".into(),
        ..Target::default()
    })
}
fn cert(f: &str, at: i64) -> Observation {
    Observation {
        at: at * DAY,
        verified: true,
        chain_ok: true,
        name_ok: true,
        cert: Certificate {
            start: at * DAY,
            end: (at + 90) * DAY,
            names: vec!["api.example".into()],
            issuer: "Test".into(),
            fingerprint: f.repeat(64),
        },
    }
}

#[test]
fn url_paste_and_idn_normalize_without_path_or_userinfo() {
    let input = "https://BÜCHER.example:8443/example?sample=redacted#frag";
    let (host, port) = endpoint(input).unwrap();
    assert_eq!((host.as_str(), port), ("xn--bcher-kva.example", 8443));
    assert_eq!(endpoint("127.0.0.1").unwrap().1, 443);
    assert_eq!(
        endpoint("[2001:db8::2]:5443").unwrap(),
        ("2001:db8::2".into(), 5443)
    );
    assert_eq!(endpoint("2001:db8::2").unwrap().1, 443);
    for s in [
        "https://user@site.example/",
        "bad host",
        "file:///path",
        "a.example:0",
        "a.example:99999",
        "*.example.org",
        "foo..bar",
        "example.org..",
        "https://a.example\\b",
    ] {
        assert!(endpoint(s).is_err(), "invalid candidate");
    }
    let mut book = Book::default();
    let hosts = vec![input.into(), "xn--bcher-kva.example:8443".into()];
    assert_eq!(book.preview(&hosts).unwrap().len(), 1);
    book.update(
        Action::Import {
            hosts,
            apps: vec![],
        },
        &BTreeSet::new(),
    )
    .unwrap();
    let text = serde_json::to_string(&book).unwrap();
    assert!(!text.contains("sample") && !text.contains("frag"));
    assert!(book.entries.iter().all(|e| !e.target.watch));
}
#[test]
fn import_is_atomic_and_app_bindings_are_scoped() {
    let mut b = Book::default();
    let known = BTreeSet::from(["first".into(), "second".into()]);
    for (name, apps) in [
        ("bad host", vec![]),
        ("ok.example", vec!["another-client".to_owned()]),
    ] {
        assert!(b
            .update(
                Action::Import {
                    hosts: vec!["app.example".into(), name.into()],
                    apps
                },
                &known
            )
            .is_err());
        assert!(b.entries.is_empty());
    }
    b.update(
        Action::Import {
            hosts: vec!["app.example".into()],
            apps: vec!["second".into(), "first".into()],
        },
        &known,
    )
    .unwrap();
    assert_eq!(b.entries[0].target.apps, ["first", "second"]);
    assert!(b.preview(&["app.example".into()]).unwrap()[0].exists);
}

#[test]
fn separate_origin_and_cdn_and_reject_late_results() {
    let mut b = Book::default();
    let mut edge = entry();
    edge.target.role = "cdn".into();
    let mut origin = edge.target.clone();
    origin.role = "origin".into();
    origin.origin = "origin.example".into();
    b.entries.push(edge);
    b.update(
        Action::Save {
            id: String::new(),
            rev: String::new(),
            target: origin,
        },
        &BTreeSet::new(),
    )
    .unwrap();
    assert_eq!(b.entries.len(), 2);
    let row = &mut b.entries[1];
    row.record(Ok(cert("a", 0)), 0);
    row.local = Some(cert("z", 90).cert);
    let (id, rev) = (row.id.clone(), row.rev.clone());
    let mut next = row.target.clone();
    next.port = 8443;
    b.update(
        Action::Save {
            id: id.clone(),
            rev: rev.clone(),
            target: next,
        },
        &BTreeSet::new(),
    )
    .unwrap();
    assert!(b.get(&id, &rev).is_err());
    assert!(b.entries[1].latest.is_none() && b.entries[1].local.is_none());
}
#[test]
fn last_success_survives_outage_and_certificate_changes_are_compared() {
    let mut row = entry();
    let s = Settings::default();
    row.record(Ok(cert("a", 0)), 1);
    row.local = Some(cert("b", 80).cert);
    assert!(row
        .clone()
        .evaluate(&s, DAY)
        .issues
        .contains(&"tls.different".to_string()));
    row.record(Err("tls.network".into()), 91 * DAY);
    let view = row.clone().evaluate(&s, 91 * DAY);
    assert_eq!(view.issues, ["tls.network"]);
    assert_eq!(view.entry.last_good, Some(1));
    row.record(Ok(cert("a", 0)), 91 * DAY);
    assert!(row
        .clone()
        .evaluate(&s, 91 * DAY)
        .issues
        .contains(&"sg.expired".to_string()));
    row.record(Ok(cert("b", 80)), 92 * DAY);
    row.record(Ok(cert("b", 80)), 93 * DAY);
    assert_eq!(
        row.previous.as_ref().unwrap().cert.fingerprint,
        "a".repeat(64)
    );
    assert!(row.evaluate(&s, 93 * DAY).issues.is_empty());
}
#[test]
fn reminders_scale_with_lifetime_and_do_not_repeat_within_a_tier() {
    let mut r = entry();
    let s = Settings::default();
    r.record(Ok(cert("a", 0)), 1);
    assert_eq!(r.reminder(&s, 59 * DAY), "");
    assert_eq!(r.reminder(&s, 60 * DAY), r.reminder(&s, 61 * DAY));
    assert_ne!(r.reminder(&s, 60 * DAY), r.reminder(&s, 76 * DAY));
    r.target.managed = true;
    assert_eq!(r.reminder(&s, 80 * DAY), "");
    assert!(!r.reminder(&s, 83 * DAY).is_empty());
    r.target.managed = false;
    r.latest.as_mut().unwrap().cert.end = 6 * DAY;
    assert_eq!(r.reminder(&s, 3 * DAY), "");
    assert!(!r.reminder(&s, 4 * DAY).is_empty());
    assert_eq!(r.clone().evaluate(&s, 6 * DAY).issues, ["sg.expired"]);
    assert!(!r.due(7 * DAY));
    r.target.watch = true;
    assert!(!r.due(60));
    assert!(r.due(7 * DAY));
}

#[test]
fn short_lived_certificates_use_the_same_instant_for_alerts_and_calendar() {
    let mut b = Book::default();
    let mut r = entry();
    let mut obs = cert("c", 0);
    obs.cert.end = 6 * 3600;
    r.record(Ok(obs), 0);
    assert!(r.reminder(&b.settings, 4 * 3600 - 1).is_empty());
    assert!(!r.reminder(&b.settings, 4 * 3600).is_empty());
    b.entries.push(r);
    let ics = String::from_utf8(b.calendar(1).unwrap()).unwrap();
    assert!(ics.contains("TRIGGER:-PT7200S\r\n"));
    assert!(!ics.contains("TRIGGER:-P1D"));
}

#[test]
fn registration_is_not_certificate_expiry_and_calendar_is_private_and_stable() {
    let mut b = Book::default();
    let mut e = entry();
    e.record(Ok(cert("b", 0)), 1);
    e.target.registration = "1970-01-03".into();
    e.target.origin = "customer.example".into();
    b.entries.push(e);
    assert_eq!(
        b.entries[0].clone().evaluate(&b.settings, 3 * DAY).issues,
        ["tls.domainPast"]
    );
    let ics = String::from_utf8(b.calendar(1).unwrap()).unwrap();
    assert_eq!(ics.matches("BEGIN:VEVENT").count(), 2);
    assert!(ics.contains("DTSTART;VALUE=DATE:19700103\r\n"));
    assert!(ics.contains("DTSTART:19700401T000000Z\r\n"));
    assert!(ics.contains("TRIGGER:-P30D\r\n"));
    assert!(!ics.contains("example") && !ics.contains(&"b".repeat(64)));
    assert_eq!(ics.as_bytes(), b.calendar(1).unwrap());
    assert!(Book::default().calendar(1).is_err());
    assert!(reminders::date("2027-02-29").is_err());
}
#[test]
fn corrupt_file_fails_closed() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("domains.json"), b"{").unwrap();
    assert!(Book::load(dir.path()).is_err());
}

#[test]
fn bulk_preview_keeps_valid_candidates_but_never_echoes_bad_lines() {
    let mut b = Book::default();
    let input = vec![
        "ok.example".to_string(),
        "".into(),
        "https://name@domain.example/path".into(),
        "https://ok.example/page".into(),
        "/tmp/file".into(),
    ];
    let preview = b.preview(&input).unwrap();
    assert_eq!(preview.len(), 3);
    assert_eq!(preview[1].invalid_line, Some(3));
    assert_eq!(preview[2].invalid_line, Some(5));
    let data = serde_json::to_string(&preview).unwrap();
    assert!(!data.contains("name@") && !data.contains("path") && !data.contains("file"));
    assert!(b
        .update(
            Action::Import {
                hosts: input,
                apps: vec![]
            },
            &BTreeSet::new()
        )
        .is_err());
    assert!(b.entries.is_empty());
}

#[test]
fn replacing_an_offline_certificate_keeps_its_apps_and_clears_obsolete_alerts() {
    let mut b = Book::default();
    b.attach("", "", cert("a", 0).cert).unwrap();
    let e = &mut b.entries[0];
    e.target.apps = vec!["app".into()];
    e.notified = "expired".into();
    let (id, rev) = (e.id.clone(), e.rev.clone());
    assert!(b.attach(&id, &rev, cert("a", 0).cert).is_err());
    b.attach(&id, &rev, cert("b", 91).cert).unwrap();
    assert!(b.attach(&id, &rev, cert("c", 91).cert).is_err());
    assert_eq!(b.entries.len(), 1);
    let new = &b.entries[0];
    assert!(new.notified.is_empty());
    assert!(new.reminder(&b.settings, 92 * DAY).is_empty());
    assert_eq!(new.target.apps, ["app"]);
    assert_eq!(
        new.previous_file.as_ref().unwrap().fingerprint,
        "a".repeat(64)
    );
    assert_eq!(new.local.as_ref().unwrap().fingerprint, "b".repeat(64));
    assert!(!new.due(200 * DAY));
}

#[test]
fn independent_domain_deadlines_do_not_repeat_on_rotation_or_multiple_endpoints() {
    let mut e = entry();
    let mut b = Book::default();
    e.target.registration = "1970-01-10".into();
    e.record(Ok(cert("a", 0)), 1);
    let warning = e.reminder(&b.settings, DAY);
    assert!(!warning.is_empty());
    e.record(Ok(cert("b", 1)), DAY);
    assert_eq!(warning, e.reminder(&b.settings, DAY));
    let mut other = Entry::new(e.target.clone());
    other.target.role = "origin".into();
    other.target.origin = "origin.example".into();
    other.record(Ok(cert("c", 1)), DAY);
    b.entries = vec![e, other];
    let ics = String::from_utf8(b.calendar(DAY).unwrap()).unwrap();
    assert_eq!(ics.matches("SUMMARY:AppRecch - DNS").count(), 1);
    assert_eq!(ics.matches("SUMMARY:AppRecch - TLS").count(), 2);
}
