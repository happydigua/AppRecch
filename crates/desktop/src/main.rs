// Hide the console window on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod approved;
mod domains;
mod policies;

use apprecch_core::adapters::{self, ListedApp, QueryRow, RemoteState, StoreError, Verified};
use apprecch_core::creds::{self, CredentialSet, Keychain, SetStatus, Values, Vault};
use apprecch_core::http::UreqTransport;
use tauri::Emitter;
use tauri_plugin_updater::UpdaterExt;
use apprecch_core::{release, protection, network};
use apprecch_core::{apps, backup, cache, clients, cloud, config, mcp_install, miniprogram, package, precheck, push, signing, store};

#[tauri::command]
fn app_info() -> apprecch_core::AppInfo {
    apprecch_core::app_info()
}

/// Always show the terms shipped with this build, even when offline.
#[tauri::command]
fn license_text() -> &'static str {
    include_str!("../../../LICENSE")
}

#[tauri::command]
fn list_stores() -> Vec<store::Store> {
    store::all()
}

#[tauri::command]
fn check_short_description(
    text: String,
    stores: Option<Vec<String>>,
) -> Vec<precheck::CheckResult> {
    precheck::check_short_description(&text, stores.as_deref())
}

#[derive(serde::Serialize)]
struct PrivacyState {
    network: network::Policy,
    recent: Vec<network::Activity>,
    encrypted: bool,
    locked: bool,
    temporary: Vec<String>,
}
#[tauri::command]
fn privacy_state() -> PrivacyState {
    PrivacyState {
        recent: network::recent(),
        network: network::current(), encrypted: protection::encrypted(),
        locked: protection::locked(), temporary: protection::session_keys()
    }
}
#[tauri::command]
fn save_network(policy: network::Policy) -> Result<PrivacyState,String> {
    network::save(policy)?;
    Ok(privacy_state())
}
#[tauri::command]
fn lock_vault() -> PrivacyState {
    clear_local_session();
    protection::lock();
    privacy_state()
}
#[tauri::command]
async fn unlock_vault(passphrase:String, enable:bool) -> Result<PrivacyState,String> {
    blocking(move || {
        protection::unlock(passphrase, enable)?;
        Ok(privacy_state())
    }).await
}

/// Field lists and help text. No values.
#[tauri::command]
fn credential_sets() -> Vec<CredentialSet> {
    creds::sets()
}

/// Configured or not, per set. No values.
#[tauri::command]
async fn credential_statuses() -> Vec<SetStatus> {
    blocking(|| creds::statuses(&Keychain)).await
}

/// Non-secret fields kept from an import whose secret was blank.
#[tauri::command]
fn credential_drafts() -> apprecch_core::drafts::Drafts {
    apprecch_core::drafts::load(&clients::active_dir())
}

/// Returns ONLY non-secret fields (Text, or local file paths — never secrets or inline PEM/JSON)
/// so the edit form can prefill IDs/emails without ever exposing secrets to the UI.
#[tauri::command]
async fn credential_public_values(set: String, account: Option<String>) -> Values {
    blocking(move || {
        let Some(spec) = creds::set(&set) else { return Values::new() };
        let Ok(Some(saved)) = Keychain.load(&account_key(&set, account.as_deref())) else {
            return Values::new();
        };
        saved
            .into_iter()
            .filter(|(k, v)| {
                spec.fields.iter().any(|f| {
                    f.key == k.as_str()
                        && (matches!(f.kind, creds::FieldKind::Text)
                            || (matches!(f.kind, creds::FieldKind::File) && !creds::is_inline_file_content(v)))
                })
            })
            .collect()
    })
    .await
}

/// Only the verification result leaves the backend.
#[tauri::command]
async fn save_credentials(set: String, values: Values, account: Option<String>, force: Option<bool>, session: Option<bool>) -> Result<String, String> {
    use apprecch_core::import::{check_account, Live};
    let epoch=protection::epoch()?;
    blocking(move || {
        // When updating an already-configured account, keep existing secret/file values
        // for any field the user left blank so they don't have to re-enter everything.
        let mut merged = values;
        let key=account_key(&set,account.as_deref());
        let prior=if session==Some(true){Keychain.load(&key)}else{Keychain.stored(&key)};
        if let (Some(spec), Ok(Some(existing))) = (creds::set(&set),prior) {
            for f in &spec.fields {
                if matches!(f.kind, creds::FieldKind::Secret | creds::FieldKind::File) {
                    let empty = merged.get(f.key).map(|s| s.trim().is_empty()).unwrap_or(true);
                    if empty {
                        if let Some(prev) = existing.get(f.key) {
                            if !prev.trim().is_empty() {
                                merged.insert(f.key.to_string(), prev.clone());
                            }
                        }
                    }
                }
            }
        }
        let v = creds::validate(&set, &merged)
            .map_err(|missing| format!("missing: {}", missing.join(", ")))?;
        // Ask the store first (read-only), with the current client's apps
        // to look up; a rejected account is not saved.
        let mut packages: std::collections::BTreeMap<String, Vec<String>> = Default::default();
        for app in apps::load(&apps_path()).map(|l| l.apps).unwrap_or_default() {
            for s in &app.stores {
                if let Some(p) = app.package_for(s) {
                    packages.entry(s.clone()).or_default().push(p.to_string());
                }
            }
        }
        let (live, reason, _) = check_account(&UreqTransport::quick(), &set, &v, &packages);
        let word = match live {
            Live::Rejected => return Err(format!("rejected: {reason}")),
            Live::Unreachable if force != Some(true) => return Err(format!("unreachable: {reason}")),
            Live::Unreachable | Live::Forced => "forced",
            Live::Verified => "verified",
            Live::Unchecked => "unchecked",
        };
        let id=account_key(&set, account.as_deref());
        if session == Some(true) {
            protection::remember(epoch,&id,&v)?;
            return Ok(word.to_owned());
        }
        if protection::epoch()? != epoch {return Err("session_changed".into())}
        Keychain.save(&id, &v)?;
        if account.as_deref().is_none_or(|a| a.is_empty() || a == clients::DEFAULT) {
            let _ = apprecch_core::drafts::remove(&clients::active_dir(), &set);
        }
        Ok(word.to_string())
    })
    .await
}

/// `huawei`, or `huawei#a2` for another account of the set.
fn account_key(set: &str, account: Option<&str>) -> String {
    match account.filter(|a| !a.is_empty() && *a != clients::DEFAULT) {
        Some(a) => format!("{set}#{a}"),
        None => set.to_string(),
    }
}

#[tauri::command]
async fn delete_credentials(set: String, account: Option<String>) -> Result<(), String> {
    blocking(move || Keychain.delete(&account_key(&set, account.as_deref()))).await
}

#[tauri::command]
async fn verify_credentials(set: String, account: Option<String>) -> Result<Verified, StoreError> {
    blocking(move || {
        adapters::verify(&Keychain, &UreqTransport::default(), &account_key(&set, account.as_deref()))
    })
    .await
}

// ---------- signing vault ----------

#[derive(serde::Serialize)]
struct SigningRow {
    #[serde(flatten)]
    item: signing::Item,
    days_left: Option<i64>,
    /// Apps of this client whose saved signing fingerprint matches.
    used_by: Vec<String>,
    /// Full local path to the stored keystore/certificate file.
    file_path: String,
}

fn signing_rows() -> Vec<SigningRow> {
    let now = cache::now();
    let dir = signing::default_dir();
    let lib = apps::load(&apps_path()).unwrap_or_default();
    signing::list(&dir)
        .into_iter()
        .map(|item| {
            let fps: Vec<String> = item.certs.iter().map(|c| c.sha256.to_uppercase()).collect();
            let used_by = lib
                .apps
                .iter()
                .filter(|a| a.signing.values().any(|f| fps.contains(&f.trim().to_uppercase())))
                .map(|a| a.name.clone())
                .collect();
            let file_path = signing::stored_path(&dir, &item).display().to_string();
            SigningRow { days_left: item.days_left(now), item, used_by, file_path }
        })
        .collect()
}

#[tauri::command]
async fn signing_list() -> Vec<SigningRow> {
    blocking(signing_rows).await
}

// A dropped file stays in the backend. A browser-picked file is input only.
fn signing_source(name:String, bytes:Option<Vec<u8>>, path:Option<String>)->Result<(String,Vec<u8>),String>{
    use std::io::Read;
    const LIMIT:usize=5*1024*1024;
    let (name,bytes)=match (path,bytes){
        (Some(path),None)=>{
            let p=std::path::Path::new(&path);
            if !p.is_file() || p.is_symlink() {return Err("Invalid signing file".into())}
            let mut data=Vec::new();
            std::fs::File::open(p).and_then(|f|f.take((LIMIT+1) as u64).read_to_end(&mut data))
                .map_err(|_|"Cannot read signing file")?;
            (p.file_name().ok_or("Invalid file name")?.to_string_lossy().into_owned(),data)
        },
        (None,Some(data))=>(name,data),
        _=>return Err("Choose one signing file".into())
    };
    if bytes.len()>LIMIT {return Err("file is larger than 5 MB".into())}
    Ok((name,bytes))
}

#[tauri::command]
async fn signing_inspect(name: String, bytes: Option<Vec<u8>>, path:Option<String>, password: Option<String>) -> Result<signing::Item, String> {
    blocking(move || {
        let (name,bytes)=signing_source(name,bytes,path)?;
        signing::inspect_bytes(&name,&bytes,password.as_deref())
    }).await
}

