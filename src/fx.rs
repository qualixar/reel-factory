//! Built-in effects: what they are called, what they need, and the HTML each one starts from.
//! Motion lives in `assets/fx/fx.js`. HyperFrames blocks are used as `block:<name>`.
use crate::{compile::esc, model::*};
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

#[derive(Serialize, Clone, Copy, Debug)]
pub struct Fx {
    pub name: &'static str,
    pub about: &'static str,
    /// Settings accepted in `params`, for the agent and the inspector.
    pub params: &'static str,
    pub captions: bool,
    pub needs_text: bool,
    /// Default ease, drawn in the motion panel.
    pub ease: [f32; 4],
}

const OUT: [f32; 4] = [0.16, 1.0, 0.3, 1.0];
const BACK: [f32; 4] = [0.34, 1.56, 0.64, 1.0];
const INOUT: [f32; 4] = [0.65, 0.0, 0.35, 1.0];

const fn g(name: &'static str, about: &'static str, params: &'static str, needs_text: bool, ease: [f32; 4]) -> Fx {
    Fx { name, about, params, captions: false, needs_text, ease }
}
const fn c(name: &'static str, about: &'static str, ease: [f32; 4]) -> Fx {
    Fx { name, about, params: "y, size, color", captions: true, needs_text: true, ease }
}

/// The 3D film sets, and the beats whose text is the source their screen plays.
pub const SETS: &[&str] = &["factory", "billboard", "worlds"];
pub const SCREENS: &[&str] = &["factory-mac", "billboard-mac", "billboard-live", "worlds-mac", "worlds-screen", "worlds-show"];

pub const PICTURES: &[&str] = &["png", "jpg", "jpeg", "webp"];

/// A plain file name of a picture, never a path.
fn is_picture(name: &str) -> bool {
    !name.starts_with('.') && !name.contains(['/', '\\']) && name.rsplit_once('.').is_some_and(|(_, e)| PICTURES.contains(&e.to_lowercase().as_str()))
}

