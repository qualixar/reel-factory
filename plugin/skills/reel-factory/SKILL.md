---
name: reel-factory
description: Edit my video, make a reel, short or ad from my clip, change a reel, open Reel Factory. Live timeline with cuts, captions, 3D worlds, sound.
metadata:
  made-by: reel teach
---

# Qualixar Reel Factory

`reel` is a program on this Mac. Every edit you send shows on the person's timeline at once.

If your message says you are already editing in Reel Factory, you have the guide. Skip this page.

Use the `reel` command in your shell. The MCP tools of the same names do the same, for when you have no shell. If `reel` is not found, use `~/.local/bin/reel`.

1. **Read the guide first, every time:** `reel guide`. It has the edits, the effects, the 3D worlds and the person's own rules. Their rules win.
2. **Start or open the reel.** Ask for the clip if you do not have it. This makes the reel, brings in the clip as `take1`, hears the words, cuts the speaker out and opens it for the person to watch:
   ```sh
   reel start my-reel --clip "/path/to/clip.mov" --fps 60
   ```
   For a reel that exists, `reel start my-reel` opens it. `reel list` shows them all. Then run `reel state` in its folder.
3. **Who edits?** If they want several agents at once, stop here: they write one message in the app, tick the agents and press Send. Only they can do that. Otherwise edit it yourself with `reel do`, following the guide.
4. **Look before you say it is done.** Run `reel render --quality draft`, take pictures from the video and look at them: the face is clear, text is inside the frame, nothing private shows. Fix what is wrong.
5. Say where the file is. Never post it.
