use std::process::ExitCode;

use std::io::{BufRead, IsTerminal, Read, Write};

use apprecch_core::adapters::{self, ErrorKind, QueryRow, StoreError, Verified};
use apprecch_core::creds::{self, FieldKind, Keychain, Values, Vault};
use apprecch_core::http::UreqTransport;
use apprecch_core::{backup, precheck, store};
use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(
    name = "apprecch",
    version,
    about = "Publish apps to every major app store from one place"
)]
struct Cli {
    /// Unlock the encrypted local vault for this command only, via a hidden terminal prompt
    #[arg(long, global = true)]
    unlock: bool,
    /// Print machine-readable JSON (same shape as the MCP tools return)
    #[arg(long, global = true)]
    json: bool,
    /// Output language: zh or en (default: from LANG)
    #[arg(long, global = true)]
    lang: Option<String>,
    /// Client (company) to work in, by name or id. Default: the one
    /// chosen in the desktop app
    #[arg(long, global = true)]
    client: Option<String>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// List stores and what their official APIs can do
    Stores,
    /// Pre-submission checks
    Check {
        #[command(subcommand)]
        what: CheckWhat,
    },
    /// Show an app's review status in each store.
    /// Without --package, queries the current app in each of its stores.
    Status {
        /// Package name / bundle id, e.g. com.example.app
        #[arg(long, short)]
        package: Option<String>,
        /// Limit to these store ids (comma separated). Default: every
        /// store with credentials saved
        #[arg(long, value_delimiter = ',')]
        stores: Option<Vec<String>>,
        /// Show the last saved result (and when it was checked) without
        /// asking the stores again
        #[arg(long)]
        cached: bool,
    },
    /// Send a new version to a store. Without --confirm it only previews:
    /// read-only checks and exactly what would be sent, plus a code. Run
    /// again with --confirm CODE to send it, once; nothing is retried.
    Release {
        /// Store id from the publishing capabilities in apprecch --json stores
        #[arg(long)]
        store: String,
        /// Package file for the selected store (see publishing.package_kinds)
        #[arg(long)]
        package: std::path::PathBuf,
        /// Release notes
        #[arg(long, default_value = "")]
        notes: String,
        /// Release notes locale (BCP 47) for stores accepting a language
        #[arg(long,default_value="")]
        notes_locale: String,
        /// Google Play track (production, qa, alpha or beta)
        #[arg(long,default_value="")]
        google_track: String,
        /// Release at YYYY-MM-DDTHH:MMZ or with ±HH:MM. Without a zone, UTC+08:00. Default on approval.
        #[arg(long)]
        at: Option<String>,
        /// Privacy policy URL (Xiaomi needs one)
        #[arg(long)]
        privacy_url: Option<String>,
        /// Environment variable containing the test account username
        #[arg(long)]
        test_account_env: Option<String>,
        /// Environment variable containing the test account password
        #[arg(long)]
        test_password_env: Option<String>,
        /// Test account login type: password or sms
        #[arg(long, default_value = "password")]
        test_login_type: String,
        /// Environment variable containing the test SMS or access code
        #[arg(long)]
        test_code_env: Option<String>,
        /// Environment variable containing reviewer instructions
        #[arg(long)]
        review_notes_env: Option<String>,
        /// App name or id; default: the current app
        #[arg(long)]
        app: Option<String>,
        /// The code from the preview; sends the release
        #[arg(long)]
        confirm: Option<String>,
        /// Send even if this package went to this store in the last hour
        #[arg(long)]
        again: bool,
    },
    /// Manage vendor push credentials, export server configs, and send test pushes
    Push {
        #[command(subcommand)]
        what: PushWhat,
    },
    /// Listing text (name, descriptions, release notes) as files: pull and
    /// compare with a store, or send changes with a confirmation code
    Metadata {
        #[command(subcommand)]
        what: MetaWhat,
    },
    /// Manage store credentials (kept only in this computer)
    Creds {
        #[command(subcommand)]
        what: CredsWhat,
    },
    /// Read package name, version and signing certificate from APK, AAB,
    /// HarmonyOS .app/.hap or IPA files
    Package { files: Vec<std::path::PathBuf> },
    /// Back up credentials to your own COS, OSS or S3-compatible bucket
    Backup {
        #[command(subcommand)]
        what: BackupWhat,
    },
    /// Check every saved credential set against its store
    Doctor,
    /// List your apps, or pull them from a store account
    Apps {
        #[command(subcommand)]
        what: Option<AppsWhat>,
    },
    /// Set up apps and store accounts from one apprecch.json file
    Config {
        #[command(subcommand)]
        what: ConfigWhat,
    },
    /// Signing vault of the current client: keystores, .p12, profiles,
    /// .p8 keys. Shows fingerprints and expiry, never key material
    Signing {
        #[command(subcommand)]
        what: Option<SigningWhat>,
    },
    /// Clients: the companies you publish for, each with its own apps,
    /// store accounts, signing files and backup destinations
    Clients {
        #[command(subcommand)]
        what: Option<ClientsWhat>,
    },
    /// Show local installation info
    Info,
    /// Run the MCP server on stdio (no subcommand), or add it to AI tools
    Mcp {
        #[command(subcommand)]
        what: Option<McpWhat>,
    },
}

#[derive(Subcommand)]
enum SigningWhat {
    /// List files with fingerprints and expiry (the default command)
    List,
    /// Show what a file is without saving it
    Inspect {
        file: std::path::PathBuf,
        /// Read the password from this environment variable
        #[arg(long)]
        password_env: Option<String>,
    },
    /// Copy a file into the vault; its password goes to the local secrets file
    Add {
        file: std::path::PathBuf,
        #[arg(long)]
        label: Option<String>,
        /// Read the password from this environment variable
        #[arg(long)]
        password_env: Option<String>,
    },
    /// Rename an item
    Rename { id: String, label: String },
    /// Remove the vault's copy and its saved password. Needs --yes
    Remove {
        id: String,
        #[arg(long)]
        yes: bool,
    },
}

#[derive(Subcommand)]
enum ClientsWhat {
    /// List clients (the default command)
    List,
    /// Add a client
    Add {
        name: String,
        #[arg(long, default_value = "")]
        note: String,
    },
    /// Rename a client
    Rename { client: String, name: String },
    /// Make a client the current one (also for the desktop app)
    Use { client: String },
    /// Permanently delete a client, its local data, and its
    /// saved secrets are deleted. Needs --yes
    Delete {
        client: String,
        #[arg(long)]
        yes: bool,
    },
}

#[derive(Subcommand)]
enum McpWhat {
    /// List the AI tools AppRecch can add itself to, and whether it's there
    Clients,
    /// Add AppRecch to an AI tool's MCP config. Shows the change first;
    /// writes only with --yes, after backing up the existing file
    Install {
        /// claude-code, claude-desktop, cursor, vscode, windsurf, codex,
        /// gemini, trae, trae-cn, kiro
        client: String,
        /// Write the change (otherwise only shown)
        #[arg(long)]
        yes: bool,
        /// Path of the apprecch program to run (default: this one)
        #[arg(long)]
        command: Option<std::path::PathBuf>,
    },
}

#[derive(Subcommand)]
enum AppsWhat {
    /// Find apps in a store account (read-only). Stores that can list an
    /// account's apps (App Store, Mac App Store, Samsung, Microsoft) need no
    /// --package; the others look one up by package name
    Pull {
        #[arg(long)]
        store: String,
        #[arg(long, short)]
        package: Option<String>,
        /// The app's id at the store (Tencent, Amazon, Microsoft)
        #[arg(long)]
        store_app_id: Option<String>,
        /// Add what was found to your apps (same package in several stores
        /// becomes one app). Without it nothing is saved
        #[arg(long)]
        save: bool,
    },
}

#[derive(Subcommand)]
enum ConfigWhat {
    /// Print the JSON Schema for apprecch.json
    Schema {
        #[arg(long, short)]
        output: Option<std::path::PathBuf>,
    },
    /// Print an apprecch.json template listing every store and account field
    Template {
        /// Write to this file instead of stdout
        #[arg(long, short)]
        output: Option<std::path::PathBuf>,
    },
    /// Check a config file without saving anything (never prints secrets)
    Check { file: std::path::PathBuf },
    /// Save the file's apps and accounts (accounts go to the local secrets file)
    Import {
        file: std::path::PathBuf,
        /// Check each account with its store first (read-only) and save
        /// only those the store accepts
        #[arg(long)]
        online: bool,
        /// With --online: save these accounts even if their store can't be reached (comma separated)
        #[arg(long, value_delimiter = ',')]
        force: Vec<String>,
    },
}

#[derive(Subcommand)]
enum MetaWhat {
    /// Read the store's text and compare it with the files
    Pull {
        #[arg(long)]
        store: String,
        /// Allow Google Play to open a temporary edit, which can invalidate an existing edit
        #[arg(long)]
        allow_google_edit: bool,
        /// App name or id; default: the current app
        #[arg(long)]
        app: Option<String>,
        /// Also write the store's text into the files (replaces existing files only with --force)
        #[arg(long)]
        write: bool,
        #[arg(long)]
        force: bool,
    },
    /// Preview sending the changed text; with --confirm CODE, send it once
    Push {
        #[arg(long)]
        store: String,
        /// Allow Google Play to open a temporary edit, which can invalidate an existing edit
        #[arg(long)]
        allow_google_edit: bool,
        #[arg(long)]
        app: Option<String>,
        #[arg(long)]
        confirm: Option<String>,
    },
    /// Update the listing of a live app and submit it for review, without a
    /// new version. Previews; with --confirm CODE, submits once
    Update(UpdateArgs),
}

