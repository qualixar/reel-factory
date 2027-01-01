//! Bring a video or sound file into a project: a fast-seeking copy, a filmstrip, loudness and words.
use crate::model::{valid_id, Media, Word};
use serde_json::Value;
use std::{path::Path, process::Command};

const PEAKS_PER_SECOND: usize = 25;
const RATE: usize = 8000;

pub(crate) fn run(cmd: &mut Command) -> Result<Vec<u8>, String> {
    let name = cmd.get_program().to_string_lossy().to_string();
    let out = cmd.output().map_err(|e| format!("cannot run {name}: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(format!("{name} failed: {}", err.lines().rev().take(3).collect::<Vec<_>>().join(" / ")));
    }
    Ok(out.stdout)
}

struct Probed {
    dur: f64,
    size: Option<(u32, u32)>,
    has_audio: bool,
    has_alpha: bool,
    is_vp9_webm: bool,
}

fn has_alpha_stream(s: &Value) -> bool {
    let pix = s["pix_fmt"].as_str().unwrap_or("");
    let tag_alpha = s["tags"]["alpha_mode"].as_str().or_else(|| s["tags"]["ALPHA_MODE"].as_str()) == Some("1");
    tag_alpha || ["yuva", "rgba", "bgra", "argb", "abgr", "gbrap"].iter().any(|p| pix.starts_with(p))
}

/// Width and height of a video.
pub fn size_of(path: &Path) -> Result<(u32, u32), String> {
    probe(path)?.size.ok_or(format!("{} has no picture", path.display()))
}

fn probe(path: &Path) -> Result<Probed, String> {
    let out = run(Command::new("ffprobe").args(["-v", "error", "-show_streams", "-show_format", "-of", "json"]).arg(path))?;
    let v: Value = serde_json::from_slice(&out).map_err(|e| e.to_string())?;
    let dur = v["format"]["duration"].as_str().and_then(|s| s.parse().ok()).ok_or("cannot read the length of this file")?;
    let streams = v["streams"].as_array().cloned().unwrap_or_default();
    let of = |kind: &str| streams.iter().find(|s| s["codec_type"] == kind);
    let vid = of("video");
    let size = vid.map(|s| (s["width"].as_u64().unwrap_or(0) as u32, s["height"].as_u64().unwrap_or(0) as u32));
    let has_alpha = vid.is_some_and(has_alpha_stream);
    let is_vp9_webm = vid.is_some_and(|s| s["codec_name"].as_str() == Some("vp9"))
        && path.extension().is_some_and(|e| e.eq_ignore_ascii_case("webm"));
    Ok(Probed { dur, size, has_audio: of("audio").is_some(), has_alpha, is_vp9_webm })
}

/// Loudness per 1/25 second, scaled so the loudest moment is 1.
pub fn peaks(pcm: &[u8]) -> Vec<f32> {
    let samples: Vec<f32> = pcm.chunks_exact(2).map(|b| f32::from(i16::from_le_bytes([b[0], b[1]])) / 32768.0).collect();
    let rms = |c: &[f32]| (c.iter().map(|s| s * s).sum::<f32>() / c.len() as f32).sqrt();
    let raw: Vec<f32> = samples.chunks(RATE / PEAKS_PER_SECOND).map(rms).collect();
    let top = raw.iter().copied().fold(0.0001, f32::max);
    raw.iter().map(|v| (v / top * 1000.0).round() / 1000.0).collect()
}

const QUIET: f32 = 0.08;

/// Stretches of sound as (start, end) in seconds.
fn sounds(peaks: &[f32]) -> Vec<(f64, f64)> {
    let secs = |i: usize| i as f64 / PEAKS_PER_SECOND as f64;
    let (mut out, mut from) = (vec![], None);
    for (i, loud) in peaks.iter().map(|p| *p >= QUIET).chain([false]).enumerate() {
        match (loud, from) {
            (true, None) => from = Some(i),
            (false, Some(f)) => {
                out.push((secs(f), secs(i)));
                from = None;
            }
            _ => {}
        }
    }
    out
}

/// Give each word a start and an end. The model is right to about 0.2 s; the sound itself is exact,
/// so a word near the start of a sound moves onto it, and no word runs on into silence.
pub fn place(spoken: &[(String, f64)], peaks: &[f32]) -> Vec<Word> {
    let sounds = sounds(peaks);
    let mut starts: Vec<f64> = spoken.iter().map(|(_, t)| *t).collect();
    // Last word first, so two words never claim the same sound.
    for i in (0..starts.len()).rev() {
        let (t, limit) = (starts[i], starts.get(i + 1).map_or(f64::MAX, |n| n - 0.06));
        let near = sounds.iter().map(|s| s.0).filter(|s| (t - 0.22..=t + 0.12).contains(s) && *s < limit);
        starts[i] = near.min_by(|a, b| (a - t).abs().total_cmp(&(b - t).abs())).unwrap_or(t.min(limit));
    }
    let end = |i: usize| {
        let (s, next) = (starts[i], starts.get(i + 1).copied().unwrap_or(f64::MAX));
        // Carry on through short dips inside a word, but not across a pause to a later breath.
        let own = sounds.iter().filter(|x| x.1 > s + 0.04 && x.0 < next);
        let stop = own.fold(None, |stop: Option<f64>, x| match stop {
            Some(stop) if x.0 - stop > 0.15 => Some(stop),
            _ => Some(x.1),
        });
        stop.unwrap_or(s + 0.3).min(next).max(s + 0.06)
    };
    spoken.iter().enumerate().map(|(i, (w, _))| Word { w: w.clone(), s: starts[i], e: end(i) }).collect()
}

/// Words and their moments from whisper.cpp's full JSON, using its alignment times (`-dtw`).
pub fn parse_whisper(text: &str) -> Result<Vec<(String, f64)>, String> {
    let v: Value = serde_json::from_str(text).map_err(|e| format!("transcript: {e}"))?;
    let list = v["transcription"].as_array().ok_or("transcript has no \"transcription\" list")?;
    let mut out: Vec<(String, f64)> = vec![];
    for t in list.iter().flat_map(|s| s["tokens"].as_array().into_iter().flatten()) {
        let (text, at) = (t["text"].as_str().unwrap_or(""), t["t_dtw"].as_f64().unwrap_or(-1.0) / 100.0);
        if text.trim().is_empty() || text.starts_with('[') || at < 0.0 {
            continue;
        }
        match out.last_mut() {
            Some(last) if !text.starts_with(' ') => last.0 += text,
            _ => out.push((text.trim().to_string(), at)),
        }
    }
    Ok(out)
}

/// `ggml-large-v3-turbo-q5_0.bin` is the `large.v3.turbo` alignment preset.
pub fn dtw_preset(model: &str) -> String {
    let name = Path::new(model).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let name = name.trim_start_matches("ggml-");
    name.split("-q").next().unwrap_or(name).replace('-', ".")
}

/// The speech model: the one named in `REEL_WHISPER_MODEL`, else the first found in the usual folders.
pub fn whisper_model() -> Option<String> {
    if let Ok(named) = std::env::var("REEL_WHISPER_MODEL") {
        return Some(named).filter(|m| !m.is_empty());
    }
    let home = std::path::PathBuf::from(std::env::var_os("HOME")?);
    let folders = [".reel/models", ".cache/whisper.cpp", ".cache/whisper", ".claude-video-vision/models"];
    let mut found: Vec<_> = folders.iter().filter_map(|f| std::fs::read_dir(home.join(f)).ok()).flatten().flatten().map(|f| f.path())
        .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("ggml-") && n.ends_with(".bin") && !n.contains("silero"))).collect();
    found.sort_by_key(|p| !p.to_string_lossy().contains("turbo"));
    found.first().map(|p| p.to_string_lossy().to_string())
}

