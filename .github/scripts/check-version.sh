#!/usr/bin/env bash
# Checks that a release tag matches the version everywhere it is set, and that the tag has
# release notes. Run by .github/workflows/release.yml before building.
#
# Usage: .github/scripts/check-version.sh v0.1.0   (from the repository root)
set -euo pipefail

tag=${1:?usage: check-version.sh <tag, e.g. v0.1.0>}
case "$tag" in
  v[0-9]*.[0-9]*.[0-9]*) want=${tag#v} ;;
  *) echo "error: '$tag' is not a version tag like v0.1.0" >&2; exit 1 ;;
esac

# The workspace version, which every crate inherits (version.workspace = true).
cargo=$(awk '/^\[workspace.package\]/ { f = 1; next } /^\[/ { f = 0 } f && /^version *=/ { gsub(/version *= *|"/, ""); print; exit }' Cargo.toml)
json() { node -e 'const j = require(require("path").resolve(process.argv[1])); console.log(process.argv.slice(2).reduce((o, k) => o?.[k], j) ?? "")' "$@"; }
tauri=$(json app/src-tauri/tauri.conf.json version)
npm=$(json app/package.json version)
lock=$(json app/package-lock.json version)
lock_root=$(json app/package-lock.json packages "" version)

bad=0
for pair in "Cargo.toml (workspace)=$cargo" "app/src-tauri/tauri.conf.json=$tauri" \
  "app/package.json=$npm" "app/package-lock.json=$lock" "app/package-lock.json (root package)=$lock_root"; do
  file=${pair%%=*}
  got=${pair#*=}
  if [ "$got" != "$want" ]; then
    echo "error: $file has version '$got', but the tag is $tag" >&2
    bad=1
  fi
done
for crate in crates/*/Cargo.toml app/src-tauri/Cargo.toml; do
  if ! grep -q '^version.workspace = true' "$crate"; then
    echo "error: $crate sets its own version; use version.workspace = true" >&2
    bad=1
  fi
done
notes=".github/release-notes/$tag.md"
if [ ! -s "$notes" ]; then
  echo "error: $notes is missing or empty; write the release notes first" >&2
  bad=1
fi
[ "$bad" -eq 0 ] || exit 1
echo "Version $want matches $tag everywhere; release notes: $notes"