#[derive(clap::Args)]
struct UpdateArgs {
    #[arg(long)]
    store: String,
    /// App name or id; default: the current app
    #[arg(long)]
    app: Option<String>,
    #[arg(long, default_value = "zh-CN")]
    lang: String,
    /// New app name. Text you don't pass stays as it is
    #[arg(long)]
    name: Option<String>,
    #[arg(long)]
    short_description: Option<String>,
    #[arg(long, conflicts_with = "description_file")]
    description: Option<String>,
    /// Read the new description from a UTF-8 text file
    #[arg(long)]
    description_file: Option<std::path::PathBuf>,
    #[arg(long)]
    release_notes: Option<String>,
    /// Send the local icon
    #[arg(long)]
    icon: bool,
    /// Send the local screenshots, replacing the store's
    #[arg(long)]
    screenshots: bool,
    /// Allow Google Play to open a temporary edit, which can invalidate an existing edit
    #[arg(long)]
    allow_google_edit: bool,
    #[arg(long)]
    confirm: Option<String>,
}

#[derive(Subcommand)]
enum BackupWhat {
    /// Manage backup destinations (bucket settings in a local file, keys in the local secrets file)
    Dest {
        #[command(subcommand)]
        what: DestWhat,
    },
    /// Encrypt every saved credential set with a passphrase and upload it
    Run {
        /// Destination id or name
        dest: String,
    },
}

#[derive(Subcommand)]
enum DestWhat {
    /// List backup destinations (never shows keys)
    List,
    /// Add a destination. Prompts for the access key; it is not echoed
    Add {
        #[arg(long)]
        name: String,
        /// cos, oss or s3
        #[arg(long)]
        provider: String,
        /// e.g. ap-guangzhou (COS), cn-hangzhou (OSS), us-east-1 (S3)
        #[arg(long)]
        region: String,
        #[arg(long)]
        bucket: String,
        /// Folder in the bucket
        #[arg(long, default_value = "apprecch-backup/")]
        prefix: String,
        /// Endpoint host; required for S3-compatible storage other than AWS
        #[arg(long, default_value = "")]
        endpoint: String,
        /// Use path-style URLs (MinIO and some S3-compatible storage)
        #[arg(long)]
        path_style: bool,
    },
    /// Delete a destination and its keys from the local secrets file
    Remove { dest: String },
    /// Upload and delete a small test file
    Test { dest: String },
}

#[derive(Subcommand)]
enum CredsWhat {
    /// Show which credential sets are saved (never shows values)
    List,
    /// Show the fields a credential set needs and where to get them
    Fields { set: String },
    /// Save a credential set. Prompts for each field; secrets are not
    /// echoed. Piped stdin is read as a JSON object instead.
    Set { set: String },
    /// Delete a saved credential set
    Delete { set: String },
    /// Export every saved set to one passphrase-encrypted file
    Export {
        /// Output file (default: AppRecch-credentials-<date>.age here)
        #[arg(long, short)]
        output: Option<std::path::PathBuf>,
    },
    /// Import an export file; sets in it replace sets with the same name
    Import { file: std::path::PathBuf },
}

#[derive(Subcommand)]
enum PushWhat {
    /// List all supported vendor push channels
    Channels,
    /// Show configured push channels for an app
    List {
        #[arg(long)]
        app: Option<String>,
    },
    /// Export configured push credentials as .env or Huawei AGC JSON
    Export {
        /// New private destination. Refuses to print credentials or overwrite.
        #[arg(short, long)]
        output: std::path::PathBuf,
        /// Output format: env or agc-json
        #[arg(long, default_value = "env")]
        format: String,
        #[arg(long)]
        app: Option<String>,
    },
    /// Send a test push notification to a single device token
    Test {
        /// Channel id: huawei, huawei_harmony, honor, xiaomi, oppo, vivo, meizu, fcm, apns
        channel: String,
        /// Environment variable containing the test device token
        #[arg(long)]
        token_env: String,
        /// Notification title
        #[arg(long, default_value = "")]
        title: String,
        /// Notification body
        #[arg(long, default_value = "")]
        body: String,
        /// Validate only without delivering to the device (where supported)
        #[arg(long)]
        validate_only: bool,
        #[arg(long)]
        app: Option<String>,
    },
}

#[derive(Subcommand)]
enum CheckWhat {
    /// Check a one-line short description against every store's rules
    ShortDesc {
        text: String,
        /// Limit to these store ids (comma separated)
        #[arg(long, value_delimiter = ',')]
        stores: Option<Vec<String>>,
    },
}

fn zh(lang: &Option<String>) -> bool {
    match lang {
        Some(l) => l.starts_with("zh"),
        None => std::env::var("LANG")
            .map(|l| l.starts_with("zh"))
            .unwrap_or(false),
    }
}

fn find_app(name: Option<&str>) -> Option<apprecch_core::apps::App> {
    let lib = apprecch_core::apps::load(&apprecch_core::apps::default_path()).unwrap_or_default();
    match name {
        Some(a) => lib.apps.iter().find(|x| x.id == a || x.name.eq_ignore_ascii_case(a)).cloned(),
        None => lib.current.as_deref().and_then(|id| lib.apps.iter().find(|x| x.id == id)).cloned(),
    }
}

fn listing_update_cmd(a: UpdateArgs, json: bool, zh: bool) -> ExitCode {
    use apprecch_core::{listing_update, metadata};
    let Some(app) = find_app(a.app.as_deref()) else {
        eprintln!("{}", if zh { "找不到这个应用；用 --app 指定" } else { "No such app; pass --app" });
        return ExitCode::from(2);
    };
    let description = match &a.description_file {
        Some(p) => match std::fs::read_to_string(p) {
            Ok(s) => Some(s),
            Err(e) => {
                eprintln!("✗ {}: {e}", p.display());
                return ExitCode::from(2);
            }
        },
        None => a.description,
    };
    let req = listing_update::Request {
        lang: a.lang,
        text: metadata::Text { name: a.name, short_description: a.short_description, description, release_notes: a.release_notes },
        icon: a.icon,
        screenshots: a.screenshots,
        allow_google_edit: a.allow_google_edit,
    };
    let vault = apprecch_core::clients::app_vault(&app, &a.store, &Keychain);
    let (t, dir) = (UreqTransport::default(), metadata::app_dir(&app.id));
    if let Some(code) = a.confirm {
        return match listing_update::execute(vault.as_ref(), &t, &app, &a.store, &dir, &req, code.trim()) {
            Err(e) => {
                eprintln!("✗ {e}");
                ExitCode::from(1)
            }
            Ok(o) => {
                if json {
                    print_json(&o);
                } else {
                    o.done.iter().for_each(|s| println!("✓ {s}"));
                    if let (Some(step), Some(e)) = (&o.failed_step, &o.error) {
                        eprintln!("✗ {step}: {e}");
                    }
                    if o.uncertain {
                        eprintln!("{}", if zh { "没有收到商店的明确回复，可能已经提交。请先到商店后台确认，不要重复提交" } else { "The store gave no clear answer and may have received it. Check its console before sending again" });
                    }
                    if o.ok {
                        println!("{}", if zh { "已提交审核" } else { "Submitted for review" });
                    }
                }
                if o.ok { ExitCode::SUCCESS } else { ExitCode::from(1) }
            }
        };
    }
    match listing_update::plan(vault.as_ref(), &t, &app, &a.store, &dir, &req) {
        Err(e) => {
            eprintln!("✗ {e}");
            ExitCode::from(1)
        }
        Ok(p) => {
            if json {
                print_json(&p);
                return ExitCode::SUCCESS;
            }
            for c in &p.changes {
                println!("~ {} {}", c.lang, c.field);
                println!("    {}: {}", if zh { "现在" } else { "now" }, c.remote.as_deref().unwrap_or("—"));
                println!("    {}: {}", if zh { "改为" } else { "new" }, c.local.as_deref().unwrap_or("—"));
            }
            for f in p.preview_icon.iter().chain(&p.preview_screenshots) {
                println!("~ {} {}×{}", f.name, f.width, f.height);
            }
            let pick = |m: &listing_update::Msg| if zh { m.zh.clone() } else { m.en.clone() };
            p.problems.iter().for_each(|m| println!("✗ {}", pick(m)));
            p.notes.iter().for_each(|m| println!("! {}", pick(m)));
            p.calls.iter().for_each(|c| println!("  {} {}", c.method, c.endpoint));
            if !p.confirm.is_empty() {
                println!("{} --confirm {}", if zh { "这只是预览，什么都没提交。确认无误后加上" } else { "Preview only; nothing was submitted. To submit, run again with" }, p.confirm);
            } else if p.problems.is_empty() {
                println!("{}", if zh { "没有要更新的内容" } else { "Nothing to update" });
            }
            ExitCode::SUCCESS
        }
    }
}

