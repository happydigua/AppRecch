use super::*;
use time::{macros::format_description, Date};

pub(super) fn date(s: &str) -> Result<Date, String> {
    Date::parse(s, format_description!("[year]-[month]-[day]")).map_err(|_| BAD.into())
}
fn days(end: i64, at: i64) -> i64 {
    let delta = end.saturating_sub(at);
    if delta > 0 {
        1 + (delta - 1) / DAY
    } else {
        delta.div_euclid(DAY)
    }
}
// Compare instants, not rounded days. For a six-hour certificate the usual
// 30-day warning starts two hours before expiry, not at issuance.
fn thresholds(settings: &Settings, cert: &Certificate, managed: bool) -> BTreeSet<i64> {
    let span = cert.end.saturating_sub(cert.start).clamp(1, 90 * DAY);
    settings
        .days
        .iter()
        .map(|d| {
            let limit = if managed { (*d).min(7) } else { *d };
            (i64::from(limit) * span / 90).max(1)
        })
        .collect()
}
fn registration(target: &Target) -> Option<i64> {
    date(&target.registration)
        .ok()?
        .next_day()
        .map(|d| d.midnight().assume_utc().unix_timestamp())
}
impl Entry {
    fn cert(&self) -> Option<&Certificate> {
        if self.target.role == "file" {
            self.local.as_ref()
        } else {
            self.latest.as_ref().map(|o| &o.cert)
        }
    }
    fn tier(&self, settings: &Settings, at: i64) -> (Option<i64>, Option<i64>) {
        let tls = self.cert().and_then(|c| {
            let left = c.end.saturating_sub(at);
            thresholds(settings, c, self.target.managed)
                .into_iter()
                .find(|d| left <= *d)
        });
        let domain = registration(&self.target).and_then(|end| {
            let left = days(end, at);
            settings
                .days
                .iter()
                .map(|d| *d as i64)
                .filter(|d| left <= *d)
                .min()
        });
        (tls, domain)
    }
    pub(super) fn evaluate(self, settings: &Settings, at: i64) -> Row {
        let (tls, domain) = self.tier(settings, at);
        let mut severity = 0;
        let mut issues = Vec::new();
        let mut issue = |code: &str, n| {
            issues.push(code.to_string());
            severity = severity.max(n)
        };
        let remaining = self.cert().map(|c| days(c.end, at));
        let domain_days = registration(&self.target).map(|end| days(end, at));
        if let Some(error) = &self.error {
            // This observation failed. Do not report a cached expiry as a live failure.
            issue(error, 2);
        } else if let Some(c) = self.cert() {
            if c.start > at {
                issue("tls.early", 3)
            }
            if c.end <= at {
                issue("sg.expired", 3)
            } else if tls.is_some() {
                issue("tls.soon", if remaining <= Some(3) { 3 } else { 1 })
            }
            if let Some(o) = &self.latest {
                if !o.name_ok {
                    issue("tls.mismatch", 3)
                }
                if !o.chain_ok && c.start <= at && c.end > at {
                    issue("tls.trust", 3)
                }
                if o.name_ok && o.chain_ok && !o.verified {
                    issue("tls.handshake", 2)
                }
                if self
                    .local
                    .as_ref()
                    .is_some_and(|file| file.fingerprint != c.fingerprint)
                {
                    issue("tls.different", 2)
                }
            }
        }
        if domain_days.is_some_and(|d| d <= 0) {
            issue("tls.domainPast", 3)
        } else if domain.is_some() {
            issue("tls.domainSoon", if domain_days <= Some(3) { 3 } else { 1 })
        }
        Row {
            issues,
            severity,
            remaining,
            domain_days,
            next_check: self.next(),
            entry: self,
        }
    }
    pub(super) fn reminder(&self, settings: &Settings, at: i64) -> String {
        let row = self.clone().evaluate(settings, at);
        if row.severity == 0 {
            return String::new();
        }
        let (cert, domain) = self.tier(settings, at);
        // A normal certificate rotation does not renew the domain. It must
        // not re-trigger a domain-only alert, or vice versa.
        let observed =
            self.error.is_none() && row.issues.iter().any(|k| !k.starts_with("tls.domain"));
        format!(
            "{:?}/{:?}/{:?}/{:?}/{}",
            row.issues,
            if observed { cert } else { None },
            domain,
            self.cert().filter(|_| observed).map(|c| &c.fingerprint),
            if domain.is_some() {
                &self.target.registration
            } else {
                ""
            }
        )
    }
}

