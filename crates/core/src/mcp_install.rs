//! Adds AppRecch's MCP server to AI coding tools' config files.
//!
//! Preview only the generated entry. Preserve unrelated fields locally and
//! check the revision before writing. Applying a plan copies the existing file to
//! `<file>.apprecch-backup-<time>` first. Only the `apprecch` entry is
//! added or replaced; other servers and settings are kept.

use std::path::{Path, PathBuf};

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Format {
    /// `{ "<key>": { "apprecch": { "command": …, "args": ["mcp"] } } }`
    Json,
    /// Codex `config.toml`: `[mcp_servers.apprecch]`.
    CodexToml,
}

#[derive(Debug, Clone, Serialize)]
pub struct Client {
    pub id: &'static str,
    pub name: &'static str,
    pub path: PathBuf,
    pub format: Format,
    /// JSON key holding the servers (`mcpServers`, or `servers` for VS Code).
    pub key: &'static str,
    /// Whether entries carry `"type": "stdio"`.
    pub typed: bool,
}

fn home() -> PathBuf {
    dirs::home_dir().unwrap_or_else(std::env::temp_dir)
}

fn app_support(app: &str) -> PathBuf {
    // macOS: ~/Library/Application Support; Windows: %APPDATA%; Linux: ~/.config
    dirs::config_dir().unwrap_or_else(home).join(app)
}

pub fn clients() -> Vec<Client> {
    let j = |id, name, path, key, typed| Client {
        id,
        name,
        path,
        format: Format::Json,
        key,
        typed,
    };
    vec![
        j(
            "claude-code",
            "Claude Code",
            home().join(".claude.json"),
            "mcpServers",
            true,
        ),
        j(
            "claude-desktop",
            "Claude Desktop",
            app_support("Claude").join("claude_desktop_config.json"),
            "mcpServers",
            false,
        ),
        j(
            "cursor",
            "Cursor",
            home().join(".cursor").join("mcp.json"),
            "mcpServers",
            false,
        ),
        j(
            "vscode",
            "VS Code",
            app_support("Code").join("User").join("mcp.json"),
            "servers",
            true,
        ),
        j(
            "windsurf",
            "Windsurf",
            home()
                .join(".codeium")
                .join("windsurf")
                .join("mcp_config.json"),
            "mcpServers",
            false,
        ),
        Client {
            id: "codex",
            name: "Codex",
            path: home().join(".codex").join("config.toml"),
            format: Format::CodexToml,
            key: "mcp_servers",
            typed: false,
        },
        j(
            "gemini",
            "Gemini CLI",
            home().join(".gemini").join("settings.json"),
            "mcpServers",
            false,
        ),
        j(
            "trae",
            "Trae",
            app_support("Trae").join("User").join("mcp.json"),
            "mcpServers",
            false,
        ),
        j(
            "trae-cn",
            "Trae CN",
            app_support("Trae CN").join("User").join("mcp.json"),
            "mcpServers",
            false,
        ),
        j(
            "kiro",
            "Kiro",
            home().join(".kiro").join("settings").join("mcp.json"),
            "mcpServers",
            false,
        ),
    ]
}

pub fn client(id: &str) -> Option<Client> {
    clients().into_iter().find(|c| c.id == id)
}

#[derive(Clone, Serialize)]
pub struct Plan {
    pub client: String,
    pub name: String,
    pub path: String,
    pub exists: bool,
    /// The entry is already there with this command: nothing to write.
    pub unchanged: bool,
    #[serde(skip)]
    before: String,
    #[serde(skip)]
    after: String,
    pub revision: String,
    /// Changed lines: `-` removed, `+` added, ` ` context.
    pub diff: Vec<String>,
}