fn meta_cmd(what: MetaWhat, json: bool, zh: bool) -> ExitCode {
    use apprecch_core::metadata;
    let what = match what {
        MetaWhat::Update(a) => return listing_update_cmd(a, json, zh),
        other => other,
    };
    let (store, app_name, allow_google_edit) = match &what {
        MetaWhat::Pull { store, app, allow_google_edit, .. }
        | MetaWhat::Push { store, app, allow_google_edit, .. } => (store.clone(), app.clone(), *allow_google_edit),
        MetaWhat::Update(_) => unreachable!("handled above"),
    };
    let Some(app) = find_app(app_name.as_deref()) else {
        eprintln!("{}", if zh { "找不到这个应用；用 --app 指定" } else { "No such app; pass --app" });
        return ExitCode::from(2);
    };
    let dir = metadata::app_dir(&app.id);
    let t = UreqTransport::default();
    let show = |c: &metadata::Change| {
        println!("~ {} {}", c.lang, c.field);
        println!("    {}: {}", if zh { "商店" } else { "store" }, c.remote.as_deref().unwrap_or("—"));
        println!("    {}: {}", if zh { "本地" } else { "files" }, c.local.as_deref().unwrap_or("—"));
    };
    match what {
        MetaWhat::Pull { write, force, .. } => {
            let remote = match metadata::pull(
                apprecch_core::clients::app_vault(&app, &store, &Keychain).as_ref(),
                &t,
                &app,
                &store,
                allow_google_edit,
            ) {
                Ok(r) => r,
                Err(e) => {
                    eprintln!("✗ {e}");
                    return ExitCode::from(1);
                }
            };
            let local = metadata::load(&dir, &store);
            let changes = metadata::diff(&local, &remote);
            if write {
                if !local.is_empty() && !force {
                    eprintln!("{}", if zh { "本地已有文件；要用商店内容覆盖，加 --force" } else { "Files exist; add --force to replace them with the store's text" });
                    return ExitCode::from(1);
                }
                match metadata::save(&dir, &store, &remote) {
                    Ok(w) => println!("{} {} → {}", if zh { "已写入文件" } else { "files written:" }, w.len(), dir.join(&store).display()),
                    Err(e) => {
                        eprintln!("✗ {e}");
                        return ExitCode::FAILURE;
                    }
                }
            } else if json {
                print_json(&serde_json::json!({"dir": dir.join(&store), "remote": remote, "local": local, "changes": changes}));
            } else {
                println!("{}: {}", if zh { "文件夹" } else { "folder" }, dir.join(&store).display());
                if local.is_empty() {
                    println!("{}", if zh { "本地还没有文件；加 --write 把商店内容存下来" } else { "No files yet; add --write to save the store's text" });
                } else if changes.is_empty() {
                    println!("{}", if zh { "本地和商店一致" } else { "The files match the store" });
                }
                changes.iter().for_each(show);
            }
            ExitCode::SUCCESS
        }
        MetaWhat::Push { confirm: Some(code), .. } => match metadata::push(
            apprecch_core::clients::app_vault(&app, &store, &Keychain).as_ref(),
            &t,
            &app,
            &store,
            &dir,
            code.trim(),
            allow_google_edit,
        ) {
            Ok(n) => {
                println!("{} {n}", if zh { "已推送修改：" } else { "changes sent:" });
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("✗ {e}");
                ExitCode::from(1)
            }
        },
        MetaWhat::Push { confirm: None, .. } => match metadata::plan_push(
            apprecch_core::clients::app_vault(&app, &store, &Keychain).as_ref(),
            &t,
            &app,
            &store,
            &dir,
            allow_google_edit,
        ) {
            Err(e) => {
                eprintln!("✗ {e}");
                ExitCode::from(1)
            }
            Ok(p) => {
                if json {
                    print_json(&p);
                    return ExitCode::SUCCESS;
                }
                p.changes.iter().for_each(show);
                for x in &p.problems {
                    println!("✗ {x}");
                }
                for c in &p.calls {
                    println!("  {} {}", c.method, c.endpoint);
                    for (k, v) in &c.params {
                        println!("       {k} = {v}");
                    }
                }
                if p.changes.is_empty() {
                    println!("{}", if zh { "没有要推送的修改" } else { "Nothing to send" });
                } else if !p.confirm.is_empty() {
                    println!("{} --confirm {}", if zh { "这只是预览，什么都没发送。确认无误后加上" } else { "Preview only; nothing was sent. To send it, run again with" }, p.confirm);
                }
                ExitCode::SUCCESS
            }
        },
        MetaWhat::Update(_) => unreachable!("handled above"),
    }
}

/// Minute precision with a fixed offset. Preserve UTC+08:00 for legacy callers.
fn release_unix(s: &str) -> Option<u64> {
    let s = s.trim();
    if !s.is_ascii() || !matches!(s.len(), 10 | 16 | 17 | 22) {
        return None;
    }
    let date = s.get(..10)?;
    let valid_digits = |part: &str| part.bytes().all(|b| b.is_ascii_digit());
    if &date[4..5] != "-" || &date[7..8] != "-" || !valid_digits(&date[..4])
        || !valid_digits(&date[5..7]) || !valid_digits(&date[8..]) {
        return None;
    }
    let hhmm = |x: &str| -> Option<(i64, i64)> {
        if x.len() != 5 || &x[2..3] != ":" || !valid_digits(&x[..2]) || !valid_digits(&x[3..]) {
            return None;
        }
        Some((x[..2].parse().ok()?, x[3..].parse().ok()?))
    };
    let (h, mi) = if s.len() == 10 { (0, 0) } else {
        if !matches!(&s[10..11], "T" | " ") { return None; }
        hhmm(&s[11..16])?
    };
    let offset = match s.get(16..).unwrap_or("") {
        "" => 8 * 60,
        "Z" => 0,
        zone if zone.starts_with(['+', '-']) => {
            let (hours, minutes) = hhmm(&zone[1..])?;
            if minutes >= 60 || hours * 60 + minutes > 14 * 60 { return None; }
            (hours * 60 + minutes) * if zone.starts_with('-') { -1 } else { 1 }
        }
        _ => return None,
    };
    let d = date;
    let mut dp = d.split('-').map(|x| x.parse::<i64>().ok());
    let (y, m, dd) = (dp.next()??, dp.next()??, dp.next()??);
    if dp.next().is_some()
        || !(1970..=9999).contains(&y) || !(0..24).contains(&h) || !(0..60).contains(&mi)
    {
        return None;
    }
    let last_day = match m {
        2 if y % 4 == 0 && (y % 100 != 0 || y % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        _ => return None,
    };
    if !(1..=last_day).contains(&dd) {
        return None;
    }
    // Days from civil (Howard Hinnant).
    let y2 = if m <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + dd - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146097 + doe - 719468;
    let secs = days * 86400 + h * 3600 + (mi - offset) * 60;
    u64::try_from(secs).ok()
}

#[allow(clippy::too_many_arguments)]
fn release_cmd(
    store: String,
    package: std::path::PathBuf,
    notes: String,
    notes_locale:String,
    google_track:String,
    at: Option<String>,
    privacy_url: Option<String>,
    test_account: Option<String>,
    test_password: Option<String>,
    test_login_type: String,
    test_code: Option<String>,
    review_notes: Option<String>,
    app: Option<String>,
    confirm: Option<String>,
    again: bool,
    json: bool,
    zh: bool,
) -> ExitCode {
    use apprecch_core::release;
    let lib = apprecch_core::apps::load(&apprecch_core::apps::default_path()).unwrap_or_default();
    let found = match &app {
        Some(a) => lib.apps.iter().find(|x| x.id == *a || x.name.eq_ignore_ascii_case(a)),
        None => lib.current.as_deref().and_then(|id| lib.apps.iter().find(|x| x.id == id)),
    };
    let Some(app) = found.cloned() else {
        eprintln!("{}", if zh { "找不到这个应用；用 --app 指定，或先在 AppRecch 里添加" } else { "No such app; pass --app, or add it in AppRecch first" });
        return ExitCode::from(2);
    };
    let release_at = match at.as_deref().map(release_unix) {
        Some(None) => {
            eprintln!("--at: {}", if zh { "格式应为 \"2027-12-20T10:00+08:00\"" } else { "use the form \"2027-12-20T10:00+08:00\"" });
            return ExitCode::from(2);
        }
        Some(x) => x,
        None => None,
    };
    let privacy_url = privacy_url.filter(|u| !u.trim().is_empty()).or_else(|| {
        let u = app.privacy_url.trim();
        (!u.is_empty()).then(|| u.to_string())
    });
    let override_review = test_account.is_some() || test_password.is_some() || test_code.is_some() || review_notes.is_some();
    let mut review_info = if override_review {
        Default::default()
    } else {
        match apprecch_core::apps::review(&apprecch_core::apps::default_path(), &app) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("{e}");
                return ExitCode::FAILURE;
            }
        }
    };
    if let Some(a) = test_account {
        review_info.account = a;
        review_info.login_type = test_login_type;
    }
    if let Some(p) = test_password {
        review_info.password = p;
    }
    if let Some(c) = test_code {
        review_info.access_code = c;
    }
    if let Some(n) = review_notes {
        review_info.notes = n;
    }
    let icp_number = (!app.icp_number.trim().is_empty()).then(|| app.icp_number.trim().to_string());
    let icp_entity = (!app.icp_entity.trim().is_empty()).then(|| app.icp_entity.trim().to_string());
    let input = release::ReleaseInput {
        store,
        package_path: package,
        store_app_id: None,
        notes,notes_locale,google_track,media_locale:String::new(),
        release_at,
        privacy_url,
        icon: None,
        screenshots: vec![],
        sync_media: false,
        review_info,
        icp_number,
        icp_entity,
    };
    let t = UreqTransport::default();
    if let Some(code) = confirm {
        return match release::execute(
            apprecch_core::clients::app_vault(&app, &input.store, &Keychain).as_ref(),
            &t,
            &app,
            &input,
            code.trim(),
            &release::journal_path(),
            again,
        ) {
            Err(e) => {
                eprintln!("✗ {e}");
                ExitCode::from(1)
            }
            Ok(o) => {
                if json {
                    print_json(&o);
                } else {
                    for d in &o.done {
                        println!("✓ {d}");
                    }
                    if let (Some(step), Some(e)) = (&o.failed_step, &o.error) {
                        println!("✗ {step}: {e}");
                        println!("{}", if zh { "没有自动重试。请先到商店后台确认状态，再决定是否重新预览和提交。" } else { "Not retried. Check the store console before previewing and sending again." });
                    } else {
                        println!("{} {}", if zh { "已提交审核" } else { "Submitted for review" }, o.reference.as_deref().unwrap_or(""));
                    }
                }
                if o.ok { ExitCode::SUCCESS } else { ExitCode::from(1) }
            }
        };
    }
    let p = release::plan(
        apprecch_core::clients::app_vault(&app, &input.store, &Keychain).as_ref(),
        &t,
        &app,
        &input,
    );
    if json {
        print_json(&p);
    } else {
        if let Some(i) = &p.package {
            println!("{} {} ({}) → {}", i.file_name, i.version_name.as_deref().unwrap_or("?"), i.version_code.unwrap_or_default(), p.store);
        }
        if let Some(v) = &p.live_version {
            println!("{}: {v} ({})", if zh { "商店当前" } else { "in the store" }, p.live_version_code.unwrap_or_default());
        }
        for c in &p.checks {
            let mark = if c.severity == release::Severity::Error { "✗" } else { "!" };
            println!("{mark} {}", c.message);
        }
        if !p.calls.is_empty() {
            println!("{}", if zh { "将依次调用：" } else { "Would call, in order:" });
        }
        for (i, c) in p.calls.iter().enumerate() {
            println!("  {}. [{}] {} {}", i + 1, c.step, c.method, c.endpoint);
            if let Some((name, size)) = &c.file {
                println!("       file: {name} ({size} bytes)");
            }
            for (k, v) in &c.params {
                println!("       {k} = {v}");
            }
        }
        if p.ok() {
            println!(
                "{} --confirm {}",
                if zh { "这只是预览，什么都没发送。确认无误后加上" } else { "Preview only; nothing was sent. To send it, run again with" },
                p.confirm
            );
        } else {
            println!("{}", if zh { "有问题，不能提交" } else { "Can't be sent as it is" });
        }
    }
    if p.ok() { ExitCode::SUCCESS } else { ExitCode::from(1) }
}

