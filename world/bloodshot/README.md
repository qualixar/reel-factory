# Bloodshot 3D MetalRT Stage (`world/bloodshot`)

Deterministic 3D MetalRT stage planner for **Qualixar Reel Factory**, written in [Blood](https://github.com/anomalyco/blood) (`v0.0.30+`) for [Bloodshot](https://github.com/anomalyco/bloodshot) (`v0.1.2+`).

Reel Factory's live timeline and multi-agent server run in **Rust** (`src/`). Bloodshot is installed automatically by `install.sh` so coding agents can render hardware ray-traced 3D plates (straight-alpha `VP9 WebM` or `ProRes 4444` and `1080p60` / `9:16` shots) with `~7–24 ms` CPU pre-render QA (`--lint --json`) and place them straight onto the live timeline via `"fx": "plate"`.

## Verify the Blood package

If you have the `blood` compiler installed (`~/.blood/bin/blood` or `~/.local/bin/blood`):

```sh
cd world/bloodshot
blood check
blood test
blood lint
blood run
```

## Render a transparent 3D MetalRT plate in a reel

```sh
reel bloodshot celadon --name cup3d --dur 2.4 --transparent yes
```

Then place it over the speaker or scene on the `graphics` track:

```sh
reel do --as claude:graphics <<'EOF'
{"do":"add","id":"p1","track":"graphics","fx":"plate","text":"cup3d","start":1.2,"dur":2.4,"params":{"y":260,"scale":0.85}}
EOF
```
