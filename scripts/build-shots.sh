#!/bin/sh
# Build the 3D shots: scripts/build-shots.sh <out folder> [<a Bloodshot checkout that is already set up>]
set -eu
here="$(cd "$(dirname "$0")/.." && pwd)"; mkdir -p "$1"; out="$(cd "$1" && pwd)"
PIN="ac83b8d"
studio="${2:-}"
if [ -z "$studio" ]; then
  studio="$here/target/bloodshot"
  [ -d "$studio/.git" ] || git clone -q https://github.com/anomalyco/bloodshot "$studio"
  git -C "$studio" checkout -q "$PIN"
  (cd "$studio" && ./scripts/bloodshot setup --no-oidn)
fi
film="$studio/src/examples/flagship/reel_word.blood"
cp "$here/world/bloodshot/shots/word.blood" "$film"
(cd "$studio" && ./scripts/bloodshot build reel_word)
install -m 755 "$studio/target/reel_word" "$out/shot-word"
rm -f "$film"
