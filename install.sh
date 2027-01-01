#!/bin/sh
# Qualixar Reel Factory: set it up on a Mac with Apple silicon.
# Needs nothing first: no Homebrew, no Node.js, no Git, no password. Whatever you already have is used.
#
#   curl -fsSL https://raw.githubusercontent.com/qualixar/reel-factory/main/install.sh | sh
#
# Everything goes in ~/.reel, plus the command ~/.local/bin/reel and "Reel Factory" in ~/Applications.
# REEL_BIN_DIR changes where the command goes. REEL_KIT=/path/to/kit.tar.gz installs a build of your own.
set -eu
REPO="qualixar/reel-factory"
NODE="v26.15.1"; NODE_SUM="61736b6519adcc3142aba5a7cffe0763cd750f96b58a27ea4c95f109d9fe6515"
HYPERFRAMES="0.10.85"
FF="https://github.com/eugeneware/ffmpeg-static/releases/download/b6.1.1"
FFMPEG_SUM="8923876afa8db5585022d7860ec7e589af192f441c56793971276d450ed3bbfa"
FFPROBE_SUM="d986a8ec7b030899fe66a8a288ed809a3543338705a3ce178cfb85869c5d80be"
MODEL="ggml-large-v3-turbo-q5_0.bin"
MODEL_SUM="394221709cd5ad1f40c46e6031ca61bce88931e6e088c188294c6d5a55ffa7e2"
BLOODSHOT="0.1.2"
BLOODSHOT_URL="https://anoma.ly/release/bloodshot/files/9a9b5a9eac22d4604675dcdb46731542e06eed8762abd054b1802463f34bf0cb/bloodshot-0.1.2-macos-arm64.tar.gz"
BLOODSHOT_SUM="9a9b5a9eac22d4604675dcdb46731542e06eed8762abd054b1802463f34bf0cb"
OIDN_URL="https://github.com/RenderKit/oidn/releases/download/v2.5.1/oidn-2.5.1.arm64.macos.tar.gz"
OIDN_SUM="98e0aca8e7ab69e9f4f0191582a500fd8b0d9085d68662f18ab6469e934a6efd"
BLOODSHOT_REQ='anchor apple generic and identifier "ly.anoma.bloodshot" and certificate leaf[subject.OU] = "5NZ4Q7NXJ4" and certificate leaf[field.1.2.840.113635.100.6.1.13] exists'
HOME_DIR="$HOME/.reel"; TOOLS="$HOME_DIR/tools"; BIN="${REEL_BIN_DIR:-$HOME/.local/bin}"

say() { printf '%s\n' "$*"; }
stop() { printf '\nStopped: %s\n' "$*" >&2; exit 1; }
have() { command -v "$1" >/dev/null 2>&1; }
# get <address> <file> <sha256>: download once, and keep it only if it is exactly the file we expect.
get() {
  curl -fsSL --retry 3 "$1" -o "$2.part" || stop "could not download $1. Check the internet connection and run this again."
  [ "$(shasum -a 256 "$2.part" | cut -d' ' -f1)" = "$3" ] || { rm -f "$2.part"; stop "$1 is not the file we expected, so it was not used."; }
  mv -f "$2.part" "$2"
}

[ "$(uname -s)" = Darwin ] && [ "$(uname -m)" = arm64 ] || stop "this version runs on Macs with Apple silicon (M1 or newer) only."
[ "$(sw_vers -productVersion | cut -d. -f1)" -ge 13 ] || stop "macOS 13 or newer is needed."
free="$(df -k "$HOME" | awk 'NR==2 {print int($4 / 1048576)}')"
[ "$free" -ge 4 ] || stop "4 GB of free space is needed. This Mac has $free GB."

tmp="$(mktemp -d)"; trap 'rm -rf "$tmp"' EXIT
mkdir -p "$TOOLS/bin" "$HOME_DIR/models" "$HOME_DIR/bin" "$BIN"
PATH="$PATH:$TOOLS/bin:$TOOLS/node/bin"; export PATH

say "1/6 Reel Factory"
kit="${REEL_KIT:-}"
if [ -z "$kit" ]; then
  kit="$tmp/kit.tar.gz"; base="https://github.com/$REPO/releases/latest/download/reel-factory-macos-arm64.tar.gz"
  sum="$(curl -fsSL "$base.sha256" | cut -d' ' -f1)" || stop "could not reach GitHub. Check the internet connection and run this again."
  get "$base" "$kit" "$sum"
fi
mkdir "$tmp/kit" && tar -xzf "$kit" -C "$tmp/kit"
install -m 755 "$tmp/kit/reel" "$BIN/.reel-new" && mv -f "$BIN/.reel-new" "$BIN/reel"
install -m 755 "$tmp"/kit/cutout-* "$HOME_DIR/bin/"
have whisper-cli || install -m 755 "$tmp/kit/whisper-cli" "$TOOLS/bin/whisper-cli"

say "2/6 Video tools"
if have ffmpeg && have ffprobe; then say "    FFmpeg is already here"; else
  get "$FF/ffmpeg-darwin-arm64.gz" "$tmp/ffmpeg.gz" "$FFMPEG_SUM"; get "$FF/ffprobe-darwin-arm64.gz" "$tmp/ffprobe.gz" "$FFPROBE_SUM"
  for t in ffmpeg ffprobe; do gunzip -c "$tmp/$t.gz" > "$TOOLS/bin/$t"; chmod 755 "$TOOLS/bin/$t"; done
fi

