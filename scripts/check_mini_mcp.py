"""Isolated MCP smoke check. The only executable available for upload is a stub."""
import json
import os
import subprocess


def check_mini(binary, root, env):
    def check(ok, message):
        if not ok:
            raise SystemExit("Mini program smoke test: " + message)

    folder = root.parent / "模拟 build"
    folder.mkdir()
    manifest = folder / "project.config.json"
    public_id = "wx" + "0" * 16
    manifest.write_text(json.dumps(dict(appid=public_id)))
    app = folder / "app.json"
    app.write_text('{"pages":[]}')
    cfg = dict(name="Demo", platform="wechat", project_dir=str(folder))
    options = dict(name="Demo", version="0.0.1", desc="Test only")
    conf, upload, history = "configure_miniprogram", "upload_wechat_miniprogram", "get_miniprogram_status"
    index = root / "clients.json"
    clients = json.loads(index.read_bytes())
    client = clients["current"]
    saved = root / "clients" / client / "miniprograms.json"
    mock = root.parent / "mock"
    mock.mkdir()
    log = root.parent / "calls"
    windows = os.name == "nt"
    cli = mock / ("miniprogram-ci.cmd" if windows else "miniprogram-ci")
    if windows:
        (mock / "miniprogram-ci").write_text("#!/bin/sh\nexit 42\n", encoding="ascii")
    cli.write_bytes(('@if not exist "%~3\\app.json" exit /b 9\n@if not exist "%~5" exit /b 9\n'
                   '@echo called>>calls\n@echo dummy-vendor-private\n@if exist refuse exit /b 3\n@exit /b 0\n' if windows else
                   '#!/bin/sh\n[ "$1" = upload ] && [ -f "$3/app.json" ] && [ -f "$5" ] || exit 9\n'
                   'echo called >>calls\necho dummy-vendor-private\n[ ! -f refuse ]\n').encode("ascii"))
    cli.chmod(0o700)
    (mock / ("node.exe" if windows else "node")).touch()
    key = root.parent / "dummy.mock"
    key.write_text("synthetic-fixture-only")
    with subprocess.Popen([str(binary), "mcp"], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          stderr=subprocess.DEVNULL, cwd=root.parent, env=dict(env, PATH=str(mock))) as proc:
        def call(tool, fields, error=False):
            req = {"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": tool, "arguments": fields}}
            proc.stdin.write((json.dumps(req) + "\n").encode())
            proc.stdin.flush()
            line = proc.stdout.readline()
            check(line and all(s.encode() not in line for s in [public_id, "dummy-vendor-private",
                    "synthetic-fixture-only", "dummy.mock"]), "unexpected private data or no reply")
            result = json.loads(line)["result"]
            check(result["isError"] == error, tool + " returned an unexpected state")
            return result.get("structuredContent")

        def confirm(fields, preview):
            return dict(fields, dry_run=False, confirm=preview["preview_id"])

        try:
            for extra in [dict(private_key="synthetic-fixture-only"), dict(mcp_upload=True),
                          dict(client="other"), dict(robot=31), dict(dry_run=False), dict(confirm=True)]:
                call(conf, dict(cfg, **extra), True)
            proof = call(conf, cfg)
            check(proof["dry_run"] and not saved.exists(), "preview modified a project")
            manifest.write_text(json.dumps(dict(appid="wx" + "1" * 16)))
            call(conf, confirm(cfg, proof), True)
            manifest.write_text(json.dumps(dict(appid=public_id)))
            proof = call(conf, cfg)
            call(conf, dict(confirm(cfg, proof), robot=2), True)
            call(conf, confirm(cfg, proof), True)
            proof = call(conf, cfg)
            index.write_text(json.dumps(dict(clients, current="missing")))
            call(conf, confirm(cfg, proof), True)
            index.write_text(json.dumps(clients))
            check(not saved.exists(), "stale preview modified a project")
            proof = call(conf, cfg)
            check(call(conf, confirm(cfg, proof))["saved"], "save")
            call(conf, confirm(cfg, proof), True)
            project = json.loads(saved.read_bytes())["items"][0]
            check(project["robot"] == 1 and project["app_id"] == public_id, "manifest or defaults")
            other = root.parent / "other"
            other.mkdir()
            call(conf, dict(cfg, project_dir=str(other), app_id=public_id), True)
            call(conf, dict(cfg, upload_dir=str(other)), True)
            if not windows:
                link = folder / "alias"
                link.symlink_to(other, target_is_directory=True)
                call(conf, dict(cfg, upload_dir=str(link)), True)
                link.unlink()
            call(upload, options, True)  # offline
            policy = root / "network.json"
            policy.write_text(json.dumps(dict(json.loads(policy.read_bytes()), offline=False)))
            call(upload, options, True)  # no opt-in
            secret = root / "secrets.json"
            secret.write_text(json.dumps({"client." + client + ".mp:" + project["id"]:
                                          {"private_key": str(key), "mcp_upload": "1"}}))
            secret.chmod(0o600)
            call(upload, dict(options, project_dir=str(folder)), True)
            call(upload, dict(options, dry_run=False), True)
            blocked = folder / ".env"
            blocked.touch()
            call(upload, options, True)
            blocked.unlink()
            app.write_text("[]")
            call(upload, options, True)
            app.write_text('{"pages":[]}')
            # A desktop project with automatic build detection stays automatic.
            data = json.loads(saved.read_bytes())
            data["items"][0]["upload_dir"] = ""
            saved.write_text(json.dumps(data))
            entry = folder / "dist"
            entry.mkdir()
            app = app.rename(entry / "app.json")
            manifest.write_text(json.dumps(dict(appid=public_id, miniprogramRoot="../other")))
            call(upload, options, True)
            manifest.write_text(json.dumps(dict(appid=public_id, miniprogramRoot="dist")))
            proof = call(conf, cfg)
            call(conf, confirm(cfg, proof))
            check(not json.loads(saved.read_bytes())["items"][0].get("upload_dir"), "lost automatic directory")
            proof = call(upload, options)
            check(proof["preview"]["directory"] == str(entry), "preview used wrong build")
            old = secret.read_bytes()
            secret.write_bytes(old.replace(b'"mcp_upload": "1"', b'"mcp_upload": "2"'))
            call(upload, confirm(options, proof), True)
            proof = call(upload, options)
            app.write_text('{"pages":["changed"]}')
            call(upload, confirm(options, proof), True)
            check(not log.exists(), "unexpected upload without confirmation")
            proof = call(upload, options)
            call(history, {})
            receipt = call(upload, confirm(options, proof))
            check(receipt["uploaded"] and not receipt["submitted"] and not receipt["published"], "receipt")
            call(upload, confirm(options, proof), True)
            call(upload, options, True)
            check(log.read_text().splitlines() == ["called"], "duplicate upload")
            event = call(history, {})["items"][0]["history"][0]
            check(event["state"] == "uploaded" and event["via"] == "mcp", "missing history")
            (root.parent / "refuse").touch()
            next_version = dict(options, version="0.0.2")
            proof = call(upload, next_version)
            call(upload, confirm(next_version, proof), True)
            call(upload, confirm(next_version, proof), True)
            events = call(history, {})["items"][0]["history"]
            check([e["state"] for e in events] == ["failed", "uploaded"], "lost failure or prior receipt")
            check(log.read_text().splitlines() == ["called", "called"], "retried after vendor failure")
            check("dummy" not in saved.read_text(encoding="utf-8"), "vendor response persisted")
        finally:
            proc.stdin.close()
            proc.wait(timeout=10)
