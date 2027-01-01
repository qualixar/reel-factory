//! Turn the state into a HyperFrames project that previews, lints and renders.
use crate::{engine::State, fx, model::*};
use serde_json::json;
use std::path::Path;

pub const GSAP: &str = "https://cdn.jsdelivr.net/npm/gsap@3.15.0/dist/gsap.min.js";

pub fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out += "&amp;",
            '<' => out += "&lt;",
            '>' => out += "&gt;",
            '"' => out += "&quot;",
            '\'' => out += "&#39;",
            c => out.push(c),
        }
    }
    out
}

/// A scene must be a HyperFrames sub-composition whose id matches its clip.
pub fn check_scene(id: &str, html: &str) -> Result<(), String> {
    if html.len() > MAX_SCENE_BYTES {
        return Err(format!("scene is over {} KB", MAX_SCENE_BYTES / 1000));
    }
    if !html.contains("<template>") {
        return Err("scene must put everything inside one <template>".into());
    }
    if !html.contains(&format!("data-composition-id=\"{id}\"")) {
        return Err(format!("scene root needs data-composition-id=\"{id}\""));
    }
    if !html.contains("__timelines") {
        return Err(format!("scene must register window.__timelines[\"{id}\"]"));
    }
    for bad in ["Math.random", "Date.now", "performance.now", "repeat: -1", "repeat:-1"] {
        if html.contains(bad) {
            return Err(format!("{bad} makes frames differ between preview and render"));
        }
    }
    Ok(())
}

