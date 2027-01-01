# Our 3D shots, written in Blood

`shots/word.blood` is the film behind `reel bloodshot word`: a word you say lands in metal behind you, on the word, in a real ray-traced set. Your cut-out stands inside the set, so the desk reflects you and the glass bends you.

It is written in [Blood](https://github.com/anomalyco/blood) 0.0.30 for [Bloodshot](https://github.com/anomalyco/bloodshot). The app itself is Rust. `src/word.rs` finds the word, frames the face, prepares the pictures and writes the small folder this film reads.

The installer brings it ready built. To change it, build it yourself. This needs macOS 15 and the Xcode command line tools:

```sh
scripts/build-shots.sh out
REEL_WORD_SHOT="$PWD/out/shot-word" reel bloodshot word --text REAL --quality draft
```
