//! Releasing from a chat: `prepare_release` checks and previews every store
//! without sending anything, `submit_release` sends the stores the user
//! approved from that preview, `get_release_progress` follows the upload.
//!
//! The confirmation codes of [`release::plan`] stay in this process, so a
//! submission is always tied to one preview: a changed package, listing or
//! store state is refused, and nothing is ever retried.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use apprecch_core::apps::{self, App, ReviewInfo};
use apprecch_core::creds::{Keychain, Vault};
use apprecch_core::http::{Transport, UreqTransport};
use apprecch_core::package::{self, PackageInfo};
use apprecch_core::release::{self, Outcome, Plan, ReleaseInput, Severity};
use apprecch_core::{clients, protection, store};
use serde_json::{json, Value};

/// Uploads outlast the tool-call limit of many AI tools (60 s in some), so a
/// call answers after this long and the upload goes on in the background.
const WAIT: Duration = Duration::from_secs(40);
/// Previews kept in memory; the oldest idle ones are dropped.
const KEEP: usize = 20;

/// Where a release reads accounts from and sends to. Replaced in tests.
#[derive(Clone)]
struct Env {
    vault: Arc<dyn Vault + Send + Sync>,
    transport: Arc<dyn Transport + Send + Sync>,
    /// Default: the submission log of the release's client.
    journal: Option<PathBuf>,
    wait: Duration,
}

impl Env {
    fn real() -> Self {
        Env {
            vault: Arc::new(Keychain),
            transport: Arc::new(UreqTransport::default()),
            journal: None,
            wait: WAIT,
        }
    }
}

enum State {
    /// Can't be submitted; the plan or `problem` says why.
    Blocked,
    Ready,
    Waiting,
    Sending,
    Finished(Outcome),
    /// Refused before anything was sent.
    Refused(String),
    /// The upload ended without a result.
    Interrupted,
}

struct Item {
    store: String,
    input: ReleaseInput,
    plan: Option<Plan>,
    problem: Option<String>,
    state: State,
}

struct Job {
    id: String,
    client: String,
    app: App,
    items: Vec<Item>,
}

impl Job {
    fn running(&self) -> bool {
        self.items.iter().any(|i| matches!(i.state, State::Waiting | State::Sending))
    }
}