fn print_json<T: serde::Serialize>(v: &T) {
    println!("{}", serde_json::to_string_pretty(v).expect("serializable"));
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let zh = zh(&cli.lang);
    if cli.unlock {
        let prompt = if zh { "本机凭据库口令 " } else { "Local vault passphrase " };
        if matches!(cli.command,Command::Mcp{what:None}) || !std::io::stdin().is_terminal()
            || rpassword::prompt_password(prompt).ok().is_none_or(|p|apprecch_core::protection::unlock(p,false).is_err()){
            if cli.json {println!("{}",serde_json::json!({"error":"vault_locked"}));}
            else {eprintln!("{}",if zh {"无法解锁本机凭据库"}else{"Unable to unlock the local vault"});}
            return ExitCode::from(2)
        }
    }
    if let Some(c) = &cli.client {
        match apprecch_core::clients::find(&apprecch_core::clients::root(), c) {
            Ok(x) => apprecch_core::clients::set_override(Some(x.id)),
            Err(e) => {
                eprintln!("{e}");
                return ExitCode::from(2);
            }
        }
    }

    if !matches!(cli.command, Command::Mcp { what: None }) {
        apprecch_core::clients::set_override(Some(apprecch_core::clients::active()));
    }
    match cli.command {
        Command::Signing { what } => return signing_cmd(what.unwrap_or(SigningWhat::List), cli.json, zh),
        Command::Clients { what } => return clients_cmd(what.unwrap_or(ClientsWhat::List), cli.json, zh),
        Command::Mcp { what: Some(w) } => return mcp_cmd(w, cli.json, zh),
        Command::Mcp { what: None } => {
            if let Err(e) = apprecch_mcp::run_stdio() {
                eprintln!("mcp: {e}");
                return ExitCode::FAILURE;
            }
        }
        Command::Info => {
            let info = apprecch_core::app_info();
            if cli.json {
                print_json(&info);
            } else {
                println!("AppRecch {}", info.version);
                println!(
                    "{} {}",
                    if zh { "数据目录" } else { "Data dir" },
                    info.data_dir
                );
                println!(
                    "{} {}",
                    if zh { "规则库" } else { "Rules" },
                    info.rules_version
                );
            }
        }
        Command::Stores => {
            let stores = store::all();
            if cli.json {
                print_json(&stores);
            } else {
                for s in stores {
                    let name = if zh { s.name_zh } else { s.name_en };
                    let state = match (s.available, zh) {
                        (true, true) if s.publishing.package_kinds.is_empty() => "仅查询（待核实）",
                        (true, false) if s.publishing.package_kinds.is_empty() => "query only (unverified)",
                        (true, true) => "支持",
                        (true, false) => "supported",
                        (false, true) => "无公开接口",
                        (false, false) => "no public API",
                    };
                    println!("{:<18} {:<28} {}", s.id, name, state);
                }
            }
        }
        Command::Config { what } => return config_cmd(what, cli.json, zh),
        Command::Apps {
            what:
                Some(AppsWhat::Pull {
                    store,
                    package,
                    store_app_id,
                    save,
                }),
        } => return apps_pull(&store, package, store_app_id, save, cli.json, zh),
        Command::Apps { what: None } => {
            let lib = match apprecch_core::apps::load(&apprecch_core::apps::default_path()) {
                Ok(l) => l,
                Err(e) => {
                    eprintln!("{e}");
                    return ExitCode::FAILURE;
                }
            };
            if cli.json {
                // Icons are data URLs; leave them out of the listing.
                let apps: Vec<_> = lib.apps.iter().map(apprecch_core::apps::public_summary).collect();
                print_json(&serde_json::json!({"apps": apps, "current": lib.current}));
            } else if lib.apps.is_empty() {
                println!(
                    "{}",
                    if zh {
                        "还没有应用，在桌面端「应用」页添加。"
                    } else {
                        "No apps yet. Add one on the Apps page of the desktop app."
                    }
                );
            } else {
                for a in &lib.apps {
                    let mark = if lib.current.as_deref() == Some(a.id.as_str()) {
                        "*"
                    } else {
                        " "
                    };
                    println!(
                        "{mark} {:<20} {:<32} {}",
                        a.name,
                        a.android_package,
                        a.stores.join(",")
                    );
                }
            }
        }
        Command::Status {
            package: None,
            stores,
            cached,
        } => {
            let lib =
                apprecch_core::apps::load(&apprecch_core::apps::default_path()).unwrap_or_default();
            let current = lib
                .current
                .as_deref()
                .and_then(|id| lib.apps.iter().find(|a| a.id == id));
            if let Some(app) = current {
                let mut app = app.clone();
                let all = app.stores.clone();
                let partial = stores.is_some();
                if let Some(s) = stores {
                    app.stores = s;
                }
                let cache_path = apprecch_core::cache::default_path();
                let (rows, checked_at, checked_by_store) = if cached {
                    match apprecch_core::cache::get(&cache_path, &app.id).and_then(|c| c.select(&app.stores)) {
                        Some(c) => (c.rows, c.checked_at, c.checked_by_store),
                        None => {
                            eprintln!(
                                "{}",
                                if zh {
                                    "还没有保存过查询结果，去掉 --cached 查询一次"
                                } else {
                                    "Nothing saved yet; run without --cached once"
                                }
                            );
                            return ExitCode::from(2);
                        }
                    }
                } else {
                    let rows = adapters::query_app(&Keychain, &UreqTransport::default(), &app);
                    let _ =
                        apprecch_core::cache::update(&cache_path, &app.id, rows.clone(), partial.then_some(all.as_slice()));
                    let now = apprecch_core::cache::now();
                    let times = rows.iter().map(|r| (r.store.clone(), now)).collect();
                    (rows, now, times)
                };
                if cli.json {
                    print_json(
                        &serde_json::json!({"app": app.name, "checked_at": checked_at,"checked_by_store":checked_by_store,"cached":cached, "stores": rows}),
                    );
                } else {
                    let ago = apprecch_core::cache::now().saturating_sub(checked_at) / 60;
                    if zh {
                        println!("{}（查询于 {ago} 分钟前）", app.name);
                    } else {
                        println!("{} (checked {ago} min ago)", app.name);
                    }
                    print_rows(&rows, zh);
                }
                if rows.iter().any(|r| r.error.is_some()) {
                    return ExitCode::from(2);
                }
                return ExitCode::SUCCESS;
            }
            eprintln!(
                "{}",
                if zh {
                    "还没有当前应用。用 apprecch config import 导入应用，或加 --package 查询某个包名"
                } else {
                    "No current app. Import apps with `apprecch config import`, or pass --package"
                }
            );
            return ExitCode::from(2);
        }
        Command::Metadata { what } => return meta_cmd(what, cli.json, zh),
        Command::Push { what } => return push_cmd(what, cli.json, zh),
        Command::Release {
            store,
            package,
            notes,notes_locale,google_track,
            at,
            privacy_url,
            test_account_env,
            test_password_env,
            test_login_type,
            test_code_env,
            review_notes_env,
            app,
            confirm,
            again,
        } => {
            let mut fields = [test_account_env, test_password_env, test_code_env, review_notes_env];
            for field in fields.iter_mut().flatten() {
                if field.is_empty() || !field.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
                    eprintln!("Invalid environment variable name");
                    return ExitCode::from(2);
                }
                let Ok(value) = std::env::var(&*field) else {
                    eprintln!("Reviewer environment variable missing");
                    return ExitCode::from(2);
                };
                *field = value;
            }
            let [test_account, test_password, test_code, review_notes] = fields;
            return release_cmd(
                store,
                package,
                notes,notes_locale,google_track,
                at,
                privacy_url,
                test_account,
                test_password,
                test_login_type,
                test_code,
                review_notes,
                app,
                confirm,
                again,
                cli.json,
                zh,
            );
        }
        Command::Status {
            package: Some(package),
            stores,
            cached,
        } => {
            if cached {
                eprintln!("--cached requires the current app. Omit --package.");
                return ExitCode::from(2);
            }
            let rows = adapters::query_many(
                &Keychain,
                &UreqTransport::default(),
                &package,
                stores.as_deref(),
            );
            if cli.json {
                print_json(
                    &serde_json::json!({"package": package, "checked_at": apprecch_core::cache::now(), "stores": rows}),
                );
            } else if rows.is_empty() {
                println!(
                    "{}",
                    if zh {
                        "还没有保存任何商店的凭据，先运行 apprecch creds set <商店>"
                    } else {
                        "No store credentials saved yet. Run: apprecch creds set <store>"
                    }
                );
            } else {
                print_rows(&rows, zh);
            }
            if rows.iter().any(|r| r.error.is_some()) {
                return ExitCode::from(2);
            }
        }
        Command::Creds { what } => return creds_cmd(what, cli.json, zh),
        Command::Backup { what } => return backup_cmd(what, cli.json, zh),
        Command::Package { files } => {
            let mut out = vec![];
            let mut failed = false;
            for f in files {
                match apprecch_core::package::parse(&f) {
                    Ok(p) => out.push(serde_json::json!(p)),
                    Err(e) => {
                        failed = true;
                        out.push(serde_json::json!({"path": f, "error": e}));
                    }
                }
            }
            if cli.json {
                print_json(&out);
            } else {
                for p in &out {
                    let g = |k: &str| p[k].as_str().unwrap_or("").to_string();
                    if let Some(e) = p.get("error") {
                        println!(
                            "{}\n  ✗ {}\n",
                            p["path"].as_str().unwrap_or(""),
                            e.as_str().unwrap_or("")
                        );
                        continue;
                    }
                    println!("{}", g("file_name"));
                    println!(
                        "  {:<10} {}",
                        if zh { "包名" } else { "package" },
                        g("package")
                    );
                    println!(
                        "  {:<10} {} ({})",
                        if zh { "版本" } else { "version" },
                        g("version_name"),
                        p["version_code"]
                    );
                    if !g("cert_sha256").is_empty() {
                        println!(
                            "  {:<10} {}",
                            if zh { "签名" } else { "cert" },
                            g("cert_sha256")
                        );
                    }
                    if let Some(pr) = p["profile"].as_object() {
                        println!(
                            "  {:<10} {} · {} · {} · {}",
                            if zh { "描述文件" } else { "profile" },
                            pr["name"].as_str().unwrap_or(""),
                            pr["kind"].as_str().unwrap_or(""),
                            pr["team_id"].as_str().unwrap_or(""),
                            pr["expires"].as_str().unwrap_or("")
                        );
                    }
                    for w in p["warnings"].as_array().into_iter().flatten() {
                        println!("  ! {}", w.as_str().unwrap_or(""));
                    }
                    println!();
                }
            }
            if failed {
                return ExitCode::FAILURE;
            }
        }
        Command::Doctor => {
            let t = UreqTransport::default();
            let mut rows = vec![];
            for st in creds::statuses(&Keychain) {
                let result = if st.configured {
                    Some(adapters::verify(&Keychain, &t, st.id))
                } else {
                    None
                };
                rows.push((st, result));
            }
            let mut bad = false;
            if cli.json {
                let v: Vec<_> = rows
                    .iter()
                    .map(|(st, r)| {
                        serde_json::json!({
                            "set": st.id,
                            "configured": st.configured,
                            "secrets_error": st.error,
                            "verified": r.as_ref().and_then(|r| r.as_ref().ok()),
                            "error": r.as_ref().and_then(|r| r.as_ref().err()),
                        })
                    })
                    .collect();
                bad = rows.iter().any(|(_, r)| matches!(r, Some(Err(_))));
                print_json(&v);
            } else {
                for (st, r) in &rows {
                    let name = if zh { st.name_zh } else { st.name_en };
                    let line = match (r, &st.error) {
                        (_, Some(e)) => format!(
                            "✗ {}: {e}",
                            if zh {
                                "读取本机凭据文件失败"
                            } else {
                                "secrets file error"
                            }
                        ),
                        (None, _) => format!("– {}", if zh { "未配置" } else { "not configured" }),
                        (Some(Ok(Verified::Online)), _) => format!(
                            "✓ {}",
                            if zh {
                                "凭据有效"
                            } else {
                                "credentials work"
                            }
                        ),
                        (Some(Ok(Verified::LocalOnly)), _) => format!(
                            "✓ {}",
                            if zh {
                                "已保存（这家没有单独验证凭据的接口，查一次状态才能确认）"
                            } else {
                                "saved (this store has no credential-only check; run a status query to confirm)"
                            }
                        ),
                        (Some(Err(e)), _) => {
                            bad = true;
                            format!("✗ {}", error_text(e, zh))
                        }
                    };
                    println!("{:<28} {line}", name);
                }
            }
            if bad {
                return ExitCode::from(2);
            }
        }
        Command::Check {
            what: CheckWhat::ShortDesc { text, stores },
        } => {
            let results = precheck::check_short_description(&text, stores.as_deref());
            let failed = results.iter().any(|r| r.level == precheck::Level::Fail);
            if cli.json {
                print_json(
                    &serde_json::json!({"rules_version": precheck::RULES_VERSION, "results": results}),
                );
            } else {
                for r in &results {
                    let mark = match r.level {
                        precheck::Level::Pass => "✓",
                        precheck::Level::Warn => "!",
                        precheck::Level::Fail => "✗",
                        precheck::Level::Skip => "–",
                    };
                    let (name, rule, msg) = if zh {
                        (&r.store_zh, &r.rule_zh, &r.message_zh)
                    } else {
                        (&r.store_en, &r.rule_en, &r.message_en)
                    };
                    println!("{mark} {:<20} {:<28} {}", name, rule, msg);
                }
            }
            if failed {
                return ExitCode::from(1);
            }
        }
    }
    ExitCode::SUCCESS
}

