//! `reel bloodshot word`: a word the speaker says lands in metal behind them, as it is said.
//! This side picks the moment, frames the speaker and writes the folder that `world/bloodshot/shots/word.blood` films.
use crate::{media, model::*};
use std::{
    fmt::Write as _,
    fs,
    io::Read,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

const LANDING: &[u8] = include_bytes!("../assets/sfx/landing.ogg");
const FONT: &[u8] = include_bytes!("../assets/fonts/Anton-Regular.ttf");
/// How tall a face is in the set, and how high its middle sits above the desk.
const FACE: f64 = 2.095;
const FACE_Y: f64 = 3.70;
const DESK: f64 = -0.42;
/// Half the picture the camera can see at the speaker, with room for reflections.
const SIDE: f64 = 4.4;
/// How far to each side the camera ever sees at the speaker. A clip that cuts their arms off must reach this far.
const SEEN: f64 = 3.4;
/// From the middle of a face to the top of the hair, in faces, and how high that is for a face of the usual size.
const HAIR: f64 = 1.1;
const HEAD: f64 = FACE_Y + HAIR * FACE;
const FPS: f64 = 30.0;
const WIDEST: f64 = 1100.0;
const ROW: f64 = 6.45;
const LEAD: f64 = 0.8;
pub const LONGEST_WORD: usize = 10;

const METALS: &[(&str, [f64; 3])] = &[("gold", [0.95, 0.62, 0.22]), ("chrome", [0.90, 0.91, 0.93]), ("copper", [0.95, 0.47, 0.29]), ("red", [0.80, 0.055, 0.045])];
/// The wall's own colour, then the light on it.
const WALLS: &[(&str, [f64; 3], [f64; 3])] = &[
    ("indigo", [0.019, 0.019, 0.046], [150.0, 190.0, 760.0]),
    ("crimson", [0.046, 0.014, 0.016], [760.0, 120.0, 110.0]),
    ("ember", [0.046, 0.024, 0.012], [860.0, 330.0, 90.0]),
    ("slate", [0.026, 0.027, 0.031], [330.0, 345.0, 400.0]),
];

#[derive(Debug, PartialEq, Clone)]
pub struct Ask {
    pub text: String,
    pub src: String,
    pub from: Option<f64>,
    pub at: Option<f64>,
    pub metal: String,
    pub wall: String,
    pub draft: bool,
    /// Put the sound of the landing in the shot itself, for use outside a timeline.
    pub sound: bool,
}

/// From `text=REAL`, `src=take1`, `in=7.3`, `at=0.8`, `metal=gold`, `wall=indigo`, `quality=draft`.
pub fn read(sets: &[String]) -> Result<Ask, String> {
    let mut a = Ask { text: String::new(), src: String::new(), from: None, at: None, metal: "gold".into(), wall: "indigo".into(), draft: false, sound: false };
    let secs = |k: &str, v: &str| v.parse::<f64>().ok().filter(|s| s.is_finite() && *s >= 0.0).map(Some).ok_or(format!("{k} is a number of seconds"));
    let one_of = |k: &str, v: &str, all: Vec<&str>| if all.contains(&v) { Ok(v.to_string()) } else { Err(format!("{k} is one of {}", all.join(", "))) };
    for kv in sets {
        let (k, v) = kv.split_once('=').ok_or(format!("{kv:?} must look like NAME=VALUE"))?;
        match k {
            "text" => a.text = v.trim().to_uppercase(),
            "src" => a.src = v.into(),
            "in" => a.from = secs(k, v)?,
            "at" => a.at = secs(k, v)?,
            "metal" => a.metal = one_of(k, v, METALS.iter().map(|m| m.0).collect())?,
            "wall" => a.wall = one_of(k, v, WALLS.iter().map(|w| w.0).collect())?,
            "quality" => a.draft = one_of(k, v, vec!["draft", "high"])? == "draft",
            "sound" => a.sound = one_of(k, v, vec!["yes", "no"])? == "yes",
            _ => return Err(format!("the word shot has no setting {k:?}: use text, src, in, at, metal, wall, sound or quality")),
        }
    }
    match a.text.chars().count() {
        0 => Err("say which word: --text REAL".into()),
        n if n > LONGEST_WORD => Err(format!("one word of up to {LONGEST_WORD} letters reads best; {:?} has {n}", a.text)),
        _ => Ok(a),
    }
}

fn plain(w: &str) -> String {
    w.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase()
}

/// Where the shot starts in the source, how long it runs, and when the word lands in it.
pub fn moment(a: &Ask, m: &Media, dur: Option<f64>) -> Result<(f64, f64, f64), String> {
    let want = plain(&a.text);
    let said = m.words.iter().find(|w| plain(&w.w) == want && a.from.is_none_or(|f| w.s >= f));
    let from = match (a.from, said) {
        (Some(f), _) => f,
        (None, Some(w)) => (w.s - a.at.unwrap_or(LEAD)).max(0.0),
        (None, None) => return Err(format!("{:?} is not said in {}. Say where to start with --in SECONDS, and when it lands with --at SECONDS", a.text, m.name)),
    };
    let dur = dur.unwrap_or(3.8).min(m.dur - from);
    if dur < 1.5 { return Err(format!("only {dur:.1} s of {} are left from {from:.1} s; this shot needs 1.5", m.name)) }
    let hit = a.at.or(said.map(|w| w.s - from)).unwrap_or(LEAD).max(0.35);
    if hit > dur - 0.6 { return Err(format!("the word lands at {hit:.1} s, too near the end of a {dur:.1} s shot")) }
    Ok((from, dur, hit))
}

/// The piece of the cut-out to film and where it stands in the set.
#[derive(Debug, PartialEq, Clone, Copy)]
pub struct Framing {
    pub crop: (u32, u32, u32, u32),
    pub size: (u32, u32),
    /// Middle and full size, in scene units.
    pub card: (f64, f64, f64, f64),
    pub lift: f64,
    /// How much higher the head is than usual, because the speaker had to be larger.
    pub rise: f64,
}

fn middle(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

/// `px` is the cut-out video's own size.
pub fn frame(m: &Media, c: &Cutout, px: (u32, u32), from: f64, dur: f64) -> Result<Framing, String> {
    let near: Vec<&[f64; 5]> = c.faces.iter().filter(|f| f[0] >= from - 0.4 && f[0] <= from + dur + 0.4).collect();
    if near.is_empty() { return Err(format!("no face was found in {} from {from:.1} s; this shot is built around one", m.name)) }
    let of = |i: usize| middle(near.iter().map(|f| f[i]).collect());
    let (pw, ph) = (f64::from(px.0), f64::from(px.1));
    // Parts of the source picture, to pixels of the cut-out.
    let (fx, fy, fh) = ((of(1) + of(3) / 2.0 - c.x) / c.w * pw, (of(2) + of(4) / 2.0 - c.y) / c.h * ph, of(4) / c.h * ph);
    // A phone held upright cuts the arms off. Then the speaker is made larger, until those cuts are out of sight.
    let usual = FACE / fh;
    let cut = [(c.x < 0.006, fx), (c.x + c.w > 0.994, pw - fx)];
    let unit = cut.into_iter().filter(|(gone, room)| *gone && *room > 1.0).map(|(_, room)| SEEN / room).fold(usual, f64::max).min(usual * 1.7);
    let (left, right) = ((fx - SIDE / unit).max(0.0), (fx + SIDE / unit).min(pw));
    let bottom = (fy + (FACE_Y - DESK) / unit).min(ph);
    let even = |v: f64| (v / 2.0).floor() as u32 * 2;
    let (x, w, h) = (even(left), even(right - left), even(bottom));
    if w < 64 || h < 64 { return Err(format!("the speaker in {} is too small for this shot", m.name)) }
    let (cw, ch) = (f64::from(w) * unit, f64::from(h) * unit);
    let shrink = (WIDEST / f64::from(w)).min(1.0);
    Ok(Framing {
        crop: (w, h, x, 0),
        size: (even(f64::from(w) * shrink), even(f64::from(h) * shrink)),
        card: ((f64::from(x) + f64::from(w) / 2.0 - fx) * unit, DESK + ch / 2.0, cw, ch),
        lift: DESK + ch - (FACE_Y + fy * unit),
        rise: FACE_Y + HAIR * fh * unit - HEAD,
    })
}

struct Pen { rings: Vec<Vec<(f32, f32)>>, unit: f32, half: f32 }

impl Pen {
    fn at(&self, x: f32, y: f32) -> (f32, f32) { (x / self.unit - self.half, y / self.unit) }
    fn curve(&mut self, steps: u32, f: impl Fn(f32, (f32, f32)) -> (f32, f32)) {
        let Some(from) = self.rings.last().and_then(|r| r.last().copied()) else { return };
        for i in 1..=steps { let p = f(i as f32 / steps as f32, from); if let Some(r) = self.rings.last_mut() { r.push(p) } }
    }
}

impl ttf_parser::OutlineBuilder for Pen {
    fn move_to(&mut self, x: f32, y: f32) { let p = self.at(x, y); self.rings.push(vec![p]) }
    fn line_to(&mut self, x: f32, y: f32) { let p = self.at(x, y); if let Some(r) = self.rings.last_mut() { r.push(p) } }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let (b, c) = (self.at(x1, y1), self.at(x, y));
        self.curve(7, |t, a| { let u = 1.0 - t; (u * u * a.0 + 2.0 * u * t * b.0 + t * t * c.0, u * u * a.1 + 2.0 * u * t * b.1 + t * t * c.1) });
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let (b, c, d) = (self.at(x1, y1), self.at(x2, y2), self.at(x, y));
        self.curve(8, |t, a| { let u = 1.0 - t; let (p, q, r, s) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
            (p * a.0 + q * b.0 + r * c.0 + s * d.0, p * a.1 + q * b.1 + r * c.1 + s * d.1) });
    }
    fn close(&mut self) {}
}

fn area(r: &[(f32, f32)]) -> f32 {
    r.iter().zip(r.iter().cycle().skip(1)).map(|(a, b)| a.0 * b.1 - b.0 * a.1).sum::<f32>() / 2.0
}

fn inside(p: (f32, f32), r: &[(f32, f32)]) -> bool {
    r.iter().zip(r.iter().cycle().skip(1)).filter(|(a, b)| (a.1 > p.1) != (b.1 > p.1) && p.0 < (b.0 - a.0) * (p.1 - a.1) / (b.1 - a.1) + a.0).count() % 2 == 1
}

/// The letters as `letter`, `outer`, `hole` and `cut` lines, with the size they fit at.
pub fn letters(text: &str) -> Result<(String, f64), String> {
    let face = ttf_parser::Face::parse(FONT, 0).map_err(|e| e.to_string())?;
    let unit = f32::from(face.capital_height().unwrap_or(1434));
    let mut drawn = vec![];
    for ch in text.chars() {
        let id = face.glyph_index(ch).ok_or(format!("the lettering has no {ch:?}; use A to Z, 0 to 9 and simple marks"))?;
        let wide = f32::from(face.glyph_hor_advance(id).unwrap_or(0)) / unit;
        let mut pen = Pen { rings: vec![], unit, half: wide / 2.0 };
        face.outline_glyph(id, &mut pen);
        let mut rings = pen.rings;
        for r in &mut rings { r.dedup(); if r.len() > 1 && r.first() == r.last() { r.pop(); } }
        rings.retain(|r| r.len() > 2);
        drawn.push((wide, rings));
    }
    if drawn.iter().all(|d| d.1.is_empty()) { return Err("there is nothing to build in that word".into()) }
    const GAP: f32 = 0.05;
    let total = drawn.iter().map(|d| d.0).sum::<f32>() + GAP * (drawn.len() - 1) as f32;
    let size = (ROW / f64::from(total)).min(2.86);
    let (mut out, mut x) = (String::new(), -total / 2.0);
    for (wide, rings) in &drawn {
        let _ = writeln!(out, "letter {:.4}", f64::from(x + wide / 2.0) * size);
        x += wide + GAP;
        // A ring inside an odd number of others is a hole.
        let deep = |r: &[(f32, f32)]| rings.iter().filter(|o| area(o).abs() > area(r).abs() && inside(r[0], o)).count();
        let line = |kind: &str, r: &[(f32, f32)]| r.iter().fold(kind.to_string(), |mut s, p| { let _ = write!(s, " {:.4} {:.4}", p.0, p.1); s });
        for o in rings.iter().filter(|r| deep(r) % 2 == 0) {
            let _ = writeln!(out, "{}", line("outer", o));
            for h in rings.iter().filter(|h| deep(h) % 2 == 1 && inside(h[0], o)) { let _ = writeln!(out, "{}", line("hole", h)); }
            out.push_str("cut\n");
        }
    }
    Ok((out, size))
}

/// Long words are small, so they stand higher, clear of the speaker's head.
fn shelf(size: f64) -> f64 {
    5.0 + (2.86 - size).max(0.0) * 1.1
}

/// A soft blur of one plane: three box passes each way.
fn blur(p: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    let (mut a, mut b) = (p.to_vec(), vec![0.0f32; p.len()]);
    let k = 1.0 / (2 * r + 1) as f32;
    for _ in 0..3 {
        for (src, dst) in a.chunks_exact(w).zip(b.chunks_exact_mut(w)) {
            let mut sum: f32 = (0..=2 * r).map(|i| src[i.saturating_sub(r).min(w - 1)]).sum();
            for x in 0..w { dst[x] = sum * k; sum += src[(x + r + 1).min(w - 1)] - src[x.saturating_sub(r)]; }
        }
        let mut sums: Vec<f32> = (0..w).map(|x| (0..=2 * r).map(|i| b[i.saturating_sub(r).min(h - 1) * w + x]).sum()).collect();
        for y in 0..h {
            let (add, drop) = ((y + r + 1).min(h - 1) * w, y.saturating_sub(r) * w);
            for x in 0..w { a[y * w + x] = sums[x] * k; sums[x] += b[add + x] - b[drop + x]; }
        }
    }
    a
}

/// One frame of the speaker: clean edges, fuller colour for the film curve, and light from behind once the metal is there.
fn dress(rgba: &[u8], w: usize, h: usize, lit: f32) -> (Vec<u8>, Vec<u8>) {
    let n = w * h;
    let matte: Vec<f32> = rgba.chunks_exact(4).map(|p| f32::from(p[3]) / 255.0).collect();
    let soft = blur(&matte, w, h, 3);
    let fill: Vec<Vec<f32>> = (0..3).map(|c| blur(&(0..n).map(|i| f32::from(rgba[i * 4 + c]) / 255.0 * matte[i]).collect::<Vec<_>>(), w, h, 3)).collect();
    let edge: Vec<f32> = matte.iter().map(|a| ((a - 0.06) / 0.88).clamp(0.0, 1.0)).collect();
    let glow = blur(&edge, w, h, 4);
    let behind = |x: isize, y: isize| glow[y.clamp(0, h as isize - 1) as usize * w + x.clamp(0, w as isize - 1) as usize];
    let (mut picture, mut alpha) = (vec![255u8; n * 4], vec![0u8; n * 2]);
    for i in 0..n {
        alpha[i * 2..i * 2 + 2].copy_from_slice(&((edge[i] * 65535.0) as u16).to_le_bytes());
        let own = |c: usize| if matte[i] > 0.98 { f32::from(rgba[i * 4 + c]) / 255.0 } else { (fill[c][i] / soft[i].max(1.0 / 255.0)).clamp(0.0, 1.0) };
        let p = [own(0), own(1), own(2)];
        let grey = 0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2];
        let (x, y) = ((i % w) as isize, (i / w) as isize);
        let rim = if edge[i] > 0.0 && lit > 0.0 {
            (0.75 * (edge[i] - behind(x, y - 9)).max(0.0) + 0.45 * (edge[i] - behind(x + 6, y - 2)).max(0.0)).min(1.0) * lit
        } else { 0.0 };
        for (c, tint) in [1.0, 0.66, 0.34].into_iter().enumerate() {
            let full = (grey + (p[c] - grey) * 1.30).clamp(0.0, 1.0);
            let deep = full + 0.22 * (full * full * (3.0 - 2.0 * full) - full);
            picture[i * 4 + c] = ((1.0 - (1.0 - deep) * (1.0 - rim * tint)) * 255.0) as u8;
        }
    }
    (picture, alpha)
}