/// What would change in `c`'s config file to run `exe mcp`. Writes nothing.
pub fn plan(c: &Client, exe: &Path) -> Result<Plan, String> {
    let exists = c.path.is_file();
    let before = if exists {
        std::fs::read_to_string(&c.path).map_err(|e| format!("{}: {e}", c.path.display()))?
    } else {
        String::new()
    };
    let exe_s = exe.display().to_string();
    let after = match c.format {
        Format::Json => {
            let mut entry = serde_json::Map::new();
            if c.typed {
                entry.insert("type".into(), "stdio".into());
            }
            entry.insert("command".into(), exe_s.clone().into());
            entry.insert("args".into(), serde_json::json!(["mcp"]));
            let entry = serde_json::Value::Object(entry);
            if before.trim().is_empty() {
                serde_json::to_string_pretty(&serde_json::json!({ c.key: { "apprecch": entry } }))
                    .map_err(|e| e.to_string())?
                    + "\n"
            } else {
                let root: serde_json::Value = serde_json::from_str(&before).map_err(|e| {
                    format!(
                        "{} is not plain JSON ({e}); add the entry by hand",
                        c.path.display()
                    )
                })?;
                if !root.is_object() {
                    return Err("the config file is not a JSON object".into());
                }
                if root.get(c.key).is_some_and(|v| !v.is_object()) {
                    return Err(format!("\"{}\" is not an object", c.key));
                }
                // Edit the text in place so the rest of the file keeps its
                // exact formatting.
                let out = json_set(&before, c.key, "apprecch", &entry)?;
                debug_assert!(serde_json::from_str::<serde_json::Value>(&out).is_ok());
                out
            }
        }
        Format::CodexToml => {
            let block = format!(
                "[mcp_servers.apprecch]\ncommand = {}\nargs = [\"mcp\"]\n",
                toml_string(&exe_s)
            );
            replace_toml_table(&before, "mcp_servers.apprecch", &block)
        }
    };
    let unchanged = normalize(&before, c.format) == normalize(&after, c.format);
    use sha2::{Digest, Sha256};
    let revision = hex::encode(Sha256::digest(
        serde_json::to_vec(&(exists, &c.id, &before, &after)).unwrap(),
    ));
    // Render only the fields generated here, never the original edit context.
    let snippet = match c.format {
        Format::CodexToml => format!(
            "[mcp_servers.apprecch]\ncommand = {}\nargs = [\"mcp\"]",
            toml_string(&exe_s)
        ),
        Format::Json => {
            let mut entry = serde_json::json!({"command":exe_s,"args":["mcp"]});
            if c.typed {
                entry["type"] = serde_json::json!("stdio");
            }
            serde_json::to_string_pretty(&serde_json::json!({c.key:{"apprecch":entry}})).unwrap()
        }
    };
    Ok(Plan {
        revision,
        client: c.id.into(),
        name: c.name.into(),
        path: c.path.display().to_string(),
        exists,
        unchanged,
        diff: if unchanged {
            vec![]
        } else {
            snippet.lines().map(|l| format!("+ {l}")).collect()
        },
        before,
        after,
    })
}

/// Spans of an object's members: (key, value start, value end), plus the
/// index of its closing brace. `open` is the index of its `{`.
/// An object's members as (key, value start, value end), and its `}`.
type Members = (Vec<(String, usize, usize)>, usize);

