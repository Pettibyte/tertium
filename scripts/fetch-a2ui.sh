#!/usr/bin/env bash
set -euo pipefail

vendor=$(cd "$(dirname "${BASH_SOURCE[0]}")/../crates/tertium-compiler/a2ui" && pwd)
commit=$(<"$vendor/COMMIT")
[[ $commit =~ ^[0-9a-f]{40}$ ]] || { echo 'Expected a full A2UI commit SHA.' >&2; exit 1; }
source="https://raw.githubusercontent.com/a2ui-project/a2ui/$commit"
staging=$(mktemp -d)
trap 'rm -rf "$staging"' EXIT

cd "$staging"
while read -r _ path; do
    mkdir -p "$(dirname "$path")"
    curl --fail --silent --show-error --location --retry 2 "$source/$path" -o "$path"
done < "$vendor/SHA256SUMS"
sha256sum --check --strict "$vendor/SHA256SUMS"

# Do not replace vendored files until all downloads pass the hash check.
while read -r _ path; do
    mkdir -p "$vendor/$(dirname "$path")"
    cp "$path" "$vendor/$path"
done < "$vendor/SHA256SUMS"