type Shared = Arc<Mutex<Job>>;
static JOBS: Mutex<Vec<Shared>> = Mutex::new(vec![]);
static WORKERS: Mutex<Vec<JoinHandle<()>>> = Mutex::new(vec![]);

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn tools() -> Vec<Value> {
    let release_id = json!({"type": "string", "description": "The release_id returned by prepare_release"});
    vec![
        json!({
            "name": "list_apps",
            "title": "List apps",
            "description": "List the user's apps in AppRecch: name, package ids, the stores each one ships to, its build folder (package_dir), and which one is current. Use it to match the app the user names, or the project you are working in, by package id.",
            "inputSchema": {"type": "object", "properties": {}, "additionalProperties": false},
            "annotations": {"readOnlyHint": true, "openWorldHint": false}
        }),
        json!({
            "name": "prepare_release",
            "title": "Prepare a release",
            "description": "First step whenever the user asks to release, publish, upload or submit a new version (for example \"release the new version\", \"upload it to the App Store\", \"upload to all stores\"). Finds the right package file for each store, compares it with the store's current version and checks it. Sends nothing. Returns a release_id and, per store, the version and file that would go out and any problems. Show the user the stores, versions, release notes and problems, and ask for their go-ahead before submit_release.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "app": {"type": "string", "description": "App name, id or package id. Default: the current app in AppRecch. When working in a project, pass its package id so the right app is used"},
                    "stores": {"type": "array", "items": {"type": "string"}, "description": "Store ids, e.g. [\"app_store\"]. Omit for all of the app's stores"},
                    "packages": {"type": "array", "items": {"type": "string"}, "description": "Absolute paths of the built packages (APK, AAB, .app, IPA, PKG, MSIX) or of folders that hold them. Omit to use the app's build folder set in AppRecch. Build the release packages first if there are none"},
                    "notes": {"type": "string", "description": "What's new in this version, as users will read it in the store. If the user gave none, write a short draft from the recent changes and show it with the preview"},
                    "notes_locale": {"type": "string", "description": "Language of the notes, BCP 47. Default: zh-CN, or en-US for Google Play and Amazon"},
                    "google_track": {"type": "string", "enum": ["production", "beta", "alpha", "qa"], "description": "Google Play track. Default: production"},
                    "release_at": {"type": "string", "description": "Go live at this time after approval, e.g. 2027-12-20T10:00+08:00. Omit to go live once approved. Only some stores support it"}
                },
                "additionalProperties": false
            },
            "annotations": {"readOnlyHint": true, "openWorldHint": true}
        }),
        json!({
            "name": "submit_release",
            "title": "Upload and submit for review",
            "description": "Upload the prepared packages and submit them for store review. This reaches the real stores and can't be undone from here. Call it only after the user has seen the prepare_release preview and agreed, and only with the stores they agreed to. Each store is sent once and never retried. Large uploads continue in the background: while `running` is true, call get_release_progress until it is false.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "release_id": release_id,
                    "stores": {"type": "array", "items": {"type": "string"}, "minItems": 1, "description": "The store ids the user agreed to send"}
                },
                "required": ["release_id", "stores"],
                "additionalProperties": false
            },
            "annotations": {"readOnlyHint": false, "destructiveHint": true, "idempotentHint": false, "openWorldHint": true}
        }),
        json!({
            "name": "get_release_progress",
            "title": "Get upload progress",
            "description": "Get the result per store of a submitted release. Waits up to 40 seconds for it to finish. This is about the upload; for the store's review afterwards use get_release_status.",
            "inputSchema": {
                "type": "object",
                "properties": {"release_id": release_id},
                "required": ["release_id"],
                "additionalProperties": false
            },
            "annotations": {"readOnlyHint": true, "openWorldHint": false}
        }),
    ]
}

/// Runs one of this module's tools; `None` if the name isn't one of them.
pub fn call(name: &str, args: &Value) -> Option<Result<Value, String>> {
    Some(match name {
        "list_apps" => list_apps(),
        "prepare_release" => prepare(&Env::real(), args),
        "submit_release" => submit(&Env::real(), args),
        "get_release_progress" => find(args).map(|job| wait(&job, WAIT)),
        _ => return None,
    })
}

/// Lets uploads finish when the AI tool closes the connection.
pub fn finish() {
    let workers = std::mem::take(&mut *lock(&WORKERS));
    for w in workers {
        let _ = w.join();
    }
}

fn text<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    args.get(key).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty())
}

fn texts(args: &Value, key: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for v in args.get(key).and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str) {
        if !out.iter().any(|x| x == v.trim()) {
            out.push(v.trim().to_string());
        }
    }
    out
}

fn list_apps() -> Result<Value, String> {
    let lib = apps::load(&apps::default_path())?;
    let list: Vec<Value> = lib
        .apps
        .iter()
        .map(|a| {
            let mut v = apps::public_summary(a);
            v["package_dir"] = json!(a.package_dir);
            v
        })
        .collect();
    Ok(json!({"current": lib.current, "apps": list}))
}

fn find_app(key: Option<&str>) -> Result<App, String> {
    let lib = apps::load(&apps::default_path())?;
    let Some(key) = key else {
        return lib
            .current
            .as_deref()
            .and_then(|id| lib.apps.iter().find(|a| a.id == id))
            .cloned()
            .ok_or_else(|| "No current app. Add the app in AppRecch first, or pass `app`.".into());
    };
    let named = |a: &&App| a.id == key || a.name.to_lowercase() == key.to_lowercase();
    let packaged = |a: &&App| [&a.android_package, &a.harmony_bundle, &a.ios_bundle_id, &a.macos_bundle_id].iter().any(|p| p.as_str() == key);
    let mut hits: Vec<&App> = lib.apps.iter().filter(named).collect();
    if hits.is_empty() {
        hits = lib.apps.iter().filter(packaged).collect();
    }
    match hits[..] {
        [app] => Ok(app.clone()),
        [] => Err(format!(
            "No app \"{key}\" for this client. Its apps: {}. For another client's app, see list_clients and pass `client`.",
            lib.apps.iter().map(|a| a.name.as_str()).collect::<Vec<_>>().join(", ")
        )),
        _ => Err(format!("Several apps match \"{key}\". Pass the id from list_apps.")),
    }
}

