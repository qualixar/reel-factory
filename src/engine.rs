//! The append-only log and the state folded from it.
use crate::{captions, hold, model::*};
use serde::Serialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Write,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct State {
    pub project: Project,
    pub clips: BTreeMap<String, Clip>,
    pub scenes: BTreeMap<String, String>,
    /// Clips whose moment was cut out. They come back if it does.
    pub parked: BTreeMap<String, Clip>,
}

impl State {
    pub fn duration(&self) -> f64 {
        self.clips.values().map(Clip::end).fold(0.0, f64::max)
    }

    fn find(&self, id: &str) -> Option<&Clip> {
        self.clips.get(id).or_else(|| self.parked.get(id))
    }

    fn cut(&self) -> Vec<&Clip> {
        self.clips.values().filter(|c| c.track == Track::Video).collect()
    }

    /// Apply one edit, then put everything back on its moment. Fails without changing anything.
    fn apply(&mut self, agent: &str, lead: bool, op: &Op, media: &[Media]) -> Result<(), String> {
        self.change(agent, lead, op, media)?;
        if matches!(op, Op::Add { .. } | Op::Set { .. } | Op::Remove { .. }) {
            hold::reflow(self, media);
        }
        Ok(())
    }

    fn change(&mut self, agent: &str, lead: bool, op: &Op, media: &[Media]) -> Result<(), String> {
        match op {
            Op::Add { clip } => self.add(agent, clip, media),
            Op::Set { id, .. } => {
                let next = self.changed(agent, lead, id, op)?;
                check_clip(&next, media)?;
                self.parked.remove(id);
                self.clips.insert(id.clone(), next);
                Ok(())
            }
            Op::Remove { id } => {
                self.owned(agent, lead, id)?;
                self.clips.remove(id);
                self.parked.remove(id);
                self.scenes.remove(id);
                Ok(())
            }
            Op::Scene { id, html } => {
                let clip = self.owned(agent, lead, id)?;
                if clip.fx != "custom" {
                    return Err(format!("{id} uses fx {:?}; only fx \"custom\" takes a scene", clip.fx));
                }
                crate::compile::check_scene(id, html)?;
                self.scenes.insert(id.clone(), html.clone());
                Ok(())
            }
            Op::Say { text } | Op::Note { text, .. } if text.trim().is_empty() => Err("text is empty".into()),
            Op::Say { text } if text.chars().count() > MAX_TEXT => Err(format!("text is longer than {MAX_TEXT} characters")),
            Op::Note { text, .. } if text.chars().count() > MAX_REQUEST => Err(format!("the request is longer than {MAX_REQUEST} characters")),
            Op::Say { .. } | Op::Note { .. } | Op::Undo { .. } | Op::Captions { .. } => Ok(()),
        }
    }

    fn add(&mut self, agent: &str, clip: &Clip, media: &[Media]) -> Result<(), String> {
        if self.find(&clip.id).is_some() {
            return Err(format!("{} already exists; use set", clip.id));
        }
        let clip = Clip { by: agent.to_string(), ..clip.clone() };
        check_clip(&clip, media)?;
        self.clips.insert(clip.id.clone(), clip);
        Ok(())
    }

    fn owned(&self, agent: &str, lead: bool, id: &str) -> Result<&Clip, String> {
        let clip = self.find(id).ok_or_else(|| format!("no clip {id:?}"))?;
        if agent != HUMAN && !lead && clip.by != agent {
            return Err(format!("{id} belongs to {}; change your own clips only", clip.by));
        }
        Ok(clip)
    }

    fn changed(&self, agent: &str, lead: bool, id: &str, op: &Op) -> Result<Clip, String> {
        let mut c = self.owned(agent, lead, id)?.clone();
        if let Op::Set { start, dur, text, fx, from, params, hold, .. } = op {
            if start.is_some() || dur.is_some() || hold.is_some() {
                c.hold = hold.clone();
            }
            c.kept = agent == HUMAN || c.kept && !lead;
            c.start = start.unwrap_or(c.start);
            c.dur = dur.unwrap_or(c.dur);
            c.from = from.unwrap_or(c.from);
            c.text = text.clone().unwrap_or(c.text);
            c.fx = fx.clone().unwrap_or(c.fx);
            c.params.extend(params.clone());
        }
        Ok(c)
    }
}

/// Rebuild the project from the log, leaving out edits that were undone.
pub fn fold(project: &Project, events: &[Event], media: &[Media]) -> State {
    let undone: BTreeSet<u64> = events.iter().filter_map(|e| if let Op::Undo { seq } = e.op { seq } else { None }).collect();
    let mut state = State { project: project.clone(), ..State::default() };
    for e in events.iter().filter(|e| !undone.contains(&e.seq)) {
        // An edit to a clip whose `add` was undone no longer applies; that is expected.
        let _ = state.apply(&e.agent, e.lead, &e.op, media);
    }
    state
}

