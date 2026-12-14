#!/bin/sh
# Builds Habibi's notes worker (llama.cpp, in its own process) and puts it
# where the app bundle picks it up: app/src-tauri/binaries/habibi-notes, copied
# to Habibi.app/Contents/MacOS/ by bundle.macOS.files in tauri.conf.json.
# Run by `npm run tauri build` (beforeBuildCommand); debug or release follows
# the app's own build.
set -eu
cd "$(dirname "$0")/../.."
target="${CARGO_TARGET_DIR:-target}"
if [ "${TAURI_ENV_DEBUG:-false}" = "true" ]; then
  cargo build -p habibi-notes
  profile=debug
else
  cargo build -p habibi-notes --release
  profile=release
fi
mkdir -p app/src-tauri/binaries
cp "$target/$profile/habibi-notes" app/src-tauri/binaries/habibi-notes
# Signed like the app itself (ad hoc), so the bundle's signature covers it.
codesign --force --sign - app/src-tauri/binaries/habibi-notes