#[tauri::command]
async fn signing_add(name: String, bytes: Option<Vec<u8>>, path:Option<String>, password: Option<String>, label: Option<String>) -> Result<Vec<SigningRow>, String> {
    blocking(move || {
        let (name,bytes)=signing_source(name,bytes,path)?;
        signing::add_bytes(&signing::default_dir(), &Keychain, &name, &bytes, password.as_deref(), label.as_deref())?;
        Ok(signing_rows())
    }).await
}

#[tauri::command]
async fn signing_rename(id: String, label: String) -> Result<Vec<SigningRow>, String> {
    blocking(move || {
        signing::rename(&signing::default_dir(), &id, &label)?;
        Ok(signing_rows())
    })
    .await
}

#[tauri::command]
async fn signing_remove(id: String) -> Result<Vec<SigningRow>, String> {
    blocking(move || {
        signing::remove(&signing::default_dir(), &Keychain, &id)?;
        Ok(signing_rows())
    })
    .await
}

#[tauri::command]
async fn signing_set_password(id: String, password: String) -> Result<Vec<SigningRow>, String> {
    blocking(move || {
        signing::set_password(&signing::default_dir(), &Keychain, &id, &password)?;
        Ok(signing_rows())
    })
    .await
}

#[derive(serde::Serialize)]
struct HarmonyCsrResult {
    key_path: String,
    csr_path: String,
    csr_pem: String,
}

#[tauri::command]
async fn harmony_generate_csr(
    out_dir: String,
    common_name: String,
    org: String,
) -> Result<HarmonyCsrResult, String> {
    blocking(move || {
        let (key_pem, csr_pem) = signing::generate_harmony_key_and_csr(&common_name, &org)?;
        let dir = if out_dir.trim().is_empty() {
            signing::default_dir().join("harmony_csr")
        } else {
            std::path::PathBuf::from(out_dir.trim())
        };
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let safe: String = common_name
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
            .collect();
        let stem = if safe.trim_matches('_').is_empty() {
            format!("harmony_{}", apprecch_core::cache::now())
        } else {
            safe
        };
        let key_path = dir.join(format!("{stem}.key.pem"));
        let csr_path = dir.join(format!("{stem}.csr"));
        if out_dir.trim().is_empty(){
            signing::save_managed_key(&key_path,&key_pem)?;
        } else {
            apprecch_core::private::export(&key_path,&key_pem)?;
        }
        if let Err(e)=apprecch_core::private::export(&csr_path,csr_pem.as_bytes()){
            let _=std::fs::remove_file(key_path);
            return Err(e)
        }
        Ok(HarmonyCsrResult {
            key_path: key_path.display().to_string(),
            csr_path: csr_path.display().to_string(),
            csr_pem,
        })
    })
    .await
}

#[tauri::command]
async fn apple_signing_overview() -> Result<apprecch_core::apple_signing::AppleSigningOverview, String> {
    blocking(|| {
        let t = apprecch_core::http::UreqTransport::default();
        apprecch_core::apple_signing::list_overview(&Keychain, &t)
    })
    .await
}

#[tauri::command]
async fn apple_cert_create(
    cert_type: String,
    common_name: String,
    password: String,
) -> Result<apprecch_core::apple_signing::CreatedCertResult, String> {
    blocking(move || {
        let t = apprecch_core::http::UreqTransport::default();
        apprecch_core::apple_signing::create_certificate(
            &Keychain,
            &t,
            &signing::default_dir(),
            &cert_type,
            &common_name,
            &password,
        )
    })
    .await
}

#[tauri::command]
async fn apple_cert_revoke(cert_id: String) -> Result<(), String> {
    blocking(move || {
        let t = apprecch_core::http::UreqTransport::default();
        apprecch_core::apple_signing::revoke_certificate(&Keychain, &t, &cert_id)
    })
    .await
}

#[tauri::command]
async fn apple_device_register(
    name: String,
    udid: String,
    platform: String,
) -> Result<apprecch_core::apple_signing::AppleDevice, String> {
    blocking(move || {
        let t = apprecch_core::http::UreqTransport::default();
        apprecch_core::apple_signing::register_device(&Keychain, &t, &name, &udid, &platform)
    })
    .await
}

#[tauri::command]
async fn apple_bundle_id_create(
    name: String,
    identifier: String,
    platform: String,
) -> Result<apprecch_core::apple_signing::AppleBundleId, String> {
    blocking(move || {
        let t = apprecch_core::http::UreqTransport::default();
        apprecch_core::apple_signing::register_bundle_id(&Keychain, &t, &name, &identifier, &platform)
    })
    .await
}

#[tauri::command]
async fn apple_bundle_id_delete(bundle_id: String) -> Result<(), String> {
    blocking(move || {
        let t = apprecch_core::http::UreqTransport::default();
        apprecch_core::apple_signing::delete_bundle_id(&Keychain, &t, &bundle_id)
    })
    .await
}

#[tauri::command]
async fn apple_profile_create(
    name: String,
    profile_type: String,
    bundle_id: String,
    cert_ids: Vec<String>,
    device_ids: Vec<String>,
) -> Result<apprecch_core::apple_signing::AppleProfile, String> {
    blocking(move || {
        let t = apprecch_core::http::UreqTransport::default();
        apprecch_core::apple_signing::create_profile(
            &Keychain,
            &t,
            &signing::default_dir(),
            &name,
            &profile_type,
            &bundle_id,
            &cert_ids,
            &device_ids,
        )
    })
    .await
}

#[tauri::command]
async fn apple_profile_download(profile_id: String) -> Result<Vec<SigningRow>, String> {
    blocking(move || {
        let t = apprecch_core::http::UreqTransport::default();
        apprecch_core::apple_signing::download_profile_to_vault(
            &Keychain,
            &t,
            &signing::default_dir(),
            &profile_id,
        )?;
        Ok(signing_rows())
    })
    .await
}

#[tauri::command]
async fn apple_profile_delete(profile_id: String) -> Result<(), String> {
    blocking(move || {
        let t = apprecch_core::http::UreqTransport::default();
        apprecch_core::apple_signing::delete_profile(&Keychain, &t, &profile_id)
    })
    .await
}

// ---------- clients ----------

#[derive(serde::Serialize)]
struct ClientRow {
    #[serde(flatten)]
    client: clients::Client,
    apps: usize,
}

#[derive(serde::Serialize)]
struct ClientList {
    clients: Vec<ClientRow>,
    current: String,
}

fn client_list() -> Result<ClientList, String> {
    let root = clients::root();
    let c = clients::list(&root)?;
    Ok(ClientList {
        clients: c
            .clients
            .into_iter()
            .map(|x| {
                let apps = apps::load(&clients::dir_in(&root, &x.id).join("apps.json"))
                    .map(|l| l.apps.len())
                    .unwrap_or(0);
                ClientRow { client: x, apps }
            })
            .collect(),
        current: c.current,
    })
}

#[tauri::command]
async fn list_clients() -> Result<ClientList, String> {
    blocking(client_list).await
}

#[tauri::command]
async fn add_client(name: String, note: String) -> Result<ClientList, String> {
    blocking(move || {
        let c = clients::add(&clients::root(), &name, &note)?;
        clients::set_current(&clients::root(), &c.id)?;
        clear_local_session();
        client_list()
    })
    .await
}

#[tauri::command]
async fn update_client(id: String, name: String, note: String) -> Result<ClientList, String> {
    blocking(move || {
        clients::update(&clients::root(), &id, &name, &note)?;
        client_list()
    })
    .await
}

#[tauri::command]
async fn set_current_client(id: String) -> Result<ClientList, String> {
    blocking(move || {
        clients::set_current(&clients::root(), &id)?;
        clear_local_session();
        client_list()
    })
    .await
}

#[tauri::command]
async fn remove_client(id: String) -> Result<ClientList, String> {
    blocking(move || {
        clients::remove(&clients::root(), &creds::RawKeychain, &id)?;
        clear_local_session();
        client_list()
    })
    .await
}

#[derive(serde::Serialize)]
struct AccountRow {
    #[serde(flatten)]
    account: clients::Account,
    configured: bool,
}

/// The current client's extra accounts (beyond each set's first one).
#[tauri::command]
async fn list_accounts() -> Vec<AccountRow> {
    blocking(|| {
        clients::accounts(&clients::active_dir())
            .into_iter()
            .map(|a| {
                let configured = Keychain
                    .load(&a.key())
                    .ok()
                    .flatten()
                    .map(|v| creds::validate(&a.set, &v).is_ok())
                    .unwrap_or(false);
                AccountRow { account: a, configured }
            })
            .collect()
    })
    .await
}

#[tauri::command]
async fn add_account(set: String, label: String) -> Result<clients::Account, String> {
    blocking(move || clients::add_account(&clients::active_dir(), &set, &label)).await
}

#[tauri::command]
async fn rename_account(set: String, id: String, label: String) -> Result<(), String> {
    blocking(move || clients::rename_account(&clients::active_dir(), &set, &id, &label)).await
}

#[tauri::command]
async fn remove_account(set: String, id: String) -> Result<(), String> {
    blocking(move || clients::remove_account(&clients::active_dir(), &Keychain, &set, &id)).await
}

#[tauri::command]
async fn query_status(package: String, stores: Option<Vec<String>>) -> Vec<QueryRow> {
    blocking(move || {
        adapters::query_many(
            &Keychain,
            &UreqTransport::default(),
            &package,
            stores.as_deref(),
        )
    })
    .await
}

