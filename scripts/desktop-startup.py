"""Boot the real desktop offline in a temporary client. No UI hooks in the product.

The webview registers localized notifications on startup. Only after that
handshake will the native watcher reconcile an old, resolved reminder.
"""
from pathlib import Path
import json
import os
import subprocess
import sys
import tempfile
import time


def put(path, data):
    path.write_text(json.dumps(data), encoding="utf-8")


def check(executable, root):
    put(root / "network.json", dict(offline=True, updates=False, refresh=False, links=False, cloud=False))
    put(root / "clients.json", dict(current="default", clients=[dict(id="default", name="Smoke", note="")]))
    folder = root / "clients" / "default"
    folder.mkdir(parents=True)
    inventory = folder / "domains.json"
    row = dict(id="0" * 32, rev="1" * 32, notified="previously-resolved",
               target=dict(host="app.example.invalid", port=443, role="service", purpose="api", watch=True))
    put(inventory, dict(entries=[row], settings=dict(days=[30, 7, 1], notify=True)))
    env = dict(os.environ, APPRECCH_DATA_DIR=str(root))
    # Do not print application output, file contents or local paths.
    with subprocess.Popen([str(executable)], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL) as app:
        try:
            deadline = time.monotonic() + 55
            while time.monotonic() < deadline:
                if app.poll() is not None:
                    raise SystemExit("Desktop exited before startup completed")
                try:
                    record = json.loads(inventory.read_text(encoding="utf-8"))["entries"][0]
                except (OSError, json.JSONDecodeError):
                    continue
                if record.get("checked") is not None:
                    raise SystemExit("Offline startup attempted a check")
                if record["notified"] == "":
                    print("Native desktop, webview IPC and offline reminder reconciliation passed")
                    return
                time.sleep(0.25)
            raise SystemExit("No offline reminder reconciliation during native startup")
        finally:
            if app.poll() is None:
                app.terminate()
                try:
                    app.wait(timeout=8)
                except subprocess.TimeoutExpired:
                    app.kill()
                    app.wait()


if __name__ == "__main__":
    exe = Path("target/debug") / ("apprecch-desktop.exe" if os.name == "nt" else "apprecch-desktop")
    with tempfile.TemporaryDirectory(prefix="AppRecch 证书 ") as folder:
        check(exe.resolve(strict=True), Path(folder))