/// Who is sending edits, and what they may touch.
pub struct Grant<'a> {
    pub agent: &'a str,
    pub role: &'a str,
    /// The person put this agent alone in charge, so it may change any clip.
    pub lead: bool,
    /// The tracks this agent owns in the current request. `None`: no request, so its own clips only.
    pub tracks: Option<&'a [Track]>,
    /// The last edit it has been shown.
    pub seen: Option<u64>,
}

impl Grant<'_> {
    fn allows(&self, op: &Op, state: &State) -> Result<(), String> {
        let Some(mine) = self.tracks else { return Ok(()) };
        let clip = match op {
            Op::Set { id, .. } | Op::Remove { id } | Op::Scene { id, .. } => state.find(id),
            _ => None,
        };
        let track = match op {
            Op::Add { clip } => Some(clip.track),
            Op::Captions { .. } => Some(Track::Captions),
            _ => clip.map(|c| c.track),
        };
        if let Some(t) = track.filter(|t| !mine.contains(t)) {
            let name = |t: &Track| format!("{t:?}").to_lowercase();
            return Err(format!("{} is not your part of this request. Yours: {}", name(&t), mine.iter().map(name).collect::<Vec<_>>().join(", ")));
        }
        match clip.filter(|c| c.kept && !self.lead) {
            Some(c) => Err(format!("the person changed {} themselves; leave it as it is", c.id)),
            None => Ok(()),
        }
    }
}

/// Note what a new or moved clip holds on to.
fn held(agent: &str, op: Op, seen: &State, now: &State) -> Op {
    match op {
        Op::Add { mut clip } if clip.track != Track::Captions || !clip.params.contains_key("auto") => {
            clip.hold = hold::of(seen, &clip);
            Op::Add { clip }
        }
        Op::Set { id, start, dur, text, fx, from, params, hold: _ } if start.is_some() || dur.is_some() || agent == HUMAN => {
            let hold = now.find(&id).and_then(|c| hold::of(if start.is_some() { seen } else { now }, &Clip { start: start.unwrap_or(c.start), dur: dur.unwrap_or(c.dur), ..c.clone() }));
            Op::Set { id, start, dur, text, fx, from, params, hold }
        }
        other => other,
    }
}

pub struct Engine {
    pub dir: PathBuf,
    pub project: Project,
    pub media: Vec<Media>,
    pub events: Vec<Event>,
    pub state: State,
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

impl Engine {
    pub fn create(dir: &Path, project: Project) -> Result<Self, String> {
        let file = dir.join("reel.json");
        if file.exists() {
            return Err(format!("{} already has a project", dir.display()));
        }
        for d in ["media", "scenes", "compositions", "renders", ".reel"] {
            fs::create_dir_all(dir.join(d)).map_err(|e| format!("cannot create {d}: {e}"))?;
        }
        write_atomic(&file, &to_json(&project)?)?;
        Self::open(dir)
    }

    /// Open to edit. Only one program at a time may do this; see `lock`.
    pub fn open(dir: &Path) -> Result<Self, String> {
        Self::load(dir, true)
    }

    /// Open to read. Never changes a file.
    pub fn look(dir: &Path) -> Result<Self, String> {
        Self::load(dir, false)
    }

    fn load(dir: &Path, mend: bool) -> Result<Self, String> {
        let read = |n: &str| fs::read_to_string(dir.join(n));
        let text = read("reel.json").map_err(|_| format!("no project in {} (run `reel new`)", dir.display()))?;
        let project: Project = serde_json::from_str(&text).map_err(|e| format!("reel.json: {e}"))?;
        let media: Vec<Media> = match read("media/media.json") {
            Ok(t) => serde_json::from_str(&t).map_err(|e| format!("media.json: {e}"))?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => vec![],
            Err(e) => return Err(format!("media.json: {e}")),
        };
        let events = read_log(&dir.join("edits.jsonl"), mend)?;
        let state = fold(&project, &events, &media);
        Ok(Self { dir: dir.into(), project, media, events, state })
    }

    /// Check a whole batch, then log it. If any edit is wrong, none are kept.
    pub fn submit(&mut self, agent: &str, role: &str, ops: Vec<Op>) -> Result<Vec<Event>, String> {
        self.submit_as(agent, role, false, ops)
    }

    /// `lead`: the person put this agent alone in charge, so it may change any clip.
    pub fn submit_as(&mut self, agent: &str, role: &str, lead: bool, ops: Vec<Op>) -> Result<Vec<Event>, String> {
        self.submit_with(&Grant { agent, role, lead, tracks: None, seen: None }, ops)
    }

