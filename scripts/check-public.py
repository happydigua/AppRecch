"""Offline release checks. Diagnostics identify the file, never a matched value."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys

# Public, deliberately non-production fixtures. Changing one requires review.
FIXTURES = {
    "crates/core/src/testdata/signing-test.jks": "716fb1d12f5c207d962cc259be555cd5c5a2c3a02538951ef645886b55cf6b5b",
    "crates/core/src/testdata/signing-test.p12": "13d665116277324de91ff647f142ee7cc963a220212d7ab9b40290706b0c8fb9",
    "crates/core/src/testdata/test-cert.der": "433b3917ac9cf3d8a09f6438634fe802a55c8a090ea99227d87b613b310ae0c3",
    "crates/core/tests/fixtures/test-cert.der": "659ba9402ed1be0b2c75f941e98477cddbf80e16bc872b1197527871ad9cec08",
    "crates/core/tests/fixtures/test-cert.pem": "8f1f862632516765cddd0ad0082c579628aa195e54a48b1d6924919d11f06f3c",
}
FORBIDDEN = re.compile(
    rb"-----BEGIN (?:RSA |EC |ENCRYPTED |OPENSSH )?PRIVATE KEY-----\s+[A-Za-z0-9+/]{40}"
    rb"|\bwx[0-9a-fA-F]{16}\b|(?:gh[pousr]_|github_pat_)[a-zA-Z0-9_]{30,}"
    rb"|\b(?:AKIA|ASIA)[A-Z0-9]{16}\b|\bAIza[\w-]{35}\b"
    rb'|"type"\s*:\s*"service_account"\s*,\s*"project_id"\s*:\s*"[^"]+"'
)
PRIVATE = re.compile(r"(?i)(?:\.(?:jks|p12|pfx|pem|p8|key|der|cer|crt|mobileprovision|keystore|age)$|^(?:\.env(?:\..*)?|apprecch\.toml|apprecch\.json|apps\.json|clients\.json|domains\.json|AppRecch-TLS.*\.(?:ics|json)|secrets\.json|google-services\.json|agconnect-services\.json)$)")
# Only these exact lines from the AWS signing example and mock JSON parser.
EXAMPLE_LINES = {
    "crates/core/src/cloud.rs": "48c895be15d51c1f607da5ba24fdb828e0bb2c7cd2e42cb7dc7547baef3823d0",
    "crates/core/src/signing.rs": "1e8c7226ec788ab2a37179f5884317bf9149f363b7d5222a4941484819afaa97",
}
failures = []


def check(condition, description):
    if not condition:
        failures.append(description)


def slots(value):
    return sorted(re.findall(r"\{[\w_]+\}", value))


def read(path):
    return json.loads(Path(path).read_text(encoding="utf-8"))


parser = argparse.ArgumentParser()
parser.add_argument("--tag")
args = parser.parse_args()
version = read("crates/desktop/tauri.conf.json")["version"]
check(f'version = "{version}"' in Path("Cargo.toml").read_text(encoding="utf-8"), "Version mismatch")
check(not args.tag or args.tag == f"v{version}", "Tag mismatch")
files = subprocess.check_output(["git", "ls-files", "-z"]).decode().split("\0")
for filename in filter(None, files):
    path = Path(filename)
    if not path.is_file() or path.is_symlink():
        failures.append("Unexpected tracked path")
        continue
    raw = path.read_bytes()
    if filename in FIXTURES:
        data = raw.replace(b"\r\n", b"\n") if path.suffix == ".pem" else raw
        check(hashlib.sha256(data).hexdigest() == FIXTURES[filename], f"Changed fixture {filename}")
    else:
        check(not PRIVATE.search(path.name) or path.name == ".env.example", f"Private filename {filename}")
        if filename in EXAMPLE_LINES:
            raw = b"\n".join(line for line in raw.splitlines()
                              if hashlib.sha256(line).hexdigest() != EXAMPLE_LINES[filename])
        check(not FORBIDDEN.search(raw), f"Sensitive content in {filename}")

locale = Path("crates/desktop/ui/locales")
base = read(locale / "en-US.json")
codes = [item["code"] for item in read(locale / "index.json")]
check(len(codes) == len(set(codes)), "Duplicate locale")
check(set(codes) == {p.stem for p in locale.glob("*-*.json")}, "Locale index mismatch")
for code in codes:
    texts = read(locale / (code + ".json"))
    notes = texts.get(f"upd.notes.{version}")
    check(isinstance(notes, str) and notes.strip(), f"{code} missing release notes for {version}")
    check(base.keys() == texts.keys(), f"{code} keys")
    for key in base.keys() & texts.keys():
        check(slots(texts[key]) == slots(base[key]), f"{code} {key} placeholders")
if failures:
    print("\n".join(failures), file=sys.stderr)
    sys.exit(1)
print(f"AppRecch {version} passed public tree checks and {len(codes)} locales × {len(base)} keys")
