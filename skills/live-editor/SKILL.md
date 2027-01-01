---
name: live-editor
description: Edit a video live while the person watches, with the `reel` command on top of HyperFrames. Use when asked to edit a clip, cut a reel or short, add captions, titles, graphics or sounds to footage, or to work in an open live editor project.
---

# Qualixar Reel Factory

The person is watching your edits land on a timeline. You send edits with `reel`; the film updates at once.
`reel` is a normal shell command: run it in your terminal, in the project folder. Nothing else is needed, and no other video or sound tool.
You can do the whole job alone. If you were given one role (cuts, graphics or sound), do only that.

## Steps
1. Look: `reel words take1`, `reel state`, `reel fx`. Search HyperFrames blocks with `reel fx chart`.
2. Plan the story in your head. Do not write a plan file.
3. Send edits in this order, one batch per step, with `reel say` before each:
   cuts, then captions, then graphics scene by scene, then sounds.
4. Check `reel state`: no gaps on the video track, nothing past the end.
5. `reel wait --after N` if you were asked to stay for changes. Do what the note says, then wait again.

Put `--as yourname:role` on every command, for example `--as claude:cuts`.

## Sending edits
One JSON object per line. Send a whole scene in one command; if one line is wrong nothing lands and you are told which.
```bash
reel do --as claude:cuts <<'EOF'
{"do":"add","id":"v1","track":"video","src":"take1","in":3.5,"start":0,"dur":2.1,"params":{"zoom":1.05,"zoomTo":1.15,"focus":46}}
{"do":"captions","src":"take1","fx":"caption-pop"}
{"do":"add","id":"t1","track":"graphics","fx":"title-rise","text":"A real build","start":2.7,"dur":2.2,"params":{"y":230,"size":150}}
{"do":"add","id":"s1","track":"sound","src":"whoosh","start":2.65,"dur":0.43}
EOF
```
- `start`, `dur`: seconds on the finished video. `in`: seconds into the source file.
- `set` changes a clip: `{"do":"set","id":"t1","start":2.9,"params":{"y":260}}`. `remove` takes `id`. `undo` takes back your last edit.
- `captions` writes every caption from the transcript and follows your cuts. Send it after all cuts are in.
- Video `params`: `zoom`, `zoomTo` (slow push), `focus` (0 left to 100 right, for wide footage in a tall frame), `volume`, `mute`.
- Change only clips you made.

## Making it good
- **Cut hard.** Start each piece about 0.04 s before its first word and end about 0.1 s after its last. Drop every pause longer than 0.3 s, false starts and repeats. Pieces sit end to end.
- **Change the picture at every cut:** alternate zoom between about 1.05 and 1.4 so cuts feel meant.
- **First 2 seconds decide.** Open on the strongest line with something moving on screen.
- **Show what is being said, on the word it is said.** One graphic at a time, each 0.8 to 2.5 s. Take times from `reel words`, moved by your cuts.
- **Never print the caption twice.** The words are already in the captions, so a graphic must add something: show the thing (a terminal for a prompt, real frames for clips, a stamp for a mistake), or sum up several lines in two or three words. If a line has nothing to show, leave it clean.
- **Keep the face clear.** In a 1080x1920 frame the face is usually between y 600 and 1150. Graphics go at y 200 to 560. Captions stay at y 1270. Keep text between x 84 and 900, and nothing important below y 1450.
- **Sounds:** one for each graphic that lands, a few hundredths early. Never more than one every second.
- **Music:** the app brings none. If a source is a song, lay it on the music track from 0 to the end at a low `volume`, about 0.15, so the voice stays clear. If there is none, leave it out and tell the person the reel has no music yet.
- **Never invent.** No claims, numbers, take numbers, quotes or results the person did not say or show. Text on screen is theirs, or a plain label for what is visible.

## Working with other agents
Each agent takes its own tracks. Graphics and sounds depend on the cuts, so run `reel wait --track captions` before placing them, then read `reel state`. While you wait you can already build a custom scene.