fn transcribe(wav: &Path, peaks: &[f32]) -> Result<Vec<Word>, String> {
    let Some(model) = whisper_model() else { return Ok(vec![]) };
    let out = wav.with_extension("");
    let preset = dtw_preset(&model);
    run(Command::new("whisper-cli").args(["-m", &model, "-ojf", "-nfa", "-dtw", &preset, "-l", "auto", "-of"]).arg(&out).arg("-f").arg(wav))?;
    let text = std::fs::read_to_string(wav.with_extension("json")).map_err(|e| format!("no transcript written: {e}"))?;
    Ok(place(&parse_whisper(&text)?, peaks))
}

/// Make the working copy: H.264 `.mp4` for opaque clips, or straight-alpha VP9 `.webm` for transparent 3D plates.
fn convert(from: &Path, to: &Path, p: &Probed) -> Result<(), String> {
    if p.size.is_some() && p.has_alpha {
        if let Some(parent) = to.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        if p.is_vp9_webm {
            // FFmpeg's default native vp9 decoder drops WebM BlockAdditional alpha unless copied directly.
            std::fs::copy(from, to).map_err(|e| format!("cannot copy {}: {e}", from.display()))?;
            return Ok(());
        }
        let mut c = Command::new("ffmpeg");
        c.args(["-v", "error", "-y", "-i"]).arg(from).args([
            "-vf", "scale=-2:'min(2160,ih)',format=yuva420p",
            "-c:v", "libvpx-vp9", "-pix_fmt", "yuva420p", "-b:v", "0", "-crf", "24", "-g", "15", "-auto-alt-ref", "0",
        ]);
        if p.has_audio {
            c.args(["-c:a", "libopus", "-b:a", "160k"]);
        } else {
            c.arg("-an");
        }
        return run(c.arg(to)).map(|_| ());
    }
    let mut c = Command::new("ffmpeg");
    c.args(["-v", "error", "-y", "-i"]).arg(from);
    if p.size.is_some() {
        c.args(["-vf", "scale=-2:'min(2160,ih)',format=yuv420p", "-c:v", "libx264", "-preset", "veryfast", "-crf", "18", "-g", "15", "-movflags", "+faststart"]);
    } else {
        c.arg("-vn");
    }
    run(c.args(["-c:a", "aac", "-b:a", "192k"]).arg(to)).map(|_| ())
}