fn members(t: &[u8], open: usize) -> Result<Members, String> {
    let bad = || "could not read the JSON file".to_string();
    let ws = |mut i: usize| {
        while i < t.len() && t[i].is_ascii_whitespace() {
            i += 1;
        }
        i
    };
    // End of the value starting at i.
    fn value_end(t: &[u8], i: usize) -> Option<usize> {
        let mut depth = 0i32;
        let mut j = i;
        let mut in_str = false;
        while j < t.len() {
            let ch = t[j];
            if in_str {
                if ch == b'\\' {
                    j += 1;
                } else if ch == b'"' {
                    in_str = false;
                    if depth == 0 {
                        return Some(j + 1);
                    }
                }
            } else {
                match ch {
                    b'"' => in_str = true,
                    b'{' | b'[' => depth += 1,
                    b'}' | b']' => {
                        depth -= 1;
                        if depth == 0 {
                            return Some(j + 1);
                        }
                        if depth < 0 {
                            return Some(j);
                        }
                    }
                    b',' if depth == 0 => return Some(j),
                    _ => {}
                }
            }
            j += 1;
        }
        None
    }
    let mut out = vec![];
    let mut i = ws(open + 1);
    loop {
        match t.get(i) {
            Some(b'}') => return Ok((out, i)),
            Some(b'"') => {
                let kend = value_end(t, i).ok_or_else(bad)?;
                let key: String = serde_json::from_slice(&t[i..kend]).map_err(|_| bad())?;
                i = ws(kend);
                if t.get(i) != Some(&b':') {
                    return Err(bad());
                }
                let vs = ws(i + 1);
                let mut ve = value_end(t, vs).ok_or_else(bad)?;
                while ve > vs && t[ve - 1].is_ascii_whitespace() {
                    ve -= 1;
                }
                out.push((key, vs, ve));
                i = ws(ve);
                if t.get(i) == Some(&b',') {
                    i = ws(i + 1);
                }
            }
            _ => return Err(bad()),
        }
    }
}

/// Indentation of the line holding byte `at`.
fn indent_at(text: &str, at: usize) -> String {
    let line_start = text[..at].rfind('\n').map(|i| i + 1).unwrap_or(0);
    text[line_start..]
        .chars()
        .take_while(|c| *c == ' ' || *c == '\t')
        .collect()
}

fn pretty_at(v: &serde_json::Value, indent: &str) -> String {
    serde_json::to_string_pretty(v)
        .unwrap_or_default()
        .replace('\n', &format!("\n{indent}"))
}

/// Inserts `object[outer][inner] = value` into JSON text, changing only
/// that part of the text.
fn json_set(
    text: &str,
    outer: &str,
    inner: &str,
    value: &serde_json::Value,
) -> Result<String, String> {
    let t = text.as_bytes();
    let open = text
        .find('{')
        .ok_or("the config file is not a JSON object")?;
    let (top, close) = members(t, open)?;
    let unit = if text.contains("\n\t") {
        "\t".to_string()
    } else {
        "  ".to_string()
    };
    let mut out = text.to_string();
    if let Some((_, vs, _)) = top.iter().find(|(k, _, _)| k == outer) {
        let (inner_members, iclose) = members(t, *vs)?;
        let ind = indent_at(text, *vs);
        let child = format!("{ind}{unit}");
        if let Some((_, s, e)) = inner_members.iter().find(|(k, _, _)| k == inner) {
            out.replace_range(*s..*e, &pretty_at(value, &child));
        } else {
            let entry = format!(
                "\n{child}{}: {}",
                serde_json::to_string(inner).unwrap(),
                pretty_at(value, &child)
            );
            match inner_members.last() {
                Some((_, _, e)) => out.insert_str(*e, &format!(",{entry}")),
                None => out.replace_range(*vs + 1..iclose, &format!("{entry}\n{ind}")),
            }
        }
    } else {
        let ind = match top.first() {
            Some((_, vs, _)) => indent_at(text, *vs),
            None => unit.clone(),
        };
        let mut obj = serde_json::Map::new();
        obj.insert(inner.to_string(), value.clone());
        let entry = format!(
            "\n{ind}{}: {}",
            serde_json::to_string(outer).unwrap(),
            pretty_at(&serde_json::Value::Object(obj), &ind)
        );
        match top.last() {
            Some((_, _, e)) => out.insert_str(*e, &format!(",{entry}")),
            None => out.replace_range(open + 1..close, &format!("{entry}\n")),
        }
    }
    serde_json::from_str::<serde_json::Value>(&out)
        .map_err(|e| format!("could not edit the file safely ({e}); add the entry by hand"))?;
    Ok(out)
}