/// Reads every package given, or those in the app's build folder.
fn packages(app: &App, given: &[String]) -> Result<(Vec<PackageInfo>, Vec<String>), String> {
    let roots = match (given, app.package_dir.trim()) {
        ([], "") => {
            return Err("No package given, and this app has no build folder in AppRecch. Find the built release packages in the project (or build them) and pass their paths in `packages`.".into())
        }
        ([], dir) => vec![dir.to_string()],
        (list, _) => list.to_vec(),
    };
    let (mut found, mut unreadable) = (vec![], vec![]);
    for root in &roots {
        let path = Path::new(root);
        let files = if path.is_dir() {
            package::scan(path).into_iter().map(|f| f.0).collect()
        } else {
            vec![path.to_path_buf()]
        };
        for f in files {
            match package::parse(&f) {
                Ok(info) => found.push(info),
                Err(e) => unreadable.push(format!("{}: {e}", f.display())),
            }
        }
    }
    if found.is_empty() {
        let why = if unreadable.is_empty() { String::new() } else { format!(" ({})", unreadable.join("; ")) };
        return Err(format!("No usable package in {}{why}. Build the release packages, or pass their paths in `packages`.", roots.join(", ")));
    }
    Ok((found, unreadable))
}

fn prepare(env: &Env, args: &Value) -> Result<Value, String> {
    if protection::locked() {
        return Err("The credential vault is locked, so the stores can't be reached from here. Release from the AppRecch desktop app, where the vault can be unlocked.".into());
    }
    let app = find_app(text(args, "app"))?;
    let review = apps::review(&apps::default_path(), &app)?;
    prepare_app(env, app, review, args)
}