/// Film frames of the speaker into the shot folder, as many at once as the Mac has fast cores.
fn pictures(cut: &Path, to: &Path, f: &Framing, from: f64, dur: f64, hit: f64) -> Result<usize, String> {
    let (w, h) = (f.size.0 as usize, f.size.1 as usize);
    let (cw, ch, x, y) = f.crop;
    let mut run = Command::new("ffmpeg").args(["-v", "error", "-c:v", "libvpx-vp9", "-ss", &format!("{from:.3}"), "-t", &format!("{dur:.3}"), "-i"]).arg(cut)
        .args(["-vf", &format!("crop={cw}:{ch}:{x}:{y},scale={w}:{h}:flags=lanczos,fps={FPS}"), "-pix_fmt", "rgba", "-f", "rawvideo", "-"])
        .stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| format!("cannot run ffmpeg: {e}"))?;
    let mut out = run.stdout.take().ok_or("no pictures from ffmpeg")?;
    let crew = std::thread::available_parallelism().map_or(4, usize::from).min(8);
    let mut made = 0;
    loop {
        let mut batch = vec![];
        for _ in 0..crew {
            let mut one = vec![0u8; w * h * 4];
            match out.read_exact(&mut one) { Ok(()) => batch.push(one), Err(_) => break }
        }
        if batch.is_empty() { break }
        let count = batch.len();
        std::thread::scope(|s| {
            let jobs: Vec<_> = batch.into_iter().enumerate().map(|(i, one)| s.spawn(move || {
                let n = made + i;
                let lit = 0.05 + 0.42 * ((n as f64 / FPS - hit + 0.02) / 0.12).clamp(0.0, 1.0) as f32;
                let (rgb, a) = dress(&one, w, h, lit);
                fs::write(to.join(format!("{n}.rgba")), rgb).and_then(|_| fs::write(to.join(format!("{n}.a16")), a)).map_err(|e| format!("cannot write the speaker's pictures: {e}"))
            })).collect();
            jobs.into_iter().try_for_each(|j| j.join().map_err(|_| "a picture could not be made".to_string())?)
        })?;
        made += count;
    }
    let end = run.wait_with_output().map_err(|e| e.to_string())?;
    if !end.status.success() || made == 0 { return Err(format!("the cut-out could not be read: {}", String::from_utf8_lossy(&end.stderr).trim())) }
    Ok(made)
}

