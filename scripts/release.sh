#!/bin/sh
# Make the download: scripts/release.sh <out folder> <path to a static whisper-cli> [<a Bloodshot checkout that is set up>]
# whisper-cli: build whisper.cpp with BUILD_SHARED_LIBS=OFF, GGML_METAL_EMBED_LIBRARY=ON, GGML_NATIVE=OFF and a deployment target of 13.0.
set -eu
here="$(cd "$(dirname "$0")/.." && pwd)"; out="$1"; whisper="$2"; kit="$(mktemp -d)"; trap 'rm -rf "$kit"' EXIT
export MACOSX_DEPLOYMENT_TARGET=13.0 RUSTFLAGS="--remap-path-prefix=$HOME=/build" CARGO_TARGET_DIR="$here/target/public"
(cd "$here" && cargo build --release --locked)
cp "$CARGO_TARGET_DIR/release/reel" "$whisper" "$here/LICENSE" "$here/CREDITS.md" "$here/assets/icon/AppIcon.icns" "$kit/"
swiftc -O -suppress-warnings -target arm64-apple-macos13.0 "$here/assets/mac/cutout.swift" -o "$kit/$("$kit/reel" helper-name)"
cp -R "$here/skills" "$here/plugin" "$here/assets/licenses" "$kit/"
"$here/scripts/build-shots.sh" "$kit" ${3:+"$3"}
mkdir -p "$out"; file="$out/reel-factory-macos-arm64.tar.gz"
tar -czf "$file" -C "$kit" .
(cd "$out" && shasum -a 256 "$(basename "$file")" > "$(basename "$file").sha256")
! strings "$kit/reel" "$kit/shot-word" "$kit"/cutout-* | grep -q "$HOME" || { echo "a private path is inside the download" >&2; exit 1; }
ls -la "$out"
