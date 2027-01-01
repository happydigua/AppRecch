//! Store rule reminders for the current client. The webview can only mark a
//! bundled rule as handled; it never supplies rule text or file paths.
use apprecch_core::{
    apps::{self, App},
    clients,
    policies::{self, Mark, View},
};
use std::{path::PathBuf, sync::LazyLock, time::Duration};
use tauri_plugin_notification::NotificationExt;

use super::domains::ReminderText;

fn current() -> Result<(PathBuf, Vec<App>), String> {
    let dir = clients::active_dir();
    let apps = apps::load(&dir.join("apps.json"))?.apps;
    Ok((dir, apps))
}

#[tauri::command]
pub async fn list_policies() -> Result<View, String> {
    super::blocking(|| {
        let (dir, apps) = current()?;
        policies::view(&dir, &apps, policies::today())
    })
    .await
}

#[tauri::command]
pub async fn mark_policy(key: String, mark: Option<Mark>) -> Result<View, String> {
    super::blocking(move || {
        let (dir, apps) = current()?;
        policies::mark(&dir, &apps, &key, mark)?;
        policies::view(&dir, &apps, policies::today())
    })
    .await
}

#[tauri::command]
pub async fn notify_policies(on: bool) -> Result<View, String> {
    super::blocking(move || {
        let (dir, apps) = current()?;
        policies::set_notify(&dir, on)?;
        policies::view(&dir, &apps, policies::today())
    })
    .await
}

static ALERT: LazyLock<ReminderText> = LazyLock::new(ReminderText::default);

#[tauri::command]
pub fn policies_language(notice: String) {
    ALERT.register(&notice);
}

/// Runs while the app is open. Reads bundled dates only, no network.
pub fn watch(handle: tauri::AppHandle) {
    std::thread::spawn(move || {
        while let Some(label) = ALERT.wait_for_label() {
            if let Ok((dir, apps)) = current() {
                let _ = policies::tick(&dir, &apps, policies::today(), || {
                    handle.notification().builder().title("AppRecch").body(&label).show().is_ok()
                });
            }
            std::thread::sleep(Duration::from_secs(300));
        }
    });
}
