//! Narrow MCP operations. No general configuration file access, project
//! commands, environment values or upload keys in the input or preview.
use super::{build::Build, MiniProgram, Platform};
use crate::{
    clients,
    creds::{Keychain, Vault},
    network, private, protection,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const STALE: &str = "Preview expired or changed. Preview again and ask the user to confirm.";
const ACCESS: &str = "Open AppRecch and verify the active client and local vault.";
const INVALID: &str = "Invalid mini-program fields. Never supply keys, passwords or tokens.";
const FOLDER: &str =
    "Select a local project and its build directory. Check the project configuration.";
const CONFLICT: &str = "This project conflicts with an existing entry. Check it in AppRecch.";
pub(super) type Outcome<T> = Result<T, &'static str>;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Configure {
    name: String,
    platform: Platform,
    project_dir: PathBuf,
    #[serde(default)]
    upload_dir: Option<PathBuf>,
    #[serde(default)]
    app_id: Option<String>,
    #[serde(default)]
    robot: Option<u8>,
}

#[derive(PartialEq)]
struct Selection {
    client: String,
    client_name: String,
    path: PathBuf,
    epoch: u64,
}
impl Selection {
    fn active() -> Outcome<Self> {
        if protection::locked() {
            return Err(ACCESS);
        }
        let root = clients::root();
        let index = clients::load(&root).ok_or(ACCESS)?;
        let client = index.current;
        let name = index
            .clients
            .into_iter()
            .find(|c| c.id == client)
            .ok_or(ACCESS)?
            .name;
        if client.is_empty()
            || !client
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
        {
            return Err(ACCESS);
        }
        let dir = clients::dir_in(&root, &client);
        let path = dir.join("miniprograms.json");
        if root.is_symlink()
            || root.join("clients.json").is_symlink()
            || root.join("clients").is_symlink()
            || dir.is_symlink()
            || path.is_symlink()
        {
            return Err(ACCESS);
        }
        Ok(Self {
            client,
            client_name: name,
            path,
            epoch: protection::epoch().map_err(|_| ACCESS)?,
        })
    }
}

pub(super) fn local_dir(path: &Path) -> Outcome<PathBuf> {
    let raw = path.to_str().ok_or(FOLDER)?;
    if !path.is_absolute()
        || raw.starts_with("//")
        || raw.starts_with(r"\\")
        || raw.trim() != raw
        || raw.chars().any(char::is_control)
        || path
            .components()
            .any(|c| c == std::path::Component::ParentDir)
        || path.is_symlink()
        || !path.is_dir()
    {
        return Err(FOLDER);
    }
    let resolved = path.canonicalize().map_err(|_| FOLDER)?;
    let data = clients::root().canonicalize().map_err(|_| FOLDER)?;
    if resolved.parent().is_none() || resolved.starts_with(&data) || data.starts_with(&resolved) {
        return Err(FOLDER);
    }
    Ok(resolved)
}

// Read only the expected public project manifest. Never run a project script
// or walk through other sources to infer missing fields.
fn manifest(dir: &Path, platform: Platform) -> Outcome<Option<Value>> {
    let file = dir.join(if platform == Platform::Alipay {
        "mini.project.json"
    } else {
        "project.config.json"
    });
    if file.is_symlink() {
        return Err(FOLDER);
    }
    if !file.try_exists().map_err(|_| FOLDER)? {
        return Ok(None);
    }
    let meta = file.metadata().map_err(|_| FOLDER)?;
    if !meta.is_file() || meta.len() > 1024 * 1024 {
        return Err(FOLDER);
    }
    let document = super::read_json(&file)
        .filter(Value::is_object)
        .ok_or(FOLDER)?;
    Ok(Some(document))
}

pub(super) fn manifest_id(dir: &Path, platform: Platform) -> Outcome<Option<String>> {
    Ok(manifest(dir, platform)?.and_then(|document| {
        document["appid"]
            .as_str()
            .map(str::trim)
            .filter(|id| !id.is_empty() && *id != "touristappid")
            .map(String::from)
    }))
}

