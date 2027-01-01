//! Cut the speaker out of a source, so graphics can sit between them and the room.
//! On a Mac this uses Apple's Vision framework; elsewhere `hyperframes remove-background`.
use crate::{media::run, model::*};
use std::{
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

const SWIFT: &str = include_str!("../assets/mac/cutout.swift");
const LOOK: (usize, usize) = (192, 192);
pub const STILLS: u32 = 8;

/// Even numbers only: video encoders need them.
fn even(v: f64) -> u32 {
    (v / 2.0).round() as u32 * 2
}

/// The smallest box, in parts of the picture, that holds the speaker in every mask, with a little air.
pub fn bounds(masks: &[u8], (w, h): (usize, usize)) -> Option<(f64, f64, f64, f64)> {
    let (mut l, mut t, mut r, mut b) = (w, h, 0, 0);
    for mask in masks.chunks_exact(w * h) {
        for (i, _) in mask.iter().enumerate().filter(|(_, v)| **v > 100) {
            let (x, y) = (i % w, i / w);
            (l, t, r, b) = (l.min(x), t.min(y), r.max(x + 1), b.max(y + 1));
        }
    }
    if r <= l || b <= t {
        return None;
    }
    let part = |v: usize, of: usize, air: f64| (v as f64 / of as f64 + air).clamp(0.0, 1.0);
    let (x, y) = (part(l, w, -0.02), part(t, h, -0.03));
    Some((x, y, part(r, w, 0.02) - x, part(b, h, 0.02) - y))
}

/// Lines such as `face 1.500 0.41 0.20 0.12 0.21`.
pub fn faces(text: &str) -> Vec<[f64; 5]> {
    let numbers = |l: &str| l.split_whitespace().map(str::parse).collect::<Result<Vec<f64>, _>>().ok();
    text.lines().filter_map(|l| numbers(l.strip_prefix("face ")?)?.try_into().ok()).collect()
}

/// The helper's file name, which changes with its source. The installer brings one ready made.
pub fn helper_name() -> String {
    format!("cutout-{:x}", SWIFT.bytes().fold(5381u64, |h, b| h.wrapping_mul(33) ^ u64::from(b)))
}

/// Build the helper once per version of its source, if it is not there.
fn helper() -> Result<PathBuf, String> {
    let home = std::env::var_os("HOME").ok_or("no home folder")?;
    let folder = Path::new(&home).join(".reel/bin");
    let (tool, source) = (folder.join(helper_name()), folder.join("cutout.swift"));
    if !tool.exists() {
        std::fs::create_dir_all(&folder).and_then(|_| std::fs::write(&source, SWIFT)).map_err(|e| format!("cannot write the cutout helper: {e}"))?;
        run(Command::new("swiftc").args(["-O", "-suppress-warnings"]).arg(&source).arg("-o").arg(&tool))?;
    }
    Ok(tool)
}

fn rate(file: &Path) -> Result<String, String> {
    let out = run(Command::new("ffprobe").args(["-v", "error", "-select_streams", "v:0", "-show_entries", "stream=r_frame_rate", "-of", "csv=p=0"]).arg(file))?;
    Ok(String::from_utf8_lossy(&out).trim().trim_end_matches(',').to_string())
}

fn with_vision(file: &Path, to: &Path, m: &Media) -> Result<Cutout, String> {
    let tool = helper()?;
    let look = Command::new(&tool).arg(file).args([LOOK.0.to_string(), LOOK.1.to_string(), "10".into()]).output().map_err(|e| e.to_string())?;
    let said = String::from_utf8_lossy(&look.stderr).to_string();
    if !look.status.success() {
        return Err(said.lines().last().unwrap_or("the cutout helper failed").to_string());
    }
    let (x, y, w, h) = bounds(&look.stdout, LOOK).ok_or("no person was found in this video")?;
    let tall = m.height.min(1920);
    let wide = even(f64::from(m.width) * f64::from(tall) / f64::from(m.height));
    let (cw, ch) = (even(w * f64::from(wide)).min(wide), even(h * f64::from(tall)).min(tall));
    let (cx, cy) = (even(x * f64::from(wide)).min(wide - cw), even(y * f64::from(tall)).min(tall - ch));
    let (size, crop) = (format!("{wide}x{tall}"), format!("crop={cw}:{ch}:{cx}:{cy}"));
    let mut masks = Command::new(&tool).arg(file).args([wide.to_string(), tall.to_string(), "1".into()]).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
    let pipe = masks.stdout.take().ok_or("no mask output")?;
    // The curve clears faint specks in the room and trims the light rim that the old background leaves on hair.
    let filter = format!("[0:v]scale={wide}:{tall},{crop}[p];[1:v]{crop},curves=all='0/0 0.22/0 0.86/1 1/1'[m];[p][m]alphamerge,format=yuva420p");
    run(Command::new("ffmpeg").args(["-v", "error", "-y", "-i"]).arg(file)
        .args(["-f", "rawvideo", "-pix_fmt", "gray", "-s", &size, "-r", &rate(file)?, "-i", "-", "-filter_complex", &filter])
        .args(["-an", "-c:v", "libvpx-vp9", "-crf", "20", "-b:v", "0", "-g", "15", "-deadline", "realtime", "-cpu-used", "5", "-row-mt", "1", "-tile-columns", "2", "-auto-alt-ref", "0"])
        .arg(to).stdin(pipe))?;
    let end = masks.wait_with_output().map_err(|e| e.to_string())?;
    if !end.status.success() {
        return Err(String::from_utf8_lossy(&end.stderr).trim().to_string());
    }
    let part = |v: u32, of: u32| f64::from(v) / f64::from(of);
    Ok(Cutout { file: name(to), x: part(cx, wide), y: part(cy, tall), w: part(cw, wide), h: part(ch, tall), faces: faces(&said), depth: String::new() })
}

fn with_hyperframes(file: &Path, to: &Path) -> Result<Cutout, String> {
    run(Command::new("hyperframes").arg("remove-background").arg(file).arg("-o").arg(to))?;
    Ok(Cutout { file: name(to), x: 0.0, y: 0.0, w: 1.0, h: 1.0, faces: vec![], depth: String::new() })
}

fn name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
}

/// Eight tall pictures from across the take, centred on the face, for cards and walls.
fn stills(file: &Path, to: &Path, m: &Media, cut: &Cutout) -> Result<(), String> {
    let middle = match cut.faces.len() {
        0 => 0.5,
        n => cut.faces.iter().map(|f| f[1] + f[3] / 2.0).sum::<f64>() / n as f64,
    };
    let every = m.dur / f64::from(STILLS);
    let filter = format!("fps=1/{every:.4},crop='min(iw,ih*9/16)':ih:'max(0,min(iw-ow,iw*{middle:.4}-ow/2))':0,scale=360:640,tile={STILLS}x1");
    run(Command::new("ffmpeg").args(["-v", "error", "-y", "-i"]).arg(file).args(["-vf", &filter, "-frames:v", "1", "-q:v", "3"]).arg(to)).map(|_| ())
}

pub fn make(dir: &Path, m: &Media) -> Result<Cutout, String> {
    if m.width == 0 {
        return Err(format!("{} has no picture", m.name));
    }
    let (file, to) = (dir.join("media").join(&m.file), dir.join(format!("media/{}-cutout.webm", m.name)));
    let cut = if cfg!(target_os = "macos") { with_vision(&file, &to, m)? } else { with_hyperframes(&file, &to)? };
    stills(&file, &dir.join(format!("media/{}-stills.jpg", m.name)), m, &cut)?;
    Ok(cut)
}
