#!/bin/sh
# Bundle the 3D sets. Needs the packages in package.json (or NODE_PATH pointing at them).
cd "$(dirname "$0")" && "${ESBUILD:-esbuild}" index.js --bundle --minify --format=iife --global-name=ReelWorld --legal-comments=eof --outfile=../assets/world/sets.js