fn apps_path() -> std::path::PathBuf {
    apps::default_path()
}

#[tauri::command]
async fn list_apps() -> Result<apps::Library, String> {
    blocking(|| apps::load(&apps_path())).await
}

#[tauri::command]
async fn save_app(app: apps::App) -> Result<apps::Library, String> {
    blocking(move || apps::upsert(&apps_path(), app)).await
}

#[tauri::command]
async fn delete_app(id: String) -> Result<apps::Library, String> {
    blocking(move || apps::delete(&apps_path(), &id)).await
}

#[tauri::command]
async fn set_current_app(id: String) -> Result<apps::Library, String> {
    blocking(move || apps::set_current(&apps_path(), &id)).await
}

/// Live status of one app in every store it ships to.
#[tauri::command]
async fn query_app_status(handle: tauri::AppHandle, id: String, stores: Option<Vec<String>>) -> Result<cache::Cached, String> {
    blocking(move || {
        let lib = apps::load(&apps_path())?;
        let app = lib
            .apps
            .into_iter()
            .find(|a| a.id == id)
            .ok_or("no such app")?;
        check_and_notify(&handle, &app, stores.as_deref())
    })
    .await
}

// ---------- status-change notifications ----------

#[derive(serde::Serialize, serde::Deserialize, Clone)]
struct Watch {
    enabled: bool,
    /// Minutes between background checks.
    minutes: u64,
    /// UI language for notification text.
    lang: String,
}

impl Default for Watch {
    fn default() -> Self {
        Watch { enabled: true, minutes: 30, lang: "zh-CN".into() }
    }
}

fn watch_path() -> std::path::PathBuf {
    clients::root().join("watch.json")
}

fn load_watch() -> Watch {
    std::fs::read_to_string(watch_path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

#[tauri::command]
fn get_watch() -> Watch {
    load_watch()
}

#[tauri::command]
fn set_watch(enabled: bool, minutes: u64, lang: String) -> Result<Watch, String> {
    let w = Watch { enabled, minutes: minutes.clamp(10, 24 * 60), lang };
    std::fs::create_dir_all(clients::root()).map_err(|e| e.to_string())?;
    std::fs::write(watch_path(), serde_json::to_string_pretty(&w).unwrap()).map_err(|e| e.to_string())?;
    Ok(w)
}

fn status_word(s: Option<apprecch_core::Status>, zh: bool) -> &'static str {
    use apprecch_core::Status::*;
    match (s, zh) {
        (Some(Draft), true) => "草稿",
        (Some(InReview), true) => "审核中",
        (Some(Rejected), true) => "被驳回",
        (Some(Pending), true) => "待上架",
        (Some(Live), true) => "已上架",
        (Some(Withdrawn), true) => "已下架",
        (_, true) => "未知",
        (Some(Draft), false) => "draft",
        (Some(InReview), false) => "in review",
        (Some(Rejected), false) => "rejected",
        (Some(Pending), false) => "pending release",
        (Some(Live), false) => "live",
        (Some(Withdrawn), false) => "withdrawn",
        (_, false) => "unknown",
    }
}

/// Queries an app (read-only), saves the result, and shows a system
/// notification for each store whose status changed since the last check.
/// With `only`, just those stores are asked; the other rows are kept.
fn check_and_notify(handle: &tauri::AppHandle, app: &apps::App, only: Option<&[String]>) -> Result<cache::Cached, String> {
    use tauri_plugin_notification::NotificationExt;
    network::current().allow(true)?;
    if protection::locked(){return Err("vault_locked".into())}
    let path = cache::default_path();
    let old = cache::get(&path, &app.id);
    let rows = match only {
        None => adapters::query_app(&Keychain, &UreqTransport::default(), app),
        Some(only) => {
            let mut some = app.clone();
            some.stores.retain(|s| only.contains(s));
            adapters::query_app(&Keychain, &UreqTransport::default(), &some)
        }
    };
    let changed = old.map(|c| c.changes_since(&rows)).unwrap_or_default();
    let saved = cache::update(&path, &app.id, rows, only.map(|_| app.stores.as_slice()))?;
    let w = load_watch();
    if w.enabled {
        let zh = w.lang.starts_with("zh");
        for c in changed {
            let store = if zh { &c.store_zh } else { &c.store_en };
            let body = format!("{store} · {} → {}", status_word(c.from, zh), status_word(c.to, zh));
            if !protection::locked() && clients::load(&clients::root()).is_some_and(|x| x.current==clients::active()) {
                let _ = handle.notification().builder().title("AppRecch").body(body).show();
            }
        }
    }
    Ok(saved)
}

/// Checks every app of the current client now and then, while the app runs.
fn start_watcher(handle: tauri::AppHandle) {
    std::thread::spawn(move || loop {
        let w = load_watch();
        std::thread::sleep(std::time::Duration::from_secs(w.minutes.max(10) * 60));
        let policy=network::current();
        if !load_watch().enabled || policy.allow(policy.refresh).is_err() || protection::locked() {
            continue;
        }
        let _scope = clients::enter(clients::active());
        let Ok(lib) = apps::load(&apps_path()) else { continue };
        for app in lib.apps.iter().filter(|a| !a.stores.is_empty()) {
            let policy=network::current();
            if policy.allow(policy.refresh).is_err() || protection::locked() {break;}
            let _ = check_and_notify(&handle, app, None);
        }
    });
}

// ---------- command line tool and MCP connections ----------

fn exe_dir() -> Option<std::path::PathBuf> {
    std::env::current_exe()
        .ok()?
        .parent()
        .map(|p| p.to_path_buf())
}

fn cli_path() -> Option<std::path::PathBuf> {
    // AppImage mount paths become unusable when the desktop exits.
    let appimage = cfg!(target_os = "linux") && std::env::var_os("APPIMAGE").is_some();
    let dir = exe_dir();
    if appimage {
        if let Some(installed) = dirs::home_dir()
            .map(|p| p.join(".local/bin/apprecch"))
            .filter(|p| p.is_file())
        {
            return Some(installed);
        }
        return mcp_install::find_cli(None)
            .filter(|path| !dir.as_ref().is_some_and(|d| path.starts_with(d)));
    }
    mcp_install::find_cli(dir.as_deref())
}

#[derive(serde::Serialize)]
struct CliStatus {
    /// Where `apprecch` is, if found.
    path: Option<String>,
    /// A copy shipped next to this app, which can be installed.
    bundled: bool,
    install_path: Option<String>,
}

#[tauri::command]
fn cli_status() -> CliStatus {
    let bundled = exe_dir()
        .map(|d| {
            d.join(if cfg!(windows) {
                "apprecch.exe"
            } else {
                "apprecch"
            })
            .is_file()
        })
        .unwrap_or(false);
    let install_path =
        (bundled && cfg!(target_os = "linux") && std::env::var_os("APPIMAGE").is_some())
            .then(|| dirs::home_dir().map(|p| p.join(".local/bin/apprecch").display().to_string()))
            .flatten();
    CliStatus {
        path: cli_path().map(|p| p.display().to_string()),
        bundled,
        install_path,
    }
}

/// Copies the bundled command line tool to ~/.local/bin.
#[tauri::command]
async fn install_cli() -> Result<String, String> {
    blocking(|| {
        let name = if cfg!(windows) {
            "apprecch.exe"
        } else {
            "apprecch"
        };
        let src = exe_dir()
            .map(|d| d.join(name))
            .filter(|p| p.is_file())
            .ok_or("no command line tool ships with this build")?;
        let dir = dirs::home_dir()
            .ok_or("no home folder")?
            .join(".local")
            .join("bin");
        let dst = dir.join(name);
        mcp_install::install_copy(&src, &dst)?;
        Ok(dst.display().to_string())
    })
    .await
}

#[derive(serde::Serialize)]
struct McpClientRow {
    id: &'static str,
    name: &'static str,
    path: String,
    /// added, not_added, no_config, unreadable, no_cli
    state: &'static str,
    error: Option<String>,
}

#[tauri::command]
async fn mcp_clients() -> Vec<McpClientRow> {
    blocking(|| {
        let exe = cli_path();
        mcp_install::clients()
            .into_iter()
            .map(|c| {
                let (state, error) = match &exe {
                    None => ("no_cli", None),
                    Some(exe) => match mcp_install::plan(&c, exe) {
                        Ok(p) if p.unchanged => ("added", None),
                        Ok(p) if p.exists => ("not_added", None),
                        Ok(_) => ("no_config", None),
                        Err(e) => ("unreadable", Some(e)),
                    },
                };
                McpClientRow {
                    id: c.id,
                    name: c.name,
                    path: c.path.display().to_string(),
                    state,
                    error,
                }
            })
            .collect()
    })
    .await
}

/// The change connecting would make (nothing is written).
#[tauri::command]
async fn mcp_plan(client: String) -> Result<mcp_install::Plan, String> {
    blocking(move || {
        let c = mcp_install::client(&client).ok_or("unknown tool")?;
        let exe = cli_path().ok_or("install the command line tool first")?;
        mcp_install::plan(&c, &exe)
    })
    .await
}

/// Writes the change shown by `mcp_plan`, if the file still matches
/// `before`. Returns the backup's path.
#[tauri::command]
async fn mcp_apply(client: String, revision: String) -> Result<Option<String>, String> {
    blocking(move || {
        let c = mcp_install::client(&client).ok_or("unknown tool")?;
        let exe = cli_path().ok_or("install the command line tool first")?;
        let p = mcp_install::plan(&c, &exe)?;
        if p.revision != revision {
            return Err("the file changed since it was shown; check again".into());
        }
        mcp_install::apply(&p)
    })
    .await
}

/// Last known status of every app, for showing at once on start.
#[tauri::command]
async fn cached_status() -> std::collections::BTreeMap<String, cache::Cached> {
    blocking(|| cache::load(&cache::default_path())).await
}

/// Stores whose API can list the apps in an account.
#[tauri::command]
fn listable_stores() -> Vec<&'static str> {
    adapters::LISTABLE.to_vec()
}