fn error_text(e: &StoreError, zh: bool) -> String {
    let kind = match (e.kind, zh) {
        (ErrorKind::NotConfigured, true) => "未配置凭据",
        (ErrorKind::NotConfigured, false) => "credentials not saved",
        (ErrorKind::AuthFailed, true) => "凭据被商店拒绝",
        (ErrorKind::AuthFailed, false) => "the store rejected the credentials",
        (ErrorKind::AppNotFound, true) => "账号下没有这个包名的应用",
        (ErrorKind::AppNotFound, false) => "no app with this package in the account",
        (ErrorKind::Api, true) => "商店返回错误",
        (ErrorKind::Api, false) => "the store returned an error",
        (ErrorKind::Network, true) => "连不上商店",
        (ErrorKind::Network, false) => "could not reach the store",
        (ErrorKind::Local, true) => "本地问题",
        (ErrorKind::Local, false) => "local problem",
        (ErrorKind::Unsupported, true) => "暂不支持",
        (ErrorKind::Unsupported, false) => "not supported yet",
        (ErrorKind::NoPackage, true) => "这个应用没填这个平台的包名",
        (ErrorKind::NoPackage, false) => "no package name set for this platform",
    };
    match &e.code {
        Some(c) => format!("{kind} [{c}] {}", e.detail),
        None => format!("{kind}: {}", e.detail),
    }
}

fn signing_cmd(what: SigningWhat, json: bool, zh: bool) -> ExitCode {
    use apprecch_core::signing;
    let dir = signing::default_dir();
    let pw = |var: &Option<String>| -> Result<Option<String>, String> {
        match var {
            None => Ok(None),
            Some(v) => std::env::var(v).map(Some).map_err(|_| format!("environment variable {v} is not set")),
        }
    };
    let show = |items: &[signing::Item]| {
        if json {
            return print_json(&items);
        }
        if items.is_empty() {
            println!("{}", if zh { "签名库是空的。用 apprecch signing add <文件> 添加。" } else { "The vault is empty. Add a file with apprecch signing add <file>." });
        }
        let now = apprecch_core::cache::now();
        for i in items {
            let exp = match i.days_left(now) {
                Some(d) if d < 0 => if zh { "已过期".to_string() } else { "expired".to_string() },
                Some(d) => if zh { format!("{d} 天后到期") } else { format!("{d} days left") },
                None => "-".into(),
            };
            println!("{}  {}  [{:?}]  {}", i.id, i.label, i.kind, exp);
            for c in &i.certs {
                println!("    {} SHA-256 {}", c.alias, c.sha256);
            }
        }
    };
    let r: Result<(), String> = (|| match what {
        SigningWhat::List => {
            show(&signing::list(&dir));
            Ok(())
        }
        SigningWhat::Inspect { file, password_env } => {
            let it = signing::inspect(&file, pw(&password_env)?.as_deref())?;
            show(std::slice::from_ref(&it));
            Ok(())
        }
        SigningWhat::Add { file, label, password_env } => {
            let it = signing::import(&dir, &Keychain, &file, pw(&password_env)?.as_deref(), label.as_deref())?;
            show(std::slice::from_ref(&it));
            Ok(())
        }
        SigningWhat::Rename { id, label } => signing::rename(&dir, &id, &label).map(|l| show(&l)),
        SigningWhat::Remove { id, yes } => {
            if !yes {
                return Err(if zh { "会删除签名库里的副本和保存的密码（原文件不动）。确认请加 --yes".into() } else { "This removes the vault's copy and saved password (the original file stays). Add --yes to confirm".into() });
            }
            signing::remove(&dir, &Keychain, &id).map(|l| show(&l))
        }
    })();
    match r {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) if e == "needs_password" => {
            eprintln!("{}", if zh { "这个文件要密码。用 --password-env 变量名 传入密码。" } else { "This file needs its password. Pass it with --password-env VAR." });
            ExitCode::from(2)
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(2)
        }
    }
}

fn clients_cmd(what: ClientsWhat, json: bool, zh: bool) -> ExitCode {
    use apprecch_core::clients as cl;
    let root = cl::root();
    let label = |c: &cl::Client| {
        if c.name.is_empty() {
            if zh { "默认客户".to_string() } else { "Default client".to_string() }
        } else {
            c.name.clone()
        }
    };
    let r: Result<Option<String>, String> = (|| match what {
        ClientsWhat::List => {
            let c = cl::list(&root)?;
            if json {
                print_json(&c);
            } else {
                for x in &c.clients {
                    let mark = if x.id == c.current { "*" } else { " " };
                    let n = cl::dir_in(&root, &x.id).join("apps.json");
                    let apps = apprecch_core::apps::load(&n).map(|l| l.apps.len()).unwrap_or(0);
                    println!("{mark} {:<24} {:<16} {apps} {}", label(x), x.id, if zh { "个应用" } else { "apps" });
                }
            }
            Ok(None)
        }
        ClientsWhat::Add { name, note } => cl::add(&root, &name, &note).map(|c| Some(format!("{} ({})", c.name, c.id))),
        ClientsWhat::Rename { client, name } => {
            let c = cl::find(&root, &client)?;
            let note = c.note.clone();
            cl::update(&root, &c.id, &name, &note).map(|_| Some(name))
        }
        ClientsWhat::Use { client } => {
            let c = cl::find(&root, &client)?;
            cl::set_current(&root, &c.id).map(|_| Some(label(&c)))
        }
        ClientsWhat::Delete { client, yes } => {
            let c = cl::find(&root, &client)?;
            if !yes {
                return Err(if zh {
                    format!(
                        "会删除客户 {} 的本机保存的账号，并永久删除该客户的本地文件。确认请加 --yes",
                        label(&c)
                    )
                } else {
                    format!(
                        "This deletes {}'s saved secrets and permanently removes its local data. Add --yes to confirm",
                        label(&c)
                    )
                });
            }
            cl::remove(&root, &apprecch_core::creds::RawKeychain, &c.id).map(|_| Some(label(&c)))
        }
    })();
    match r {
        Ok(Some(msg)) => {
            if json {
                print_json(&serde_json::json!({"ok": true, "client": msg}));
            } else {
                println!("✓ {msg}");
            }
            ExitCode::SUCCESS
        }
        Ok(None) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(2)
        }
    }
}

