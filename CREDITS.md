# Open source this stands on

| Project | What it does here | Licence | How it is used |
|---|---|---|---|
| [heygen-com/hyperframes](https://github.com/heygen-com/hyperframes) | Turns the timeline into frames and video, transcribes the clip | Apache 2.0 | Installed beside the app |
| [anomalyco/bloodshot](https://github.com/anomalyco/bloodshot) and [anomalyco/blood](https://github.com/anomalyco/blood) | Film our 3D shots, and check finished videos | MIT, licence in `assets/licenses/` | Our shot is built with them; the Bloodshot command is installed beside the app |
| [RenderKit/oidn](https://github.com/RenderKit/oidn) | Takes the noise out of the 3D shots | Apache 2.0 | Installed beside the app |
| [harfbuzz/ttf-parser](https://github.com/harfbuzz/ttf-parser) | Reads the shapes of letters for the 3D words | MIT or Apache 2.0 | Compiled in |
| [mrdoob/three.js](https://github.com/mrdoob/three.js) | The 3D worlds | MIT | Bundled, licence in `assets/world/` |
| [FFmpeg/FFmpeg](https://github.com/FFmpeg/FFmpeg) | Reads and writes video and sound | LGPL 2.1 or later; some builds are GPL | Installed beside the app |
| [ggml-org/whisper.cpp](https://github.com/ggml-org/whisper.cpp) | Hears the words in your clip | MIT, and so is OpenAI's Whisper model | Installed beside the app |
| [tokio-rs/axum](https://github.com/tokio-rs/axum) and [tokio-rs/tokio](https://github.com/tokio-rs/tokio) | The local server | MIT | Compiled in |
| [greensock/GSAP](https://github.com/greensock/GSAP) | The timeline inside each film | [GSAP standard licence](https://gsap.com/community/standard-license/): free, not open source, and not for no-code animation builders that compete with Webflow | Loaded from a CDN by the film page |

Optional: [DepthAnything/Video-Depth-Anything](https://github.com/DepthAnything/Video-Depth-Anything). The small model (Apache 2.0) made the depth in our own launch reel. The app does not run it for you yet.

Fonts: Anton, Geist, Geist Mono and Instrument Serif, all under the SIL Open Font License. The licence texts are in `assets/fonts/`.

Sounds: all CC0. `landing` is ours, the rest are from Freesound. Every author and link is in `assets/sfx/sfx.json`.

The speaker cutout uses Apple's Vision framework, which is part of macOS.

Claude Code, Codex, Antigravity and the model names belong to their owners. This project is independent and is not endorsed by them.
