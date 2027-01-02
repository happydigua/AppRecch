//! Minimal MCP server over stdio (newline-delimited JSON-RPC 2.0).
//!
//! Every tool is read-only except `submit_release`, which sends a new version
//! the user has previewed and approved (see [`release`]).
//! No tool accepts or returns a credential or signing key.

mod release;

use std::io::{self, BufRead, Write};

use apprecch_core::adapters;
use apprecch_core::creds::{self, Keychain};
use apprecch_core::http::UreqTransport;
use serde_json::{json, Value};

const SERVER_NAME: &str = "apprecch";
const DEFAULT_PROTOCOL: &str = "2025-06-18";

/// Tells the AI how everyday requests map to the tools.
const INSTRUCTIONS: &str = "AppRecch publishes the user's apps to app stores (App Store, Google Play, Huawei, Honor, Xiaomi, OPPO, vivo, Samsung and more). \
When the user asks to release, publish, upload or submit a new version, to one store or to all of them: \
1) pick the app (list_apps; match the project's package id) and make sure release packages are built; \
2) call prepare_release, with no `stores` when they want all stores; \
3) show the stores, versions, release notes and problems, and get the user's go-ahead once; \
4) call submit_release with the stores they agreed to, then get_release_progress until it finishes; \
5) report every store's result. \
When they ask about review progress or a rejection, call get_release_status. \
Only submit_release changes anything. Never call it without the user's go-ahead on the preview, and never retry a failed submission on your own. \
Answer in the user's language. Never ask for keys or use desktop control.";

fn tools() -> Value {
    let mut list = base_tools();
    if let Some(l) = list.as_array_mut() {
        l.extend(release::tools());
    }
    for t in list.as_array_mut().into_iter().flatten() {
        // A release stays with the client it was prepared for.
        if matches!(t["name"].as_str(), Some("list_clients" | "submit_release" | "get_release_progress")) {
            continue;
        }
        t["inputSchema"]["properties"]["client"] = json!({"type": "string", "description": "Client (company) name or id. Default: the current client"});
    }
    list
}

