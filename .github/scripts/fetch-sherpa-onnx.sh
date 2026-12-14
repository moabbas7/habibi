#!/usr/bin/env bash
# Download sherpa-onnx's prebuilt static libraries (macOS) into a folder outside target/ and
# print their lib directory, for SHERPA_ONNX_LIB_DIR.
#
# Why: without SHERPA_ONNX_LIB_DIR, sherpa-onnx-sys's build script extracts the libraries into
# target/sherpa-onnx-prebuilt/ and runs again only when that variable changes. rust-cache
# prunes that folder but keeps the build script's output, so a cached CI build links against a
# folder that no longer exists ("could not find native static library sherpa-onnx-c-api").
#
# Usage: fetch-sherpa-onnx.sh <dest-dir>   (run from the repository root)
set -euo pipefail

dest=${1:?usage: fetch-sherpa-onnx.sh <dest-dir>}

# The version must match the sherpa-onnx-sys crate in Cargo.lock.
version=$(awk '/^name = "sherpa-onnx-sys"$/ { getline; gsub(/version = |"/, ""); print; exit }' Cargo.lock)
if [ -z "$version" ]; then
  echo "error: sherpa-onnx-sys not found in Cargo.lock" >&2
  exit 1
fi

case "$(uname -s)-$(uname -m)" in
  Darwin-arm64) arch=osx-arm64 ;;
  Darwin-x86_64) arch=osx-x64 ;;
  *) echo "error: unsupported platform $(uname -s)-$(uname -m)" >&2; exit 1 ;;
esac

# SHA-256 of the release archives (the same as the digests GitHub shows for the release assets).
case "$version-$arch" in
  2.0.4-osx-arm64) sha256=9ad41dac6b0dec78a6750a494eb596c9eadce91e0f232bfe1b361b1ced7cd25e ;;
  2.0.4-osx-x64) sha256=70a47de34c8a1708d80720940b3f197fefef690fd6837e1cbb1772527041a9a2 ;;
  *)
    echo "error: no pinned SHA-256 for sherpa-onnx $version ($arch)." >&2
    echo "Add it to $0 after sherpa-onnx-sys is updated." >&2
    exit 1
    ;;
esac

stem="sherpa-onnx-v$version-$arch-static-lib"
lib_dir="$dest/$stem/lib"

if [ ! -f "$lib_dir/libsherpa-onnx-c-api.a" ]; then
  mkdir -p "$dest"
  archive="$dest/$stem.tar.bz2"
  url="https://github.com/k2-fsa/sherpa-onnx/releases/download/v$version/$stem.tar.bz2"
  echo "Downloading $url" >&2
  curl --fail --location --silent --show-error --retry 3 --output "$archive.part" "$url"
  actual=$(shasum -a 256 "$archive.part" | cut -d' ' -f1)
  if [ "$actual" != "$sha256" ]; then
    rm -f "$archive.part"
    echo "error: SHA-256 mismatch for $stem.tar.bz2: expected $sha256, got $actual" >&2
    exit 1
  fi
  rm -rf "${dest:?}/$stem"
  tar -xjf "$archive.part" -C "$dest"
  rm -f "$archive.part"
  if [ ! -f "$lib_dir/libsherpa-onnx-c-api.a" ]; then
    echo "error: $stem.tar.bz2 has no lib/libsherpa-onnx-c-api.a" >&2
    exit 1
  fi
fi

(cd "$lib_dir" && pwd)