fn prepare_app(env: &Env, app: App, review: ReviewInfo, args: &Value) -> Result<Value, String> {
    let mut stores = texts(args, "stores");
    if stores.is_empty() {
        stores = app.stores.clone();
    }
    if stores.is_empty() {
        return Err("This app has no stores yet. Add them in AppRecch, or pass `stores`.".into());
    }
    if let Some(bad) = stores.iter().find(|s| store::find(s).is_none()) {
        return Err(format!("Unknown store id: {bad}. See list_stores."));
    }
    let release_at = match text(args, "release_at") {
        Some(t) => Some(release::parse_time(t).ok_or("release_at must look like 2027-12-20T10:00+08:00")?),
        None => None,
    };
    let (found, unreadable) = packages(&app, &texts(args, "packages"))?;
    let filled = |s: &str| (!s.trim().is_empty()).then(|| s.trim().to_string());
    let notes = text(args, "notes").unwrap_or_default().to_string();
    let item = |store: &String| {
        let pick = package::pick(&app, store, &found);
        let input = ReleaseInput {
            store: store.clone(),
            package_path: pick.map(|p| PathBuf::from(&p.path)).unwrap_or_default(),
            notes: notes.clone(),
            notes_locale: text(args, "notes_locale").unwrap_or_default().into(),
            google_track: text(args, "google_track").filter(|_| store == "google_play").unwrap_or_default().into(),
            release_at,
            privacy_url: filled(&app.privacy_url).filter(|_| matches!(store.as_str(), "xiaomi" | "meizu")),
            review_info: review.clone(),
            icp_number: filled(&app.icp_number),
            icp_entity: filled(&app.icp_entity),
            ..Default::default()
        };
        let problem = if !release::RELEASABLE.contains(&store.as_str()) {
            Some("AppRecch can't send a new version to this store; use the store's own console".to_string())
        } else if app.package_for(store).is_none() {
            Some("this app has no package name for the store; add it in AppRecch".to_string())
        } else if pick.is_none() {
            let kinds: Vec<_> = apprecch_core::precheck::accepted_kinds(store).iter().map(|k| format!("{k:?}")).collect();
            Some(format!("no {} package of {} found for this store", kinds.join(" / "), app.package_for(store).unwrap_or("this app")))
        } else {
            None
        };
        let plan = problem.is_none().then(|| {
            release::plan(clients::app_vault(&app, store, &*env.vault).as_ref(), &*env.transport, &app, &input)
        });
        let ready = plan.as_ref().is_some_and(|p| p.ok() && !p.confirm.is_empty());
        Item { store: store.clone(), input, plan, problem, state: if ready { State::Ready } else { State::Blocked } }
    };
    let client = clients::active();
    let items: Vec<Item> = std::thread::scope(|scope| {
        let item = &item;
        let client = &client;
        let all: Vec<_> = stores
            .iter()
            .map(|s| {
                scope.spawn(move || {
                    let _scope = clients::enter(client.clone());
                    item(s)
                })
            })
            .collect();
        all.into_iter().map(|h| h.join().map_err(|_| "Couldn't prepare the release".to_string())).collect::<Result<_, _>>()
    })?;

    let id = {
        use std::sync::atomic::{AtomicU32, Ordering};
        static NEXT: AtomicU32 = AtomicU32::new(1);
        format!("r{}-{}", apprecch_core::cache::now(), NEXT.fetch_add(1, Ordering::Relaxed))
    };
    let ready = items.iter().any(|i| matches!(i.state, State::Ready));
    let mut out = json!({
        "release_id": id,
        "sent": false,
        "client": client,
        "app": app.name,
        "notes": notes,
        "release_at": release_at,
        "stores": items.iter().map(preview).collect::<Vec<_>>(),
        "next": if ready {
            "Nothing has been sent. Show the user each store with its version and file, the release notes and every problem, then ask for their go-ahead. After they agree, call submit_release with this release_id and the stores they agreed to."
        } else {
            "Nothing can be sent yet. Explain the problems per store and how to fix them, then call prepare_release again."
        }
    });
    if !unreadable.is_empty() {
        out["unreadable_packages"] = json!(unreadable);
    }
    let mut jobs = lock(&JOBS);
    if jobs.len() >= KEEP {
        if let Some(i) = jobs.iter().position(|j| !lock(j).running()) {
            jobs.remove(i);
        }
    }
    jobs.push(Arc::new(Mutex::new(Job { id, client, app, items })));
    Ok(out)
}

fn names(id: &str) -> Value {
    store::find(id).map_or(json!(id), |s| json!({"zh": s.name_zh, "en": s.name_en}))
}

fn preview(i: &Item) -> Value {
    let mut v = json!({"store": i.store, "name": names(&i.store), "ready": matches!(i.state, State::Ready)});
    if let Some(p) = &i.problem {
        v["errors"] = json!([p]);
    }
    if let Some(p) = &i.plan {
        let of = |s: Severity| p.checks.iter().filter(|c| c.severity == s).map(|c| c.message.as_str()).collect::<Vec<_>>();
        v["errors"] = json!(of(Severity::Error));
        v["warnings"] = json!(of(Severity::Warning));
        v["current_version"] = json!(p.live_version);
        if let Some(info) = &p.package {
            v["version"] = json!(info.version_name);
            v["build"] = info.build_version.as_ref().map_or(json!(info.version_code), |b| json!(b));
            v["file"] = json!(info.path);
        }
        if !p.track.is_empty() {
            v["track"] = json!(p.track);
        }
    }
    v
}

fn find(args: &Value) -> Result<Shared, String> {
    let id = text(args, "release_id").ok_or("Missing required argument: release_id")?;
    lock(&JOBS)
        .iter()
        .find(|j| lock(j).id == id)
        .cloned()
        .ok_or_else(|| "Unknown release_id. The AI tool may have restarted since. If a submission had started, check get_release_status first. Then call prepare_release again.".into())
}