/// The apps in the account saved for a store (read-only).
#[tauri::command]
async fn list_store_apps(store: String) -> Result<Vec<ListedApp>, StoreError> {
    blocking(move || adapters::list_apps(&Keychain, &UreqTransport::default(), &store)).await
}

/// Looks one app up in a store by package name (or the store's own app id).
#[tauri::command]
async fn lookup_store_app(
    store: String,
    package: String,
    store_app_id: Option<String>,
) -> Result<RemoteState, StoreError> {
    blocking(move || {
        adapters::query_with(
            &Keychain,
            &UreqTransport::default(),
            &store,
            package.trim(),
            store_app_id.as_deref(),
        )
    })
    .await
}

/// Adds or updates apps from what was found in stores.
#[tauri::command]
async fn import_found_apps(found: Vec<ListedApp>) -> Result<apps::Library, String> {
    blocking(move || {
        let path = apps_path();
        let mut lib = apps::load(&path)?;
        for app in apps::merge_found(&lib, &found) {
            lib = apps::upsert(&path, app)?;
        }
        Ok(lib)
    })
    .await
}

/// Resolve file references relative to the selected configuration.
fn config_base(path: &Option<String>) -> Option<std::path::PathBuf> {
    path.as_deref()
        .and_then(|s| std::path::Path::new(s).parent())
        .map(ToOwned::to_owned)
        .or_else(dirs::home_dir)
}
#[tauri::command]
async fn check_config_online(content: String, source_path: Option<String>) -> Result<apprecch_core::import::Outcome,String> {
    blocking(move || Ok(apprecch_core::import::check(&config_input(content,&source_path)?, config_base(&source_path).as_deref(), &UreqTransport::quick())))
        .await
}

#[tauri::command]
async fn release_history() -> Vec<release::JournalEntry> {
    blocking(|| release::journal(&release::journal_path()).into_iter().rev().collect()).await
}

#[tauri::command]
async fn import_config(content: String, dry_run: bool, source_path: Option<String>) -> Result<config::Report,String> {
    blocking(move || {
        Ok(config::apply_all(
            &config_input(content,&source_path)?,
            config_base(&source_path).as_deref(),
            &apprecch_core::clients::root(),
            &apprecch_core::creds::RawKeychain,
            dry_run,
        ))
    })
    .await
}

/// What the last live import changed, to undo it. Memory only.
static LAST_IMPORT: std::sync::Mutex<Option<apprecch_core::import::Undo>> = std::sync::Mutex::new(None);

/// Check a config file, check each account with its store, and save what
/// the stores accept. `force` lists accounts to save although their store
/// couldn't be reached.
#[tauri::command]
async fn import_config_live(
    content: String,
    force: Vec<String>,
    again: bool,
    source_path: Option<String>,
) -> Result<apprecch_core::import::Outcome,String> {
    let epoch=protection::epoch()?;
    blocking(move || {
        let content=config_input(content,&source_path)?;
        let (out, undo) = apprecch_core::import::import(
            &content,
            config_base(&source_path).as_deref(),
            &apprecch_core::clients::root(),
            &apprecch_core::creds::RawKeychain,
            &UreqTransport::quick(),
            &force,
        );
        let mut last = LAST_IMPORT.lock().unwrap();
        if protection::epoch()?!=epoch {return Err("session_changed".into())}
        let earlier = if again { last.take() } else { None };
        let undo = match earlier {
            Some(e) => e.then(undo),
            None => undo,
        };
        *last = (!undo.is_empty()).then_some(undo);
        Ok(out)
    })
    .await
}

/// Puts back what the last live import saved.
#[tauri::command]
async fn undo_import() -> Result<(), String> {
    let Some(undo) = LAST_IMPORT.lock().unwrap().take() else {
        return Err("nothing to undo".into());
    };
    blocking(move || undo.apply(&apprecch_core::creds::RawKeychain)).await
}

#[tauri::command]
fn config_template() -> String {
    config::template()
}

struct ConfigSelection {
    client: String, path:String, handle:String, text:String, at:std::time::Instant,
}
static PICKED:std::sync::Mutex<Option<ConfigSelection>>=std::sync::Mutex::new(None);
fn clear_local_session(){
    network::clear_recent();
    protection::clear_session();
    domains::forget(true);
    *PICKED.lock().unwrap()=None;
    *LAST_IMPORT.lock().unwrap()=None;
}
fn config_input(content:String,path:&Option<String>)->Result<String,String>{
    if let Some(path)=path {
        let picked=PICKED.lock().unwrap();
        let selected=picked.as_ref().filter(|f| f.path==*path && f.handle==content
            && f.client==clients::active() && f.at.elapsed().as_secs()<1800).ok_or("session_changed")?;
        return Ok(selected.text.clone());
    }
    if content.starts_with("local-config-"){return Err("session_changed".into())}
    Ok(content)
}

#[derive(serde::Serialize)]
struct PickedFile {
    path: String,
    name: String,
    size: u64,
    content: String,
}

/// Reads a config file dropped on the window. Only .json and .toml, up to 1 MB.
#[tauri::command]
async fn read_config_file(path: String) -> Result<PickedFile, String> {
    blocking(move || {
        let p = std::path::PathBuf::from(&path);
        let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
        if ext != "json" && ext != "toml" {
            return Err("not a .json or .toml file".into());
        }
        let size = std::fs::metadata(&p).map_err(|e| e.to_string())?.len();
        if size > 1024 * 1024 {
            return Err("file is larger than 1 MB".into());
        }
        if !p.is_file() || p.is_symlink() {return Err("Invalid config file".into())}
        let text=std::fs::read_to_string(&p).map_err(|_|"Cannot read config file")?;
        let handle=format!("local-config-{}",apprecch_core::private::id());
        *PICKED.lock().unwrap()=Some(ConfigSelection{client:clients::active(),path:path.clone(),handle:handle.clone(),text,at:std::time::Instant::now()});
        Ok(PickedFile {
            path,
            name: p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            size,
            content: handle,
        })
    })
    .await
}

/// Writes the template to Downloads and returns its path.
#[tauri::command]
async fn save_config_template() -> Result<String, String> {
    blocking(|| {
        let dir = dirs::download_dir()
            .or_else(dirs::home_dir)
            .ok_or("no Downloads folder")?;
        let path = dir.join("apprecch.json");
        if path.exists() {
            return Err(format!("{} already exists", path.display()));
        }
        std::fs::write(&path, config::template()).map_err(|e| e.to_string())?;
        Ok(path.display().to_string())
    })
    .await
}

#[derive(serde::Serialize)]
struct Inspected {
    path: String,
    info: Option<package::PackageInfo>,
    error: Option<String>,
}

/// Reads package name, version and signing certificate from each file.
#[tauri::command]
async fn inspect_packages(paths: Vec<String>) -> Vec<Inspected> {
    blocking(move || {
        paths
            .into_iter()
            .map(|p| match std::fs::metadata(&p) {
                Ok(meta) if meta.len()>16*1024*1024*1024u64 => Inspected{path:p,info:None,error:Some("too_large".into())},
                Ok(meta) if meta.is_file() => match package::parse(std::path::Path::new(&p)) {
                Ok(info) => Inspected {
                    path: p,
                    info: Some(info),
                    error: None,
                },
                Err(e) => Inspected {
                    path: p,
                    info: None,
                    error: Some(e),
                },
                },
                _=>Inspected{path:p,info:None,error:Some("unreadable".into())},
            })
            .collect()
    })
    .await
}

#[derive(serde::Serialize)]
struct ScannedPackage {
    path: String,
    modified_at: u64,
    info: Option<package::PackageInfo>,
    error: Option<String>,
}

