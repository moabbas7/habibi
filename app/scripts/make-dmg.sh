#!/bin/sh
# Packages a built Habibi.app as a drag-to-Applications .dmg, after checking the app is
# what a release should be: Apple silicon, ad-hoc signed with the microphone entitlement,
# the notes worker inside, and the version and minimum macOS from tauri.conf.json.
#
# Usage: app/scripts/make-dmg.sh <path/to/Habibi.app> <out.dmg>   (from the repository root)
# Needs python3. dmgbuild is installed into a temporary venv from app/dmg/requirements.txt
# (pinned with hashes) and removed afterwards.
set -eu

app=${1:?usage: make-dmg.sh <Habibi.app> <out.dmg>}
out=${2:?usage: make-dmg.sh <Habibi.app> <out.dmg>}
root=$(cd "$(dirname "$0")/../.." && pwd)
conf="$root/app/src-tauri/tauri.conf.json"

fail() { echo "error: $*" >&2; exit 1; }

version=$(plutil -extract version raw -o - "$conf")
min_macos=$(plutil -extract bundle.macOS.minimumSystemVersion raw -o - "$conf")
plist="$app/Contents/Info.plist"

[ -d "$app" ] || fail "$app not found"
for bin in habibi habibi-notes; do
  [ -f "$app/Contents/MacOS/$bin" ] || fail "$app has no Contents/MacOS/$bin"
  archs=$(lipo -archs "$app/Contents/MacOS/$bin")
  [ "$archs" = arm64 ] || fail "MacOS/$bin is built for '$archs', expected arm64 only"
done
[ "$(plutil -extract CFBundleShortVersionString raw -o - "$plist")" = "$version" ] ||
  fail "Info.plist version is not $version"
[ "$(plutil -extract LSMinimumSystemVersion raw -o - "$plist")" = "$min_macos" ] ||
  fail "Info.plist minimum macOS is not $min_macos"
codesign --verify --deep --strict "$app" || fail "the app's signature does not verify"
codesign --verify --strict "$app/Contents/MacOS/habibi-notes" || fail "the notes worker's signature does not verify"
codesign -d --entitlements - --xml "$app" 2>/dev/null | grep -q 'com.apple.security.device.audio-input' ||
  fail "the app is missing the microphone entitlement"

venv=$(mktemp -d "${TMPDIR:-/tmp}/habibi-dmgbuild.XXXXXX")
trap 'rm -rf "$venv"' EXIT
python3 -m venv "$venv"
"$venv/bin/pip" install --quiet --disable-pip-version-check --require-hashes --only-binary :all: \
  -r "$root/app/dmg/requirements.txt"

mkdir -p "$(dirname "$out")"
rm -f "$out"
"$venv/bin/dmgbuild" -s "$root/app/dmg/settings.py" \
  -D app="$app" -D icon="$root/app/src-tauri/icons/icon.icns" \
  "Habibi $version" "$out"
hdiutil verify -quiet "$out" || fail "hdiutil could not verify $out"

# The copy inside the .dmg must still verify strictly: a stray Finder attribute on the
# bundle would make macOS call the downloaded app damaged.
mnt=$(mktemp -d "${TMPDIR:-/tmp}/habibi-dmg-mount.XXXXXX")
hdiutil attach -readonly -nobrowse -mountpoint "$mnt" "$out" >/dev/null
ok=1
codesign --verify --deep --strict "$mnt/Habibi.app" || ok=0
[ -L "$mnt/Applications" ] || ok=0
hdiutil detach "$mnt" >/dev/null
rmdir "$mnt"
[ "$ok" -eq 1 ] || fail "the app inside $out does not verify, or the Applications link is missing"
echo "$out"