fn filmstrip(from: &Path, to: &Path, dur: f64) -> Result<(u32, f64), String> {
    // Browsers refuse pictures wider than 16,384 pixels, so at most 48 frames of 320.
    let count = (dur * 2.0).ceil().clamp(1.0, 48.0);
    let step = dur / count;
    let filter = format!("fps=1/{step:.5},scale=320:180:force_original_aspect_ratio=increase,crop=320:180,tile={count}x1");
    run(Command::new("ffmpeg").args(["-v", "error", "-y", "-i"]).arg(from).args(["-vf", &filter, "-frames:v", "1", "-q:v", "4"]).arg(to))?;
    Ok((count as u32, step))
}

pub fn import(dir: &Path, file: &Path, name: &str) -> Result<Media, String> {
    if !valid_id(name) {
        return Err(format!("bad source name {name:?}: use a-z, 0-9 and -"));
    }
    let src_probe = probe(file)?;
    let folder = dir.join("media");
    std::fs::create_dir_all(&folder).map_err(|e| format!("cannot make media folder: {e}"))?;
    let ext = match (src_probe.size.is_some(), src_probe.has_alpha) {
        (true, true) => "webm",
        (true, false) => "mp4",
        (false, _) => "m4a",
    };
    let target = format!("{name}.{ext}");
    convert(file, &folder.join(&target), &src_probe)?;
    let out_probe = probe(&folder.join(&target))?;
    let (dur, size, has_audio) = (out_probe.dur, out_probe.size, src_probe.has_audio);
    let (strip, strip_step) = match size {
        Some(_) => filmstrip(&folder.join(&target), &folder.join(format!("{name}-strip.jpg")), dur)?,
        None => (0, 0.0),
    };
    let (mut loud, mut words) = (vec![], vec![]);
    if has_audio {
        let rate = RATE.to_string();
        loud = peaks(&run(Command::new("ffmpeg").args(["-v", "error", "-i"]).arg(file).args(["-ac", "1", "-ar", &rate, "-f", "s16le", "-"]))?);
        let work = dir.join(".reel/import").join(name);
        std::fs::create_dir_all(&work).map_err(|e| format!("cannot make a work folder: {e}"))?;
        let wav = work.join("sound.wav");
        run(Command::new("ffmpeg").args(["-v", "error", "-y", "-i"]).arg(file).args(["-ac", "1", "-ar", "16000"]).arg(&wav))?;
        let heard = transcribe(&wav, &loud);
        let _ = std::fs::remove_dir_all(&work);
        words = heard?;
    }
    let (width, height) = size.unwrap_or((0, 0));
    Ok(Media { name: name.into(), file: target, dur, width, height, has_audio, strip, strip_step, peaks: loud, words, cutout: None, made: String::new() })
}