pub const ALL: &[Fx] = &[
    g("title-rise", "Big title, words rise out of a line", "y, size, color, align", true, OUT),
    g("marker", "Words with a marker stroke drawn behind them", "y, size, color", true, INOUT),
    g("pill", "Small label with a dot that pops in", "x (its middle), y, color", true, BACK),
    g("terminal", "Terminal window that types; split lines with |", "y", true, OUT),
    g("stamp", "Ink stamp slams down and shakes", "x (its middle), y, size, color, rotate", true, BACK),
    g("rec-frame", "Camera viewfinder corners and a red REC dot", "", false, OUT),
    g("filmstrip", "Row of real frames from a source slides past; text is the source name", "y", true, INOUT),
    g("picture", "A picture from the images folder, on a card that swings in; text is the file name", "x (its middle), y, size (width), rotate", true, OUT),
    g("plate", "3D transparent plate or B-roll video layer (Bloodshot MetalRT WebM/MP4); text is the source name", "x (its middle), y, size (width), in (source second), scale, rotate", true, OUT),
    g("counter", "Number counts up; text is the label", "from, to, y, prefix, suffix", true, OUT),
    g("checklist", "Lines tick off one by one; split lines with |", "y", true, BACK),
    g("arrow", "Hand-drawn arrow with a label", "x (its middle), y, rotate, color", true, INOUT),
    g("wipe", "Coloured bars sweep across to hide a cut", "color", false, INOUT),
    g("end-card", "Closing card; split title and line with |", "color", true, OUT),
    g("factory", "3D film set: robot arms build the video on a Mac's keys. Spans the whole film; text is the brand. Needs `reel cutout`", "", true, INOUT),
    g("factory-light", "Factory beat: the room is taken away and daylight comes on", "", false, INOUT),
    g("factory-build", "Factory beat: the arms build the real timeline out of bricks", "", false, INOUT),
    g("factory-mac", "Factory beat: pull up to show it all stands on a Mac; text is the source its screen plays", "in (source second)", true, INOUT),
    g("factory-prompt", "Factory beat: the prompt types onto glass; text is the real prompt", "", true, OUT),
    g("factory-mistake", "Factory beat: a clip is dropped, then put right", "", false, INOUT),
    g("factory-clips", "Factory beat: pictures from the take circle the speaker", "", false, INOUT),
    g("factory-screen", "Factory beat: fly along the Mac's live screen", "", false, INOUT),
    g("factory-end", "Factory beat: wide closing shot; text is the last line", "", true, OUT),
    g("worlds", "3D film set: the speaker's own face in a new world on every phrase. Spans the whole film; text is the brand. Needs `reel cutout`", "", true, INOUT),
    g("worlds-bricks", "Worlds beat: the face as a wall of clips turns over into the real one. The opening", "label (hook, *word* in gold); stay: keep it in bricks", false, INOUT),
    g("worlds-razor", "Worlds beat: three cursors cut the picture; the pieces turn over", "label", false, OUT),
    g("worlds-sun", "Worlds beat: posters in changing prints; text is the word, split over two lines", "label", true, OUT),
    g("worlds-dots", "Worlds beat: the head as points of light, seen from the side", "label", false, INOUT),
    g("worlds-mac", "Worlds beat: out of the screen to the Mac; text is a wide recording", "in, label", true, INOUT),
    g("worlds-prompt", "Worlds beat: the face written in letters; text is the real prompt", "label", true, OUT),
    g("worlds-mistake", "Worlds beat: the picture breaks and falls to pieces", "label", false, OUT),
    g("worlds-tunnel", "Worlds beat: a tunnel of every clip, then a kaleidoscope", "label", false, INOUT),
    g("worlds-screen", "Worlds beat: dive into a recording on the Mac; text is that source", "in, x, y (0 to 1 on the recording), far (20 to 60), label", true, OUT),
    g("worlds-show", "Worlds beat: the next place in a recording; use as many as needed", "in; x, y, w: the part of the recording to show, 0 to 1; dx, dy, in2, at: where it snaps to, and when; or stops: [[seconds, x, y, w], ...] to crash into one place after another and hold, 1 s or more each; tall for a page or phone; word: one giant word behind the speaker, who stands behind the recording (use in place of label); hands; label", true, OUT),
    g("worlds-layers", "Worlds beat: one plain clip pulled apart in depth into every look, then shut again", "at and shut (seconds, when it opens and closes), label", false, INOUT),
    g("worlds-lanes", "Worlds beat: the timeline as a road; every edit drops and lands on its track", "label", false, INOUT),
    g("worlds-feed", "Worlds beat: a wall of phones, each playing the speaker in another look", "label", false, INOUT),
    g("worlds-repos", "Worlds beat: names slam in one by one; text is up to 7 of them as owner/name, with commas", "label", true, OUT),
    g("worlds-card", "Worlds beat: a prompt or command to copy, held so it can be read; text is the words. Give it 3 s or more", "at (when Copy is pressed), label", true, OUT),
    g("worlds-end", "Worlds beat: back into bricks with the brand, so the film loops; text is the last line, and after a | a smaller one", "", true, OUT),
    g("billboard", "3D film set: the speaker's clip takes over a night city from a giant 3D billboard. Spans the whole film; text is the brand. Needs `reel cutout`", "", true, INOUT),
    g("billboard-light", "City beat: the screen floods the street with daylight", "", false, INOUT),
    g("billboard-lean", "City beat: the speaker leans out of the billboard over the street", "", false, OUT),
    g("billboard-layers", "City beat: the film's own timeline flies out as giant glowing bars", "", false, OUT),
    g("billboard-mac", "City beat: a second tower lights up with a screen; text is the source it plays", "in (source second)", true, OUT),
    g("billboard-ticker", "City beat: the prompt runs round the tower as news tickers; text is the real prompt", "", true, OUT),
    g("billboard-blackout", "City beat: the whole city loses power, then reboots", "", false, INOUT),
    g("billboard-city", "City beat: every window in every building becomes the speaker's clips", "", false, INOUT),
    g("billboard-live", "City beat: fly back to the billboard, now playing a tall recording of the work; text is that source", "in (source second)", true, INOUT),
    g("billboard-end", "City beat: drones write the brand in the sky; text is the last line", "", true, OUT),
    g("custom", "Your own scene, sent with the scene edit", "", false, OUT),
    c("caption-pop", "Three words at a time, the spoken word lights up", BACK),
    c("caption-clean", "Plain bright words, the spoken word turns gold; for 3D sets and rich pictures", OUT),
    c("caption-box", "Spoken word sits in a coloured box", OUT),
    c("caption-line", "Quiet full line near the bottom", OUT),
];

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Sound {
    pub name: String,
    pub dur: f64,
    pub author: String,
    pub licence: String,
    pub source: String,
}

pub fn sounds() -> &'static [Sound] {
    static S: OnceLock<Vec<Sound>> = OnceLock::new();
    S.get_or_init(|| serde_json::from_str(include_str!("../assets/sfx/sfx.json")).expect("bundled sound list is valid"))
}

pub fn sound(name: &str) -> Option<&'static Sound> {
    sounds().iter().find(|s| s.name == name)
}

pub fn find(name: &str) -> Option<&'static Fx> {
    ALL.iter().find(|f| f.name == name)
}

/// The block name in `block:<name>`, if it is a safe one.
pub fn block(fx: &str) -> Option<&str> {
    fx.strip_prefix("block:").filter(|n| valid_id(n) || n.chars().next().is_some_and(|c| c.is_ascii_digit()) && valid_id(&format!("a{n}")))
}

/// Part of a 3D film set: drawn by the set, not by itself.
pub fn of_set(fx: &str) -> bool {
    SETS.iter().any(|s| fx == *s || fx.strip_prefix(s).is_some_and(|r| r.starts_with('-')))
}

