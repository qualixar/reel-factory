<p align="center">
  <img src="docs/images/banner.webp" width="100%" alt="Qualixar Reel Factory. One message. Your AI agents edit the reel, live, while you watch.">
</p>

<h1 align="center">Reel Factory: the AI video editor your agents drive, live</h1>

<p align="center"><b>A free, open source video editor for Mac, for Claude Code, Codex and Antigravity.</b><br>Drop in a clip of yourself talking. Write one message. Claude Code, Codex and Antigravity cut it, caption it, build 3D scenes from your own face and add sound, on one timeline, while you watch. The editor is written in Rust. Its ray-traced 3D shots are written in Blood.</p>

<p align="center">
  <a href="https://github.com/qualixar/reel-factory"><img alt="GitHub stars" src="https://img.shields.io/github/stars/qualixar/reel-factory?style=for-the-badge&label=%E2%98%85%20Star%20us&color=ffc21a&labelColor=0b0c12"></a>
  <a href="LICENSE"><img alt="Free, MIT licence" src="https://img.shields.io/badge/free-MIT%20licence-2148ff?style=for-the-badge&labelColor=0b0c12"></a>
  <a href="https://github.com/qualixar/reel-factory/releases"><img alt="Latest release" src="https://img.shields.io/badge/release-v0.1.0-ff2f18?style=for-the-badge&labelColor=0b0c12"></a>
  <img alt="Written in Rust and Blood" src="https://img.shields.io/badge/written%20in-Rust%20%2B%20Blood-ffc21a?style=for-the-badge&labelColor=0b0c12">
  <img alt="For Macs with Apple silicon" src="https://img.shields.io/badge/mac-Apple%20silicon-f1eadb?style=for-the-badge&labelColor=0b0c12">
</p>

<p align="center"><b><a href="#copy-this-prompt">Install</a> · <a href="#how-it-goes">How it goes</a> · <a href="#what-is-inside">What is inside</a> · <a href="#use-it-in-comfyui">ComfyUI nodes</a> · <a href="#questions">Questions</a> · <a href="docs/HOW-IT-WORKS.md">How it works</a></b></p>

## Copy this prompt

Paste it into Claude Code, Codex or Antigravity. That is the whole setup.

```text
Set up Qualixar Reel Factory on my Mac. Follow https://github.com/qualixar/reel-factory and install everything I need. Ask me where to keep my reels.
```

Your agent asks you two or three questions, installs what is missing, and opens the app. You do not need Node.js, Homebrew, Git, a password or any coding.

<p align="center"><img src="docs/images/reel-factory-live.gif" width="100%" alt="The developer view of Reel Factory. Edits stream in as code while three agents fill the timeline, and the film on the right changes with each one."></p>
<p align="center"><sub>The developer view: a replay of a real run, sped up. Every line of code is one edit landing on the timeline.</sub></p>

<p align="center"><img src="docs/images/word-in-3d.webp" width="300" alt="A man says the word real. Four gold letters drop in behind his head and land, gold chips fly, and glass balls lift off his desk and circle him."></p>
<p align="center"><sub>One command, <code>reel bloodshot word --text REAL</code>, on a plain clip of someone talking. Filmed in Blood, on a Mac.</sub></p>

## How it goes

1. **Record yourself.** Ten to sixty seconds, any camera. One plain clip is enough.
2. **Say what you want.** "Make a reel nobody can scroll past. Put me in a new world on every phrase."
3. **Watch it happen.** The first cut and captions land in about a second. Then the agents build the rest in front of you.
4. **Change anything by asking.** "Make the opening faster." Or drag it on the timeline yourself. Your own changes are never overwritten by agents working side by side.
5. **Export.** A finished MP4 on your Mac.

## One agent or three

| You have | What happens |
|---|---|
| Claude Code, Codex **and** Antigravity | They work at the same time. One takes the graphics, one the sound, one the cut. Two agents never get the same job. |
| Any two | They share the three jobs. If one fails, the other takes its job. |
| Only one | It makes the whole reel. |

Pick the model for each one, from Claude Opus to GPT-6.3 Astra to Gemini Neon, how hard it thinks, and what it may touch. The lists come from your own tools, so new models show up when you get them. Reel Factory uses the sign-in you already have and never sees your password.

## What is inside