fn n(v: f64) -> String {
    let s = format!("{v:.3}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn timing(c: &Clip, lane: u32) -> String {
    format!("data-start=\"{}\" data-duration=\"{}\" data-track-index=\"{lane}\"", n(c.start), n(c.dur))
}

fn video(c: &Clip, media: &[Media]) -> String {
    let Some(m) = media.iter().find(|m| m.name == c.src) else { return String::new() };
    let focus = c.num("focus", 50.0).clamp(0.0, 100.0);
    let attrs = format!("{} data-media-start=\"{}\" src=\"media/{}\"", timing(c, 0), n(c.from), esc(&m.file));
    let picture = format!(
        "<div class=\"vid\" id=\"{id}-wrap\" data-zoom=\"{}\" data-zoom-to=\"{}\" style=\"--focus:{}%\"><video class=\"clip\" id=\"{id}\" {attrs} muted playsinline crossorigin=\"anonymous\" width=\"{}\" height=\"{}\"></video></div>",
        n(c.num("zoom", 1.0).clamp(1.0, 4.0)), n(c.num("zoomTo", c.num("zoom", 1.0)).clamp(1.0, 4.0)), n(focus), m.width, m.height, id = c.id
    );
    if !m.has_audio || c.params.get("mute").and_then(|v| v.as_bool()) == Some(true) {
        return picture;
    }
    format!("{picture}\n<audio id=\"{}-sound\" {} data-volume=\"{}\"></audio>", c.id, attrs.replacen("data-track-index=\"0\"", "data-track-index=\"5\"", 1), n(volume(c, 1.0)))
}

fn volume(c: &Clip, default: f64) -> f64 {
    c.num("volume", default).clamp(0.0, 3.0)
}

fn audio(c: &Clip, media: &[Media]) -> String {
    let (file, default) = match (fx::sound(&c.src), media.iter().find(|m| m.name == c.src)) {
        (Some(s), _) => (format!("assets/sfx/{}.ogg", s.name), 0.6),
        (None, Some(m)) => (format!("media/{}", m.file), 0.3),
        (None, None) => return String::new(),
    };
    let lane = if c.track == Track::Music { 7 } else { 6 };
    format!("<audio id=\"{}\" {} data-media-start=\"{}\" src=\"{}\" data-volume=\"{}\"></audio>", c.id, timing(c, lane), n(c.from), esc(&file), n(volume(c, default)))
}

/// CSS variables from `params`. Values are checked, never pasted.
fn style(c: &Clip) -> String {
    let mut css = String::new();
    for (key, unit, lo, hi) in [("x", "px", 0.0, 4000.0), ("y", "px", 0.0, 4000.0), ("size", "px", 12.0, 600.0), ("rotate", "deg", -180.0, 180.0)] {
        if c.params.get(key).and_then(|v| v.as_f64()).is_some() {
            css += &format!("--{key}:{}{unit};", n(c.num(key, 0.0).clamp(lo, hi)));
        }
    }
    let color = c.params.get("color").and_then(|v| v.as_str()).unwrap_or("");
    if color.len() <= 9 && color.starts_with('#') && color[1..].chars().all(|c| c.is_ascii_hexdigit()) {
        css += &format!("--c:{color};");
    }
    match c.params.get("align").and_then(|v| v.as_str()) {
        Some(a @ ("left" | "center" | "right")) => css += &format!("--a:{a};"),
        _ => {}
    }
    css
}

fn graphic(c: &Clip, state: &State, media: &[Media]) -> String {
    let lane = if c.track == Track::Captions { 3 } else { 2 };
    if let Some(name) = fx::block(&c.fx) {
        return sub(c, name, &format!("compositions/{name}.html"), lane);
    }
    if c.fx == "custom" {
        return match state.scenes.contains_key(&c.id) {
            true => sub(c, &c.id, &format!("scenes/{}.html", c.id), lane),
            false => String::new(),
        };
    }
    if c.fx == "plate" {
        let Some(m) = media.iter().find(|m| m.name == c.text && m.width > 0) else { return String::new() };
        let from = c.num("in", c.from).clamp(0.0, m.dur.max(0.0));
        let data = esc(&serde_json::to_string(&c.params).unwrap_or_else(|_| "{}".into()));
        let vid = format!(
            "<div class=\"t\"><video class=\"clip\" id=\"{id}-plate\" {} data-media-start=\"{}\" src=\"media/{}\" muted playsinline crossorigin=\"anonymous\" width=\"{}\" height=\"{}\"></video></div>",
            timing(c, lane), n(from), esc(&m.file), m.width, m.height, id = c.id
        );
        return format!("<div class=\"clip fx plate\" id=\"{}\" {} data-fx=\"plate\" data-p=\"{data}\" style=\"{}\">{vid}</div>", c.id, timing(c, lane), style(c));
    }
    let data = esc(&serde_json::to_string(&c.params).unwrap_or_else(|_| "{}".into()));
    format!("<div class=\"clip fx {fx}\" id=\"{}\" {} data-fx=\"{fx}\" data-p=\"{data}\" style=\"{}\">{}</div>", c.id, timing(c, lane), style(c), fx::markup(c, media), fx = c.fx)
}

fn sub(c: &Clip, composition: &str, src: &str, lane: u32) -> String {
    let (w, h) = (c.num("width", 1080.0), c.num("height", 1920.0));
    format!(
        "<div class=\"sub\" style=\"left:{}px;top:{}px;transform:scale({});transform-origin:0 0\"><div class=\"clip\" id=\"{}\" data-composition-id=\"{composition}\" data-composition-src=\"{src}\" {} data-width=\"{w}\" data-height=\"{h}\" style=\"width:{w}px;height:{h}px\"></div></div>",
        n(c.num("x", 0.0)), n(c.num("y", 0.0)), n(c.num("scale", 1.0).clamp(0.05, 5.0)), c.id, timing(c, lane)
    )
}

/// Where the full source picture lies in the film frame, as parts of the frame: x, y, width, height.
fn lies(c: &Clip, m: &Media, p: &Project) -> [f64; 4] {
    let (w, h, mw, mh) = (f64::from(p.width), f64::from(p.height), f64::from(m.width), f64::from(m.height));
    let k = (w / mw).max(h / mh);
    let (dw, dh) = (mw * k / w, mh * k / h);
    [(1.0 - dw) * c.num("focus", 50.0).clamp(0.0, 100.0) / 100.0, (1.0 - dh) / 2.0, dw, dh]
}

/// The 3D set: a canvas over the film, the videos it draws from, and its beats as data.
fn set(state: &State, media: &[Media]) -> Option<String> {
    let whole = state.clips.values().find(|c| fx::SETS.contains(&c.fx.as_str()))?;
    let film = state.duration();
    let (mut videos, mut cuts) = (String::new(), vec![]);
    for c in state.clips.values().filter(|c| c.track == Track::Video) {
        let Some(m) = media.iter().find(|m| m.name == c.src) else { continue };
        let [x, y, w, h] = lies(c, m, &state.project);
        let mut cut = json!({"video": c.id, "at": c.start, "len": c.dur, "shot": {"x": x, "y": y, "w": w, "h": h}, "face": 0.5, "from": c.from});
        if let Some(k) = &m.cutout {
            let id = format!("{}-cutout", c.id);
            videos += &format!("<video class=\"clip\" id=\"{id}\" {} data-media-start=\"{}\" src=\"media/{}\" muted playsinline crossorigin=\"anonymous\" width=\"{}\" height=\"{}\"></video>\n", timing(c, 8), n(c.from), esc(&k.file), (k.w * f64::from(m.width)).round(), (k.h * f64::from(m.height)).round());
            if !k.depth.is_empty() {
                videos += &format!("<video class=\"clip\" id=\"{}-depth\" {} data-media-start=\"{}\" src=\"media/{}\" muted playsinline crossorigin=\"anonymous\" width=\"756\" height=\"510\"></video>\n", c.id, timing(c, 7), n(c.from), esc(&k.depth));
                cut["deep"] = json!(format!("{}-depth", c.id));
            }
            let near: Vec<f64> = k.faces.iter().filter(|f| f[0] >= c.from && f[0] <= c.from + c.dur).map(|f| f[1] + f[3] / 2.0).collect();
            let face = if near.is_empty() { k.x + k.w / 2.0 } else { near.iter().sum::<f64>() / near.len() as f64 };
            cut["cut"] = json!(id);
            cut["person"] = json!({"x": x + k.x * w, "y": y + k.y * h, "w": k.w * w, "h": k.h * h});
            cut["face"] = json!(x + face * w);
            cut["faces"] = json!(k.faces.iter().filter(|f| f[0] >= c.from - 1.0 && f[0] <= c.from + c.dur + 1.0).collect::<Vec<_>>());
        }
        cuts.push(cut);
    }
    cuts.sort_by(|a, b| a["at"].as_f64().unwrap_or(0.0).total_cmp(&b["at"].as_f64().unwrap_or(0.0)));
    let beats: Vec<_> = state.clips.values().filter(|c| fx::of_set(&c.fx)).map(|c| json!({"id": c.id, "fx": c.fx, "at": c.start, "len": c.dur, "text": c.text, "p": c.params})).collect();
    let bricks: Vec<_> = state.clips.values().filter(|c| !fx::SETS.contains(&c.fx.as_str())).map(|c| {
        let strip = media.iter().find(|m| c.track == Track::Video && m.name == c.src && m.dur > 0.0);
        let name = if c.text.is_empty() { c.fx.trim_start_matches("factory-").trim_start_matches("billboard-").trim_start_matches("worlds-").to_string() + &c.src } else { c.text.clone() };
        json!({"track": c.track, "at": c.start, "len": c.dur, "name": name, "strip": strip.map(|m| format!("media/{}-strip.jpg", m.name)), "part": strip.map(|m| [c.from / m.dur, c.dur / m.dur])})
    }).collect();
    let mut screens: Vec<_> = state.clips.values().filter(|c| fx::SCREENS.contains(&c.fx.as_str())).filter_map(|c| Some((c, media.iter().find(|m| m.name == c.text)?))).collect();
    screens.sort_by(|a, b| a.0.start.total_cmp(&b.0.start));
    for (i, (c, m)) in screens.iter().enumerate() {
        let from = c.num("in", 0.0).clamp(0.0, (m.dur - 0.5).max(0.0));
        videos += &format!("<video class=\"clip\" id=\"{}-screen\" data-start=\"{}\" data-duration=\"{}\" data-track-index=\"{}\" data-media-start=\"{}\" src=\"media/{}\" muted playsinline crossorigin=\"anonymous\" width=\"{}\" height=\"{}\"></video>\n", c.id, n(c.start), n((if c.fx.starts_with("worlds-") { c.dur + 0.5 } else { film - c.start }).min(film - c.start).min(m.dur - from)), 9 + i, n(from), esc(&m.file), m.width, m.height);
    }
    let stills = media.iter().find(|m| m.cutout.is_some()).map(|m| format!("media/{}-stills.jpg", m.name));
    let data = json!({"set": whole.fx, "brand": whole.text, "dur": film, "beats": beats, "cuts": cuts, "bricks": bricks, "stills": stills, "screens": screens.iter().map(|(c, _)| format!("{}-screen", c.id)).collect::<Vec<_>>()});
    let data = data.to_string().replace('<', "\\u003c");
    Some(format!("<div class=\"set\">\n{videos}<canvas id=\"set\" width=\"{}\" height=\"{}\"></canvas>\n</div>\n<script type=\"application/json\" id=\"set-data\">{data}</script>\n<script src=\"assets/world/sets.js\"></script>", state.project.width, state.project.height))
}

/// The whole `index.html`. Later tracks draw on top of earlier ones.
pub fn index_html(state: &State, media: &[Media]) -> String {
    let p = &state.project;
    let mut clips: Vec<&Clip> = state.clips.values().collect();
    clips.sort_by(|a, b| a.track.cmp(&b.track).then(a.start.total_cmp(&b.start)).then(a.id.cmp(&b.id)));
    let mut body: Vec<String> = clips
        .iter()
        .map(|c| match c.track {
            Track::Video => video(c, media),
            Track::Graphics if fx::of_set(&c.fx) => String::new(),
            Track::Graphics | Track::Captions => graphic(c, state, media),
            Track::Sound | Track::Music => audio(c, media),
        })
        .filter(|s| !s.is_empty())
        .collect();
    let videos = clips.iter().filter(|c| c.track == Track::Video).count().min(body.len());
    if let Some(set) = set(state, media) {
        body.insert(videos, set);
    }
    format!(
        "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<title>{title}</title>\n<meta name=\"viewport\" content=\"width={w}, height={h}\">\n<script src=\"{GSAP}\"></script>\n<link rel=\"stylesheet\" href=\"assets/fx/fx.css\">\n<style>\n@font-face{{font-family:\"Instrument Serif\";src:url(\"assets/fonts/InstrumentSerif-Italic.woff2\") format(\"woff2\");font-style:normal}}\n@font-face{{font-family:\"Geist\";src:url(\"assets/fonts/Geist-Variable.woff2\") format(\"woff2\");font-weight:100 900}}\n@font-face{{font-family:\"Geist Mono\";src:url(\"assets/fonts/GeistMono-Medium.woff2\") format(\"woff2\");font-weight:500}}\n@font-face{{font-family:\"Anton\";src:url(\"assets/fonts/Anton-Regular.ttf\");font-weight:400 900}}\nhtml,body{{margin:0;width:{w}px;height:{h}px;overflow:hidden;background:#0c0706}}\n#root{{position:relative;width:100%;height:100%;overflow:hidden;font-family:\"Geist\",sans-serif}}\n</style>\n</head>\n<body>\n<div id=\"root\" data-composition-id=\"main\" data-start=\"0\" data-duration=\"{d}\" data-width=\"{w}\" data-height=\"{h}\" data-fps=\"{fps}\">\n{body}\n</div>\n<script src=\"assets/fx/fx.js\"></script>\n<script>\nwindow.__timelines[\"main\"] = window.reelTimeline(gsap);\n</script>\n</body>\n</html>\n",
        title = esc(&p.title), w = p.width, h = p.height, fps = p.fps, d = n(state.duration().max(1.0)), body = body.join("\n")
    )
}

/// Write the project to disk, so `hyperframes preview` and `render` work on it directly.
pub fn write(dir: &Path, state: &State, media: &[Media]) -> Result<(), String> {
    for (id, html) in &state.scenes {
        crate::engine::write_atomic(&dir.join(format!("scenes/{id}.html")), html)?;
    }
    crate::engine::write_atomic(&dir.join("index.html"), &index_html(state, media))
}

const BUNDLED: &[(&str, &[u8])] = &[
    ("assets/fx/fx.js", include_bytes!("../assets/fx/fx.js")),
    ("assets/fx/fx.css", include_bytes!("../assets/fx/fx.css")),
    ("assets/world/sets.js", include_bytes!("../assets/world/sets.js")),
    ("assets/world/LICENSE-three.txt", include_bytes!("../assets/world/LICENSE-three.txt")),
    ("assets/fonts/Geist-Variable.woff2", include_bytes!("../assets/fonts/Geist-Variable.woff2")),
    ("assets/fonts/GeistMono-Medium.woff2", include_bytes!("../assets/fonts/GeistMono-Medium.woff2")),
    ("assets/fonts/Anton-Regular.ttf", include_bytes!("../assets/fonts/Anton-Regular.ttf")),
    ("assets/fonts/InstrumentSerif-Italic.woff2", include_bytes!("../assets/fonts/InstrumentSerif-Italic.woff2")),
    ("assets/fonts/OFL-InstrumentSerif.txt", include_bytes!("../assets/fonts/OFL-InstrumentSerif.txt")),
    ("assets/fonts/OFL-Anton.txt", include_bytes!("../assets/fonts/OFL-Anton.txt")),
    ("assets/fonts/OFL-Geist.txt", include_bytes!("../assets/fonts/OFL-Geist.txt")),
    ("assets/sfx/sfx.json", include_bytes!("../assets/sfx/sfx.json")),
    ("assets/sfx/landing.ogg", include_bytes!("../assets/sfx/landing.ogg")),
    ("assets/sfx/click.ogg", include_bytes!("../assets/sfx/click.ogg")),
    ("assets/sfx/ding.ogg", include_bytes!("../assets/sfx/ding.ogg")),
    ("assets/sfx/impact.ogg", include_bytes!("../assets/sfx/impact.ogg")),
    ("assets/sfx/pop.ogg", include_bytes!("../assets/sfx/pop.ogg")),
    ("assets/sfx/riser.ogg", include_bytes!("../assets/sfx/riser.ogg")),
    ("assets/sfx/tick.ogg", include_bytes!("../assets/sfx/tick.ogg")),
    ("assets/sfx/typing.ogg", include_bytes!("../assets/sfx/typing.ogg")),
    ("assets/sfx/whoosh.ogg", include_bytes!("../assets/sfx/whoosh.ogg")),
];

/// Copy effects, fonts and sounds into the project so it stands on its own.
pub fn install_assets(dir: &Path) -> Result<(), String> {
    for (name, bytes) in BUNDLED {
        let to = dir.join(name);
        let parent = to.parent().ok_or("bad asset path")?;
        std::fs::create_dir_all(parent).and_then(|_| std::fs::write(&to, bytes)).map_err(|e| format!("cannot write {name}: {e}"))?;
    }
    Ok(())
}