fn normalize(s: &str, f: Format) -> String {
    match f {
        Format::Json => serde_json::from_str::<serde_json::Value>(s)
            .map(|v| v.to_string())
            .unwrap_or_else(|_| s.to_string()),
        Format::CodexToml => s.trim().to_string(),
    }
}

fn toml_string(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

/// Replaces `[name]` and its keys (up to the next table header), or appends.
fn replace_toml_table(text: &str, name: &str, block: &str) -> String {
    let header = format!("[{name}]");
    let lines: Vec<&str> = text.lines().collect();
    if let Some(start) = lines.iter().position(|l| l.trim() == header) {
        let end = lines[start + 1..]
            .iter()
            .position(|l| l.trim_start().starts_with('['))
            .map(|i| start + 1 + i)
            .unwrap_or(lines.len());
        let mut out: Vec<String> = lines[..start].iter().map(|s| s.to_string()).collect();
        out.extend(block.trim_end().lines().map(String::from));
        if end < lines.len() {
            out.push(String::new());
        }
        out.extend(lines[end..].iter().map(|s| s.to_string()));
        return out.join("\n") + "\n";
    }
    let mut out = text.trim_end().to_string();
    if !out.is_empty() {
        out.push_str("\n\n");
    }
    out.push_str(block);
    out
}

/// Writes a plan, after copying the existing file next to it. Returns the
/// backup's path. Refuses if the file changed since the plan was made.
pub fn apply(p: &Plan) -> Result<Option<String>, String> {
    if p.unchanged {
        return Ok(None);
    }
    let path = Path::new(&p.path);
    let now = if path.is_file() {
        std::fs::read_to_string(path).map_err(|e| e.to_string())?
    } else {
        String::new()
    };
    if path.is_file() != p.exists || now != p.before {
        return Err("the file changed since it was checked; check again".into());
    }
    let backup = if path.is_file() {
        let b = PathBuf::from(format!(
            "{}.apprecch-backup-{}",
            p.path,
            crate::private::id()
        ));
        crate::private::export(&b, now.as_bytes())?;
        Some(b.display().to_string())
    } else {
        None
    };
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    crate::private::write(path, p.after.as_bytes())?;
    Ok(backup)
}

/// AppImage mounts are ephemeral. Update a stable user copy atomically so
/// existing MCP processes can finish with the old executable.
pub fn install_copy(src: &Path, dst: &Path) -> Result<(), String> {
    let dir = dst.parent().ok_or("missing CLI directory")?;
    crate::private::directory(dir)?;
    if dst.is_symlink() || (dst.exists() && !dst.is_file()) {
        return Err("Check the CLI destination before installing".into());
    }
    let mut input = std::fs::File::open(src).map_err(|e| e.to_string())?;
    let mut copy = tempfile::NamedTempFile::new_in(dir).map_err(|e| e.to_string())?;
    std::io::copy(&mut input, &mut copy).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        copy.as_file()
            .set_permissions(std::fs::Permissions::from_mode(0o755))
            .map_err(|e| e.to_string())?;
    }
    copy.as_file().sync_all().map_err(|e| e.to_string())?;
    copy.persist(dst)
        .map(|_| ())
        .map_err(|e| e.error.to_string())
}

