# Contributing

A reel that came out wrong is the most useful report. Open an issue with your message to the agents, which agents and models you used, and `edits.jsonl` from the reel's folder. That file holds your words and the timeline, not your video, so read it before you share it.

## The code

- `cargo build --release`, then `cargo test`. The tests call no AI model. They need FFmpeg.
- Use a home of your own while you work: `REEL_HOME=/some/folder target/release/reel app --port 4610`.
- The 3D worlds are in `world/`. Run `npm install` there, then `PATH="$PWD/node_modules/.bin:$PATH" ./build.sh`.
- Read [How it works](docs/HOW-IT-WORKS.md) first. Those rules each have a test. To change one, bring the case that fails.

| File | What it holds |
|---|---|
| `plan.rs` | who does what |
| `studio.rs`, `agents.rs` | starting, watching and stopping agents |
| `engine.rs`, `hold.rs` | the timeline, and keeping things on their word |
| `hub.rs`, `server.rs` | the app, and one project in it |
| `compile.rs`, `world/` | the film |

Security problems: please use GitHub's private "Report a vulnerability" button under the Security tab, not a public issue.