## The 3D factory: an ad film in one camera move
Use it when the person wants an ad, a launch or something striking, not a plain talking clip. Three robot arms build the speaker's video on the keys of a Mac.
It needs the speaker cut out once: `reel cutout take1`. Then direct it with beats on the graphics track, each placed on the words it belongs to:
```bash
reel do --as claude:director <<'EOF'
{"do":"add","id":"v1","track":"video","src":"take1","in":3.4,"start":0,"dur":15.2}
{"do":"add","id":"set","track":"graphics","fx":"factory","text":"Brand Name","start":0,"dur":16.2}
{"do":"add","id":"light","track":"graphics","fx":"factory-light","start":2.65,"dur":1}
{"do":"add","id":"prompt","track":"graphics","fx":"factory-prompt","text":"the real prompt","start":7.65,"dur":0.85}
{"do":"captions","src":"take1","fx":"caption-clean"}
EOF
```
- Beats, in this order: `factory-light`, `factory-build`, `factory-mac` (text is the source its screen plays, usually a recording of the work; `params.in` picks the second), `factory-prompt`, `factory-mistake`, `factory-clips`, `factory-screen`, `factory-end`. Leave out any the speech does not call for.
- The camera arrives on a beat as it starts, so start a beat on its first word. Beats do not overlap.
- Keep one uncut take with its natural pauses: the camera never cuts. Let the set run about 1 s past the last video clip; the lamp goes off there and the title stays.
- The brand and last line are the person's own. The prompt on the glass must be one that was really used.

## The worlds: their own face, rebuilt in a new world on every phrase
The strongest opening there is here, and the default for a reel that must stop people. The face is a wall of coloured clips that turns over into the real person, is cut apart, becomes posters, points of light, letters, broken glass, a tunnel; then it dives into a real recording as proof and ends where it began, so it loops. Needs `reel cutout take1`.
```bash
reel do --as claude:director <<'EOF'
{"do":"add","id":"set","track":"graphics","fx":"worlds","text":"Brand Name","start":0,"dur":22}
{"do":"add","id":"w1","track":"graphics","fx":"worlds-bricks","start":0,"dur":1.2,"params":{"label":"I gave my face to *3 AI agents*"}}
{"do":"add","id":"w3","track":"graphics","fx":"worlds-sun","text":"DAYLIGHT","start":2.84,"dur":1.2}
{"do":"add","id":"s1","track":"graphics","fx":"worlds-show","text":"studio","start":13.4,"dur":1.3,"params":{"in":9.6,"x":0.5,"y":0.45,"w":0.44,"in2":0.6,"label":"Pick *any* model"}}
EOF
```
- While the person speaks, one world to each phrase, 0.8 to 2.1 s, chosen by what the words mean: `worlds-bricks` first, always; `worlds-razor` (cutting, a desk, work); `worlds-sun` (a word worth a poster, `text`; write "DAY LIGHT" with a space to choose where it breaks); `worlds-dots` (real, human, looking closely); `worlds-mac` (a computer; `text` is a wide recording); `worlds-prompt` (`text` is the real prompt); `worlds-mistake` (mistakes, trouble); `worlds-tunnel` (many, every, all); `worlds-screen` (the last words before the proof; `text` is a recording). Start each 0.1 to 0.4 s before its key word. No gaps: a world lasts until the next one starts.
- Then the proof, `worlds-show`, as many as needed, 1.1 to 1.8 s each, one short `label` with one *word* in gold. `x`, `y`, `w` pick the part of the recording to show; `in2` (0.6 to 0.9) is how far it snaps in. Use sped-up recordings where little happens.
- More worlds: `worlds-feed` (a wall of phones: reels, scrolling, everywhere); `worlds-layers` (one clip pulled apart into every look and shut again; `at` and `shut` are seconds); `worlds-lanes` (edits drop onto a timeline like a road); `worlds-repos` (up to 7 names as owner/name slam in); `worlds-card` (a prompt to copy, held 3 s or more).
- Plain panels one after another get dull. Give a show a `word` in place of a label: one giant word behind the speaker, who stands behind the recording. Use `stops` to crash into a place and hold it for a second.
- Before you start, look at the room behind the speaker. If it shows private things, ask whether to keep it. The worlds that cut the speaker out do not show it; bricks, razor, mistake, layers and the end do.
- Last, `worlds-end`, 1.7 s, `text` is the last line. Under the shows and the end the face still needs footage: put a second, muted clip of the same source on the video track.
- Claims in labels must be true of the recording.

