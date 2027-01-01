//! Domain commands only accept an explicit customer. The webview cannot
//! supply certificate bytes or choose arbitrary paths.
use apprecch_core::{
    clients,
    tls::{Action, Candidate, Session, View},
};
use std::{
    sync::{Condvar, LazyLock, Mutex},
    time::Duration,
};
use tauri::Emitter;
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_notification::NotificationExt;

#[tauri::command]
pub async fn domains_action(client: String, action: Action) -> Result<View, String> {
    super::blocking(move || Session::new(client)?.apply(action)).await
}

#[tauri::command]
pub async fn domains_preview(client: String, hosts: Vec<String>) -> Result<Vec<Candidate>, String> {
    super::blocking(move || Session::new(client)?.preview(hosts)).await
}

struct Dropped {
    at: std::time::Instant,
    path: std::path::PathBuf,
    session: Session,
}
static DROPPED: Mutex<Option<Dropped>> = Mutex::new(None);
pub fn remember(event: &tauri::DragDropEvent) {
    if let tauri::DragDropEvent::Drop { paths, .. } = event {
        let mut slot = DROPPED.lock().unwrap();
        *slot = None;
        if let [path] = paths.as_slice() {
            if matches!(
                path.extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase()
                    .as_str(),
                "cer" | "der" | "pem" | "crt"
            ) {
                if let Ok(session) = Session::new(clients::active()) {
                    *slot = Some(Dropped {
                        at: std::time::Instant::now(),
                        path: path.clone(),
                        session,
                    });
                }
            }
        }
    }
}
pub fn forget(all: bool) {
    let mut slot = DROPPED.lock().unwrap();
    if all
        || slot
            .as_ref()
            .is_some_and(|item| item.at.elapsed() > Duration::from_secs(15))
    {
        *slot = None;
    }
}
#[tauri::command]
pub async fn domains_file(
    app: tauri::AppHandle,
    client: String,
    id: String,
    rev: String,
    dropped: Option<String>,
) -> Result<Option<View>, String> {
    super::blocking(move || {
        let session = Session::new(client)?;
        if let Some(expected) = dropped {
            let chosen = DROPPED
                .lock()
                .unwrap()
                .take()
                .filter(|v| {
                    v.at.elapsed() < Duration::from_secs(15)
                        && v.path.to_str() == Some(expected.as_str())
                })
                .ok_or("tls.invalidFile")?;
            return chosen.session.file(id, rev, &chosen.path).map(Some);
        }
        let picked = app
            .dialog()
            .file()
            .add_filter("X.509", &["crt", "cer", "pem", "der"])
            .blocking_pick_file();
        let Some(file) = picked else { return Ok(None) };
        let path = file.into_path().map_err(|_| "tls.invalidFile")?;
        session.file(id, rev, &path).map(Some)
    })
    .await
}

#[tauri::command]
pub async fn domains_export(
    app: tauri::AppHandle,
    client: String,
    calendar: bool,
) -> Result<bool, String> {
    super::blocking(move || {
        let session = Session::new(client)?;
        let (label, ext) = if calendar {
            ("iCalendar", "ics")
        } else {
            ("JSON", "json")
        };
        let file = app
            .dialog()
            .file()
            .add_filter(label, &[ext])
            .set_file_name(format!("AppRecch-TLS.{ext}"))
            .blocking_save_file();
        let Some(file) = file else { return Ok(false) };
        let mut path = file.into_path().map_err(|_| "tls.storage")?;
        if path.extension().is_none() {
            path.set_extension(ext);
        }
        session.export(&path, calendar)?;
        Ok(true)
    })
    .await
}

// Only a generic, localized alert is shown on the lock screen. A native timer
// continues while a desktop webview is minimized. No OS daemon is installed.
#[derive(Default)]
pub(super) struct ReminderText {
    label: Mutex<String>,
    ready: Condvar,
}

impl ReminderText {
    pub(super) fn register(&self, notice: &str) {
        let notice = notice.trim();
        if notice.is_empty() {
            return;
        }
        if let Ok(mut label) = self.label.lock() {
            *label = notice.chars().take(240).collect();
            self.ready.notify_one();
        }
    }

    // WebKit can take longer than the initial timer to start. Wait for the
    // first translation so a cold start never skips a whole reminder interval.
    pub(super) fn wait_for_label(&self) -> Option<String> {
        let label = self.label.lock().ok()?;
        let label = self.ready.wait_while(label, |s| s.is_empty()).ok()?;
        Some(label.clone())
    }
}

static ALERT: LazyLock<ReminderText> = LazyLock::new(ReminderText::default);

#[tauri::command]
pub fn domains_language(notice: String) {
    ALERT.register(&notice);
}

pub fn watch(handle: tauri::AppHandle) {
    std::thread::spawn(move || {
        while let Some(label) = ALERT.wait_for_label() {
            if clients::active_dir().join("domains.json").is_file() {
                if let Ok(session) = Session::new(clients::active()) {
                    let notify = || {
                        handle
                            .notification()
                            .builder()
                            .title("AppRecch")
                            .body(&label)
                            .show()
                            .is_ok()
                    };
                    if session.tick(notify).is_ok() {
                        let _ = handle.emit("domains-changed", ());
                    }
                }
            }
            std::thread::sleep(Duration::from_secs(60));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{mpsc, Arc};

    #[test]
    fn late_webview_wakes_the_first_reminder_check() {
        let text = Arc::new(ReminderText::default());
        let watcher = Arc::clone(&text);
        let (tx, rx) = mpsc::channel();
        let worker = std::thread::spawn(move || tx.send(watcher.wait_for_label()).unwrap());
        text.register("  ");
        assert_eq!(
            rx.recv_timeout(Duration::from_millis(40)),
            Err(mpsc::RecvTimeoutError::Timeout)
        );
        text.register("检查证书");
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(5)).unwrap().as_deref(),
            Some("检查证书")
        );
        worker.join().unwrap();
    }

    #[test]
    fn early_registration_and_language_changes_keep_the_current_label() {
        let text = ReminderText::default();
        text.register("Check certificates");
        assert_eq!(text.wait_for_label().as_deref(), Some("Check certificates"));
        text.register(&"新".repeat(260));
        text.register("");
        assert_eq!(text.wait_for_label(), Some("新".repeat(240)));
    }
}