fn submit(env: &Env, args: &Value) -> Result<Value, String> {
    let stores = texts(args, "stores");
    if stores.is_empty() {
        return Err("Missing required argument: stores".into());
    }
    let job = find(args)?;
    {
        let mut j = lock(&job);
        if j.running() {
            return Err("This release is already being sent. Call get_release_progress.".into());
        }
        // All or nothing, so a wrong list never sends half of what was asked.
        for s in &stores {
            match j.items.iter().find(|i| i.store == *s).map(|i| &i.state) {
                Some(State::Ready) => {}
                None => return Err(format!("{s} isn't in this release. Nothing was sent.")),
                Some(State::Blocked) => return Err(format!("{s} has unresolved errors. Nothing was sent. Leave it out, or fix them and call prepare_release again.")),
                Some(_) => return Err(format!("{s} was already sent from this preview. Nothing more was sent. See get_release_progress.")),
            }
        }
        for i in j.items.iter_mut().filter(|i| stores.contains(&i.store)) {
            i.state = State::Waiting;
        }
    }
    let worker = std::thread::spawn({
        let (job, env) = (job.clone(), env.clone());
        move || send(&env, &job, &stores)
    });
    let mut workers = lock(&WORKERS);
    workers.retain(|w| !w.is_finished());
    workers.push(worker);
    drop(workers);
    Ok(wait(&job, env.wait))
}

/// Sends store by store. One store's failure never stops the others.
fn send(env: &Env, job: &Shared, stores: &[String]) {
    let (app, client) = {
        let j = lock(job);
        (j.app.clone(), j.client.clone())
    };
    let _scope = clients::enter(client);
    let journal = env.journal.clone().unwrap_or_else(release::journal_path);
    for id in stores {
        let set = |state: State| {
            if let Some(i) = lock(job).items.iter_mut().find(|i| i.store == *id) {
                i.state = state;
            }
        };
        let Some((input, code)) = lock(job)
            .items
            .iter()
            .find(|i| i.store == *id)
            .map(|i| (i.input.clone(), i.plan.as_ref().map(|p| p.confirm.clone()).unwrap_or_default()))
        else {
            continue;
        };
        set(State::Sending);
        let run = std::panic::AssertUnwindSafe(|| {
            release::execute(clients::app_vault(&app, id, &*env.vault).as_ref(), &*env.transport, &app, &input, &code, &journal, false)
        });
        set(match std::panic::catch_unwind(run) {
            Ok(Ok(out)) => State::Finished(out),
            Ok(Err(e)) => State::Refused(e),
            Err(_) => State::Interrupted,
        });
    }
}

fn wait(job: &Shared, limit: Duration) -> Value {
    let start = Instant::now();
    while lock(job).running() && start.elapsed() < limit {
        std::thread::sleep(Duration::from_millis(100));
    }
    progress(&lock(job))
}