// For automatic WeChat roots only inspect known project manifests. Never
// consult parent folders, run scripts or follow a manifest outside the project.
pub(super) fn auto_dir(project: &Path) -> Outcome<PathBuf> {
    let root = local_dir(project)?;
    for sub in [
        "",
        "dist/build/mp-weixin",
        "unpackage/dist/build/mp-weixin",
        "dist/dev/mp-weixin",
        "dist",
    ] {
        let dir = if sub.is_empty() {
            project.to_owned()
        } else {
            project.join(sub)
        };
        if !dir.is_dir() {
            continue;
        }
        if !local_dir(&dir)?.starts_with(&root) {
            return Err(FOLDER);
        }
        if let Some(config) = manifest(&dir, Platform::Wechat)? {
            let child = config["miniprogramRoot"].as_str().unwrap_or("").trim();
            if child.is_empty() {
                return Ok(dir);
            }
            if child.contains([':', '\\']) || Path::new(child).is_absolute() {
                return Err(FOLDER);
            }
            let build = dir.join(child);
            if !local_dir(&build)?.starts_with(&root) {
                return Err(FOLDER);
            }
            return Ok(build);
        }
        if dir.join("app.json").is_file() {
            return Ok(dir);
        }
    }
    Ok(project.to_owned())
}
fn valid_id(platform: Platform, id: &str) -> bool {
    match platform {
        Platform::Wechat => {
            id.len() == 18
                && id.starts_with("wx")
                && id.bytes().skip(2).all(|b| b.is_ascii_hexdigit())
        }
        Platform::Alipay => (8..=32).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_digit()),
        Platform::Douyin => {
            (8..=40).contains(&id.len())
                && id.starts_with("tt")
                && id.bytes().all(|b| b.is_ascii_alphanumeric())
        }
    }
}
fn clean_label(s: &str, limit: usize) -> bool {
    !s.trim().is_empty()
        && s.chars().count() <= limit
        && !s.contains("PRIVATE KEY")
        && !s
            .chars()
            .any(|c| c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
}

impl Configure {
    fn plan(self, selection: &Selection) -> Outcome<Action> {
        let name = self.name.trim();
        if !clean_label(name, 96) || self.robot.is_some_and(|n| !(1..=30).contains(&n)) {
            return Err(INVALID);
        }
        let root = local_dir(&self.project_dir)?;
        let lib = super::load(&selection.path).map_err(|_| ACCESS)?;
        let previous = lib.items.iter().find(|old| {
            old.platform == self.platform && Path::new(&old.project_dir) == self.project_dir
        });
        let upload = match self.upload_dir.as_deref() {
            Some(dir) => dir.to_owned(),
            None => match previous.filter(|old| !old.upload_dir.is_empty()) {
                Some(old) => PathBuf::from(&old.upload_dir),
                None if self.platform == Platform::Wechat => auto_dir(&self.project_dir)?,
                None => self.project_dir.clone(),
            },
        };
        let build = local_dir(&upload)?;
        if !build.starts_with(&root) {
            return Err(FOLDER);
        }
        let mut chosen = self.app_id.as_deref().map(str::trim).map(String::from);
        for dir in std::iter::once(&root).chain((build != root).then_some(&build)) {
            if let Some(found) = manifest_id(dir, self.platform)? {
                if chosen.as_ref().is_some_and(|id| *id != found) {
                    return Err("AppID does not match the project. Check it locally.");
                }
                chosen = Some(found);
            }
        }
        let app_id = chosen.filter(|id| valid_id(self.platform, id)).ok_or(
            "Check the platform and AppID in the project manifest or provide its public AppID.",
        )?;
        let mut item = MiniProgram {
            id: String::new(),
            name: name.to_owned(),
            app_id,
            platform: self.platform,
            project_dir: self.project_dir.to_str().ok_or(FOLDER)?.to_owned(),
            upload_dir: upload.to_str().ok_or(FOLDER)?.to_owned(),
            robot: self.robot.unwrap_or_else(super::default_robot),
            last_upload: None,
        };
        // Never change the project or point existing credentials at another
        // directory. Allow only label/robot changes on an exact match.
        let mut existing = None;
        for old in lib
            .items
            .into_iter()
            .filter(|old| old.platform == item.platform)
        {
            if old.app_id == item.app_id {
                if old.upload_dir.is_empty() && self.upload_dir.is_none() {
                    item.upload_dir.clear();
                }
                if existing.is_some()
                    || old.id.is_empty()
                    || old.project_dir != item.project_dir
                    || old.upload_dir != item.upload_dir
                {
                    return Err(CONFLICT);
                }
                item.id = old.id.clone();
                item.robot = self.robot.unwrap_or(old.robot);
                existing = Some(old);
            } else if old.name == item.name || old.project_dir == item.project_dir {
                return Err(CONFLICT);
            }
        }
        Ok(Action::Configure {
            item,
            existing,
            root,
            build,
        })
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Upload {
    name: String,
    version: String,
    #[serde(default)]
    desc: String,
}

const ENABLE:&str="Select an upload key and enable MCP upload for this project in AppRecch first. Never send a key in chat.";
const FAILED:&str="Upload could not be confirmed. Check AppRecch history and WeChat before taking any further action. Do not retry automatically.";

impl Upload {
    fn plan(self, selection: &Selection) -> Outcome<Action> {
        network::current()
            .allow(true)
            .map_err(|_| "Network disabled in AppRecch.")?;
        if !clean_label(&self.name, 96)
            || self.version.is_empty()
            || self.version.len() > 64
            || !self
                .version
                .starts_with(|c: char| c.is_ascii_alphanumeric())
            || !self
                .version
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-+".contains(&b))
            || (!self.desc.is_empty()
                && (!clean_label(&self.desc, 200) || self.desc.starts_with('-')))
        {
            return Err(INVALID);
        }
        let lib = super::load(&selection.path).map_err(|_| ACCESS)?;
        let mut matches = lib
            .items
            .iter()
            .filter(|i| i.name == self.name && i.platform == Platform::Wechat);
        let item = matches
            .next()
            .ok_or("Save the named WeChat project in AppRecch first.")?
            .clone();
        if matches.next().is_some()
            || !valid_id(item.platform, &item.app_id)
            || !(1..=30).contains(&item.robot)
        {
            return Err(CONFLICT);
        }
        let v = Keychain
            .load(&super::secret_key(&item.id))
            .map_err(|_| ACCESS)?
            .ok_or(ENABLE)?;
        let grant = v
            .get("mcp_upload")
            .filter(|s| !s.is_empty())
            .ok_or(ENABLE)?;
        if !v.contains_key("private_key") {
            return Err(ENABLE);
        }
        if lib
            .events(&item.id)
            .iter()
            .any(|e| e.operation == "upload" && e.version == self.version && e.state != "failed")
        {
            return Err("Already uploaded or outcome unknown for this version. Check WeChat and AppRecch. Do not retry.");
        }
        if super::find_bin("node").is_none() || super::find_bin("miniprogram-ci").is_none() {
            return Err("Install Node.js and miniprogram-ci locally first.");
        }
        let build = Build::capture(&item, None)?;
        super::check_project(&item, &build.directory, v.get("private_key")).map_err(|_| ENABLE)?;
        let desc = if self.desc.trim().is_empty() {
            format!("Upload {} via AppRecch", self.version)
        } else {
            self.desc.trim().into()
        };
        Ok(Action::Upload {
            item,
            grant: grant.clone(),
            version: self.version,
            desc,
            build,
        })
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Status {
    name: Option<String>,
}

fn status(args: Value, selection: &Selection) -> Outcome<Value> {
    let filter: Status = serde_json::from_value(args).map_err(|_| INVALID)?;
    let lib = super::load(&selection.path).map_err(|_| ACCESS)?;
    let mut items = Vec::new();
    for item in lib
        .items
        .iter()
        .filter(|i| filter.name.as_ref().is_none_or(|n| n == &i.name))
    {
        let v = Keychain
            .load(&super::secret_key(&item.id))
            .map_err(|_| ACCESS)?
            .unwrap_or_default();
        let events: Vec<_> = lib
            .events(&item.id)
            .iter()
            .take(20)
            .map(super::Event::public)
            .collect();
        items.push(json!({"name":item.name,"platform":item.platform,"upload_key_configured":v.contains_key("private_key"),
            "mcp_upload":v.contains_key("mcp_upload"),"history":events,
            "console":if item.platform==Platform::Wechat{super::WECHAT_VERSIONS}else{item.platform.console_url()}}));
    }
    if *selection != Selection::active()? {
        return Err(STALE);
    }
    Ok(
        json!({"client":selection.client,"items":items,"source":"local_only","notice":"Manual notes do not confirm remote status."}),
    )
}

#[derive(PartialEq)]
enum Action {
    Configure {
        item: MiniProgram,
        existing: Option<MiniProgram>,
        root: PathBuf,
        build: PathBuf,
    },
    Upload {
        item: MiniProgram,
        grant: String,
        version: String,
        desc: String,
        build: Build,
    },
}
impl Action {
    fn preview(&self) -> Value {
        match self {
            Self::Configure { item, existing, .. } => json!({
                "operation":if existing.is_some(){"update_name_and_robot"}else{"add"},
                "previous":existing.as_ref().map(|old|json!({"name":old.name,"robot":old.robot})),
                "name":item.name,"platform":item.platform,"app_id_suffix":item.app_id.get(item.app_id.len()-4..),
                "project_dir":item.project_dir,"upload_dir":item.upload_dir,"robot":item.robot,
                "next":"After saving, select the upload key in AppRecch. No key or code will be uploaded."
            }),
            Self::Upload {
                item,
                version,
                desc,
                build,
                ..
            } => json!({"operation":"upload_development_build_only","destination":"WeChat",
                "name":item.name,"app_id_suffix":&item.app_id[item.app_id.len()-4..],"robot":item.robot,
                "directory":build.directory,
                "version":version,"desc":desc,"entries":build.files,"bytes":build.bytes,
                "notice":"Sends the build to WeChat using the local key. Does not submit for review or publish."}),
        }
    }
    fn apply(self, selection: &Selection) -> Outcome<Value> {
        match self {
            Self::Configure { item, .. } => {
                super::upsert_locked(&selection.path, item)
                    .map_err(|_| "Unable to save the mini-program. Check AppRecch.")?;
                Ok(json!({"saved":true,"uploaded":false,"credentials_changed":false}))
            }
            Self::Upload {
                item,
                version,
                desc,
                build,
                ..
            } => {
                let stage = tempfile::tempdir().map_err(|_| FOLDER)?;
                private::protect(stage.path()).map_err(|_| FOLDER)?;
                if build != Build::capture(&item, Some(stage.path()))?
                    || *selection != Selection::active()?
                {
                    return Err(STALE);
                }
                let res = super::upload_locked(
                    &selection.path,
                    &Keychain,
                    &item.id,
                    &version,
                    &desc,
                    Some(stage.path()),
                )
                .map_err(|_| FAILED)?;
                if !res.ok {
                    return Err(FAILED);
                }
                Ok(
                    json!({"uploaded":true,"version":version,"uploaded_at":res.uploaded_at,"submitted":false,
                    "published":false,"versions_url":super::WECHAT_VERSIONS}),
                )
            }
        }
    }
}

struct Preview {
    id: String,
    time: Instant,
    selection: Selection,
    action: Action,
    args: Value,
}

/// In-memory, single-use preview owned by one stdio connection.
#[derive(Default)]
pub struct Session(Option<Preview>);
impl Session {
    pub fn call(&mut self, name: &str, mut args: Value) -> Outcome<Value> {
        if name == "get_miniprogram_status" {
            let selection = Selection::active()?;
            let _scope = clients::enter(selection.client.clone());
            return status(args, &selection);
        }
        let previous = self.0.take();
        let fields = args.as_object_mut().ok_or(INVALID)?;
        let dry = fields
            .remove("dry_run")
            .unwrap_or(Value::Bool(true))
            .as_bool()
            .ok_or(INVALID)?;
        let confirm = fields.remove("confirm");
        if dry && confirm.is_some() {
            return Err(STALE);
        }
        let selection = Selection::active()?;
        let _scope = clients::enter(selection.client.clone());
        let confirmed = if dry {
            None
        } else {
            Some(
                previous
                    .filter(|p| {
                        confirm.as_ref().and_then(Value::as_str) == Some(&p.id)
                            && p.time.elapsed() < Duration::from_secs(300)
                            && p.selection == selection
                            && p.args == args
                    })
                    .ok_or(STALE)?,
            )
        };
        // Preview never creates a lock file. Commit re-reads the project and
        // library under the same advisory lock as desktop edits.
        let _lock = if dry {
            None
        } else {
            Some(super::library_lock(&selection.path).map_err(|_| ACCESS)?)
        };
        let action = match name {
            "configure_miniprogram" => serde_json::from_value::<Configure>(args.clone())
                .map_err(|_| INVALID)?
                .plan(&selection)?,
            "upload_wechat_miniprogram" => serde_json::from_value::<Upload>(args.clone())
                .map_err(|_| INVALID)?
                .plan(&selection)?,
            _ => return Err(INVALID),
        };
        if selection != Selection::active()? {
            return Err(STALE);
        }
        if let Some(p) = confirmed {
            if p.action != action || p.time.elapsed() >= Duration::from_secs(300) {
                return Err(STALE);
            }
            return action.apply(&selection);
        }
        let id = private::id();
        let answer = json!({"dry_run":true,"preview_id":id,"expires_in_seconds":300,
            "client":selection.client,"client_name":selection.client_name,"preview":action.preview(),
            "instructions":"Show this preview to the user and wait for explicit approval. Only then repeat the same tool and fields with dry_run=false and confirm=preview_id. Never request keys."});
        self.0 = Some(Preview {
            id,
            time: Instant::now(),
            selection,
            action,
            args,
        });
        Ok(answer)
    }
}