## The city: an ad on a giant 3D billboard
The bigger of the two ads. One flight: the speaker's clip on a phone, then on a tower over a wet night city; they lean out of the screen; the lights fail; every window in town plays them; drones write the brand. Needs `reel cutout take1`.
```bash
reel do --as claude:director <<'EOF'
{"do":"add","id":"v1","track":"video","src":"take1","in":3.4,"start":0,"dur":15.2}
{"do":"add","id":"set","track":"graphics","fx":"billboard","text":"Brand Name","start":0,"dur":16.2}
{"do":"add","id":"lean","track":"graphics","fx":"billboard-lean","start":4.05,"dur":1.6}
{"do":"captions","src":"take1","fx":"caption-clean"}
EOF
```
- Beats, in this order: `billboard-light` (a word about light, day or starting), `billboard-lean` (the claim; give it 1.5 s), `billboard-layers` (making or building), `billboard-mac` (text is a wide screen recording), `billboard-ticker` (text is the prompt really used), `billboard-blackout` (a mistake or problem; the power dies 40% in), `billboard-city` (scale: every, all, everyone), `billboard-live` (text is a tall 9:16 recording), `billboard-end` (text is the last line; 2.5 s or more). Leave out any the speech does not call for.
- The rules of the factory apply: start a beat on its first word, never overlap beats, one uncut take, end the set about 1 s after the clip.

## Pictures
`"fx":"picture"` with `text` set to a file name puts a picture from the project's `images` folder on screen.

## Recipes
When the person names a recipe, or wants a reel like an earlier one, run `reel recipe use <name>` and follow what it prints on their clip. `reel recipe list` has the names. When they like a finished reel, offer to keep it: `reel recipe save <name>`.

## The word shot: what they say lands in metal behind them
The strongest single moment here. The speaker sits at a dark desk in a ray-traced 3D set; the word they say drops in behind their head in real metal as they say it, and the glass on the desk flies around them. It needs `reel cutout take1`, a tall reel and a seated or standing speaker.
```bash
reel bloodshot word --text REAL --src take1 --name real --quality draft
```
- It finds the word in the transcript, starts 0.8 s before it and runs 3.8 s (`--dur`). For a word that is not spoken give `--in` and `--at`. One word, up to 10 letters.
- `--metal gold|chrome|copper|red`, `--wall indigo|crimson|ember|slate`. Choose them for what the word means.
- A draft takes about 15 seconds. When the person likes it, make it again under the same name without `--quality draft`: about 2 minutes.
- It prints two edits that place the shot, with the speaker's own voice in it, and its sound. Cut the same seconds out of the plain clip. Do not caption the word that lands.
- Once or twice in a reel, on the word that matters most.

## Your own 3D scenes, and videos on top of videos
- `"fx":"plate"` with `text` set to a source name puts any imported video on the graphics track, see-through if the file is (`.webm` or ProRes 4444 with alpha). Place it with `x`, `y`, `size`, `scale` and `in`.
- If you write a scene in Blood for [Bloodshot](https://github.com/anomalyco/bloodshot), or have a Bloodshot `.json` project, `reel bloodshot <file> --name mine --dur 2.4` checks it, renders it and brings it in. It is see-through only if the scene leaves its background empty.

## Before you say it is done
After `reel render`, run `reel qa`. It looks for unsafe flashes, black or broken pictures, and sound that clips or cuts off.

## HyperFrames blocks
`"fx":"block:<name>"` installs and plays any block from the HyperFrames registry, fitted to the frame. Place it with `params` `x`, `y`, `scale`.
Blocks come with sample text, so use them only when the sample suits the video or the block has no text.

## Your own scene
For something no effect does: add a clip with `"fx":"custom"` first (it shows as being built), then send the scene.
```json
{"do":"scene","id":"hero","html":"<template><style>#root{position:absolute;inset:0}</style><div id=\"root\" data-composition-id=\"hero\" data-width=\"1080\" data-height=\"1920\">...</div><script>const tl=gsap.timeline({paused:true});/* tweens */window.__timelines[\"hero\"]=tl;</script></template>"}
```
Everything inside one `<template>`. Style the root by `#root`. No random numbers, clocks or endless repeats. Times inside a scene start at 0.
