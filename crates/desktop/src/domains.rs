//! Domain commands only accept an explicit customer. The webview cannot
//! supply certificate bytes or choose arbitrary paths.
use apprecch_core::{
    clients,
    tls::{Action, Candidate, Session, View},
};
use std::{sync::Mutex, time::Duration};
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
static ALERT: Mutex<String> = Mutex::new(String::new());
#[tauri::command]
pub fn domains_language(notice: String) {
    if let Ok(mut msg) = ALERT.lock() {
        *msg = notice.chars().take(240).collect();
    }
}

pub fn watch(handle: tauri::AppHandle) {
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(4));
        loop {
            let label = ALERT.lock().map(|m| m.clone()).unwrap_or_default();
            if !label.is_empty() && clients::active_dir().join("domains.json").is_file() {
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