    pub fn submit_with(&mut self, g: &Grant, ops: Vec<Op>) -> Result<Vec<Event>, String> {
        let (agent, role) = (g.agent, g.role);
        if !valid_agent(agent) || (!role.is_empty() && !valid_agent(role)) {
            return Err("agent and role take letters, numbers, spaces, - _ .".into());
        }
        if ops.is_empty() {
            return Err("no edits".into());
        }
        let mut state = self.state.clone();
        let seen = self.as_seen(g.seen);
        let mut events = Vec::with_capacity(ops.len());
        for (i, op) in ops.into_iter().enumerate() {
            let fail = |e: String| format!("edit {}: {e}. Nothing was changed.", i + 1);
            g.allows(&op, &state).map_err(fail)?;
            let own_captions = matches!(op, Op::Captions { .. });
            let lead = g.lead || g.tracks.is_some() || own_captions;
            for op in self.expand(agent, op, &state, &events).map_err(fail)? {
                let op = held(agent, op, seen.as_ref().unwrap_or(&state), &state);
                let event = Event { seq: self.next_seq(&events), t: now_ms(), agent: agent.into(), role: role.into(), lead, op };
                if matches!(event.op, Op::Undo { .. }) {
                    events.push(event);
                    let all: Vec<Event> = self.events.iter().chain(&events).cloned().collect();
                    state = fold(&self.project, &all, &self.media);
                } else {
                    state.apply(agent, lead, &event.op, &self.media).map_err(fail)?;
                    events.push(event);
                }
            }
        }
        if state.cut() != self.state.cut() {
            // Captions written from the transcript are written again, so they always match the cut.
            let (mut next, mut more) = (state.clone(), vec![]);
            for op in captions::again(&state, &self.media) {
                next.apply(EDITOR, true, &op, &self.media)?;
                more.push(op);
            }
            let words = |s: &State| -> Vec<Clip> { s.clips.values().filter(|c| c.track == Track::Captions).map(|c| Clip { by: String::new(), ..c.clone() }).collect() };
            if words(&next) != words(&state) {
                for op in more {
                    events.push(Event { seq: self.next_seq(&events), t: now_ms(), agent: EDITOR.into(), role: String::new(), lead: true, op });
                }
                state = next;
            }
        }
        append_log(&self.dir.join("edits.jsonl"), &events)?;
        self.events.extend(events.iter().cloned());
        self.state = state;
        Ok(events)
    }

    /// The timeline as it was at edit `seq`, if the cut has changed since. Times an agent sends are about that one.
    fn as_seen(&self, seq: Option<u64>) -> Option<State> {
        let seq = seq?;
        let last = self.events.last()?.seq;
        if seq >= last {
            return None;
        }
        let upto: Vec<Event> = self.events.iter().filter(|e| e.seq <= seq).cloned().collect();
        let then = fold(&self.project, &upto, &self.media);
        (!then.cut().is_empty() && then.cut() != self.state.cut()).then_some(then)
    }

    fn next_seq(&self, pending: &[Event]) -> u64 {
        pending.last().or(self.events.last()).map_or(1, |e| e.seq + 1)
    }

    /// Turn shorthand edits into the exact edits that get logged.
    fn expand(&self, agent: &str, op: Op, state: &State, pending: &[Event]) -> Result<Vec<Op>, String> {
        match op {
            Op::Captions { src, fx, max } => captions::from_transcript(&src, &fx, max, state, &self.media),
            // Only the engine says what a clip holds on to, or that the person changed it.
            Op::Add { clip } if clip.hold.is_some() || clip.kept => Ok(vec![Op::Add { clip: Clip { hold: None, kept: false, ..clip } }]),
            Op::Undo { seq } => Ok(vec![Op::Undo { seq: Some(self.undo_target(agent, seq, pending)?) }]),
            Op::Add { mut clip } if clip.id.is_empty() => {
                clip.id = format!("c{}", self.next_seq(pending));
                Ok(vec![Op::Add { clip }])
            }
            other => Ok(vec![other]),
        }
    }

    fn undo_target(&self, agent: &str, seq: Option<u64>, pending: &[Event]) -> Result<u64, String> {
        let all: Vec<&Event> = self.events.iter().chain(pending).collect();
        let undone: BTreeSet<u64> = all.iter().filter_map(|e| if let Op::Undo { seq } = e.op { seq } else { None }).collect();
        let edits = |e: &&&Event| {
            matches!(e.op, Op::Add { .. } | Op::Set { .. } | Op::Remove { .. } | Op::Scene { .. })
                && !undone.contains(&e.seq)
                && (agent == HUMAN && seq.is_some() || e.agent == agent)
        };
        let found = match seq {
            Some(s) => all.iter().filter(edits).find(|e| e.seq == s),
            None => all.iter().filter(edits).next_back(),
        };
        found.map(|e| e.seq).ok_or_else(|| "nothing of yours to undo".into())
    }

