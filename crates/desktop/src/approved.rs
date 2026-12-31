//! An App Store release must always go through a native, per-version prompt.
//! Only the language code is supplied by the webview, never the prompt text.
use apprecch_core::{
    adapters::apple_release::Selection, clients, creds::Keychain, http::UreqTransport,
};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};

fn lines(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_control() && !matches!(c,'\u{2028}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
        .take(180)
        .collect()
}

#[tauri::command]
pub async fn release_approved_version(
    app: tauri::AppHandle,
    target: Selection,
    lang: String,
) -> Result<bool, String> {
    super::blocking(move || {
        if lang.len() != 5 || !lang.bytes().all(|b| b.is_ascii_alphabetic() || b == b'-') {
            return Err("approved.verify".into());
        }
        let asset = app
            .asset_resolver()
            .get(format!("locales/{lang}.json"))
            .ok_or("approved.verify")?;
        let strings: serde_json::Value =
            serde_json::from_slice(asset.bytes()).map_err(|_| "approved.verify")?;
        let text = |key: &str| strings[key].as_str().unwrap_or("");
        if ["approved.ask", "approved.action", "cr.cancel"]
            .iter()
            .any(|k| text(k).is_empty())
        {
            return Err("approved.verify".into());
        }
        target.release(&Keychain, &UreqTransport::default(), |live| {
            let platform = if target.store == "app_store" {
                "App Store · iOS"
            } else {
                "Mac App Store · macOS"
            };
            let client = clients::load(&clients::root())
                .and_then(|list| list.clients.into_iter().find(|c| c.id == target.client))
                .map(|c| c.name)
                .filter(|n| !n.trim().is_empty())
                .unwrap_or_else(|| text("client.default").into());
            let account = clients::accounts(&clients::active_dir())
                .into_iter()
                .find(|a| a.set == "apple" && a.id == target.account)
                .map(|a| a.label)
                .filter(|n| !n.trim().is_empty())
                .unwrap_or_else(|| target.account.clone());
            let body = format!(
                "{}\n\n{platform}\n{} · {} ({})\n{} · Apple ID {}\n{} · {}\n{} · {}",
                text("approved.ask"),
                lines(&live.name),
                lines(&target.version),
                live.build,
                lines(&target.bundle),
                target.apple_id,
                text("client.label"),
                lines(&client),
                text("cr.set"),
                lines(&account)
            );
            app.dialog()
                .message(body)
                .title(format!("AppRecch · {}", text("approved.action")))
                .kind(MessageDialogKind::Warning)
                .buttons(MessageDialogButtons::OkCancelCustom(
                    text("approved.action").into(),
                    text("cr.cancel").into(),
                ))
                .blocking_show()
        })
    })
    .await
}