/// Scans a fixed build folder (and 1 level of subdirectories) for the newest
/// APK / AAB / APP / HAP / IPA / MSIX packages, sorted newest-first.
#[tauri::command]
async fn scan_package_dir(dir: String) -> Result<Vec<ScannedPackage>, String> {
    blocking(move || {
        let root = std::path::PathBuf::from(dir.trim());
        if !root.is_dir() {
            return Err(format!("folder does not exist: {}", root.display()));
        }
        let exts = ["apk", "aab", "app", "hap", "ipa", "pkg", "msix", "msixbundle", "appx"];
        let mut candidates: Vec<(std::path::PathBuf, u64)> = vec![];
        let mut push_from = |d: &std::path::Path, recurse: bool| {
            let Ok(rd) = std::fs::read_dir(d) else { return };
            for entry in rd.flatten() {
                let p = entry.path();
                let name = entry.file_name().to_string_lossy().into_owned();
                if name.starts_with('.') || name == "node_modules" || name == "target" {
                    continue;
                }
                if p.is_file() {
                    let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
                    if exts.contains(&ext.as_str()) {
                        let mtime = entry
                            .metadata()
                            .ok()
                            .and_then(|m| m.modified().ok())
                            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                            .map(|d| d.as_secs())
                            .unwrap_or(0);
                        candidates.push((p, mtime));
                    }
                } else if recurse && p.is_dir() {
                    if let Ok(sub) = std::fs::read_dir(&p) {
                        for se in sub.flatten() {
                            let sp = se.path();
                            if sp.is_file() {
                                let ext = sp.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
                                if exts.contains(&ext.as_str()) {
                                    let mtime = se
                                        .metadata()
                                        .ok()
                                        .and_then(|m| m.modified().ok())
                                        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                                        .map(|d| d.as_secs())
                                        .unwrap_or(0);
                                    candidates.push((sp, mtime));
                                }
                            }
                        }
                    }
                }
            }
        };
        push_from(&root, true);
        candidates.sort_by(|a, b| b.1.cmp(&a.1));
        candidates.truncate(24);
        Ok(candidates
            .into_iter()
            .map(|(p, modified_at)| {
                let ps = p.display().to_string();
                match package::parse(&p) {
                    Ok(info) => ScannedPackage { path: ps, modified_at, info: Some(info), error: None },
                    Err(e) => ScannedPackage { path: ps, modified_at, info: None, error: Some(e) },
                }
            })
            .collect())
    })
    .await
}

/// Pre-checks the packages for each store. `versions` is each store's
/// current version code from the last status refresh.
#[tauri::command]
async fn check_packages(
    id: String,
    packages: Vec<package::PackageInfo>,
    stores: Vec<String>,
    versions: std::collections::BTreeMap<String, i64>,
) -> Result<Vec<precheck::CheckResult>, String> {
    blocking(move || {
        let lib = apps::load(&apps_path())?;
        let mut app = lib.apps.into_iter().find(|a| a.id == id).ok_or("no such app")?;
        let vault_fps: Vec<String> = signing::list(&signing::default_dir())
            .into_iter()
            .flat_map(|it| it.certs.into_iter().map(|c| c.sha256.to_uppercase()))
            .collect();
        if !vault_fps.is_empty() {
            for pkg in &packages {
                if !app.signing.contains_key(&pkg.platform) {
                    if let Some(fp) = pkg.cert_sha256.as_deref() {
                        if vault_fps.contains(&fp.trim().to_uppercase()) {
                            app.signing.insert(pkg.platform.clone(), fp.trim().to_uppercase());
                        }
                    }
                }
            }
        }
        Ok(precheck::check_packages(&app, &packages, &stores, &versions))
    })
    .await
}

fn find_app(id: &str) -> Result<apps::App, String> {
    let lib = apps::load(&apps_path())?;
    lib.apps.into_iter().find(|a| a.id == id).ok_or_else(|| "no such app".to_string())
}

/// Uses the account the app is bound to for this store, if any.
use clients::app_vault;

#[derive(serde::Serialize)]
struct MetaView {
    dir: String,
    local: apprecch_core::metadata::Listing,
    remote: apprecch_core::metadata::Listing,
    changes: Vec<apprecch_core::metadata::Change>,
}

/// The store's listing next to the files. Google Play needs explicit edit permission.
#[tauri::command]
async fn metadata_pull(app: String, store: String, allow_google_edit: Option<bool>) -> Result<MetaView, String> {
    use apprecch_core::metadata;
    blocking(move || {
        let app = find_app(&app)?;
        let dir = metadata::app_dir(&app.id);
        let v = app_vault(&app, &store, &Keychain);
        let remote = metadata::pull(v.as_ref(), &UreqTransport::default(), &app, &store, allow_google_edit.unwrap_or(false)).map_err(|e| e.to_string())?;
        let local = metadata::load(&dir, &store);
        let changes = metadata::diff(&local, &remote);
        Ok(MetaView { dir: dir.display().to_string(), local, remote, changes })
    })
    .await
}

/// Writes the store's text into the files (local only).
#[tauri::command]
async fn metadata_save(app: String, store: String, listing: apprecch_core::metadata::Listing) -> Result<usize, String> {
    blocking(move || {
        let current = find_app(&app)?;
        let dir = apprecch_core::metadata::app_dir(&current.id);
        apprecch_core::metadata::save(&dir, &store, &listing).map(|w| w.len())
    })
    .await
}

#[tauri::command]
async fn metadata_plan(app: String, store: String, allow_google_edit: Option<bool>, lang:Option<String>) -> Result<apprecch_core::metadata::PushPlan, String> {
    use apprecch_core::metadata;
    blocking(move || {
        let app = find_app(&app)?;
        let v = app_vault(&app, &store, &Keychain);
        metadata::plan_push_locale(v.as_ref(), &UreqTransport::default(), &app, &store, &metadata::app_dir(&app.id), allow_google_edit.unwrap_or(false),lang.as_deref()).map_err(|e| e.to_string())
    })
    .await
}

/// Sends the changed text once, if `confirm` matches the preview.
#[tauri::command]
async fn metadata_push(app: String, store: String, confirm: String, allow_google_edit: Option<bool>, lang:Option<String>) -> Result<usize, String> {
    use apprecch_core::metadata;
    blocking(move || {
        let app = find_app(&app)?;
        let v = app_vault(&app, &store, &Keychain);
        metadata::push_locale(v.as_ref(), &UreqTransport::default(), &app, &store, &metadata::app_dir(&app.id), &confirm, allow_google_edit.unwrap_or(false),lang.as_deref()).map_err(|e| e.to_string())
    })
    .await
}

/// Opens the app's listing folder in Finder / Explorer.
#[tauri::command]
fn metadata_open(app: String) -> Result<(), String> {
    let dir = apprecch_core::metadata::app_dir(&find_app(&app)?.id);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let opener = if cfg!(target_os = "macos") { "open" } else if cfg!(windows) { "explorer" } else { "xdg-open" };
    std::process::Command::new(opener).arg(&dir).spawn().map(|_| ()).map_err(|e| e.to_string())
}

fn external_link(raw: &str, policy: &network::Policy) -> Result<tauri::Url, String> {
    policy.allow(policy.links)?;
    let url = tauri::Url::parse(raw.trim()).map_err(|_| "err.openBrowser")?;
    if !matches!(url.scheme(), "https" | "http")
        || !url.has_host()
        || !url.username().is_empty()
        || url.password().is_some()
        || raw.chars().any(char::is_control)
    {
        return Err("err.openBrowser".into());
    }
    Ok(url)
}

#[tauri::command]
async fn open_url(url: String) -> Result<(), String> {
    blocking(move || {
        use std::process::{Command, Stdio};
        let url = external_link(&url, &network::current())?;
        #[cfg(target_os = "macos")]
        let mut cmd = Command::new("open");
        #[cfg(target_os = "windows")]
        let mut cmd = {
            let mut command = Command::new("rundll32.exe");
            command.arg("url.dll,FileProtocolHandler");
            command
        };
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        let mut cmd = Command::new("xdg-open");
        // A successfully spawned launcher can still reject the URL.
        let status = cmd
            .arg(url.as_str())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map_err(|_| "err.openBrowser")?;
        if status.success() {
            Ok(())
        } else {
            Err("err.openBrowser".into())
        }
    })
    .await
}

// ---------- listing media (icon & screenshots) ----------

#[derive(serde::Serialize)]
struct MediaView {
    assets: apprecch_core::metadata::MediaAssets,
    checks: Vec<apprecch_core::metadata::MediaCheck>,
}

fn build_media_view(app: &apps::App) -> MediaView {
    let dir = apprecch_core::metadata::app_dir(&app.id);
    let assets = apprecch_core::metadata::load_media(&dir, true);
    let checks = apprecch_core::metadata::check_media(&assets, &app.stores);
    MediaView { assets, checks }
}

#[tauri::command]
async fn media_load(app: String) -> Result<MediaView, String> {
    blocking(move || {
        let app = find_app(&app)?;
        Ok(build_media_view(&app))
    })
    .await
}

#[tauri::command]
async fn media_set_icon(app: String, path: String) -> Result<MediaView, String> {
    blocking(move || {
        let app = find_app(&app)?;
        let dir = apprecch_core::metadata::app_dir(&app.id);
        let assets = apprecch_core::metadata::set_icon_from_path(&dir, std::path::Path::new(&path))?;
        let checks = apprecch_core::metadata::check_media(&assets, &app.stores);
        Ok(MediaView { assets, checks })
    })
    .await
}

#[tauri::command]
async fn media_set_icon_bytes(app: String, bytes: Vec<u8>) -> Result<MediaView, String> {
    blocking(move || {
        let app = find_app(&app)?;
        let dir = apprecch_core::metadata::app_dir(&app.id);
        let assets = apprecch_core::metadata::set_icon_from_bytes(&dir, &bytes)?;
        let checks = apprecch_core::metadata::check_media(&assets, &app.stores);
        Ok(MediaView { assets, checks })
    })
    .await
}

#[tauri::command]
async fn media_remove_icon(app: String) -> Result<MediaView, String> {
    blocking(move || {
        let app = find_app(&app)?;
        let dir = apprecch_core::metadata::app_dir(&app.id);
        let assets = apprecch_core::metadata::remove_icon(&dir);
        let checks = apprecch_core::metadata::check_media(&assets, &app.stores);
        Ok(MediaView { assets, checks })
    })
    .await
}