/// The compiled film: `REEL_WORD_SHOT`, or what the installer put in `~/.reel/bin`.
fn film() -> Result<PathBuf, String> {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    std::env::var_os("REEL_WORD_SHOT").map(PathBuf::from).into_iter().chain([home.join(".reel/bin/shot-word")]).find(|p| p.is_file())
        .ok_or("the 3D shots are not here. They need macOS 15 or newer; if you have it, run the Reel Factory installer again".into())
}

/// Without the denoiser the picture is full of specks, so more light is gathered instead.
fn cleaner() -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME")?);
    std::env::var_os("BLOODSHOT_OIDN_LIB").map(PathBuf::from).into_iter()
        .chain([home.join(".reel/tools/oidn/lib/libOpenImageDenoise.dylib"), home.join(".local/opt/oidn/lib/libOpenImageDenoise.dylib")]).find(|p| p.is_file())
}

/// Make the shot at `to`, with the speaker's own sound. Returns when the word lands.
pub fn render(dir: &Path, a: &Ask, size: (u32, u32), fps: u32, dur: Option<f64>, to: &Path) -> Result<f64, String> {
    let film = film()?;
    let text = fs::read_to_string(dir.join("media/media.json")).map_err(|_| "there are no sources yet; `reel import` a clip first")?;
    let all: Vec<Media> = serde_json::from_str(&text).map_err(|e| format!("media.json: {e}"))?;
    let m = match a.src.as_str() {
        "" => all.iter().find(|m| m.cutout.is_some()).ok_or("no source has been cut out yet; run `reel cutout <source>` first")?,
        name => all.iter().find(|m| m.name == name).ok_or(format!("no source {name:?}"))?,
    };
    let c = m.cutout.as_ref().ok_or(format!("cut the speaker out first: reel cutout {}", m.name))?;
    if f64::from(size.0) > f64::from(size.1) * 0.85 { return Err("the word shot is for tall reels, such as 1080x1920 or 1080x1350".into()) }
    let (from, dur, hit) = moment(a, m, dur)?;
    let cut = dir.join("media").join(&c.file);
    let f = frame(m, c, media::size_of(&cut)?, from, dur)?;
    let (lines, letter) = letters(&a.text)?;
    let work = dir.join(".reel/bloodshot/word");
    let _ = fs::remove_dir_all(&work);
    fs::create_dir_all(&work).map_err(|e| format!("cannot create {}: {e}", work.display()))?;
    let made = film_it(&film, &work, a, &Plan { f, lines, letter, from, dur, hit, size, fps }, &cut, &dir.join("media").join(&m.file), m.has_audio, to);
    let _ = fs::remove_dir_all(&work);
    made.map(|_| hit)
}