- **Worlds.** Your face as a wall of bricks, cut into panels, printed on posters, drawn in light, written in the words of your prompt. Built in 3D from your own clip.
- **Your word, in metal.** Say "real" and REAL drops in behind your head in gold, on the word, while the glass on your desk flies around you. You sit inside a ray-traced set, so the desk reflects you and the glass bends you. A preview takes about 15 seconds on an M5 Pro. Needs macOS 15.
- **Recipes.** Like how a reel turned out? Keep the way it was made and use it on your next clip, or send the small file to a friend: `reel recipe save my-style`.
- **Two film sets.** A night city where you are on every screen, and a robot factory that builds your video on a laptop.
- **Captions on the word.** They follow every cut, by themselves.
- **Hundreds of HyperFrames blocks,** found by searching, plus scenes an agent draws for you.
- **Creator and developer views.** Big and simple, or every edit as it is written.
- **Replay the edit.** Play the whole build back, for your own behind the scenes.
- **A plugin for your agents.** After setup, say "make a reel from this clip" in any new Claude Code, Codex or Antigravity chat. The plugin has one short skill and nine MCP tools, and it costs about 80 tokens in the skill list. Hermes gets the skill. `reel teach` adds an agent you install later.
- **Your own rules.** Write how you like your reels in `~/.reel/rules.md`, in plain words. Every agent reads it before it edits, and your rules win.
- **Your folder.** Choose where your reels live. Each one is a normal folder you can move, copy or back up.

## Use it in ComfyUI