fn base_tools() -> Value {
    json!([
        {
            "name": "list_stores",
            "title": "List stores",
            "description": "List every app store AppRecch knows, with region, credential type and what its official API can do (upload_submit, withdraw, exact_status, rejection_reason, scheduled_release, staged_rollout). 'unverified' means no official source was found yet.",
            "inputSchema": {"type": "object", "properties": {}, "additionalProperties": false},
            "annotations": {"readOnlyHint": true, "openWorldHint": false}
        },
        {
            "name": "get_store_capabilities",
            "title": "Get store capabilities",
            "description": "Get one store's capabilities by id, e.g. oppo, vivo, xiaomi, honor, huawei_android, huawei_harmony, tencent, meizu, app_store, mac_app_store, google_play, appgallery_global, samsung, microsoft, amazon, rustore.",
            "inputSchema": {
                "type": "object",
                "properties": {"store": {"type": "string", "description": "Store id"}},
                "required": ["store"],
                "additionalProperties": false
            },
            "annotations": {"readOnlyHint": true, "openWorldHint": false}
        },
        {
            "name": "check_short_description",
            "title": "Pre-check a short description",
            "description": "Check an app's one-line short description against every store's length and punctuation rules before submitting. Returns pass, fail or skip per store.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "text": {"type": "string", "description": "The short description"},
                    "stores": {"type": "array", "items": {"type": "string"}, "description": "Optional store ids to limit the check"}
                },
                "required": ["text"],
                "additionalProperties": false
            },
            "annotations": {"readOnlyHint": true, "openWorldHint": false}
        },
        {
            "name": "get_release_status",
            "title": "Get release status",
            "description": "Get an app's review status in each store, asked live from the stores with the credentials saved on this computer (read-only; nothing is submitted). Returns the unified status, the store's raw status text, version and rejection reason, or an error per store. Without `package`, uses the current app chosen in AppRecch and its stores. `checked_at` is Unix seconds; with `cached: true` the last saved result is returned without asking the stores.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "package": {"type": "string", "description": "Package name / bundle id, e.g. com.example.app"},
                    "stores": {"type": "array", "items": {"type": "string"}, "description": "Optional store ids. Default: every store with credentials saved"},
                    "cached": {"type": "boolean", "description": "Current app only: return the last saved result and when it was checked, without asking the stores"}
                },
                "additionalProperties": false
            },
            "annotations": {"readOnlyHint": true, "openWorldHint": true}
        },
        {
            "name": "find_store_apps",
            "title": "Find apps in a store account",
            "description": "Read-only: find apps in the store account saved on this computer. App Store, Mac App Store, Samsung, Microsoft and Meizu list every app in the account; other stores need `package` and look that one up. Returns what was found and how it would merge into the user's app list (the same package in several stores becomes one app). Saves nothing: the user adds apps with `apprecch apps pull --save` or in the desktop app.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "store": {"type": "string", "description": "Store id, e.g. app_store, samsung, oppo"},
                    "package": {"type": "string", "description": "Package name / bundle id to look up"},
                    "store_app_id": {"type": "string", "description": "The app's id at the store (Tencent, Amazon, Microsoft)"}
                },
                "required": ["store"],
                "additionalProperties": false
            },
            "annotations": {"readOnlyHint": true, "openWorldHint": true}
        },
        {
            "name": "get_config_template",
            "title": "Get config template",
            "description": "Get the apprecch.json template and its JSON Schema: the user's apps (name, android_package, harmony_bundle, ios_bundle_id, macos_bundle_id, stores) and one accounts.<id> object per store account with its fields; the schema describes every field. Use it to help the user write their config. For secret fields write {\"env\": \"VAR\"} or {\"file\": \"~/path\"} instead of the value, so you never handle secrets. The user then runs `apprecch config import <file>` or uses the desktop app.",
            "inputSchema": {"type": "object", "properties": {}, "additionalProperties": false},
            "annotations": {"readOnlyHint": true, "openWorldHint": false}
        },
        {
            "name": "check_config",
            "title": "Check a config file",
            "description": "Validate an apprecch.json file on disk without saving anything. Returns errors and warnings by location (e.g. accounts.oppo.client_secret), which secrets are written in plain text, and a verdict: blocked, attention or ready. With online: true, also checks each complete account with its store (read-only calls) and reports verified / rejected / unreachable per account. Never returns secret values.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": {"type": "string", "description": "Path to the apprecch.json file"},
                    "online": {"type": "boolean", "description": "Also check each account with its store (read-only). Default false."}
                },
                "required": ["path"],
                "additionalProperties": false
            },
            "annotations": {"readOnlyHint": true, "openWorldHint": true}
        },
        {
            "name": "list_credentials",
            "title": "List credential sets",
            "description": "Show which store accounts have credentials saved on this computer. Only says configured or not; credential values are never returned by any tool.",
            "inputSchema": {"type": "object", "properties": {}, "additionalProperties": false},
            "annotations": {"readOnlyHint": true, "openWorldHint": false}
        },
        {
            "name": "list_clients",
            "title": "List clients",
            "description": "List the clients and current selection.",
            "inputSchema": {"type": "object", "properties": {}, "additionalProperties": false},
            "annotations": {"readOnlyHint": true, "openWorldHint": false}
        }
    ])
}

fn text_result(value: Value) -> Value {
    json!({
        "content": [{"type": "text", "text": serde_json::to_string_pretty(&value).unwrap_or_default()}],
        "structuredContent": value,
        "isError": false
    })
}

fn tool_error(msg: &str) -> Value {
    json!({"content": [{"type": "text", "text": msg}], "isError": true})
}

fn call_tool(name: &str, args: &Value) -> Value {
    use apprecch_core::clients;
    if name == "list_clients" {
        return match clients::list(&clients::root()) {
            Ok(c) => text_result(json!(c)),
            Err(e) => tool_error(&e),
        };
    }
    let _scope = clients::enter(clients::active());
    if let Some(c) = args.get("client").and_then(Value::as_str) {
        match clients::find(&clients::root(), c) {
            Ok(x) => clients::set_override(Some(x.id)),
            Err(e) => return tool_error(&e),
        }
    }
    let r = call_tool_in_client(name, args);
    r
}