    /// The sources and every clip, as an agent reads them.
    pub fn describe(&self) -> String {
        let line = |c: &Clip| {
            let mut c = c.clone();
            // Bookkeeping that an agent cannot use.
            c.hold = None;
            for k in ["words", "auto", "max"] { c.params.remove(k); }
            serde_json::to_string(&c).unwrap_or_default()
        };
        let mut clips: Vec<&Clip> = self.state.clips.values().collect();
        clips.sort_by(|a, b| a.track.cmp(&b.track).then(a.start.total_cmp(&b.start)));
        let sources: Vec<String> = self.media.iter().map(|m| format!("{} {:.2}s{}", m.name, m.dur, if m.cutout.is_some() { " (speaker cut out)" } else { "" })).collect();
        let mut out = format!("sources: {}\nlength: {:.2}s\n{}", sources.join(", "), self.state.duration(), clips.iter().map(|c| line(c)).collect::<Vec<_>>().join("\n"));
        if !self.state.parked.is_empty() {
            out += &format!("\nhidden, because the words under them were cut out: {}", self.state.parked.keys().cloned().collect::<Vec<_>>().join(", "));
        }
        out
    }

    pub fn save_media(&self) -> Result<(), String> {
        write_atomic(&self.dir.join("media/media.json"), &to_json(&self.media)?)
    }

    pub fn notes_after(&self, seq: u64) -> Vec<Event> {
        self.events.iter().filter(|e| e.seq > seq && matches!(e.op, Op::Note { .. })).cloned().collect()
    }
}

fn to_json<T: Serialize>(v: &T) -> Result<String, String> {
    serde_json::to_string_pretty(v).map_err(|e| e.to_string())
}

pub fn write_atomic(path: &Path, text: &str) -> Result<(), String> {
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, text).and_then(|_| fs::rename(&tmp, path)).map_err(|e| format!("cannot write {}: {e}", path.display()))
}

/// Hold this project for one program, until the returned file is dropped.
pub fn lock(dir: &Path) -> Result<fs::File, String> {
    let path = dir.join(".reel/lock");
    fs::create_dir_all(dir.join(".reel")).map_err(|e| format!("project folder: {e}"))?;
    let f = fs::OpenOptions::new().create(true).truncate(false).write(true).open(&path).map_err(|e| format!("project lock: {e}"))?;
    f.try_lock().map_err(|_| format!("{} is already open in another Reel Factory", dir.display()))?;
    Ok(f)
}

/// Read the log: one batch of edits on each line. A half-written last line (a crash mid-write) is left out,
/// and cut off when `mend`. Anything else unreadable is an error, never an empty history.
fn read_log(path: &Path, mend: bool) -> Result<Vec<Event>, String> {
    let bytes = match fs::read(path) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
        Err(e) => return Err(format!("cannot read edits.jsonl: {e}")),
    };
    let whole = bytes.iter().rposition(|b| *b == b'\n').map_or(0, |i| i + 1);
    if whole < bytes.len() && mend {
        fs::OpenOptions::new().write(true).open(path).and_then(|f| f.set_len(whole as u64)).map_err(|e| format!("cannot mend edits.jsonl: {e}"))?;
    }
    let text = std::str::from_utf8(&bytes[..whole]).map_err(|e| format!("edits.jsonl is damaged: {e}"))?;
    let mut out = vec![];
    for (i, line) in text.lines().enumerate().filter(|(_, l)| !l.trim().is_empty()) {
        let bad = |e: serde_json::Error| format!("edits.jsonl line {}: {e}", i + 1);
        if line.starts_with('[') { out.extend(serde_json::from_str::<Vec<Event>>(line).map_err(bad)?) } else { out.push(serde_json::from_str(line).map_err(bad)?) }
    }
    Ok(out)
}

/// Add a batch as one line, so a crash keeps all of it or none of it.
fn append_log(path: &Path, events: &[Event]) -> Result<(), String> {
    let mut text = match events {
        [one] => serde_json::to_string(one),
        many => serde_json::to_string(many),
    }.map_err(|e| e.to_string())?;
    text.push('\n');
    let mut f = fs::OpenOptions::new().create(true).append(true).open(path).map_err(|e| format!("cannot open the log: {e}"))?;
    let before = f.metadata().map_err(|e| e.to_string())?.len();
    f.write_all(text.as_bytes()).and_then(|_| f.sync_data()).map_err(|e| {
        let _ = f.set_len(before);
        format!("cannot write the log: {e}")
    })
}
