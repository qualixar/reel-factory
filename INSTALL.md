# Setting up Reel Factory with your agent

People paste this into Claude Code, Codex or Antigravity:

```text
Set up Qualixar Reel Factory on my Mac. Follow https://github.com/qualixar/reel-factory and install everything I need. Ask me where to keep my reels.
```

## For the agent

The person you are helping may never have used a terminal. Do the work yourself. Explain each step in one plain sentence. Do not ask them to install anything or type commands.

**1. Look first.** Run `uname -sm` and `sw_vers -productVersion`. It must say `Darwin arm64` and macOS 13 or newer. If not, tell them Reel Factory does not run on their computer yet, and stop.

**2. Ask these questions, in one message:**
- Where should your reels live? Suggest `~/Movies/Reel Factory`.
- Do you have a clip of yourself talking, 10 to 60 seconds? If so, where is it?
- Shall I go ahead? It downloads about 1 GB into `~/.reel` and adds Reel Factory to your Applications folder. It also adds a small plugin to each agent you have, so they know it is there. It needs no password.

**3. Install, after they say yes.** Read the script before you run it.
```sh
curl -fsSL https://raw.githubusercontent.com/qualixar/reel-factory/main/install.sh -o /tmp/install-reel.sh
sh /tmp/install-reel.sh
```
It uses what is already on the Mac and brings the rest: FFmpeg, Node.js, HyperFrames, Bloodshot (the 9 MB Apple silicon MetalRT 3D engine), whisper.cpp and a speech model. It can take several minutes, so allow a long timeout. If it stops, it says why. Fix that one thing and run it again; finished downloads are kept. Never use `sudo`.

**4. Set their folder**, with the path they chose:
```sh
~/.local/bin/reel folder "$HOME/Movies/Reel Factory"
```

**5. If they gave you a clip**, make their first reel from it. Use the real path of the clip, and a short folder name without spaces.
```sh
cd "$HOME/Movies/Reel Factory"
~/.local/bin/reel new my-first-reel --title "My first reel"
~/.local/bin/reel import "/path/to/their clip.mov" --name take1 --project my-first-reel
~/.local/bin/reel cutout take1 --project my-first-reel
```

**6. Open it.** `~/.local/bin/reel open my-first-reel`, or `~/.local/bin/reel` if there is no clip yet.

**7. Check your own plugin.** The installer says which agents have it. If one is missing, run `~/.local/bin/reel teach` again. If your shell is in a sandbox, ask to run it outside, because it writes to the agents' settings. It works in new chats, not in this one.

**8. Tell them what to do now:** write one message in the box, tick the agents they have, press Send. Next time, they open Reel Factory from the Applications folder. If it helped, they can star it: https://github.com/qualixar/reel-factory

Do not send a message in the app for them, start its agents, or change its settings, unless they ask.

## Remove it

Run `reel teach off`, then `reel quit`. Delete `~/.reel`, `~/.local/bin/reel` and `~/Applications/Reel Factory.app`. The reels stay in their folder.
