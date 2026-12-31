"""Keep the release in draft until all GitHub asset digests match the files we verified."""
from pathlib import Path
import hashlib
import json
import os
import subprocess
import time


def github(*args):
    return json.loads(subprocess.check_output(["gh", *args]))


def check_upload(tag, folder):
    release = github("release", "view", tag, "--json", "databaseId,tagName,isDraft,isPrerelease")
    if release["tagName"] != tag or not release["isDraft"] or release["isPrerelease"]:
        raise SystemExit("Unexpected release state")
    local = {p.name: (p.stat().st_size, "sha256:" + hashlib.sha256(p.read_bytes()).hexdigest())
             for p in folder.iterdir() if p.is_file()}
    if len(local) != 14 or "latest.json" not in local:
        raise SystemExit("Incomplete local release")
    repo = os.environ["GITHUB_REPOSITORY"]
    endpoint = f"repos/{repo}/releases/{release['databaseId']}/assets?per_page=100"
    for delay in (0, 3, 8, 15):
        time.sleep(delay)
        assets = github("api", endpoint)
        remote = {a["name"]: (a["size"], a.get("digest")) for a in assets if a["state"] == "uploaded"}
        if remote == local and len(assets) == len(local):
            print(f"Verified {len(local)} uploaded files and SHA-256 digests before publication")
            return
    raise SystemExit("Draft contents or SHA-256 digests differ from the verified release files")


if __name__ == "__main__":
    check_upload(os.environ["GITHUB_REF_NAME"], Path("publish-assets"))
