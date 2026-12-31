"""Exercise a release CLI and its stdio MCP server against an isolated, offline library."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import tempfile


def require(value, reason):
    if not value:
        raise SystemExit(reason)


def check(binary, previous):
    version = json.loads(Path("crates/desktop/tauri.conf.json").read_text(encoding="utf-8"))["version"]
    with tempfile.TemporaryDirectory(prefix="apprecch-smoke-") as folder:
        root = Path(folder) / "测试 18"
        root.mkdir()
        env = {k: v for k, v in os.environ.items() if not k.upper().startswith("APPRECCH_")}
        env["APPRECCH_DATA_DIR"] = str(root)
        policy = {"offline": True, "updates": False, "refresh": False, "links": False, "cloud": False}
        (root / "network.json").write_text(json.dumps(policy), encoding="utf-8")

        def run(program, *args, stdin=b""):
            reply = subprocess.run([str(program), *args], cwd=folder, env=env, input=stdin,
                                   capture_output=True, timeout=60)
            require(reply.returncode == 0, f"Offline command failed: {args[0]}")
            return reply.stdout.decode("utf-8")

        def read(program, *args):
            return json.loads(run(program, "--json", *args))

        require(run(binary, "--version").strip() == f"apprecch {version}", "CLI version mismatch")
        data = run(binary, "--json", "stores")
        subprocess.run(["node", "scripts/publish-smoke.cjs"], input=data.encode("utf-8"), check=True)
        first = previous or binary
        demo = {"name": "Example 体检", "android_package": "org.example.offline",
                "ios_bundle_id": "org.example.ios", "stores": ["google_play", "app_store"]}
        config = Path(folder) / "示例.json"
        config.write_text(json.dumps({"apps": [demo]}), encoding="utf-8")
        read(first, "config", "check", str(config))
        require(read(first, "apps")["apps"] == [], "Check changed the empty library")
        read(first, "config", "import", str(config))
        old = read(first, "apps")
        current = read(binary, "apps")
        require(len(current["apps"]) == len(old["apps"]) == 1, "Unexpected app count")
        require(current["current"] == old["current"], "Changed app selection")
        app = current["apps"][0]
        require(app["id"] and app["id"] == old["apps"][0]["id"], "Changed app identity")
        require(all(app[k] == v for k, v in demo.items()), "Lost existing app or stores")
        demo["macos_bundle_id"] = "org.example.desktop"
        demo["stores"].append("mac_app_store")
        config.write_text(json.dumps({"apps": [demo]}), encoding="utf-8")
        read(binary, "config", "import", str(config))
        updated = read(binary, "apps")["apps"]
        require(len(updated) == 1 and updated[0]["id"] == app["id"] and
                all(updated[0][k] == v for k, v in demo.items()), "Mac app identity update failed")
        requests = [
            {"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-03-26"}},
            {"jsonrpc": "2.0", "method": "notifications/initialized"},
            {"jsonrpc": "2.0", "id": 2, "method": "tools/list", "params": {}},
        ]
        wire = "".join(json.dumps(m) + "\n" for m in requests).encode()
        responses = [json.loads(s) for s in run(binary, "mcp", stdin=wire).splitlines()]
        require([r["id"] for r in responses] == [1, 2], "MCP response mismatch")
        require(responses[0]["result"]["serverInfo"]["version"] == version, "MCP version mismatch")
        tools = responses[1]["result"]["tools"]
        writes = [t for t in tools if t["annotations"]["readOnlyHint"] is not True]
        require({t["name"] for t in writes} == {"configure_miniprogram", "upload_wechat_miniprogram"},
                "Unexpected MCP write tool")
        require(all(t["inputSchema"]["properties"]["dry_run"]["default"] is True for t in writes),
                "MCP writes must preview first")
        from check_mini_mcp import check_mini
        check_mini(binary, root, env)
        print(f"Verified CLI {version}, offline import, identity and {len(tools)} MCP tools including two guarded writes")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--previous", type=Path)
    args = parser.parse_args()
    check(args.binary.resolve(strict=True), args.previous.resolve(strict=True) if args.previous else None)