fn mcp_cmd(what: McpWhat, json: bool, zh: bool) -> ExitCode {
    use apprecch_core::mcp_install as mi;
    let exe = std::env::current_exe().unwrap_or_else(|_| "apprecch".into());
    match what {
        McpWhat::Clients => {
            let rows: Vec<_> = mi::clients()
                .into_iter()
                .map(|c| {
                    let state = mi::plan(&c, &exe)
                        .map(|p| {
                            if p.unchanged {
                                "added"
                            } else if p.exists {
                                "not_added"
                            } else {
                                "no_config"
                            }
                        })
                        .unwrap_or("unreadable");
                    serde_json::json!({"id": c.id, "name": c.name, "path": c.path, "state": state})
                })
                .collect();
            if json {
                print_json(&rows);
            } else {
                for r in &rows {
                    println!(
                        "{:<16} {:<12} {}",
                        r["id"].as_str().unwrap_or(""),
                        r["state"].as_str().unwrap_or(""),
                        r["path"].as_str().unwrap_or("")
                    );
                }
            }
            ExitCode::SUCCESS
        }
        McpWhat::Install {
            client,
            yes,
            command,
        } => {
            let Some(c) = mi::client(&client) else {
                let ids: Vec<_> = mi::clients().iter().map(|c| c.id).collect();
                eprintln!("unknown client {client}; one of: {}", ids.join(", "));
                return ExitCode::from(2);
            };
            let exe = command.unwrap_or(exe);
            let p = match mi::plan(&c, &exe) {
                Ok(p) => p,
                Err(e) => {
                    eprintln!("{e}");
                    return ExitCode::FAILURE;
                }
            };
            let backup = if yes && !p.unchanged {
                match mi::apply(&p) {
                    Ok(b) => b,
                    Err(e) => {
                        eprintln!("{e}");
                        return ExitCode::FAILURE;
                    }
                }
            } else {
                None
            };
            if json {
                print_json(
                    &serde_json::json!({"client": p.client, "path": p.path, "unchanged": p.unchanged, "diff": p.diff, "written": yes && !p.unchanged, "backup": backup}),
                );
                return ExitCode::SUCCESS;
            }
            println!("{} · {}", p.name, p.path);
            if p.unchanged {
                println!(
                    "{}",
                    if zh {
                        "已经接入，无需修改"
                    } else {
                        "Already added; nothing to change"
                    }
                );
                return ExitCode::SUCCESS;
            }
            for l in &p.diff {
                println!("{l}");
            }
            if yes {
                if let Some(b) = backup {
                    println!(
                        "{} {b}",
                        if zh {
                            "原文件已备份到"
                        } else {
                            "Backed up the old file to"
                        }
                    );
                }
                println!(
                    "{}",
                    if zh {
                        "已写入。重启这个工具后生效。"
                    } else {
                        "Written. Restart the tool to load it."
                    }
                );
            } else {
                println!(
                    "{}",
                    if zh {
                        "这是预览，没有写入。加 --yes 写入（会先备份原文件）。"
                    } else {
                        "Preview only; nothing written. Add --yes to write it (the old file is backed up first)."
                    }
                );
            }
            ExitCode::SUCCESS
        }
    }
}

fn apps_pull(
    store: &str,
    package: Option<String>,
    store_app_id: Option<String>,
    save: bool,
    json: bool,
    zh: bool,
) -> ExitCode {
    let t = UreqTransport::default();
    let found = match package.as_deref().map(str::trim).filter(|p| !p.is_empty()) {
        Some(pkg) => {
            adapters::query_with(&Keychain, &t, store, pkg, store_app_id.as_deref()).map(|s| {
                vec![adapters::ListedApp {
                    store: store.to_string(),
                    package: pkg.to_string(),
                    name: s.app_name,
                    app_id: s.app_id,
                }]
            })
        }
        None => adapters::list_apps(&Keychain, &t, store),
    };
    let found = match found {
        Ok(f) => f,
        Err(e) => {
            if json {
                print_json(&serde_json::json!({"store": store, "error": e}));
            } else {
                eprintln!("{store}: {e}");
                if e.kind == adapters::ErrorKind::Unsupported && package.is_none() {
                    eprintln!(
                        "{}",
                        if zh {
                            "这个商店的接口不能列出应用，加 --package <包名> 查找"
                        } else {
                            "This store's API can't list apps; pass --package <name>"
                        }
                    );
                }
            }
            return ExitCode::from(2);
        }
    };
    let path = apprecch_core::apps::default_path();
    let mut lib = apprecch_core::apps::load(&path).unwrap_or_default();
    let merged = apprecch_core::apps::merge_found(&lib, &found);
    if save {
        for a in merged.clone() {
            match apprecch_core::apps::upsert(&path, a) {
                Ok(l) => lib = l,
                Err(e) => {
                    eprintln!("{e}");
                    return ExitCode::FAILURE;
                }
            }
        }
    }
    if json {
        let apps: Vec<_> = merged.iter().map(apprecch_core::apps::public_summary).collect();
        print_json(&serde_json::json!({"store": store, "found": found, "apps": apps, "saved": save}));
    } else {
        for f in &found {
            println!(
                "{:<32} {:<28} {}",
                if f.package.is_empty() {
                    "-"
                } else {
                    &f.package
                },
                f.name.as_deref().unwrap_or("-"),
                f.app_id.as_deref().unwrap_or("-")
            );
        }
        println!(
            "{}",
            match (save, zh) {
                (true, true) => format!("已保存到你的应用列表（共 {} 个应用）", lib.apps.len()),
                (true, false) => format!("Saved to your apps ({} apps)", lib.apps.len()),
                (false, true) => "只读查看，没有保存。加 --save 加到应用列表".to_string(),
                (false, false) => "Read-only; nothing saved. Add --save to add them".to_string(),
            }
        );
    }
    ExitCode::SUCCESS
}

fn print_rows(rows: &[QueryRow], zh: bool) {
    for r in rows {
        let name = if zh { &r.store_zh } else { &r.store_en };
        match (&r.state, &r.error) {
            (Some(s), _) => {
                let status = s
                    .status
                    .map(|s| format!("{s:?}"))
                    .unwrap_or_else(|| "-".into());
                let version = match (&s.version_name, s.version_code) {
                    (Some(n), Some(c)) => format!("{n} ({c})"),
                    (Some(n), None) => n.clone(),
                    (None, Some(c)) => c.to_string(),
                    _ => "-".into(),
                };
                println!(
                    "{:<24} {:<10} {:<14} {}",
                    name, status, version, s.raw_status
                );
                if let Some(reason) = &s.reason {
                    println!(
                        "{:<24} {} {reason}",
                        "",
                        if zh { "原因：" } else { "Reason:" }
                    );
                }
            }
            (None, Some(e)) => println!("{:<24} ✗ {}", name, error_text(e, zh)),
            _ => {}
        }
    }
}