/// Prefer the CLI shipped alongside the desktop, then installed copies.
pub fn find_cli(beside: Option<&Path>) -> Option<PathBuf> {
    let name = if cfg!(windows) {
        "apprecch.exe"
    } else {
        "apprecch"
    };
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).collect())
        .unwrap_or_default();
    dirs.push(home().join(".cargo").join("bin"));
    dirs.push(home().join(".local").join("bin"));
    dirs.push(PathBuf::from("/usr/local/bin"));
    dirs.push(PathBuf::from("/opt/homebrew/bin"));
    if let Some(b) = beside {
        dirs.insert(0, b.to_path_buf());
    }
    dirs.into_iter()
        .filter(|d| d.is_absolute())
        .map(|d| d.join(name))
        .find(|p| p.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upgrading_cli_preserves_link_targets() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("bundled");
        let dst = dir.path().join("bin/apprecch");
        std::fs::write(&src, b"version one").unwrap();
        install_copy(&src, &dst).unwrap();
        let previous = dir.path().join("old");
        std::fs::hard_link(&dst, &previous).unwrap();
        std::fs::write(&src, b"version two").unwrap();
        install_copy(&src, &dst).unwrap();
        assert_eq!(std::fs::read(&dst).unwrap(), b"version two");
        assert_eq!(std::fs::read(&previous).unwrap(), b"version one");
        #[cfg(unix)]
        {
            let link = dir.path().join("symlink");
            std::os::unix::fs::symlink(&previous, &link).unwrap();
            assert!(install_copy(&src, &link).is_err());
        }
    }

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("apprecch-mcpi-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn c(path: PathBuf, format: Format, key: &'static str, typed: bool) -> Client {
        Client {
            id: "t",
            name: "T",
            path,
            format,
            key,
            typed,
        }
    }

    #[test]
    fn json_keeps_other_servers_and_backs_up() {
        let d = tmp("json");
        let f = d.join("mcp.json");
        std::fs::write(
            &f,
            r#"{"theme":"dark","mcpServers":{"other":{"command":"x"}}}"#,
        )
        .unwrap();
        let cl = c(f.clone(), Format::Json, "mcpServers", false);
        let p = plan(&cl, Path::new("/opt/bin/apprecch")).unwrap();
        assert!(!p.unchanged && p.exists);
        assert!(p.diff.iter().any(|l| l.contains("/opt/bin/apprecch")));
        assert_eq!(
            std::fs::read_to_string(&f).unwrap(),
            p.before,
            "plan writes nothing"
        );
        let backup = apply(&p).unwrap().unwrap();
        assert!(Path::new(&backup).is_file());
        let v: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&f).unwrap()).unwrap();
        assert_eq!(v["theme"], "dark");
        assert_eq!(v["mcpServers"]["other"]["command"], "x");
        assert_eq!(v["mcpServers"]["apprecch"]["args"][0], "mcp");
        assert!(v["mcpServers"]["apprecch"].get("type").is_none());
        // Second time: nothing to do.
        assert!(plan(&cl, Path::new("/opt/bin/apprecch")).unwrap().unchanged);
    }

    #[test]
    fn new_file_vscode_style_and_stale_plan() {
        let d = tmp("vs");
        let f = d.join("User").join("mcp.json");
        let cl = c(f.clone(), Format::Json, "servers", true);
        let p = plan(&cl, Path::new("/x/apprecch")).unwrap();
        assert!(!p.exists);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(&f, "{}").unwrap();
        assert!(apply(&p).is_err(), "file changed since the plan");
        let p = plan(&cl, Path::new("/x/apprecch")).unwrap();
        apply(&p).unwrap();
        let v: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&f).unwrap()).unwrap();
        assert_eq!(v["servers"]["apprecch"]["type"], "stdio");
    }

    #[test]
    fn bad_json_is_refused() {
        let d = tmp("bad");
        let f = d.join("mcp.json");
        std::fs::write(&f, "{ // comment\n}").unwrap();
        assert!(plan(&c(f, Format::Json, "mcpServers", false), Path::new("/x")).is_err());
    }

    #[test]
    fn codex_toml_append_and_replace() {
        let d = tmp("codex");
        let f = d.join("config.toml");
        std::fs::write(&f, "model = \"o3\"\n\n[mcp_servers.apprecch]\ncommand = \"old\"\nargs = [\"mcp\"]\n\n[other]\nx = 1\n").unwrap();
        let cl = c(f.clone(), Format::CodexToml, "mcp_servers", false);
        let p = plan(&cl, Path::new("/new/apprecch")).unwrap();
        assert!(p.after.contains("command = \"/new/apprecch\""));
        assert!(!p.after.contains("\"old\""));
        assert!(p.after.contains("[other]\nx = 1"));
        assert!(p.after.starts_with("model = \"o3\""));
        let fresh = replace_toml_table(
            "model = \"o3\"\n",
            "mcp_servers.apprecch",
            "[mcp_servers.apprecch]\ncommand = \"a\"\n",
        );
        assert_eq!(
            fresh,
            "model = \"o3\"\n\n[mcp_servers.apprecch]\ncommand = \"a\"\n"
        );
    }

    #[test]
    fn text_edit_keeps_formatting() {
        let src = "{\n  \"tip\": \"\\u2014 dash\",\n  \"n\": [1, 2],\n  \"mcpServers\": {\n    \"other\": {\"command\": \"x\"}\n  }\n}\n";
        let v = serde_json::json!({"command": "/a", "args": ["mcp"]});
        let out = json_set(src, "mcpServers", "apprecch", &v).unwrap();
        assert!(out.starts_with("{\n  \"tip\": \"\\u2014 dash\",\n  \"n\": [1, 2],"));
        assert!(out.contains(
            "\"other\": {\"command\": \"x\"},\n    \"apprecch\": {\n      \"command\": \"/a\""
        ));
        // Replace in place.
        let again = json_set(
            &out,
            "mcpServers",
            "apprecch",
            &serde_json::json!({"command": "/b"}),
        )
        .unwrap();
        assert!(again.contains("\"command\": \"/b\"") && !again.contains("\"/a\""));
        // Key missing, and empty objects.
        let added = json_set("{\n  \"a\": 1\n}", "mcpServers", "apprecch", &v).unwrap();
        let p: serde_json::Value = serde_json::from_str(&added).unwrap();
        assert_eq!(p["mcpServers"]["apprecch"]["command"], "/a");
        assert_eq!(p["a"], 1);
        for src in ["{}", "{\"mcpServers\": {}}"] {
            let p: serde_json::Value =
                serde_json::from_str(&json_set(src, "mcpServers", "apprecch", &v).unwrap())
                    .unwrap();
            assert_eq!(p["mcpServers"]["apprecch"]["args"][0], "mcp");
        }
    }

    #[test]
    fn every_client_has_a_path() {
        for c in clients() {
            assert!(c.path.is_absolute(), "{}", c.id);
        }
    }

    #[test]
    fn private_context_never_crosses_the_preview_boundary() {
        let tmp = tempfile::tempdir().unwrap();
        for (format, key, original) in [
            (
                Format::Json,
                "mcpServers",
                r#"{"mcpServers":{"other":{"env":{"VALUE":"private-fixture"}}}}"#,
            ),
            (
                Format::CodexToml,
                "mcp_servers",
                "[mcp_servers.other.env]\nVALUE = \"private-fixture\"\n",
            ),
        ] {
            let f = tmp.path().join(key);
            std::fs::write(&f, original).unwrap();
            let p = plan(&c(f.clone(), format, key, false), Path::new("/apprecch")).unwrap();
            let wire = serde_json::to_string(&p).unwrap();
            assert!(
                !wire.contains("private-fixture")
                    && !wire.contains("\"before\"")
                    && !wire.contains("\"after\"")
            );
            assert!(wire.contains("apprecch"));
            let backup = apply(&p).unwrap().unwrap();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                for path in [&f, Path::new(&backup)] {
                    assert_eq!(
                        std::fs::metadata(path).unwrap().permissions().mode() & 0o777,
                        0o600
                    );
                }
            }
            assert!(std::fs::read_to_string(&f)
                .unwrap()
                .contains("private-fixture"));
            assert!(apply(&p).is_err());
        }
    }
}