impl Book {
    // Stable anonymous UIDs let calendar clients recognise repeated exports.
    // Emit UTC for TLS instants, all-day local dates for domain registrations.
    pub(super) fn calendar(&self, at: i64) -> Result<Vec<u8>, String> {
        let fmt = format_description!("[year][month][day]T[hour][minute][second]Z");
        let stamp = |s| {
            OffsetDateTime::from_unix_timestamp(s)
                .map_err(|_| BAD)?
                .format(fmt)
                .map_err(|_| BAD)
        };
        let mut text = String::from(
            "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//AppRecch//Domains//EN\r\nCALSCALE:GREGORIAN\r\n",
        );
        let mut registrations = BTreeSet::new();
        for e in &self.entries {
            let mut event =
                |kind: &str, start: String, alarms: BTreeSet<i64>| -> Result<(), String> {
                    if e.id.len() != 32 || !e.id.bytes().all(|b| b.is_ascii_hexdigit()) {
                        return Err(IO.into());
                    }
                    text += &format!(
                    "BEGIN:VEVENT\r\nUID:{}-{kind}@apprecch.local\r\nDTSTAMP:{}\r\nSEQUENCE:{}\r\n\
                     {start}\r\nSUMMARY:AppRecch - {kind}\r\nCLASS:PRIVATE\r\n",
                    e.id, stamp(at)?, at.min(i32::MAX as i64)
                );
                    for n in alarms {
                        let duration = if n % DAY == 0 {
                            format!("P{}D", n / DAY)
                        } else {
                            format!("PT{n}S")
                        };
                        text += &format!(
                            "BEGIN:VALARM\r\nACTION:DISPLAY\r\nTRIGGER:-{duration}\r\n\
                         DESCRIPTION:AppRecch - {kind}\r\nEND:VALARM\r\n"
                        );
                    }
                    text += "END:VEVENT\r\n";
                    Ok(())
                };
            if let Some(c) = e.cert() {
                event(
                    "TLS",
                    format!("DTSTART:{}", stamp(c.end)?),
                    thresholds(&self.settings, c, e.target.managed),
                )?;
            }
            if registration(&e.target).is_some()
                && registrations.insert((&e.target.host, &e.target.registration))
            {
                event(
                    "DNS",
                    format!(
                        "DTSTART;VALUE=DATE:{}",
                        e.target.registration.replace('-', "")
                    ),
                    self.settings
                        .days
                        .iter()
                        .map(|d| i64::from(*d) * DAY)
                        .collect(),
                )?;
            }
        }
        if !text.contains("BEGIN:VEVENT") {
            return Err("tls.noDates".into());
        }
        text += "END:VCALENDAR\r\n";
        Ok(text.into_bytes())
    }
}

impl Session {
    /// No private keys or URLs enter the export. The report is deliberately local,
    /// explicit, and contains customer-specific public service metadata.
    pub fn export(&self, path: &Path, calendar: bool) -> Result<(), String> {
        let book = self.load()?;
        let suffix = if calendar { "ics" } else { "json" };
        if path
            .extension()
            .is_none_or(|s| !s.eq_ignore_ascii_case(suffix))
        {
            return Err(IO.into());
        }
        let at = now();
        let bytes = if calendar {
            book.calendar(at)?
        } else {
            let mut view = book.view(at);
            for row in &mut view.rows {
                row.entry.notified.clear()
            }
            serde_json::to_vec_pretty(&serde_json::json!({"at":at,"inventory":view}))
                .map_err(|_| IO)?
        };
        self.active()?;
        private::export(path, &bytes).map_err(|_| IO.into())
    }

    /// One active customer only. Re-evaluate on launch, timer and wake. No
    /// scheduler, account service or network connection is needed for reminders.
    pub fn tick(&self, notify: impl FnOnce() -> bool) -> Result<View, String> {
        let policy = network::current();
        if policy.allow(policy.refresh).is_ok() {
            let initial = self.load()?;
            for e in initial.entries.iter().filter(|e| e.due(now())).take(8) {
                if let Err(reason) = self.check(&e.id, &e.rev, true) {
                    if matches!(
                        reason.as_str(),
                        "tls.busy" | "network_disabled" | "network_offline"
                    ) {
                        break;
                    }
                    if reason == STALE {
                        self.active()?;
                        continue;
                    }
                    return Err(reason);
                }
            }
        }
        let book = self.load()?;
        let at = now();
        if book.settings.notify
            && book
                .entries
                .iter()
                .any(|e| e.notified != e.reminder(&book.settings, at))
        {
            self.edit(|b| {
                if !b.settings.notify {
                    return Ok(());
                }
                let changed = b.entries.iter().any(|e| {
                    let key = e.reminder(&b.settings, at);
                    !key.is_empty() && key != e.notified
                });
                if !changed || notify() {
                    for e in &mut b.entries {
                        e.notified = e.reminder(&b.settings, at)
                    }
                }
                Ok(())
            })?;
        }
        self.apply(Action::List)
    }
}