pub fn check(clip: &Clip, media: &[Media]) -> Result<(), String> {
    if SETS.contains(&clip.fx.as_str()) && !media.iter().any(|m| m.cutout.is_some()) {
        return Err("the speaker is not cut out yet: run `reel cutout <source>`".into());
    }
    if SCREENS.contains(&clip.fx.as_str()) && !media.iter().any(|m| m.name == clip.text && m.width > 0) {
        return Err(format!("{} text must be the name of a video source, got {:?}", clip.fx, clip.text));
    }
    if clip.track == Track::Graphics && block(&clip.fx).is_some() {
        return Ok(());
    }
    let want_captions = clip.track == Track::Captions;
    let Some(f) = find(&clip.fx).filter(|f| f.captions == want_captions) else {
        let names: Vec<_> = ALL.iter().filter(|f| f.captions == want_captions).map(|f| f.name).collect();
        return Err(format!("no effect {:?} for this track. Use: {}, or block:<name> on graphics", clip.fx, names.join(", ")));
    };
    if f.name == "picture" && !is_picture(&clip.text) {
        return Err(format!("picture text must be a file name in the images folder ({}), got {:?}", PICTURES.join(", "), clip.text));
    }
    if f.name == "plate" && !media.iter().any(|m| m.name == clip.text && m.width > 0) {
        return Err(format!("plate text must be the name of an imported video or Bloodshot 3D source, got {:?}", clip.text));
    }
    if f.needs_text && clip.text.trim().is_empty() {
        return Err(format!("{} needs text", f.name));
    }
    Ok(())
}

fn words(text: &str) -> String {
    text.split_whitespace().map(|w| format!("<span class=\"m\"><span class=\"w\">{}</span></span>", esc(w))).collect::<Vec<_>>().join(" ")
}

fn lines(text: &str, each: impl Fn(&str) -> String) -> String {
    text.split('|').map(str::trim).filter(|l| !l.is_empty()).map(each).collect()
}

fn filmstrip(text: &str, media: &[Media]) -> String {
    let Some(m) = media.iter().find(|m| m.name == text) else { return String::new() };
    let n = m.strip.max(1);
    let frame = |i: u32| {
        let x = if n > 1 { f64::from(i) * 100.0 / f64::from(n - 1) } else { 0.0 };
        format!("<i style=\"background-image:url('media/{}-strip.jpg');background-size:{}% 100%;background-position:{x:.3}% 0\"></i>", esc(&m.name), n * 100)
    };
    (0..n.min(12)).map(|i| frame(i * n / n.min(12))).collect()
}

/// The static HTML inside a clip. The end state is visible without any motion.
pub fn markup(clip: &Clip, media: &[Media]) -> String {
    let t = &clip.text;
    match clip.fx.as_str() {
        "title-rise" | "caption-line" => format!("<div class=\"t\">{}</div>", words(t)),
        "marker" => format!("<div class=\"t\"><b class=\"ink\"></b><span>{}</span></div>", esc(t)),
        "pill" => format!("<div class=\"t\"><i></i><span>{}</span></div>", esc(t)),
        "stamp" => format!("<div class=\"t\"><span>{}</span></div>", esc(t)),
        "terminal" => {
            let body = lines(t, |l| format!("<p><em>›</em><span>{}</span></p>", esc(l)));
            format!("<div class=\"t\"><header><i></i><i></i><i></i></header>{body}</div>")
        }
        "picture" => format!("<div class=\"t\"><img src=\"images/{}\" alt=\"\"></div>", esc(t)),
        "rec-frame" => "<div class=\"t\"><i></i><i></i><i></i><i></i><b><u></u>REC</b></div>".into(),
        "filmstrip" => format!("<div class=\"t\"><div class=\"row\">{}</div></div>", filmstrip(t, media)),
        "counter" => {
            let p = |k: &str| clip.params.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
            format!("<div class=\"t\"><b>{}<span class=\"n\">{}</span>{}</b><p>{}</p></div>", esc(&p("prefix")), clip.num("to", 100.0).round(), esc(&p("suffix")), esc(t))
        }
        "checklist" => format!("<div class=\"t\">{}</div>", lines(t, |l| format!("<p><svg viewBox=\"0 0 40 40\"><path d=\"M9 21l8 8 15-17\"/></svg><span>{}</span></p>", esc(l)))),
        "arrow" => format!("<div class=\"t\"><span>{}</span><svg viewBox=\"0 0 200 160\"><path d=\"M20 20C40 90 90 130 176 132\"/><path d=\"M140 104l38 28-40 20\"/></svg></div>", esc(t)),
        "wipe" => "<div class=\"t\"><i></i><i></i><i></i><i></i><i></i></div>".into(),
        "end-card" => {
            let mut parts = t.splitn(2, '|').map(str::trim);
            format!("<div class=\"t\"><b class=\"bg\"></b><h1>{}</h1><p>{}</p></div>", words(parts.next().unwrap_or("")), esc(parts.next().unwrap_or("")))
        }
        "caption-pop" | "caption-box" | "caption-clean" => format!("<div class=\"t\">{}</div>", t.split_whitespace().map(|w| format!("<span class=\"w\">{}</span>", esc(w))).collect::<Vec<_>>().join(" ")),
        _ => String::new(),
    }
}
