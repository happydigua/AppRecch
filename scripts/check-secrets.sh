#!/usr/bin/env bash
# Run on Linux x86_64 CI. Never print a matching line or a token.
set -euo pipefail
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
mkdir "$tmp/tree"
git archive HEAD | tar -xf - -C "$tmp/tree"
url=https://github.com/gitleaks/gitleaks/releases/download/v8.30.1/gitleaks_8.30.1_linux_x64.tar.gz
curl --fail --silent --show-error --location --retry 2 "$url" -o "$tmp/scanner.tar.gz"
echo "551f6fc83ea457d62a0d98237cbad105af8d557003051f41f3e7ca7b3f2470eb  $tmp/scanner.tar.gz" | sha256sum -c -
tar -xzf "$tmp/scanner.tar.gz" -C "$tmp" gitleaks
# check-public.py separately verifies the exact digest of this binary fixture.
rm "$tmp/tree/crates/core/src/testdata/signing-test.p12"
"$tmp/gitleaks" dir "$tmp/tree" --no-banner --redact=100 --no-color