#[tauri::command]
async fn media_add_screenshots(app: String, paths: Vec<String>) -> Result<MediaView, String> {
    blocking(move || {
        let app = find_app(&app)?;
        let dir = apprecch_core::metadata::app_dir(&app.id);
        let srcs: Vec<std::path::PathBuf> = paths.into_iter().map(std::path::PathBuf::from).collect();
        let assets = apprecch_core::metadata::add_screenshots_from_paths(&dir, &srcs)?;
        let checks = apprecch_core::metadata::check_media(&assets, &app.stores);
        Ok(MediaView { assets, checks })
    })
    .await
}

#[tauri::command]
async fn media_add_screenshots_bytes(app: String, files: Vec<(String, Vec<u8>)>) -> Result<MediaView, String> {
    blocking(move || {
        let app = find_app(&app)?;
        let dir = apprecch_core::metadata::app_dir(&app.id);
        let assets = apprecch_core::metadata::add_screenshots_from_bytes(&dir, &files)?;
        let checks = apprecch_core::metadata::check_media(&assets, &app.stores);
        Ok(MediaView { assets, checks })
    })
    .await
}

#[tauri::command]
async fn media_remove_screenshot(app: String, name: String) -> Result<MediaView, String> {
    blocking(move || {
        let app = find_app(&app)?;
        let dir = apprecch_core::metadata::app_dir(&app.id);
        let assets = apprecch_core::metadata::remove_screenshot(&dir, &name)?;
        let checks = apprecch_core::metadata::check_media(&assets, &app.stores);
        Ok(MediaView { assets, checks })
    })
    .await
}

#[tauri::command]
async fn media_plan(
    app: String,
    store: String,
    lang: String,
    include_icon: bool,
    include_screenshots: bool,
) -> Result<apprecch_core::metadata::MediaPushPlan, String> {
    blocking(move || {
        let app = find_app(&app)?;
        let v = app_vault(&app, &store, &Keychain);
        apprecch_core::metadata::plan_media_push(
            v.as_ref(),
            &app,
            &store,
            &apprecch_core::metadata::app_dir(&app.id),
            &lang,
            include_icon,
            include_screenshots,
        )
        .map_err(|e| e.to_string())
    })
    .await
}

#[tauri::command]
async fn media_push(
    app: String,
    store: String,
    lang: String,
    include_icon: bool,
    include_screenshots: bool,
    confirm: String,
) -> Result<usize, String> {
    blocking(move || {
        let app = find_app(&app)?;
        let v = app_vault(&app, &store, &Keychain);
        apprecch_core::metadata::push_media(
            v.as_ref(),
            &UreqTransport::default(),
            &app,
            &store,
            &apprecch_core::metadata::app_dir(&app.id),
            &lang,
            include_icon,
            include_screenshots,
            &confirm,
        )
        .map_err(|e| e.to_string())
    })
    .await
}

#[tauri::command]
async fn media_diffs(app: String, lang:Option<String>) -> Result<Vec<apprecch_core::metadata::MediaDiff>, String> {
    blocking(move || {
        let app = find_app(&app)?;
        let dir = apprecch_core::metadata::app_dir(&app.id);
        Ok(app
            .stores
            .iter()
            .map(|s| apprecch_core::metadata::diff_media_sync_for(&dir, s,lang.as_deref().unwrap_or("zh-CN")))
            .collect())
    })
    .await
}

#[derive(serde::Deserialize)]
struct ReleaseArgs {
    app: String,
    store: String,
    path: String,
    #[serde(default)]
    notes: String,
    #[serde(default)]
    notes_locale:String,
    #[serde(default)]
    media_locale:String,
    #[serde(default)]
    google_track:String,
    /// Unix seconds; none = release once approved.
    #[serde(default)]
    release_at: Option<u64>,
    #[serde(default)]
    privacy_url: Option<String>,
    #[serde(default)]
    sync_media: bool,
    #[serde(default)]
    review_info: Option<apps::ReviewInfo>,
}

// Previews may only use the URL shown in the form or explicitly saved in this app.
// Never copy a URL from another store's cache into the library during a preview.
fn resolve_privacy_url(store: &str, saved: &str, override_url: Option<String>) -> Option<String> {
    if !matches!(store, "xiaomi" | "meizu") {
        return None;
    }
    override_url.as_deref().into_iter().chain([saved])
        .map(str::trim).find(|url| !url.is_empty()).map(str::to_owned)
}

#[test]
fn privacy_url_is_scoped_to_explicit_inputs_and_relevant_stores() {
    let saved = "https://example.org/saved";
    let typed = "https://example.org/typed";
    assert_eq!(resolve_privacy_url("xiaomi", saved, Some(typed.into())).as_deref(), Some(typed));
    assert_eq!(resolve_privacy_url("meizu", saved, None).as_deref(), Some(saved));
    assert_eq!(resolve_privacy_url("xiaomi", "", None), None);
    assert_eq!(resolve_privacy_url("google_play", saved, Some(typed.into())), None);
}

impl ReleaseArgs {
    fn split(self) -> Result<(apps::App, release::ReleaseInput), String> {
        let lib = apps::load(&apps_path())?;
        let app = lib.apps.into_iter().find(|a| a.id == self.app).ok_or("no such app")?;
        let (icon, screenshots) = if self.sync_media && (self.store == "xiaomi" || self.store == "oppo" || self.store == "meizu") {
            let dir = apprecch_core::metadata::app_dir(&app.id);
            let assets = apprecch_core::metadata::load_media(&dir, false);
            let (ad_ic, ad_sc) = apprecch_core::metadata::prepare_media_for_store(
                &dir,
                &self.store,
                assets.icon.as_ref(),
                &assets.screenshots,
            )
            .map_err(|e| e.to_string())?;
            (
                ad_ic.map(|ic| std::path::PathBuf::from(ic.path)),
                ad_sc.into_iter().map(|sc| std::path::PathBuf::from(sc.path)).collect(),
            )
        } else {
            (None, vec![])
        };
        let privacy_url = resolve_privacy_url(&self.store, &app.privacy_url, self.privacy_url);
        let review_info = match self.review_info {
            Some(input) => input,
            None => apps::review(&apps_path(), &app)?,
        };
        let icp_number = (!app.icp_number.trim().is_empty()).then(|| app.icp_number.trim().to_string());
        let icp_entity = (!app.icp_entity.trim().is_empty()).then(|| app.icp_entity.trim().to_string());
        let input = release::ReleaseInput {
            store: self.store,
            package_path: self.path.into(),
            store_app_id: None,
            notes: self.notes,
            notes_locale:self.notes_locale,media_locale:self.media_locale,google_track:self.google_track,
            release_at: self.release_at,
            privacy_url,
            icon,
            screenshots,
            sync_media: self.sync_media,
            review_info,
            icp_number,
            icp_entity,
        };
        Ok((app, input))
    }
}

/// What a release to one store would send, after read-only checks.
#[tauri::command]
async fn release_plan(args: ReleaseArgs) -> Result<release::Plan, String> {
    blocking(move || {
        let (app, input) = args.split()?;
        let v = app_vault(&app, &input.store, &Keychain);
        Ok(release::plan(v.as_ref(), &UreqTransport::default(), &app, &input))
    })
    .await
}

/// Sends a release the developer previewed and confirmed with its code.
#[derive(Clone, serde::Serialize)]
struct ReleaseProgress {
    client_id: String,
    app_id: String,
    store: String,
    phase: String,
    sent: u64,
    total: u64,
    pct: u8,
    bps: u64,
}

/// Runs once; never retried.
#[tauri::command]
async fn release_execute(
    window: tauri::Window,
    args: ReleaseArgs,
    confirm: String,
    allow_repeat: bool,
) -> Result<release::Outcome, String> {
    blocking(move || {
        let (app, input) = args.split()?;
        let v = app_vault(&app, &input.store, &Keychain);
        let store_id = input.store.clone();
        let client_id = clients::active();
        let app_id = app.id.clone();
        let pkg_size = std::fs::metadata(&input.package_path).map(|m| m.len()).unwrap_or(0);
        let _ = window.emit(
            "release-progress",
            ReleaseProgress {
                client_id: client_id.clone(),
                app_id: app_id.clone(),
                store: store_id.clone(),
                phase: "starting".into(),
                sent: 0,
                total: pkg_size,
                pct: 0,
                bps: 0,
            },
        );
        let state = std::sync::Mutex::new((0u64, None::<std::time::Instant>));
        let win = window.clone();
        let transport = UreqTransport::with_progress(move |chunk_sent, chunk_total, chunk_done| {
            let mut st = state.lock().unwrap();
            let started = *st.1.get_or_insert_with(std::time::Instant::now);
            let total = pkg_size.max(st.0.saturating_add(chunk_total));
            let sent = st.0.saturating_add(chunk_sent).min(total);
            if chunk_done && chunk_total < pkg_size {
                st.0 = st.0.saturating_add(chunk_total);
            }
            let elapsed = started.elapsed().as_secs_f64().max(0.05);
            let bps = (sent as f64 / elapsed) as u64;
            let pct = if total > 0 {
                ((sent.saturating_mul(100)) / total).min(100) as u8
            } else {
                0
            };
            let phase = if (chunk_done && sent >= total) || pct >= 100 {
                "finalizing"
            } else {
                "uploading"
            };
            let _ = win.emit(
                "release-progress",
                ReleaseProgress {
                    client_id: client_id.clone(),
                    app_id: app_id.clone(),
                    store: store_id.clone(),
                    phase: phase.into(),
                    sent,
                    total,
                    pct,
                    bps,
                },
            );
        });
        release::execute(v.as_ref(), &transport, &app, &input, &confirm, &release::journal_path(), allow_repeat)
    })
    .await
}

