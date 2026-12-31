"""Read public GitHub release counters on demand. No client telemetry or store access."""
import argparse
from collections import Counter
from datetime import datetime, timezone
import json
from pathlib import Path
import subprocess


REPO = "happydigua/AppRecch"
COLUMNS = ("mac_dmg", "win_msi", "linux_deb_rpm", "win_setup", "linux_appimage",
           "mac_update", "signature", "manifest", "other")


def kind(name):
    name = name.lower()
    if name.endswith(".sig"):
        return "signature"
    if name == "latest.json":
        return "manifest"
    if not name.startswith(("apprecch_", "apprecch-")):
        return "other"
    for suffix, group in ((".dmg", "mac_dmg"), (".msi", "win_msi"),
                          ((".deb", ".rpm"), "linux_deb_rpm"), ("-setup.exe", "win_setup"),
                          (".appimage", "linux_appimage"), (".app.tar.gz", "mac_update")):
        if name.endswith(suffix):
            return group
    return "other"


def summarize(releases):
    result = {}
    for release in releases:
        if release.get("draft") or release.get("prerelease"):
            continue
        counts = Counter()
        for asset in release["assets"]:
            counts[kind(asset["name"])] += asset["download_count"]
        result[release["tag_name"]] = {k: counts[k] for k in COLUMNS}
    return result


def totals(row):
    return (sum(row[k] for k in COLUMNS[:3]), row["win_setup"] + row["linux_appimage"],
            row["mac_update"], row["signature"] + row["manifest"], row["other"], sum(row.values()))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--json", action="store_true", help="include individual platform counters")
    parser.add_argument("--input", type=Path, help="read a local GitHub releases JSON export offline")
    args = parser.parse_args()
    if args.input:
        releases = json.loads(args.input.read_text(encoding="utf-8"))
    else:
        # gh handles authentication. Never fetch binary assets because that changes the counters.
        raw = subprocess.check_output(["gh", "api", "--hostname", "github.com", "--paginate", "--slurp",
                                       f"repos/{REPO}/releases?per_page=100"])
        releases = [r for page in json.loads(raw) for r in page]
    rows = summarize(releases)
    total = {k: sum(row[k] for row in rows.values()) for k in COLUMNS}
    if args.json:
        print(json.dumps({"repository": REPO, "read_at": datetime.now(timezone.utc).isoformat(),
                          "source": "file" if args.input else "github", "unit": "file_downloads",
                          "releases": rows, "total": total}, indent=2))
        return
    print("Version     DMG/MSI/DEB/RPM   EXE/AppImage*   Mac updates   Sig/JSON   Other   All")
    for tag, row in [*rows.items(), ("Total", total)]:
        print("{:<11} {:>15} {:>15} {:>13} {:>10} {:>7} {:>5}".format(tag, *totals(row)))
    print("* Also used by the updater. Counts include verification, repeat and automated downloads.")
    print("Unique installations and active users are unknown.")


if __name__ == "__main__":
    main()