say "3/6 The film engine"
old=""; if have node; then [ "$(node -p 'process.versions.node.split(".")[0]')" -ge 22 ] || old=yes; fi
if ! have node || [ -n "$old" ]; then
  get "https://nodejs.org/dist/$NODE/node-$NODE-darwin-arm64.tar.gz" "$tmp/node.tar.gz" "$NODE_SUM"
  rm -rf "$TOOLS/node"; mkdir -p "$TOOLS/node"; tar -xzf "$tmp/node.tar.gz" -C "$TOOLS/node" --strip-components 1
  PATH="$TOOLS/node/bin:$PATH"
fi
if have hyperframes; then say "    HyperFrames is already here"; else
  # Our own folder, so nothing global changes and no password is needed.
  npm install --silent --no-fund --no-audit --prefix "$TOOLS/hyperframes" "hyperframes@$HYPERFRAMES" || stop "HyperFrames did not install. Run this again, or tell us: https://github.com/$REPO/issues"
  ln -sf "$TOOLS/hyperframes/node_modules/.bin/hyperframes" "$TOOLS/bin/hyperframes"
fi
[ -z "$old" ] && [ ! -x "$TOOLS/node/bin/node" ] || ln -sf "$TOOLS/node/bin/node" "$TOOLS/bin/node"

say "4/6 The 3D shots"
# A bonus: whatever goes wrong here, the editor is still installed.
shots() {
  [ "$(sw_vers -productVersion | cut -d. -f1)" -ge 15 ] || { say "    these need macOS 15 or newer, so they are left out"; return 0; }
  install -m 755 "$tmp/kit/shot-word" "$HOME_DIR/bin/.shot-new" && mv -f "$HOME_DIR/bin/.shot-new" "$HOME_DIR/bin/shot-word" || return 1
  if [ -e "$TOOLS/oidn/lib/libOpenImageDenoise.dylib" ] || [ -e "$HOME/.local/opt/oidn/lib/libOpenImageDenoise.dylib" ]; then say "    Open Image Denoise is already here"; else
    (get "$OIDN_URL" "$tmp/oidn.tar.gz" "$OIDN_SUM") || return 1
    rm -rf "$TOOLS/oidn" && mkdir -p "$TOOLS/oidn" && tar -xzf "$tmp/oidn.tar.gz" -C "$TOOLS/oidn" --strip-components 1 || return 1
  fi
  if have bloodshot; then say "    Bloodshot is already here"; else
    (get "$BLOODSHOT_URL" "$tmp/bloodshot.tar.gz" "$BLOODSHOT_SUM") || return 1
    mkdir -p "$tmp/bloodshot" && tar --no-same-owner --no-same-permissions -xzf "$tmp/bloodshot.tar.gz" -C "$tmp/bloodshot" -- bloodshot || return 1
    codesign --verify --strict --check-notarization -R="$BLOODSHOT_REQ" "$tmp/bloodshot/bloodshot" || { say "    the signature of Bloodshot did not verify, so it was not used"; return 1; }
    install -m 755 "$tmp/bloodshot/bloodshot" "$TOOLS/bin/.bloodshot-new" && mv -f "$TOOLS/bin/.bloodshot-new" "$TOOLS/bin/bloodshot" || return 1
    [ -e "$BIN/bloodshot" ] || ln -sf "$TOOLS/bin/bloodshot" "$BIN/bloodshot"
  fi
}
shots || say "    left out for now. Everything else works; run this installer again to add them"

say "5/6 The speech model, so it can hear your words (574 MB, once)"
if ls "$HOME_DIR"/models/ggml-*.bin "$HOME"/.cache/whisper.cpp/ggml-*.bin >/dev/null 2>&1; then say "    already here"; else
  get "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/$MODEL" "$HOME_DIR/models/$MODEL" "$MODEL_SUM"
fi

say "6/6 The app in your Applications folder"
app="$HOME/Applications/Reel Factory.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$tmp/kit/AppIcon.icns" "$app/Contents/Resources/AppIcon.icns"
cat > "$app/Contents/Info.plist" <<P
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>Reel Factory</string><key>CFBundleIdentifier</key><string>com.qualixar.reel-factory</string>
<key>CFBundleExecutable</key><string>open-reel</string><key>CFBundleIconFile</key><string>AppIcon</string>
<key>CFBundlePackageType</key><string>APPL</string><key>LSMinimumSystemVersion</key><string>13.0</string><key>LSUIElement</key><true/>
</dict></plist>
P
cat > "$app/Contents/MacOS/open-reel" <<P
#!/bin/zsh
# Use the same tools and sign-ins as your terminal.
export PATH="\$(/bin/zsh -lic 'print -rn -- "\$PATH"' 2>/dev/null | tail -1):/usr/bin:/bin:/usr/sbin:/sbin"
cd "\$HOME"
said="\$("$BIN/reel" 2>&1)" || osascript -e 'on run a' -e 'display alert "Reel Factory did not open" message (item 1 of a)' -e 'end run' "\$said"
P
chmod 755 "$app/Contents/MacOS/open-reel"

"$BIN/reel" help >/dev/null || stop "the app was copied but does not start. Tell us: https://github.com/$REPO/issues"
found=""
for pair in "claude:Claude Code" "codex:Codex" "agy:Antigravity"; do have "${pair%%:*}" && found="$found${found:+, }${pair#*:}"; done
# A small plugin in each agent, so "make a reel from this clip" works in any chat. `reel teach off` takes it back.
"$BIN/reel" teach 2>/dev/null | sed 's/^/    /' || true
say ""
say "Ready. Open Reel Factory from your Applications folder, or type: reel"
say "Agents found: ${found:-none yet. You need one of Claude Code, Codex or Antigravity}"
say "If it helps you, a star helps other people find it: https://github.com/$REPO"