fn call_tool_in_client(name: &str, args: &Value) -> Value {
    use apprecch_core::{precheck, store};
    if let Some(r) = release::call(name, args) {
        return r.map_or_else(|e| tool_error(&e), text_result);
    }
    match name {
        "list_stores" => text_result(json!({"stores": store::all()})),
        "get_store_capabilities" => match args.get("store").and_then(Value::as_str) {
            Some(id) => match store::find(id) {
                Some(s) => text_result(json!(s)),
                None => tool_error(&format!("Unknown store id: {id}")),
            },
            None => tool_error("Missing required argument: store"),
        },
        "check_short_description" => {
            let Some(text) = args.get("text").and_then(Value::as_str) else {
                return tool_error("Missing required argument: text");
            };
            let only: Option<Vec<String>> = args.get("stores").and_then(Value::as_array).map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str().map(String::from))
                    .collect()
            });
            let results = precheck::check_short_description(text, only.as_deref());
            text_result(json!({"rules_version": precheck::RULES_VERSION, "results": results}))
        }
        "get_release_status" => match args.get("package").and_then(Value::as_str) {
            None => {
                let lib = apprecch_core::apps::load(&apprecch_core::apps::default_path())
                    .unwrap_or_default();
                match lib
                    .current
                    .as_deref()
                    .and_then(|id| lib.apps.iter().find(|a| a.id == id))
                {
                    Some(app) => {
                        let mut app = app.clone();
                        let all = app.stores.clone();
                        if let Some(stores) = args.get("stores").and_then(Value::as_array) {
                            app.stores.retain(|s| stores.iter().any(|v| v.as_str() == Some(s)));
                        }
                        let path = apprecch_core::cache::default_path();
                        if args.get("cached").and_then(Value::as_bool) == Some(true) {
                            return match apprecch_core::cache::get(&path, &app.id).and_then(|c| c.select(&app.stores)) {
                                Some(c) => text_result(
                                    json!({"app": app.name, "checked_at": c.checked_at, "cached": true, "checked_by_store":c.checked_by_store, "stores": c.rows}),
                                ),
                                None => tool_error("Nothing saved yet for the current app; call again without `cached`."),
                            };
                        }
                        let rows = adapters::query_app(&Keychain, &UreqTransport::default(), &app);
                        let checked_at = apprecch_core::cache::now();
                        let _ = apprecch_core::cache::update(&path, &app.id, rows.clone(), Some(&all));
                        text_result(json!({"app": app.name, "checked_at": checked_at, "stores": rows}))
                    }
                    None => tool_error(
                        "No current app. Pass `package`, or add an app in AppRecch (or import a config file).",
                    ),
                }
            }
            Some(pkg) => {
                if args.get("cached").and_then(Value::as_bool) == Some(true) {
                    return tool_error("Cached status requires the current app. Omit package.");
                }
                let stores: Option<Vec<String>> =
                    args.get("stores").and_then(Value::as_array).map(|a| {
                        a.iter()
                            .filter_map(|v| v.as_str().map(String::from))
                            .collect()
                    });
                let rows = adapters::query_many(
                    &Keychain,
                    &UreqTransport::default(),
                    pkg,
                    stores.as_deref(),
                );
                text_result(
                    json!({"package": pkg, "checked_at": apprecch_core::cache::now(), "stores": rows}),
                )
            }
        },
        "get_config_template" => text_result(
            json!({"template": apprecch_core::config::template(), "schema": serde_json::from_str::<Value>(&apprecch_core::config::schema()).unwrap_or(Value::Null)}),
        ),
        "check_config" => match args.get("path").and_then(Value::as_str) {
            None => tool_error("Missing required argument: path"),
            Some(path) => match std::fs::read_to_string(path) {
                Err(e) => tool_error(&format!("{path}: {e}")),
                Ok(text) => {
                    let base = std::path::Path::new(path).parent();
                    if args.get("online").and_then(Value::as_bool) == Some(true) {
                        return text_result(json!(apprecch_core::import::check(
                            &text,
                            base,
                            &UreqTransport::quick()
                        )));
                    }
                    let r = apprecch_core::config::apply_all(
                        &text,
                        base,
                        &apprecch_core::clients::root(),
                        &apprecch_core::creds::RawKeychain,
                        true,
                    );
                    text_result(json!(r))
                }
            },
        },
        "find_store_apps" => {
            let Some(store) = args.get("store").and_then(Value::as_str) else {
                return tool_error("Missing required argument: store");
            };
            let t = UreqTransport::default();
            let pkg = args
                .get("package")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|p| !p.is_empty());
            let found = match pkg {
                Some(p) => adapters::query_with(
                    &Keychain,
                    &t,
                    store,
                    p,
                    args.get("store_app_id").and_then(Value::as_str),
                )
                .map(|s| {
                    vec![adapters::ListedApp {
                        store: store.to_string(),
                        package: p.to_string(),
                        name: s.app_name,
                        app_id: s.app_id,
                    }]
                }),
                None => adapters::list_apps(&Keychain, &t, store),
            };
            match found {
                Ok(found) => {
                    let lib = apprecch_core::apps::load(&apprecch_core::apps::default_path())
                        .unwrap_or_default();
                    let apps: Vec<_> = apprecch_core::apps::merge_found(&lib, &found)
                        .into_iter()
                        .map(|a| apprecch_core::apps::public_summary(&a))
                        .collect();
                    text_result(
                        json!({"store": store, "found": found, "would_merge_into": apps, "saved": false}),
                    )
                }
                Err(e) => text_result(json!({"store": store, "error": e})),
            }
        }
        "list_credentials" => text_result(json!({"sets": creds::statuses(&Keychain)})),
        other => tool_error(&format!("Unknown tool: {other}")),
    }
}