/// Records the signing certificate the developer confirmed for an app.
#[tauri::command]
async fn set_app_signing(
    id: String,
    platform: String,
    fingerprint: String,
) -> Result<apps::Library, String> {
    blocking(move || {
        let lib = apps::load(&apps_path())?;
        let mut app = lib
            .apps
            .into_iter()
            .find(|a| a.id == id)
            .ok_or("no such app")?;
        app.signing.insert(platform, fingerprint);
        apps::upsert(&apps_path(), app)
    })
    .await
}

/// Backup destinations: bucket settings only, never keys.
#[tauri::command]
async fn backup_destinations() -> Result<Vec<cloud::Destination>, String> {
    blocking(|| cloud::list(&cloud::default_path())).await
}

/// Keys go from the form straight into the local secrets file. Leaving both empty
/// when editing keeps the saved keys.
#[tauri::command]
async fn save_backup_destination(
    dest: cloud::Destination,
    access_key_id: String,
    secret_access_key: String,
) -> Result<cloud::Destination, String> {
    blocking(move || {
        let keys = if access_key_id.trim().is_empty() && secret_access_key.trim().is_empty() {
            None
        } else {
            Some((access_key_id, secret_access_key))
        };
        cloud::save(&cloud::default_path(), &Keychain, dest, keys)
    })
    .await
}

#[tauri::command]
async fn remove_backup_destination(id: String) -> Result<(), String> {
    blocking(move || cloud::remove(&cloud::default_path(), &Keychain, &id)).await
}

#[tauri::command]
async fn test_backup_destination(id: String) -> Result<String, String> {
    blocking(move || {
        let d = cloud::find(&cloud::default_path(), &id)?;
        cloud::test(&UreqTransport::default(), &Keychain, &d)
    })
    .await
}

#[derive(serde::Serialize)]
struct CloudBackupResult {
    uploaded: cloud::Uploaded,
    summary: backup::Summary,
}

#[tauri::command]
async fn backup_to_destination(
    id: String,
    passphrase: String,
) -> Result<CloudBackupResult, String> {
    blocking(move || {
        let d = cloud::find(&cloud::default_path(), &id)?;
        let (uploaded, summary) =
            cloud::backup_credentials(&UreqTransport::default(), &Keychain, &d, &passphrase)?;
        Ok(CloudBackupResult { uploaded, summary })
    })
    .await
}

#[derive(serde::Serialize)]
struct ExportResult {
    path: String,
    summary: backup::Summary,
}

/// Writes the encrypted export to the Downloads folder (or home) and says where.
#[tauri::command]
async fn export_credentials(passphrase: String) -> Result<ExportResult, String> {
    blocking(move || {
        let (bytes, summary) = backup::export_all(
            &Keychain,
            &passphrase,
            Some(&apprecch_core::signing::default_dir()),
        )?;
        let dir = dirs::download_dir()
            .or_else(dirs::home_dir)
            .ok_or("no Downloads folder")?;
        let path = dir.join(backup::default_file_name());
        apprecch_core::private::export(&path, &bytes)?;
        Ok(ExportResult {
            path: path.display().to_string(),
            summary,
        })
    })
    .await
}

/// `content` is the export file the user picked, read by the page.
#[tauri::command]
async fn preview_restore(content: String, passphrase: String) -> Result<backup::Preview, String> {
    blocking(move || backup::preview(&Keychain, content.as_bytes(), &passphrase, &clients::active_dir())).await
}

#[tauri::command]
async fn import_credentials(
    content: String,
    passphrase: String,
) -> Result<backup::Summary, String> {
    blocking(move || {
        backup::import_all(
            &Keychain,
            content.as_bytes(),
            &passphrase,
            &backup::default_files_dir(),
            Some(&apprecch_core::signing::default_dir()),
        )
    })
    .await
}

// ---------- mini programs ----------

#[tauri::command]
async fn mp_list() -> Result<Vec<miniprogram::MiniProgramView>, String> {
    blocking(|| miniprogram::list_views(&miniprogram::default_path(), &Keychain)).await
}

#[tauri::command]
async fn mp_env() -> miniprogram::EnvStatus {
    blocking(miniprogram::check_env).await
}

#[tauri::command]
async fn mp_inspect_dir(dir: String) -> miniprogram::InspectResult {
    blocking(move || miniprogram::inspect_dir(std::path::Path::new(dir.trim()))).await
}

#[tauri::command]
async fn mp_save(
    item: miniprogram::MiniProgram,
    private_key: Option<String>,
    mcp_upload: Option<bool>,
) -> Result<Vec<miniprogram::MiniProgramView>, String> {
    blocking(move || {
        let path = miniprogram::default_path();
        miniprogram::save_project(
            &path,
            &Keychain,
            item,
            private_key,
            mcp_upload.unwrap_or(false),
        )?;
        miniprogram::list_views(&path, &Keychain)
    })
    .await
}

#[tauri::command]
async fn mp_mark(
    id: String,
    version: String,
    at: u64,
    from: String,
    state: String,
) -> Result<Vec<miniprogram::MiniProgramView>, String> {
    blocking(move || {
        let path = miniprogram::default_path();
        miniprogram::mark(&path, &id, &version, at, &from, &state)?;
        miniprogram::list_views(&path, &Keychain)
    })
    .await
}

#[tauri::command]
async fn mp_delete(id: String) -> Result<Vec<miniprogram::MiniProgramView>, String> {
    blocking(move || {
        let path = miniprogram::default_path();
        miniprogram::delete(&path, &Keychain, &id)?;
        miniprogram::list_views(&path, &Keychain)
    })
    .await
}

#[tauri::command]
async fn mp_upload(
    id: String,
    version: String,
    desc: String,
) -> Result<miniprogram::UploadResult, String> {
    blocking(move || {
        miniprogram::upload(&miniprogram::default_path(), &Keychain, &id, &version, &desc)
    })
    .await
}

#[tauri::command]
async fn mp_preview(id: String, desc: String) -> Result<miniprogram::UploadResult, String> {
    blocking(move || {
        miniprogram::preview(&miniprogram::default_path(), &Keychain, &id, &desc)
    })
    .await
}

/// Keychain and network calls block, so keep them off the UI thread.
async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    let client = clients::active();
    tauri::async_runtime::spawn_blocking(move || {
        let _scope = clients::enter(client);
        f()
    })
        .await
        .expect("background task panicked")
}

#[derive(serde::Serialize)]
struct UpdateInfo {
    available: bool,
    current_version: String,
    version: Option<String>,
    body: Option<String>,
    date: Option<String>,
    mandatory: bool,
    min_version: Option<String>,
}

fn parse_semver_tuple(v: &str) -> Option<(u64, u64, u64)> {
    let clean = v.trim().trim_start_matches(['v', 'V']);
    let core = clean.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next().unwrap_or("0").parse().ok()?;
    let patch = parts.next().unwrap_or("0").parse().ok()?;
    Some((major, minor, patch))
}

fn version_lt(current: &str, min_ver: &str) -> bool {
    match (parse_semver_tuple(current), parse_semver_tuple(min_ver)) {
        (Some(c), Some(m)) => c < m,
        _ => false,
    }
}

/// Parse optional `[force-update]`, `[mandatory]`, `<!-- force-update -->`,
/// `[min-version: x.y.z]`, or `<!-- min-version: x.y.z -->` directives from
/// release notes, and return `(mandatory, min_version, cleaned_body)`.
fn parse_update_policy(
    body: Option<&str>,
    current_version: &str,
) -> (bool, Option<String>, Option<String>) {
    let Some(raw) = body else {
        return (false, None, None);
    };
    let mut mandatory = false;
    let mut min_version: Option<String> = None;
    let mut kept_lines = Vec::new();

    for line in raw.lines() {
        let trimmed = line.trim();
        let lower = trimmed.to_ascii_lowercase();
        if lower == "[force-update]"
            || lower == "[mandatory]"
            || lower == "<!-- force-update -->"
            || lower == "<!-- mandatory -->"
        {
            mandatory = true;
            continue;
        }
        if let Some(rest) = lower
            .strip_prefix("[min-version:")
            .and_then(|s| s.strip_suffix(']'))
            .or_else(|| {
                lower
                    .strip_prefix("<!-- min-version:")
                    .and_then(|s| s.strip_suffix("-->"))
            })
        {
            let mv = rest.trim().trim_start_matches('v').to_string();
            if !mv.is_empty() {
                if version_lt(current_version, &mv) {
                    mandatory = true;
                }
                min_version = Some(mv);
            }
            continue;
        }
        if lower.contains("[force-update]")
            || lower.contains("[mandatory]")
            || lower.contains("<!-- force-update -->")
        {
            mandatory = true;
        }
        kept_lines.push(line);
    }

    let cleaned = kept_lines.join("\n").trim().to_string();
    let cleaned_body = if cleaned.is_empty() { None } else { Some(cleaned) };
    (mandatory, min_version, cleaned_body)
}

#[tauri::command]
async fn apple_availability(
    target: adapters::apple_availability::Target,
) -> Result<adapters::apple_availability::Report, String> {
    blocking(move || target.read(&Keychain, &UreqTransport::quick())).await
}