struct Plan { f: Framing, lines: String, letter: f64, from: f64, dur: f64, hit: f64, size: (u32, u32), fps: u32 }

#[allow(clippy::too_many_arguments)]
fn film_it(film: &Path, work: &Path, a: &Ask, p: &Plan, cut: &Path, source: &Path, sound: bool, to: &Path) -> Result<(), String> {
    let n = pictures(cut, work, &p.f, p.from, p.dur, p.hit)?;
    let metal = METALS.iter().find(|m| m.0 == a.metal).ok_or("no such metal")?.1;
    let wall = WALLS.iter().find(|w| w.0 == a.wall).ok_or("no such wall")?;
    let three = |v: [f64; 3]| format!("{} {} {}", v[0], v[1], v[2]);
    let step = (0.30 / a.text.chars().count() as f64).min(0.075);
    let (cx, cy, cw, ch) = p.f.card;
    let spec = format!("fps {FPS}\npictures {n}\npicture {} {}\nsecs {:.4}\nhit {:.4}\nstep {step:.4}\nsize {:.4}\nlift {:.4}\nshelf {:.4}\ncard {cx:.4} {cy:.4} {cw:.4} {ch:.4}\nmetal {}\nwall {}\nglow {}\n{}",
        p.f.size.0, p.f.size.1, p.dur, p.hit, p.letter, p.f.lift, shelf(p.letter) + p.f.rise, three(metal), three(wall.1), three(wall.2), p.lines);
    fs::write(work.join("shot.txt"), spec).map_err(|e| format!("cannot write the shot: {e}"))?;

    let half = |v: u32| (v / 4) * 2;
    let (size, fps) = if a.draft { ((half(p.size.0), half(p.size.1)), p.fps.min(30)) } else { (p.size, p.fps) };
    let silent = work.join("silent.mp4");
    let mut go = Command::new(film);
    go.env("REEL_SHOT", work).args(["--scale", "1", "--size", &format!("{}x{}", size.0, size.1), "--fps", &fps.to_string(), "--shutter-samples", "1"]);
    let clean = cleaner();
    go.env("BLOODSHOT_SPP", match (a.draft, clean.is_some()) { (true, true) => "4", (false, true) => "6", (true, false) => "32", (false, false) => "96" });
    if let Some(lib) = clean { go.env("BLOODSHOT_DENOISE", "oidn").env("BLOODSHOT_OIDN_LIB", lib); }
    if !a.draft {
        // Only the fall is fast enough to need its motion softened.
        let at = |s: f64| (s.max(0.0) * f64::from(fps)).round() as u32;
        go.args(["--shutter-range", &format!("{}..{}:3", at(p.hit - 0.34), at(p.hit + 0.35))]);
    }
    media::run(go.arg("--render").arg(&silent))?;

    let mut join = Command::new("ffmpeg");
    join.args(["-v", "error", "-y", "-i"]).arg(&silent);
    if sound { join.args(["-ss", &format!("{:.3}", p.from), "-t", &format!("{:.3}", p.dur), "-i"]).arg(source); }
    let boom = work.join("landing.ogg");
    if a.sound { fs::write(&boom, LANDING).map_err(|e| e.to_string())?; join.arg("-i").arg(&boom); }
    let fade = format!("afade=t=in:curve=qsin:d=0.12,afade=t=out:st={:.3}:d=0.1", p.dur - 0.1);
    let drop = format!("adelay={}:all=1,volume=0.45", ((p.hit - 0.3).max(0.0) * 1000.0) as u32);
    let mix = match (sound, a.sound) {
        (true, true) => Some(format!("[2:a]{drop}[b];[1:a][b]amix=inputs=2:duration=longest:normalize=0,volume=0.85,alimiter=limit=0.85:level=false,atrim=0:{:.3},{fade}[a]", p.dur)),
        (true, false) => Some(format!("[1:a]{fade}[a]")),
        (false, true) => Some(format!("[1:a]{drop},atrim=0:{:.3},{fade}[a]", p.dur)),
        (false, false) => None,
    };
    if let Some(mix) = mix { join.args(["-filter_complex", &mix, "-map", "0:v", "-map", "[a]", "-c:a", "aac", "-b:a", "256k"]); }
    media::run(join.args(["-c:v", "copy"]).arg(to)).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(more: &[&str]) -> Result<Ask, String> { read(&more.iter().map(|s| s.to_string()).collect::<Vec<_>>()) }
    fn clip() -> Media {
        let word = |w: &str, s: f64| Word { w: w.into(), s, e: s + 0.3 };
        Media { name: "take1".into(), file: "take1.mp4".into(), dur: 18.6, width: 3840, height: 2160, has_audio: true, strip: 0, strip_step: 0.0, peaks: vec![], words: vec![word("real,", 8.1), word("Real", 13.34)], ..Media::default() }
    }
    fn speaker() -> Cutout {
        Cutout { file: "c.webm".into(), x: 0.14645, y: 0.28229, w: 0.59754, h: 0.71771, faces: vec![[8.0, 0.398, 0.4512, 0.1253, 0.2227]], depth: String::new() }
    }

    #[test]
    fn settings_are_read_and_wrong_ones_named() {
        let a = ask(&["text=real", "src=take1", "metal=chrome", "quality=draft"]).unwrap();
        assert_eq!((a.text.as_str(), a.metal.as_str(), a.wall.as_str(), a.draft), ("REAL", "chrome", "indigo", true));
        for (bad, why) in [(&["text="][..], "which word"), (&["text=EXTRAORDINARY"], "up to 10"), (&["text=A", "metal=teal"], "gold, chrome"), (&["text=A", "in=-2"], "seconds"), (&["text=A", "glaze=1"], "no setting")] {
            assert!(ask(bad).unwrap_err().contains(why), "{bad:?}");
        }
    }

    #[test]
    fn the_word_lands_when_it_is_said() {
        let near = |a: (f64, f64, f64), b: (f64, f64, f64)| (a.0 - b.0).abs() + (a.1 - b.1).abs() + (a.2 - b.2).abs() < 1e-6;
        assert!(near(moment(&ask(&["text=REAL"]).unwrap(), &clip(), None).unwrap(), (7.3, 3.8, 0.8)));
        assert!(near(moment(&ask(&["text=REAL", "in=12"]).unwrap(), &clip(), None).unwrap(), (12.0, 3.8, 1.34)));
        assert!(moment(&ask(&["text=WOW"]).unwrap(), &clip(), None).unwrap_err().contains("not said"));
        assert!(moment(&ask(&["text=WOW", "in=2"]).unwrap(), &clip(), None).is_ok());
        assert!(moment(&ask(&["text=WOW", "in=18"]).unwrap(), &clip(), None).unwrap_err().contains("left"));
        assert!(moment(&ask(&["text=WOW", "in=2", "at=3.6"]).unwrap(), &clip(), None).unwrap_err().contains("near the end"));
    }

    #[test]
    fn the_face_stands_in_the_middle_and_the_desk_hides_the_cut() {
        let f = frame(&clip(), &speaker(), (2040, 1378), 7.3, 3.8).unwrap();
        assert!(f.size.0 <= 1100 && f.size.0 % 2 == 0 && f.size.1 % 2 == 0);
        assert!((f.card.1 - f.card.3 / 2.0 - DESK).abs() < 1e-9, "the card starts below the desk");
        assert!(f.lift.abs() < 0.35, "a seated speaker needs almost no lift: {}", f.lift);
        // A close-up that ends at the chest stands lower, and the whole set comes down with it.
        let close = Cutout { y: 0.1, h: 0.9, faces: vec![[8.0, 0.35, 0.3, 0.3, 0.5]], ..speaker() };
        assert!(frame(&clip(), &close, (2040, 1728), 7.3, 3.8).unwrap().lift < -1.0);
        // Filmed upright: both arms leave the picture, so both cuts end up beyond what the camera sees.
        let tall = Media { width: 1080, height: 1920, ..clip() };
        let upright = Cutout { x: 0.0, w: 1.0, y: 0.28, h: 0.72, faces: vec![[8.0, 0.30, 0.45, 0.39, 0.22]], ..speaker() };
        let u = frame(&tall, &upright, (1080, 1382), 7.3, 3.8).unwrap();
        assert!(u.card.0 - u.card.2 / 2.0 <= -3.35 && u.card.0 + u.card.2 / 2.0 >= 3.35, "{u:?}");
        assert!(u.rise > 0.2 && f.rise.abs() < 1e-9);
        assert!(frame(&clip(), &Cutout { faces: vec![], ..speaker() }, (2040, 1378), 7.3, 3.8).unwrap_err().contains("no face"));
    }

    #[test]
    fn letters_keep_their_holes_and_long_words_fit() {
        let (real, size) = letters("REAL").unwrap();
        let count = |t: &str, k: &str| t.lines().filter(|l| l.starts_with(k)).count();
        assert_eq!((count(&real, "letter"), count(&real, "outer"), count(&real, "hole"), count(&real, "cut")), (4, 4, 2, 4));
        assert!((2.5..=2.86).contains(&size));
        assert_eq!(count(&letters("B8").unwrap().0, "hole"), 4);
        assert_eq!(count(&letters("!").unwrap().0, "outer"), 2);
        let long = letters("AUTOMATION").unwrap().1;
        assert!(long < 1.5 && shelf(long) > 6.4 && shelf(2.86) == 5.0);
        assert!(letters("असली").unwrap_err().contains("lettering has no"));
    }

    #[test]
    fn edges_lose_the_old_room_and_flat_planes_stay_flat() {
        assert!(blur(&[0.5; 40 * 30], 40, 30, 3).iter().all(|v| (v - 0.5).abs() < 1e-4));
        // A dark speaker on a white room: the half-covered edge must stay dark.
        let (w, h) = (40usize, 40usize);
        let px: Vec<u8> = (0..w * h).flat_map(|i| match i % w { x if x < 18 => [20, 20, 20, 255], x if x < 20 => [200, 200, 200, 128], _ => [255, 255, 255, 0] }).collect();
        let (rgb, a) = dress(&px, w, h, 0.0);
        let at = 20 * w + 19;
        assert!(rgb[at * 4] < 60, "edge is {}", rgb[at * 4]);
        assert!(u16::from_le_bytes([a[at * 2], a[at * 2 + 1]]) > 20000);
    }
}