Already making video in ComfyUI? [**Reel Factory for ComfyUI**](https://github.com/qualixar/comfyui-reel-factory) adds four nodes to your workflows.

<p align="center"><a href="https://github.com/qualixar/comfyui-reel-factory"><img src="docs/images/comfyui-word-in-3d.webp" width="100%" alt="A ComfyUI workflow running. A clip of a man talking goes into the node Word Lands in 3D, and comes out with REAL in gold letters behind his head."></a></p>
<p align="center"><sub>A real run in ComfyUI 0.50 on an M5 Pro. The wait is sped up: this draft took 28 seconds the first time and 16 after that.</sub></p>

| Node | What it does |
|---|---|
| **Word Lands in 3D** | Puts 3D text behind the person, at the moment they say the word |
| **Live Captions** | Shows each word on the video as it is said |
| **Open in Reel Factory** | Sends up to four clips from ComfyUI to the live timeline, for your agents to edit |
| **Finished Reel** | Brings the edited reel back into ComfyUI |

Install Reel Factory first, then add the nodes and start ComfyUI again:

```sh
cd ComfyUI/custom_nodes
git clone https://github.com/qualixar/comfyui-reel-factory
```

Four ready workflows come with it. [See the nodes and workflows](https://github.com/qualixar/comfyui-reel-factory).

## Setup, privacy and help

<details>
<summary><b>What it needs, and what it costs</b></summary>

<br>

- A Mac with Apple silicon (M1 or newer) and 4 GB of free space. The installer asks for macOS 13 or newer, and the 3D word shot for macOS 15; we have tested on macOS 26 only. Windows and Linux are not ready.
- One of Claude Code, Codex or Antigravity, signed in. Reel Factory is free. Your agent's own plan or limits still apply.
- The full setup took 90 seconds on our connection. It downloads about 1 GB: FFmpeg, Node.js, HyperFrames, the 3D tools and a speech model, and only what you do not have.

Everything goes in `~/.reel`, plus the `reel` command, Reel Factory in your Applications folder, and the plugin in each agent. To remove it, run `reel teach off` and `reel quit`, then delete the first three. Your reels stay.

</details>

<details>
<summary><b>Where your video goes</b></summary>

<br>

The editor runs on your Mac and does not upload your clip. Speech is turned into words on your Mac, and so is the cutout of you. Your agents read those words, the timeline and your messages, and send them to their own companies as they do in any chat. The film page loads GSAP from a public address. HyperFrames' usage counting is switched off when it runs from here.

Only your own browser can open the editor, and it listens on your Mac only. The details and the limits are in [How it works](docs/HOW-IT-WORKS.md).

</details>

<details>
<summary><b>Setting it up by hand</b></summary>

<br>

```sh
curl -fsSL https://raw.githubusercontent.com/qualixar/reel-factory/main/install.sh -o install-reel.sh
less install-reel.sh
sh install-reel.sh
reel
```

Each download is checked against a fixed fingerprint before it is used. The steps your agent follows are in [INSTALL.md](INSTALL.md).

The app is the part that edits, so install it first. To add the plugin to one agent by hand:

```sh
claude plugin marketplace add qualixar/reel-factory
claude plugin install reel-factory@qualixar-reel-factory

codex plugin marketplace add qualixar/reel-factory
codex plugin add reel-factory@qualixar-reel-factory

agy plugin install ~/.reel/plugin/plugin
```

To build it yourself, install Rust and run `cargo build --release`.

</details>

<details>
<summary><b>Something is not working</b></summary>

<br>

- **The page says it is locked.** Open Reel Factory from your Applications folder, or type `reel`. That lets your browser in.
- **An agent says Sign in.** Click it. The agent's own sign-in page opens.
- **No captions.** The clip had no clear speech, or the speech model is missing. Run the installer again.
- **Anything else.** [Open an issue](https://github.com/qualixar/reel-factory/issues) with what you typed and what you saw. `~/.reel/log.txt` often says why.

</details>

## Questions

**Can Claude Code edit a video?**
Yes, with Reel Factory. It gives Claude Code, Codex and Antigravity a real timeline to work on: cuts, captions, 3D scenes, graphics and sound. You see each edit as it lands, and you can change it by hand.

**Do I need to know video editing or coding?**
No. You write what you want in plain words. The timeline is there if you want to drag things yourself.

**Is it really free?**
Yes, under the MIT licence, with no watermark and no account with us. Your AI agent's own plan or limits still apply.

**How do I put text behind a person in a video?**
Ask for it: "put the word REAL behind me in gold when I say it". Or run `reel bloodshot word --text REAL`, or use the [ComfyUI node](https://github.com/qualixar/comfyui-reel-factory).

**Which shapes can it make?**
Tall 9:16 for Instagram Reels, YouTube Shorts and TikTok, square, and wide 16:9.

**Does it work on Windows or Linux?**
Not yet. It needs a Mac with Apple silicon.

## Built on open source

[HyperFrames](https://github.com/heygen-com/hyperframes) renders the film. [Bloodshot](https://github.com/anomalyco/bloodshot) and [Blood](https://github.com/anomalyco/blood) film our [3D shots](world/bloodshot/), and [Open Image Denoise](https://github.com/RenderKit/oidn) cleans them. [three.js](https://github.com/mrdoob/three.js) draws the 3D worlds. [FFmpeg](https://github.com/FFmpeg/FFmpeg) handles video and sound. [whisper.cpp](https://github.com/ggml-org/whisper.cpp) hears your words. [Axum](https://github.com/tokio-rs/axum) and [Tokio](https://github.com/tokio-rs/tokio) run the app, which is written in [Rust](https://github.com/rust-lang/rust). Licences and thanks are in [CREDITS.md](CREDITS.md).

The rest is ours: the timeline that several agents can share, the plan that gives each job one owner, and the worlds.

## Star it

If Reel Factory saves you an evening of editing, [give it a star](https://github.com/qualixar/reel-factory). It is how other people find it, and how we know to keep going. Ideas and broken reels are welcome in [issues](https://github.com/qualixar/reel-factory/issues). To change the code, start with [CONTRIBUTING.md](CONTRIBUTING.md).

<br>

<p align="center">
  <a href="https://qualixar.com"><img src="assets/icon/icon.png" width="84" alt="Reel Factory icon"></a>
</p>
<p align="center">
  Made by <a href="https://github.com/varun369"><b>Varun Pratap Bhardwaj</b></a> at <a href="https://qualixar.com"><b>Qualixar</b></a>,<br>an independent research initiative in AI Reliability Engineering.
</p>
<p align="center">
  <a href="https://qualixar.com">qualixar.com</a> · <a href="https://x.com/varunPbhardwaj">X</a> · <a href="https://instagram.com/qualixar_ai">Instagram</a> · <a href="https://github.com/qualixar">More from Qualixar</a>
</p>
<p align="center"><sub>The code is under the MIT licence. The Qualixar name and logo are not part of it. Claude, Codex, Antigravity, GPT and Gemini belong to their owners. This project is independent and not endorsed by them.</sub></p>