#[tauri::command]
fn push_channels() -> Vec<push::ChannelSpec> {
    push::channels()
}

#[tauri::command]
async fn push_statuses(app: String) -> Result<Vec<push::ChannelStatus>, String> {
    blocking(move || {
        let v = clients::ClientVaultRef(&Keychain);
        Ok(push::statuses(&v, &app))
    })
    .await
}

#[tauri::command]
async fn push_public_values(app: String, channel: String) -> Result<Values, String> {
    blocking(move || {
        let v = clients::ClientVaultRef(&Keychain);
        Ok(push::public_values(&v, &app, &channel))
    })
    .await
}

#[tauri::command]
async fn push_save(app: String, channel: String, values: Values) -> Result<(), String> {
    blocking(move || {
        let v = clients::ClientVaultRef(&Keychain);
        push::save(&v, &app, &channel, &values)
    })
    .await
}

#[tauri::command]
async fn push_delete(app: String, channel: String) -> Result<(), String> {
    blocking(move || {
        let v = clients::ClientVaultRef(&Keychain);
        push::delete(&v, &app, &channel)
    })
    .await
}

#[tauri::command]
async fn push_export_env(app: String) -> Result<String, String> {
    blocking(move || {
        let v = clients::ClientVaultRef(&Keychain);
        let path = clients::active_dir()
            .join("exports")
            .join(format!("AppRecch-push-{}.env", apprecch_core::private::id()));
        apprecch_core::private::export(&path, push::export_env(&v, &app).as_bytes())?;
        Ok(path.display().to_string())
    })
    .await
}

#[tauri::command]
async fn push_export_agc_json(app: String) -> Result<String, String> {
    blocking(move || {
        let v = clients::ClientVaultRef(&Keychain);
        let path = clients::active_dir()
            .join("exports")
            .join(format!("AppRecch-push-{}.json", apprecch_core::private::id()));
        apprecch_core::private::export(&path, push::export_huawei_agc_json(&v, &app).as_bytes())?;
        Ok(path.display().to_string())
    })
    .await
}

#[tauri::command]
async fn push_send_test(
    app: String,
    channel: String,
    req: push::TestPushRequest,
) -> Result<push::TestPushResult, String> {
    blocking(move || {
        let lib = apps::load(&apps_path()).unwrap_or_default();
        let default_pkg = lib
            .apps
            .iter()
            .find(|a| a.id == app)
            .map(|a| a.android_package.trim().to_string())
            .filter(|s| !s.is_empty());
        let v = clients::ClientVaultRef(&Keychain);
        push::send_test(&v, &UreqTransport::default(), &app, &channel, default_pkg.as_deref(), &req)
    })
    .await
}

#[tauri::command]
async fn check_update(app: tauri::AppHandle, automatic: Option<bool>) -> Result<UpdateInfo, String> {
    let policy=network::current();
    policy.allow(automatic!=Some(true) || policy.updates)?;
    let current_version = app.package_info().version.to_string();
    let updater = app.updater().map_err(|e| e.to_string())?;
    match updater.check().await.map_err(|e| e.to_string())? {
        Some(update) => {
            let (mandatory, min_version, body) =
                parse_update_policy(update.body.as_deref(), &current_version);
            Ok(UpdateInfo {
                available: true,
                current_version,
                version: Some(update.version),
                body,
                date: update.date.map(|d| d.to_string()),
                mandatory,
                min_version,
            })
        }
        None => Ok(UpdateInfo {
            available: false,
            current_version,
            version: None,
            body: None,
            date: None,
            mandatory: false,
            min_version: None,
        }),
    }
}

#[tauri::command]
async fn install_update(app: tauri::AppHandle) -> Result<(), String> {
    network::current().allow(true)?;
    let updater = app.updater().map_err(|e| e.to_string())?;
    let Some(update) = updater.check().await.map_err(|e| e.to_string())? else {
        return Err("Already on the latest version".into());
    };
    let handle = app.clone();
    let downloaded = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
    let dl = downloaded.clone();
    update
        .download_and_install(
            move |chunk, total| {
                let done = dl.fetch_add(chunk as u64, std::sync::atomic::Ordering::Relaxed) + chunk as u64;
                let _ = handle.emit(
                    "update-progress",
                    serde_json::json!({ "downloaded": done, "total": total }),
                );
            },
            || {},
        )
        .await
        .map_err(|e| e.to_string())?;
    app.restart();
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .on_window_event(|_, event| {
            if let tauri::WindowEvent::DragDrop(drop) = event { domains::remember(drop); }
        })
        .on_webview_event(|_, event| {
            if let tauri::WebviewEvent::DragDrop(drop) = event { domains::remember(drop); }
        })
        .setup(|app| {
            start_watcher(app.handle().clone());
            domains::watch(app.handle().clone());
            policies::watch(app.handle().clone());
            std::thread::spawn(|| loop {
                std::thread::sleep(std::time::Duration::from_secs(30));
                let _=protection::epoch();
                domains::forget(false);
                let mut picked=PICKED.lock().unwrap();
                if picked.as_ref().is_some_and(|f|f.at.elapsed().as_secs()>=1800){*picked=None;}
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            app_info,
            license_text,
            approved::release_approved_version,
            apple_availability,
            domains::domains_action,
            domains::domains_preview,
            domains::domains_file,
            domains::domains_export,
            domains::domains_language,
            policies::list_policies,
            policies::mark_policy,
            policies::notify_policies,
            policies::policies_language,
            get_watch,
            set_watch,
            import_config_live,
            metadata_pull,
            metadata_save,
            metadata_plan,
            metadata_push,
            metadata_open,
            open_url,
            scan_package_dir,
            media_load,
            media_set_icon,
            media_set_icon_bytes,
            media_remove_icon,
            media_add_screenshots,
            media_add_screenshots_bytes,
            media_remove_screenshot,
            media_plan,
            media_push,
            media_diffs,
            credential_drafts,
            credential_public_values,
            release_plan,
            release_execute,
            undo_import,
            list_stores,
            check_short_description,
            credential_sets,
            credential_statuses,
            save_credentials,
            delete_credentials,
            verify_credentials,
            query_status,
            export_credentials,
            preview_restore,
            import_credentials,
            list_apps,
            save_app,
            delete_app,
            set_current_app,
            query_app_status,
            import_config,
            save_config_template,
            backup_destinations,
            save_backup_destination,
            remove_backup_destination,
            test_backup_destination,
            backup_to_destination,
            inspect_packages,
            check_packages,
            set_app_signing,
            cached_status,
            release_history,
            check_config_online,
            cli_status,
            list_clients,
            signing_list,
            signing_inspect,
            signing_add,
            privacy_state, save_network, unlock_vault, lock_vault,
            signing_rename,
            signing_remove,
            signing_set_password,
            harmony_generate_csr,
            apple_signing_overview,
            apple_cert_create,
            apple_cert_revoke,
            apple_device_register,
            apple_bundle_id_create,
            apple_bundle_id_delete,
            apple_profile_create,
            apple_profile_download,
            apple_profile_delete,
            config_template,
            read_config_file,
            add_client,
            update_client,
            set_current_client,
            remove_client,
            list_accounts,
            add_account,
            rename_account,
            remove_account,
            install_cli,
            mcp_clients,
            mcp_plan,
            mcp_apply,
            listable_stores,
            list_store_apps,
            lookup_store_app,
            import_found_apps,
            mp_list,
            mp_env,
            mp_inspect_dir,
            mp_save,
            mp_mark,
            mp_delete,
            mp_upload,
            mp_preview,
            push_channels,
            push_statuses,
            push_public_values,
            push_save,
            push_delete,
            push_export_env,
            push_export_agc_json,
            push_send_test,
            check_update,
            install_update
        ])
        .run(tauri::generate_context!())
        .expect("error while running AppRecch");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn external_links_respect_network_settings_and_web_schemes() {
        let mut policy = network::Policy::default();
        for channel in push::channels() {
            assert!(external_link(channel.console_url, &policy).is_ok());
        }
        for raw in [
            "",
            "javascript:noop()",
            "file:///test",
            "https://user@example.org/",
            "https://example.org/\n",
        ] {
            assert!(external_link(raw, &policy).is_err());
        }
        let url = "https://example.org/";
        policy.links = false;
        assert_eq!(external_link(url, &policy).unwrap_err(), "network_disabled");
        policy.offline = true;
        assert_eq!(external_link(url, &policy).unwrap_err(), "network_offline");
    }

    #[test]
    fn update_policy_normal_force_and_min_version() {
        let (m, mv, body) = parse_update_policy(Some("常规优化与修复"), "0.1.5");
        assert!(!m);
        assert_eq!(mv, None);
        assert_eq!(body.as_deref(), Some("常规优化与修复"));

        let (m, _, body) = parse_update_policy(Some("[force-update]\n安全修复"), "0.1.5");
        assert!(m);
        assert_eq!(body.as_deref(), Some("安全修复"));

        let (m, mv, body) =
            parse_update_policy(Some("<!-- min-version: 0.1.6 -->\n协议升级"), "0.1.5");
        assert!(m);
        assert_eq!(mv.as_deref(), Some("0.1.6"));
        assert_eq!(body.as_deref(), Some("协议升级"));

        let (m, mv, _) =
            parse_update_policy(Some("<!-- min-version: 0.1.5 -->\n协议升级"), "0.1.5");
        assert!(!m);
        assert_eq!(mv.as_deref(), Some("0.1.5"));
    }
}
