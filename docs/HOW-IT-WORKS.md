# How Reel Factory works

Status: version 0.1, built and tested on one Mac.

## One app
- `reel` opens the app in the browser. There is one program, on `http://127.0.0.1:4600`. If another program has that port, it moves to 4610, 4620 and so on.
- Every reel is a page in it: `/p/<name>/`. The first page lists them, with memory in use and a Quit button.
- It uses two ports, always two. The editor is on the first. The film is on the second, because scenes are code that an agent wrote, and a separate address stops them from reaching the controls.
- A reel closes after 10 minutes with no tab, no agent, no import and no export. The app quits after 30 minutes with nothing open. Every edit is on disk before it is shown, so closing loses nothing.
- `reel status` shows what is open. `reel quit` stops everything, agents included. After a crash, the next start ends any agent that was left behind.

## Who does what
Three jobs: cuts (with captions), graphics, sound (with music). In one request a job has one owner.
1. A setting says what an agent MAY do: any job, or only one of the three. It cannot create a clash.
2. All possible splits are compared, 27 at most. First, everyone you ticked gets work if possible. Then the film that is done soonest wins, counted in steps of 15 seconds so the split does not flip. Then taste: Claude for graphics, Antigravity for cuts, Codex for sound.
3. Times are the middle of the last five runs on this computer with the same agent, model, effort and jobs. Until there are any, rough guesses.
4. The split is shown before you send. So is a job that nobody you ticked may do.
5. Each agent gets a ticket for its own tracks. The editor refuses everything else it sends, whatever name it uses. The ticket ends when its run ends.
6. An agent that fails, goes silent for five minutes or adds nothing loses its ticket first, then is stopped, and only then does the next agent get the job. Nobody gets the same job twice.
7. A change to a finished film goes to one agent that may do all of it.
8. What you change by hand stays. Agents working side by side cannot touch it. An agent working alone on your request can.

## Everything stays on its word
- On Send, the editor itself puts a first cut and captions on the timeline. Nobody waits for them.
- Each graphic and sound remembers the moment of the clip it was placed on. When the cut changes, it moves with that moment. If the moment is cut out, it is hidden, and comes back if the moment does.
- An agent's times are read against the timeline it was last shown, so a cut made meanwhile does not put its work in the wrong place.
- Captions are written again after each cut. Captions you edited are kept.

## What an agent knows
- `reel teach` installs a small plugin in Claude Code, Codex and Antigravity, through each one's own program: one skill and the MCP tools. Hermes, or an agent whose program refuses, gets the skill alone. Never both, because both would be listed and paid for. `reel teach off` takes it back. A skill file you changed is left alone.
- Agents list every skill in every chat and cut long descriptions, some to about 60 characters. So ours is under 160, says what it is for in the first words, and only points at `reel guide`. A test holds it there, and holds the nine MCP tools under 2,200 characters.
- `reel guide` prints how to edit here, then your own rules from `~/.reel/rules.md`. Agents started from the app get the same text. A rules file that cannot be read stops the request with the reason.
- Any `reel` command an agent runs starts the app if it is closed, and opens the reel in it.

## The record
`edits.jsonl` is the truth: one batch on each line, written and flushed before anybody sees it. A crash keeps all of a batch or none of it. A damaged file is an error, never an empty film. One program at a time may write to a project.

## Who may ask
- The page opens only in a browser let in by `reel`, which is remembered.
- A command in the project folder can edit under its own name. It cannot pass as you, change settings or start agents.
- Films have an address that cannot be guessed.
- Limit: programs running under your own user can read your files. Tickets stop mistakes and confused agents. They are not a wall against hostile software on your own account.
