//! The data: clips, edits (ops) and the checks every edit must pass.
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

pub const MAX_SECONDS: f64 = 600.0;
pub const MAX_TEXT: usize = 400;
pub const MAX_REQUEST: usize = 6000;
pub const MAX_SCENE_BYTES: usize = 200_000;
pub const HUMAN: &str = "you";
/// The editor itself: the first cut, and captions written again after a cut.
pub const EDITOR: &str = "reel";

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Track {
    Video,
    Graphics,
    Captions,
    Sound,
    Music,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Clip {
    #[serde(default)]
    pub id: String,
    pub track: Track,
    pub start: f64,
    pub dur: f64,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub text: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub fx: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub src: String,
    /// Where in the source file this clip begins, in seconds.
    #[serde(default, rename = "in")]
    pub from: f64,
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub params: Map<String, Value>,
    #[serde(default)]
    pub by: String,
    /// What it stays on when the cut changes. Worked out by the engine.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hold: Option<Hold>,
    /// The person changed this clip themselves, so agents at work on a request leave it alone.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub kept: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "on", rename_all = "lowercase")]
pub enum Hold {
    /// A moment in a source, such as the start of a word.
    Word { src: String, t: f64, clip: String },
    /// So many seconds after the last video clip ends: the one that was last then, `at`.
    End { after: f64, #[serde(default, skip_serializing_if = "Option::is_none")] at: Option<Last> },
    /// The whole film, and so many seconds more.
    Whole { tail: f64, #[serde(default, skip_serializing_if = "Option::is_none")] at: Option<Last> },
}

/// The very end of a video clip: its source, the second there, and the clip.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Last {
    pub src: String,
    pub t: f64,
    pub clip: String,
}

impl Clip {
    pub fn blank() -> Self {
        Self { id: String::new(), track: Track::Graphics, start: 0.0, dur: 0.0, text: String::new(), fx: String::new(), src: String::new(), from: 0.0, params: Map::new(), by: String::new(), hold: None, kept: false }
    }

    pub fn end(&self) -> f64 {
        self.start + self.dur
    }
    pub fn num(&self, key: &str, default: f64) -> f64 {
        self.params.get(key).and_then(Value::as_f64).filter(|n| n.is_finite()).unwrap_or(default)
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "do", rename_all = "lowercase")]
pub enum Op {
    Add {
        #[serde(flatten)]
        clip: Clip,
    },
    Set {
        id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        start: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        dur: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        text: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        fx: Option<String>,
        #[serde(default, rename = "in", skip_serializing_if = "Option::is_none")]
        from: Option<f64>,
        #[serde(default, skip_serializing_if = "Map::is_empty")]
        params: Map<String, Value>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        hold: Option<Hold>,
    },
    Remove {
        id: String,
    },
    /// Write the HTML of a custom scene. The clip shows as "being built" until this lands.
    Scene {
        id: String,
        html: String,
    },
    /// One plain sentence for the person watching.
    Say {
        text: String,
    },
    /// A request from the person. Agents read these with `reel wait`.
    Note {
        text: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        at: Option<f64>,
    },
    /// Take back an earlier edit. Without `seq`, the agent's own last edit.
    Undo {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        seq: Option<u64>,
    },
    /// Cut a source's transcript into caption clips that follow the video cuts.
    Captions {
        src: String,
        #[serde(default)]
        fx: String,
        #[serde(default)]
        max: usize,
    },
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Event {
    pub seq: u64,
    /// Milliseconds since 1970.
    pub t: u64,
    pub agent: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub role: String,
    /// The person asked this agent directly, so it may change clips others made.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub lead: bool,
    pub op: Op,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Word {
    pub w: String,
    pub s: f64,
    pub e: f64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Media {
    pub name: String,
    pub file: String,
    pub dur: f64,
    pub width: u32,
    pub height: u32,
    pub has_audio: bool,
    /// Frames in the filmstrip image, one per `strip_step` seconds.
    pub strip: u32,
    pub strip_step: f64,
    /// Loudness, 0 to 1, 25 per second.
    pub peaks: Vec<f32>,
    pub words: Vec<Word>,
    /// The speaker without the background, if `reel cutout` has run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cutout: Option<Cutout>,
    /// How this source was made, if Reel Factory made it: `word REAL, metal gold, wall indigo`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub made: String,
}

/// A see-through video of the speaker, cropped to where they are. All places are parts of the source picture.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Cutout {
    pub file: String,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    /// Where the face is: seconds, x, y, width, height.
    pub faces: Vec<[f64; 5]>,
    /// How near each part is, white nearest, cropped like `file`. Without it, sets guess from the light.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub depth: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Project {
    pub title: String,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
}

impl Default for Project {
    fn default() -> Self {
        Self { title: "untitled".into(), width: 1080, height: 1920, fps: 30 }
    }
}

const CLIP_KEYS: &[&str] = &["do", "id", "track", "start", "dur", "text", "fx", "src", "in", "params"];

fn known_keys(kind: &str) -> Option<&'static [&'static str]> {
    Some(match kind {
        "add" => CLIP_KEYS,
        "set" => &["do", "id", "start", "dur", "text", "fx", "in", "params"],
        "remove" => &["do", "id"],
        "scene" => &["do", "id", "html"],
        "say" => &["do", "text"],
        "note" => &["do", "text", "at"],
        "undo" => &["do", "seq"],
        "captions" => &["do", "src", "fx", "max"],
        _ => return None,
    })
}

/// Read edits as agents write them: one JSON object per line, or a JSON array.
pub fn parse_ops(text: &str) -> Result<Vec<Op>, String> {
    let text = text.trim();
    let values: Vec<Value> = if text.starts_with('[') {
        serde_json::from_str(text).map_err(|e| format!("not valid JSON: {e}"))?
    } else {
        let lines = text.lines().enumerate().filter(|(_, l)| !l.trim().is_empty());
        lines.map(|(i, l)| serde_json::from_str(l).map_err(|e| format!("line {}: not valid JSON: {e}", i + 1))).collect::<Result<_, _>>()?
    };
    values.into_iter().enumerate().map(|(i, v)| parse_op(v).map_err(|e| format!("edit {}: {e}. Nothing was changed.", i + 1))).collect()
}

fn parse_op(v: Value) -> Result<Op, String> {
    let kind = v.get("do").and_then(Value::as_str).unwrap_or("").to_string();
    let keys = known_keys(&kind).ok_or("\"do\" must be add, set, remove, scene, say, note, undo or captions")?;
    if let Some(bad) = v.as_object().and_then(|o| o.keys().find(|k| !keys.contains(&k.as_str()))) {
        return Err(format!("{kind} has no field {bad:?}; effect settings go inside \"params\""));
    }
    serde_json::from_value(v).map_err(|e| e.to_string())
}

pub fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 48
        && id.starts_with(|c: char| c.is_ascii_lowercase())
        && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

pub fn valid_agent(name: &str) -> bool {
    !name.is_empty() && name.len() <= 24 && name.chars().all(|c| c.is_ascii_alphanumeric() || " -_.".contains(c))
}

fn check_time(clip: &Clip) -> Result<(), String> {
    let all = [clip.start, clip.dur, clip.from];
    if all.iter().any(|n| !n.is_finite()) {
        return Err("start, dur and in must be numbers".into());
    }
    if clip.start < 0.0 || clip.from < 0.0 {
        return Err("start and in cannot be negative".into());
    }
    if clip.dur < 0.04 {
        return Err("dur must be at least 0.04 seconds".into());
    }
    if clip.end() > MAX_SECONDS {
        return Err(format!("clip ends at {:.1}s, the limit is {MAX_SECONDS}s", clip.end()));
    }
    Ok(())
}

/// Everything a clip must satisfy on its own, whoever wrote it.
pub fn check_clip(clip: &Clip, media: &[Media]) -> Result<(), String> {
    if !valid_id(&clip.id) {
        return Err(format!("bad id {:?}: use a-z, 0-9 and -, starting with a letter", clip.id));
    }
    check_time(clip)?;
    if clip.text.chars().count() > MAX_TEXT {
        return Err(format!("text is longer than {MAX_TEXT} characters"));
    }
    match clip.track {
        Track::Video => check_source(clip, media),
        Track::Sound | Track::Music if clip.src.is_empty() => Err("sound needs src, see `reel fx sound`".into()),
        Track::Sound | Track::Music if crate::fx::sound(&clip.src).is_some() => Ok(()),
        Track::Sound | Track::Music => check_source(clip, media),
        Track::Graphics | Track::Captions => crate::fx::check(clip, media),
    }
}

fn check_source(clip: &Clip, media: &[Media]) -> Result<(), String> {
    let Some(m) = media.iter().find(|m| m.name == clip.src) else {
        let names: Vec<_> = media.iter().map(|m| m.name.as_str()).collect();
        return Err(format!("no source {:?}. Sources: {}", clip.src, names.join(", ")));
    };
    if clip.from + clip.dur > m.dur + 0.05 {
        return Err(format!("{} is {:.2}s long, this clip needs up to {:.2}s", m.name, m.dur, clip.from + clip.dur));
    }
    Ok(())
}