fn progress(j: &Job) -> Value {
    let running = j.running();
    let rows: Vec<Value> = j
        .items
        .iter()
        .map(|i| {
            let mut v = json!({"store": i.store, "name": names(&i.store)});
            v["state"] = json!(match &i.state {
                State::Blocked | State::Ready => "not_sent",
                State::Waiting => "waiting",
                State::Sending => "sending",
                State::Finished(o) if o.ok => "submitted",
                State::Finished(_) | State::Refused(_) | State::Interrupted => "failed",
            });
            match &i.state {
                State::Finished(o) => {
                    v["done_steps"] = json!(o.done);
                    if !o.ok {
                        v["failed_step"] = json!(o.failed_step);
                        v["error"] = json!(o.error);
                        v["advice"] = json!("Never retried automatically. Part of it may have reached the store: check the store console before sending again.");
                    }
                }
                // `execute` refuses only when its final check fails, or when it
                // can't write the submission log; the message says which.
                State::Refused(e) => v["error"] = json!(e),
                State::Interrupted => v["error"] = json!("Stopped unexpectedly. Check the store console before sending again."),
                _ => {}
            }
            v
        })
        .collect();
    json!({
        "release_id": j.id,
        "app": j.app.name,
        "running": running,
        "stores": rows,
        "next": if running {
            "Still uploading. Call get_release_progress again until running is false. Do not submit again."
        } else {
            "Tell the user the result of every store. `submitted` means sent for the store's review, not approved yet; get_release_status shows the review."
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use apprecch_core::creds::MemoryVault;
    use apprecch_core::http::MockTransport;
    use std::io::Write;

    fn harmony_package(dir: &Path, code: u32) -> String {
        let path = dir.join(format!("ledger-{code}.app"));
        let mut z = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
        z.start_file("pack.info", zip::write::SimpleFileOptions::default()).unwrap();
        write!(z, r#"{{"summary":{{"app":{{"bundleName":"com.acme.ledger","version":{{"code":{code},"name":"1.9.0"}}}}}}}}"#).unwrap();
        z.finish().unwrap();
        path.display().to_string()
    }

    fn app(dir: &Path) -> App {
        App {
            id: "a".into(),
            name: "Ledger".into(),
            harmony_bundle: "com.acme.ledger".into(),
            stores: vec!["huawei_harmony".into(), "tencent".into(), "app_store".into()],
            package_dir: dir.display().to_string(),
            ..Default::default()
        }
    }

    fn env(dir: &Path, t: Arc<MockTransport>) -> Env {
        let vault = MemoryVault::default();
        vault.save("huawei", &[("client_id".to_string(), "demo".to_string()), ("client_secret".into(), "private-secret".into())].into()).unwrap();
        Env { vault: Arc::new(vault), transport: t, journal: Some(dir.join("releases.json")), wait: Duration::from_secs(20) }
    }

    /// Huawei with version 180 live; `submit` answers the last call.
    fn huawei(submit: &'static str) -> Arc<MockTransport> {
        Arc::new(MockTransport::new(move |r| {
            let ends = |s: &str| r.url.ends_with(s);
            MockTransport::ok(if ends("/token") {
                r#"{"access_token":"tok","expires_in":7200}"#
            } else if ends("/appid-list") {
                r#"{"ret":{"code":0},"appids":[{"key":"com.acme.ledger","value":"100"}]}"#
            } else if ends("/for-obs") {
                r#"{"ret":{"code":0},"urlInfo":{"url":"https://upload.example.invalid/f","objectId":"o"}}"#
            } else if ends("/app-submit") {
                submit
            } else if ends("/app-info") {
                r#"{"ret":{"code":0},"appInfo":{"releaseState":0,"versionNumber":"1.8.0","versionCode":"180","onShelfVersionNumber":"1.8.0","onShelfVersionCode":"180"}}"#
            } else {
                r#"{"ret":{"code":0},"pkgStateList":[{"successStatus":0}]}"#
            })
        }))
    }

    fn submits(t: &MockTransport) -> usize {
        t.requests.lock().unwrap().iter().filter(|r| r.url.ends_with("/app-submit")).count()
    }

    #[test]
    fn prepares_all_stores_then_sends_only_the_approved_ones_once() {
        let dir = tempfile::tempdir().unwrap();
        harmony_package(dir.path(), 190);
        let t = huawei(r#"{"ret":{"code":0}}"#);
        let env = env(dir.path(), t.clone());
        let p = prepare_app(&env, app(dir.path()), Default::default(), &json!({"notes": "修复问题"})).unwrap();
        let row = |v: &Value, s: &str| v["stores"].as_array().unwrap().iter().find(|r| r["store"] == s).unwrap().clone();
        let hw = row(&p, "huawei_harmony");
        assert_eq!((&hw["ready"], &hw["current_version"], &hw["version"], &hw["build"]), (&json!(true), &json!("1.8.0"), &json!("1.9.0"), &json!(190)), "{p}");
        for blocked in ["tencent", "app_store"] {
            assert_eq!(row(&p, blocked)["ready"], false);
            assert!(!row(&p, blocked)["errors"].as_array().unwrap().is_empty());
        }
        assert!(!p.to_string().contains("private-secret"));
        assert!(t.requests.lock().unwrap().iter().all(|r| !r.url.contains("for-obs") && !r.url.contains("submit")));

        let id = &p["release_id"];
        // One store that can't go stops the whole call before anything is sent.
        let e = submit(&env, &json!({"release_id": id, "stores": ["huawei_harmony", "tencent"]})).unwrap_err();
        assert!(e.contains("Nothing was sent"));
        assert!(submit(&env, &json!({"release_id": id})).is_err());
        assert_eq!(submits(&t), 0);

        let done = submit(&env, &json!({"release_id": id, "stores": ["huawei_harmony"]})).unwrap();
        assert_eq!(done["running"], false);
        assert_eq!(row(&done, "huawei_harmony")["state"], "submitted", "{done}");
        assert_eq!(row(&done, "tencent")["state"], "not_sent");
        assert_eq!(submits(&t), 1);

        // Neither the same preview nor a new one sends the same package again.
        assert!(submit(&env, &json!({"release_id": id, "stores": ["huawei_harmony"]})).unwrap_err().contains("already sent"));
        let p = prepare_app(&env, app(dir.path()), Default::default(), &json!({"notes": "修复问题"})).unwrap();
        let again = submit(&env, &json!({"release_id": p["release_id"], "stores": ["huawei_harmony"]})).unwrap();
        assert_eq!(row(&again, "huawei_harmony")["state"], "failed");
        assert_eq!(submits(&t), 1);
    }

    #[test]
    fn changed_package_is_refused_and_store_errors_are_reported() {
        let dir = tempfile::tempdir().unwrap();
        let path = harmony_package(dir.path(), 190);
        let t = huawei(r#"{"ret":{"code":204144727,"msg":"incomplete"}}"#);
        let env = env(dir.path(), t.clone());
        let args = json!({"stores": ["huawei_harmony"], "packages": [path], "notes": "n"});
        let go = |p: &Value| submit(&env, &json!({"release_id": p["release_id"], "stores": ["huawei_harmony"]})).unwrap()["stores"][0].clone();
        let p = prepare_app(&env, app(dir.path()), Default::default(), &args).unwrap();
        // Same name, different build.
        std::fs::rename(harmony_package(dir.path(), 191), &path).unwrap();
        let r = go(&p);
        assert!(r["state"] == "failed" && r["error"].as_str().unwrap().contains("preview again"), "{r}");
        assert!(!t.requests.lock().unwrap().iter().any(|r| r.url.contains("for-obs")));

        let p = prepare_app(&env, app(dir.path()), Default::default(), &args).unwrap();
        let r = go(&p);
        assert_eq!((&r["state"], &r["failed_step"]), (&json!("failed"), &json!("submit")), "{r}");
        assert_eq!(submits(&t), 1);
    }

    #[test]
    fn missing_or_old_packages_explain_themselves() {
        let dir = tempfile::tempdir().unwrap();
        let t = huawei("{}");
        let env = env(dir.path(), t);
        let run = |a: App, args: Value| prepare_app(&env, a, Default::default(), &args);
        assert!(run(app(dir.path()), json!({})).unwrap_err().contains("No usable package"));
        let bare = App { package_dir: String::new(), ..app(dir.path()) };
        assert!(run(bare, json!({})).unwrap_err().contains("no build folder"));
        harmony_package(dir.path(), 180);
        let p = run(app(dir.path()), json!({"stores": ["huawei_harmony"], "notes": "n"})).unwrap();
        assert!(p["stores"][0]["errors"].to_string().contains("not higher"), "{p}");
        assert!(run(app(dir.path()), json!({"stores": ["nowhere"]})).is_err());
        assert!(run(app(dir.path()), json!({"release_at": "tomorrow"})).is_err());
        assert!(find(&json!({"release_id": "gone"})).is_err());
    }
}