fn creds_cmd(what: CredsWhat, json: bool, zh: bool) -> ExitCode {
    let vault = Keychain;
    let lookup = |id: &str| {
        creds::set(id).ok_or_else(|| {
            let ids: Vec<_> = creds::sets().iter().map(|s| s.id).collect();
            eprintln!(
                "{} {id}. {}: {}",
                if zh {
                    "没有这个凭据组："
                } else {
                    "Unknown credential set:"
                },
                if zh { "可用" } else { "Available" },
                ids.join(", ")
            );
            ExitCode::from(64)
        })
    };
    match what {
        CredsWhat::List => {
            let st = creds::statuses(&vault);
            if json {
                print_json(&st);
            } else {
                for s in st {
                    let mark = if s.configured { "✓" } else { "–" };
                    let name = if zh { s.name_zh } else { s.name_en };
                    println!("{mark} {:<8} {name}", s.id);
                }
            }
        }
        CredsWhat::Fields { set } => {
            let s = match lookup(&set) {
                Ok(s) => s,
                Err(c) => return c,
            };
            if json {
                print_json(&s);
            } else {
                println!("{}", if zh { s.help_zh } else { s.help_en });
                for f in &s.fields {
                    println!(
                        "  {:<14} {}",
                        f.key,
                        if zh { f.label_zh } else { f.label_en }
                    );
                }
            }
        }
        CredsWhat::Delete { set } => {
            if let Err(c) = lookup(&set) {
                return c;
            }
            if let Err(e) = vault.delete(&set) {
                eprintln!("secrets file: {e}");
                return ExitCode::FAILURE;
            }
            println!("{}", if zh { "已删除" } else { "Deleted" });
        }
        CredsWhat::Export { output } => {
            let Some(pass) = passphrase(zh, true) else {
                return ExitCode::from(64);
            };
            let (bytes, summary) = match backup::export_all(
                &vault,
                &pass,
                Some(&apprecch_core::signing::default_dir()),
            ) {
                Ok(v) => v,
                Err(e) => {
                    eprintln!("{e}");
                    return ExitCode::FAILURE;
                }
            };
            let path = output.unwrap_or_else(|| backup::default_file_name().into());
            if let Err(e) = apprecch_core::private::export(&path, &bytes) {
                eprintln!("{}: {e}", path.display());
                return ExitCode::FAILURE;
            }
            if json {
                print_json(&serde_json::json!({"file": path, "summary": summary}));
            } else {
                for w in &summary.warnings {
                    eprintln!("! {w}");
                }
                println!(
                    "{} {} ({})",
                    if zh { "已导出到" } else { "Exported to" },
                    path.display(),
                    summary.sets.join(", ")
                );
                println!(
                    "{}",
                    if zh {
                        "文件已用口令加密。请自己保存到安全的地方（对象存储、网盘、U 盘）；口令丢了就打不开。AppRecch 不保存任何副本。"
                    } else {
                        "The file is encrypted with your passphrase. Keep it somewhere safe (object storage, cloud drive, USB); without the passphrase it can't be opened. AppRecch keeps no copy."
                    }
                );
            }
        }
        CredsWhat::Import { file } => {
            let data = match std::fs::read(&file) {
                Ok(d) => d,
                Err(e) => {
                    eprintln!("{}: {e}", file.display());
                    return ExitCode::FAILURE;
                }
            };
            let Some(pass) = passphrase(zh, false) else {
                return ExitCode::from(64);
            };
            match backup::import_all(
                &vault,
                &data,
                &pass,
                &backup::default_files_dir(),
                Some(&apprecch_core::signing::default_dir()),
            ) {
                Ok(summary) => {
                    if json {
                        print_json(&summary);
                    } else {
                        for w in &summary.warnings {
                            eprintln!("! {w}");
                        }
                        println!(
                            "{} {}",
                            if zh { "已导入：" } else { "Imported:" },
                            summary.sets.join(", ")
                        );
                    }
                }
                Err(e) => {
                    eprintln!("{e}");
                    return ExitCode::FAILURE;
                }
            }
        }
        CredsWhat::Set { set } => {
            let s = match lookup(&set) {
                Ok(s) => s,
                Err(c) => return c,
            };
            let values: Values = if std::io::stdin().is_terminal() {
                println!("{}", if zh { s.help_zh } else { s.help_en });
                let mut v = Values::new();
                for f in &s.fields {
                    let label = if zh { f.label_zh } else { f.label_en };
                    let input = match f.kind {
                        FieldKind::Secret => {
                            rpassword::prompt_password(format!("{label}: ")).unwrap_or_default()
                        }
                        _ => {
                            print!("{label}: ");
                            let _ = std::io::stdout().flush();
                            let mut line = String::new();
                            let _ = std::io::stdin().lock().read_line(&mut line);
                            line
                        }
                    };
                    v.insert(f.key.to_string(), input.trim().to_string());
                }
                v
            } else {
                let mut text = String::new();
                let _ = std::io::stdin().read_to_string(&mut text);
                match serde_json::from_str(&text) {
                    Ok(v) => v,
                    Err(_) => {
                        eprintln!("stdin: expected a JSON object of field: value");
                        return ExitCode::from(64);
                    }
                }
            };
            let values = match creds::validate(&set, &values) {
                Ok(v) => v,
                Err(missing) => {
                    eprintln!(
                        "{} {}",
                        if zh { "缺少：" } else { "Missing:" },
                        missing.join(", ")
                    );
                    return ExitCode::from(64);
                }
            };
            // Ask the store first (read-only); a rejected account isn't saved.
            use apprecch_core::import::{check_account, Live};
            let (live, reason, _) = check_account(&UreqTransport::quick(), &set, &values, &Default::default());
            match live {
                Live::Rejected => {
                    eprintln!("✗ {}: {reason}", if zh { "商店拒绝了这个账号，没有保存" } else { "The store rejected this account; not saved" });
                    return ExitCode::from(1);
                }
                Live::Unreachable if std::env::var_os("APPRECCH_SAVE_UNVERIFIED").is_none() => {
                    eprintln!(
                        "! {}: {reason}",
                        if zh { "连不上商店，没有保存；要仍然保存，设置 APPRECCH_SAVE_UNVERIFIED=1 再运行" } else { "Can't reach the store, not saved; to save anyway, run again with APPRECCH_SAVE_UNVERIFIED=1" }
                    );
                    return ExitCode::from(1);
                }
                _ => {}
            }
            if let Err(e) = vault.save(&set, &values) {
                eprintln!("secrets file: {e}");
                return ExitCode::FAILURE;
            }
            println!(
                "{}",
                match (live == Live::Verified, zh) {
                    (true, true) => "商店已确认，已保存到本机。",
                    (true, false) => "The store accepted it; saved to this computer.",
                    (false, true) => "已保存到本机（这家商店暂无法在线核对）。运行 apprecch doctor 检查。",
                    (false, false) => "Saved to this computer (this store can't be checked online yet). Run: apprecch doctor",
                }
            );
        }
    }
    ExitCode::SUCCESS
}

/// Passphrase from APPRECCH_PASSPHRASE, or asked twice (export) / once (import).
fn backup_cmd(what: BackupWhat, json: bool, zh: bool) -> ExitCode {
    use apprecch_core::cloud;
    let path = cloud::default_path();
    let t = UreqTransport::default();
    let find = |id: &str| {
        cloud::find(&path, id).map_err(|e| {
            eprintln!("{e}");
            ExitCode::FAILURE
        })
    };
    match what {
        BackupWhat::Dest {
            what: DestWhat::List,
        } => match cloud::list(&path) {
            Ok(list) if json => print_json(&list),
            Ok(list) if list.is_empty() => println!(
                "{}",
                if zh {
                    "还没有备份位置。用 apprecch backup dest add 添加"
                } else {
                    "No backup destinations. Add one with: apprecch backup dest add"
                }
            ),
            Ok(list) => {
                for d in list {
                    println!(
                        "{:<22} {:<4} {}/{}  ({})",
                        d.name,
                        format!("{:?}", d.provider).to_lowercase(),
                        d.bucket,
                        d.prefix,
                        d.host()
                    );
                }
            }
            Err(e) => {
                eprintln!("{e}");
                return ExitCode::FAILURE;
            }
        },
        BackupWhat::Dest {
            what:
                DestWhat::Add {
                    name,
                    provider,
                    region,
                    bucket,
                    prefix,
                    endpoint,
                    path_style,
                },
        } => {
            let provider = match provider.to_lowercase().as_str() {
                "cos" => cloud::Provider::Cos,
                "oss" => cloud::Provider::Oss,
                "s3" => cloud::Provider::S3,
                other => {
                    eprintln!("provider must be cos, oss or s3, not {other}");
                    return ExitCode::from(64);
                }
            };
            let d = cloud::Destination {
                id: String::new(),
                name,
                provider,
                region,
                bucket,
                endpoint,
                prefix,
                path_style,
            };
            let bad = cloud::validate(&d);
            if !bad.is_empty() {
                eprintln!("invalid: {}", bad.join(", "));
                return ExitCode::from(64);
            }
            let id = rpassword::prompt_password(if zh {
                "Access Key ID / SecretId："
            } else {
                "Access key ID: "
            })
            .unwrap_or_default();
            let secret = rpassword::prompt_password(if zh {
                "Secret Access Key / SecretKey："
            } else {
                "Secret access key: "
            })
            .unwrap_or_default();
            match cloud::save(&path, &Keychain, d, Some((id, secret))) {
                Ok(d) if json => print_json(&d),
                Ok(d) => println!(
                    "{} {} ({})",
                    if zh { "已添加" } else { "Added" },
                    d.name,
                    d.id
                ),
                Err(e) => {
                    eprintln!("{e}");
                    return ExitCode::FAILURE;
                }
            }
        }
        BackupWhat::Dest {
            what: DestWhat::Remove { dest },
        } => {
            let d = match find(&dest) {
                Ok(d) => d,
                Err(c) => return c,
            };
            if let Err(e) = cloud::remove(&path, &Keychain, &d.id) {
                eprintln!("{e}");
                return ExitCode::FAILURE;
            }
            println!("{}", if zh { "已删除" } else { "Deleted" });
        }
        BackupWhat::Dest {
            what: DestWhat::Test { dest },
        } => {
            let d = match find(&dest) {
                Ok(d) => d,
                Err(c) => return c,
            };
            match cloud::test(&t, &Keychain, &d) {
                Ok(key) if json => print_json(&serde_json::json!({"ok": true, "key": key})),
                Ok(_) => println!(
                    "{}",
                    if zh {
                        "连接正常，可以写入"
                    } else {
                        "Connected; uploads work"
                    }
                ),
                Err(e) => {
                    eprintln!("{e}");
                    return ExitCode::FAILURE;
                }
            }
        }
        BackupWhat::Run { dest } => {
            let d = match find(&dest) {
                Ok(d) => d,
                Err(c) => return c,
            };
            let Some(pass) = passphrase(zh, true) else {
                return ExitCode::from(64);
            };
            match cloud::backup_credentials(&t, &Keychain, &d, &pass) {
                Ok((up, summary)) if json => {
                    print_json(&serde_json::json!({"uploaded": up, "summary": summary}))
                }
                Ok((up, summary)) => {
                    for w in &summary.warnings {
                        eprintln!("! {w}");
                    }
                    println!(
                        "{} {}/{} ({} bytes; {})",
                        if zh { "已上传到" } else { "Uploaded to" },
                        d.bucket,
                        up.key,
                        up.bytes,
                        summary.sets.join(", ")
                    );
                }
                Err(e) => {
                    eprintln!("{e}");
                    return ExitCode::FAILURE;
                }
            }
        }
    }
    ExitCode::SUCCESS
}

fn passphrase(zh: bool, confirm: bool) -> Option<String> {
    if let Ok(p) = std::env::var("APPRECCH_PASSPHRASE") {
        return Some(p);
    }
    let p = rpassword::prompt_password(if zh { "口令：" } else { "Passphrase: " }).ok()?;
    if confirm {
        if p.chars().count() < backup::MIN_PASSPHRASE {
            eprintln!(
                "{}",
                if zh {
                    "口令至少 8 个字符"
                } else {
                    "Use at least 8 characters"
                }
            );
            return None;
        }
        let again = rpassword::prompt_password(if zh { "再输一次：" } else { "Again: " }).ok()?;
        if again != p {
            eprintln!(
                "{}",
                if zh {
                    "两次不一致"
                } else {
                    "They don't match"
                }
            );
            return None;
        }
    }
    Some(p)
}