/// Handles one JSON-RPC message. Returns `None` for notifications.
pub fn handle(msg: &Value) -> Option<Value> {
    let id = msg.get("id").cloned();
    let method = msg.get("method").and_then(Value::as_str).unwrap_or("");
    let params = msg.get("params").cloned().unwrap_or(Value::Null);

    // Notifications (no id) never get a reply.
    let id = id?;

    let result = match method {
        "initialize" => {
            let version = params
                .get("protocolVersion")
                .and_then(Value::as_str)
                .unwrap_or(DEFAULT_PROTOCOL);
            Ok(json!({
                "protocolVersion": version,
                "capabilities": {"tools": {"listChanged": false}},
                "serverInfo": {"name": SERVER_NAME, "title": "AppRecch", "version": apprecch_core::VERSION},
                "instructions": INSTRUCTIONS
            }))
        }
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({"tools": tools()})),
        "tools/call" => {
            let name = params.get("name").and_then(Value::as_str).unwrap_or("");
            let args = params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            Ok(call_tool(name, &args))
        }
        _ => Err(json!({"code": -32601, "message": format!("Method not found: {method}")})),
    };

    Some(match result {
        Ok(r) => json!({"jsonrpc": "2.0", "id": id, "result": r}),
        Err(e) => json!({"jsonrpc": "2.0", "id": id, "error": e}),
    })
}

/// Runs the server on stdin/stdout until stdin closes.
pub fn run_stdio() -> io::Result<()> {
    let stdin = io::stdin();
    let mut stdout = io::stdout().lock();
    for line in stdin.lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let reply = match serde_json::from_str::<Value>(&line) {
            Ok(msg) => handle(&msg),
            Err(e) => Some(
                json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": format!("Parse error: {e}")}}),
            ),
        };
        if let Some(reply) = reply {
            writeln!(stdout, "{reply}")?;
            stdout.flush()?;
        }
    }
    release::finish();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initialize_echoes_protocol() {
        let r = handle(&json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26"}})).unwrap();
        assert_eq!(r["result"]["protocolVersion"], "2025-03-26");
    }

    #[test]
    fn notifications_get_no_reply() {
        assert!(handle(&json!({"jsonrpc":"2.0","method":"notifications/initialized"})).is_none());
    }

    #[test]
    fn only_submit_release_writes() {
        for t in tools().as_array().unwrap() {
            let write = t["name"] == "submit_release";
            assert_eq!(t["annotations"]["readOnlyHint"], !write, "{}", t["name"]);
            assert_eq!(t["annotations"]["destructiveHint"] == true, write, "{}", t["name"]);
        }
    }

    #[test]
    fn check_tool_flags_oppo() {
        let r = handle(&json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"check_short_description","arguments":{"text":"随手记账，三秒记一笔","stores":["oppo"]}}})).unwrap();
        assert_eq!(
            r["result"]["structuredContent"]["results"][0]["level"],
            "fail"
        );
    }
}