fn config_cmd(what: ConfigWhat, json: bool, zh: bool) -> ExitCode {
    use apprecch_core::config;
    let what_kind = if matches!(what, ConfigWhat::Schema { .. }) {
        "schema"
    } else {
        "template"
    };
    let (file, dry) = match what {
        ConfigWhat::Template { output } | ConfigWhat::Schema { output } => {
            let t = if matches!(what_kind, "schema") {
                config::schema()
            } else {
                config::template()
            };
            match output {
                Some(p) => {
                    if let Err(e) = std::fs::write(&p, t) {
                        eprintln!("{}: {e}", p.display());
                        return ExitCode::FAILURE;
                    }
                    println!("{}", p.display());
                }
                None => print!("{t}"),
            }
            return ExitCode::SUCCESS;
        }
        ConfigWhat::Check { file } => (file, true),
        ConfigWhat::Import { file, online: true, force } => return config_import_online(&file, &force, json, zh),
        ConfigWhat::Import { file, .. } => (file, false),
    };
    let text = match std::fs::read_to_string(&file) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("{}: {e}", file.display());
            return ExitCode::FAILURE;
        }
    };
    let base = file.parent().map(|p| p.to_path_buf());
    let r = config::apply_all(
        &text,
        base.as_deref(),
        &apprecch_core::clients::root(),
        &apprecch_core::creds::RawKeychain,
        dry,
    );
    if json {
        print_json(&r);
    } else {
        for i in &r.issues {
            let mark = if i.severity == config::Severity::Error {
                "✗"
            } else {
                "!"
            };
            println!("{mark} {}: {}", i.at, i.message);
        }
        let verb = match (r.ok(), r.dry_run, zh) {
            (false, _, true) => "有错误，什么都没保存",
            (false, _, false) => "Errors found; nothing was saved",
            (true, true, true) => "检查通过，可以导入",
            (true, true, false) => "Looks good; ready to import",
            (true, false, true) => "已导入",
            (true, false, false) => "Imported",
        };
        if !r.clients.is_empty() {
            println!("{}: {}", if zh { "客户" } else { "clients" }, r.clients.join(", "));
        }
        if r.template {
            println!("{}", if zh { "这是空白模板：请先让 AI 或你自己填好再导入。" } else { "This is the blank template: fill it in (or have AI do it) before importing." });
        }
        if !r.untouched.is_empty() {
            println!("{}: {}", if zh { "未填写，已跳过" } else { "not filled in, skipped" }, r.untouched.join(", "));
        }
        println!(
            "{verb} · {}: {} · {}: {}",
            if zh { "应用" } else { "apps" },
            r.apps.join(", "),
            if zh { "账号" } else { "accounts" },
            r.accounts.join(", ")
        );
        if !r.plain_secrets.is_empty() && !r.dry_run {
            println!(
                "{}",
                if zh {
                    "这个文件里有明文密钥，已保存到本机，请删除这个文件。"
                } else {
                    "This file has plain-text secrets. They are now in the local secrets file; delete the file."
                }
            );
        }
    }
    if r.ok() && r.verdict != "blocked" {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

fn config_import_online(file: &std::path::Path, force: &[String], json: bool, zh: bool) -> ExitCode {
    use apprecch_core::import::{self, Live};
    let text = match std::fs::read_to_string(file) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("{}: {e}", file.display());
            return ExitCode::FAILURE;
        }
    };
    let (out, _undo) = import::import(
        &text,
        file.parent(),
        &apprecch_core::clients::root(),
        &apprecch_core::creds::RawKeychain,
        &apprecch_core::http::UreqTransport::quick(),
        force,
    );
    if json {
        print_json(&out);
    } else {
        for i in out.report.issues.iter().filter(|i| i.severity == apprecch_core::config::Severity::Error) {
            println!("✗ {}: {}", i.at, i.message);
        }
        for c in &out.checked {
            let (mark, word) = match (&c.live, zh) {
                (Live::Verified, true) => ("✓", "已验证，已保存"),
                (Live::Verified, false) => ("✓", "verified, saved"),
                (Live::Unchecked, true) => ("✓", "已保存（暂无法在线核对）"),
                (Live::Unchecked, false) => ("✓", "saved (can't be checked online yet)"),
                (Live::Forced, true) => ("!", "连不上，按要求已保存"),
                (Live::Forced, false) => ("!", "unreachable, saved as asked"),
                (Live::Rejected, true) => ("✗", "被商店拒绝，未保存"),
                (Live::Rejected, false) => ("✗", "rejected by the store, not saved"),
                (Live::Unreachable, true) => ("!", "连不上，未保存（可用 --force 仍然保存）"),
                (Live::Unreachable, false) => ("!", "unreachable, not saved (use --force to save anyway)"),
            };
            let why = if c.reason.is_empty() { String::new() } else { format!(" · {}", c.reason) };
            println!("{mark} {}: {word}{why}", c.account);
        }
        if !out.report.untouched.is_empty() {
            println!("{}: {}", if zh { "未填写，已跳过" } else { "not filled in, skipped" }, out.report.untouched.join(", "));
        }
        println!("{}: {}", if zh { "应用" } else { "apps" }, out.report.apps.join(", "));
    }
    if out.report.verdict == "blocked" {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}

fn push_cmd(what: PushWhat, json: bool, zh: bool) -> ExitCode {
    use apprecch_core::push;
    let resolve_app = |app_arg: &Option<String>| -> Result<apprecch_core::apps::App, ExitCode> {
        let lib = apprecch_core::apps::load(&apprecch_core::apps::default_path()).unwrap_or_default();
        let found = match app_arg {
            Some(a) => lib.apps.iter().find(|x| x.id == *a || x.name.eq_ignore_ascii_case(a)),
            None => lib.current.as_deref().and_then(|id| lib.apps.iter().find(|x| x.id == id)),
        };
        match found {
            Some(a) => Ok(a.clone()),
            None => {
                eprintln!(
                    "{}",
                    if zh {
                        "找不到这个应用；用 --app 指定，或先在 AppRecch 里添加"
                    } else {
                        "No such app; pass --app, or add it in AppRecch first"
                    }
                );
                Err(ExitCode::from(2))
            }
        }
    };

    match what {
        PushWhat::Channels => {
            let list = push::channels();
            if json {
                print_json(&list);
            } else {
                for ch in &list {
                    let name = if zh { ch.name_zh } else { ch.name_en };
                    println!("{:<16} {:<10} {}", ch.id, ch.platform, name);
                }
            }
            ExitCode::SUCCESS
        }
        PushWhat::List { app } => {
            let Ok(app) = resolve_app(&app) else { return ExitCode::from(2) };
            let list = push::statuses(&Keychain, &app.id);
            if json {
                print_json(&list);
            } else {
                for st in &list {
                    let mark = if st.configured { "✓" } else { "·" };
                    println!("{mark} {:<16} {}", st.id, if st.configured { "configured" } else { "not set" });
                }
            }
            ExitCode::SUCCESS
        }
        PushWhat::Export { format, app, output } => {
            let Ok(app) = resolve_app(&app) else { return ExitCode::from(2) };
            let out = match format.to_ascii_lowercase().as_str() {
                "agc" | "agc-json" | "json" => push::export_huawei_agc_json(&Keychain, &app.id),
                _ => push::export_env(&Keychain, &app.id),
            };
            if let Err(e) = apprecch_core::private::export(&output, out.as_bytes()) {
                eprintln!("{e}");
                return ExitCode::FAILURE;
            }
            if json {
                print_json(&serde_json::json!({"file":output}));
            } else {
                println!("{}", output.display());
            }
            ExitCode::SUCCESS
        }
        PushWhat::Test {
            channel,
            token_env,
            title,
            body,
            validate_only,
            app,
        } => {
            let Some(token) = (!token_env.is_empty() && token_env.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_'))
                .then(|| std::env::var(token_env).ok())
                .flatten()
            else {
                eprintln!("Device token environment variable missing");
                return ExitCode::from(2);
            };
            let Ok(app) = resolve_app(&app) else { return ExitCode::from(2) };
            let default_pkg = (!app.android_package.trim().is_empty()).then(|| app.android_package.trim());
            let req = push::TestPushRequest {
                token,
                title,
                body,
                validate_only,
                click_url: None,
            };
            match push::send_test(&Keychain, &UreqTransport::default(), &app.id, &channel, default_pkg, &req) {
                Ok(res) => {
                    if json {
                        print_json(&res);
                    } else if res.ok {
                        println!("✓ [{}] {} ({})", res.channel, res.detail, res.message_id.as_deref().unwrap_or("-"));
                    } else {
                        eprintln!("✗ [{}] HTTP {} — {}", res.channel, res.status, res.detail);
                    }
                    if res.ok { ExitCode::SUCCESS } else { ExitCode::from(1) }
                }
                Err(e) => {
                    eprintln!("✗ {e}");
                    ExitCode::from(1)
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn release_time_parses() {
        assert_eq!(super::release_unix("2024-01-01 09:01"), Some(1_704_070_860));
        assert_eq!(super::release_unix("2024-01-01T09:01"), Some(1_704_070_860));
        for timestamp in ["2024-01-01T01:01Z", "2024-01-01T06:31+05:30", "2023-12-31 20:01-05:00"] {
            assert_eq!(super::release_unix(timestamp), Some(1_704_070_860));
        }
        assert_eq!(super::release_unix("明天"), None);
        assert!(super::release_unix("2028-02-29 23:59").is_some());
        for invalid in [
            "2027-12-01T11:00+14:01", "2027-12-01T11:00-00:60", "2027-12-01T11:00+2",
            "2027-12-01T11:00+99:30", "2027-01-01T00:00x", "2027-01-01T+1:00",
            "2027-02-29", "2027-00-01", "2027-04-31", "2027-12-01 24:00",
            "2027-01-01 12:60", "2027-01-01 10:xx", "2027-03-01 10:05:09",
            "2027-01-01-02", "9223372036854775807-01-01",
        ] {
            assert_eq!(super::release_unix(invalid), None, "{invalid}");
        }
    }
}
