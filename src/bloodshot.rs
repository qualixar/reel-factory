//! Render deterministic 3D MetalRT plates and run picture/audio QA with `bloodshot`.
//! Installed alongside `reel` by `install.sh`, so agents can verify a shot on the CPU
//! in milliseconds (`--lint --json`) and layer straight-alpha VP9 WebM 3D props onto the timeline.
use crate::{media, model::{valid_id, Media}, word};
use serde_json::{json, Value};
use std::{
    path::{Path, PathBuf},
    process::Command,
};

/// Find `bloodshot` in `BLOODSHOT_BIN`, `PATH`, or the folders `install.sh` uses.
pub fn find_bin() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("BLOODSHOT_BIN").map(PathBuf::from).filter(|p| p.is_file()) {
        return Some(p);
    }
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    let on_path = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect::<Vec<_>>()).unwrap_or_default();
    let extra = [
        home.join(".reel/tools/bin"),
        home.join(".local/bin"),
        home.join(".blood/bin"),
        PathBuf::from("/opt/homebrew/bin"),
        PathBuf::from("/usr/local/bin"),
    ];
    on_path.into_iter().chain(extra).map(|d| d.join("bloodshot")).find(|p| p.is_file())
}

pub struct Shot<'a> {
    /// `"word"`, a `.json` `bloodshot project` file, or a compiled `.blood` scene binary.
    pub film: &'a str,
    /// Source name in `media/` (e.g. `"cup3d"`).
    pub name: &'a str,
    pub size: (u32, u32),
    pub fps: u32,
    pub dur: Option<f64>,
    pub transparent: bool,
    /// Optional `KEY=VALUE` cue overrides (`--set`).
    pub sets: &'a [String],
}

fn check_set(kv: &str) -> Result<(), String> {
    let Some((k, v)) = kv.split_once('=') else {
        return Err(format!("--set {kv:?} must look like NAME=VALUE"));
    };
    let ok_key = !k.is_empty() && k.len() <= 48 && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    let ok_val = !v.is_empty() && v.len() <= 80 && !v.chars().any(char::is_control);
    if !ok_key || !ok_val {
        return Err(format!("unsafe --set value {kv:?}"));
    }
    Ok(())
}

fn run_lint(cmd: &mut Command) -> Result<(), String> {
    let out = cmd.output().map_err(|e| format!("cannot run bloodshot: {e}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    if !stdout.trim().is_empty() {
        return check_lint_json(&stdout);
    }
    if out.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&out.stderr);
    Err(format!("bloodshot lint failed: {}", stderr.trim()))
}
pub fn check_lint_json(raw: &str) -> Result<(), String> {
    let v: Value = serde_json::from_str(raw.trim()).map_err(|e| format!("bloodshot lint output was not JSON: {e}"))?;
    if v["clean"] == true {
        return Ok(());
    }
    let count = v["findings"]["total"].as_u64().unwrap_or(1);
    let first = v.get("first_defect").filter(|d| !d.is_null()).map(Value::to_string).unwrap_or_else(|| "defect reported".into());
    Err(format!("bloodshot pre-render check found {count} defect(s): {first}"))
}

enum Target {
    ProjectJson(PathBuf),
    Binary(PathBuf),
}

fn resolve_target(film: &str) -> Result<Target, String> {
    let p = Path::new(film);
    if p.extension().is_some_and(|e| e == "json") {
        let full = p.canonicalize().map_err(|e| format!("{film}: {e}"))?;
        return Ok(Target::ProjectJson(full));
    }
    if p.is_file() {
        let full = p.canonicalize().map_err(|e| format!("{film}: {e}"))?;
        return Ok(Target::Binary(full));
    }
    Err(format!(
        "unknown Bloodshot film {film:?}: use `word`, a `.json` Bloodshot project, or a compiled `.blood` scene executable"
    ))
}

/// The word shot brings the speaker and their sound with it, so it goes on the video track, with its landing under it.
fn word_shot(dir: &Path, shot: &Shot<'_>) -> Result<(Media, String), String> {
    let ask = word::read(shot.sets)?;
    let work = dir.join(".reel/bloodshot");
    std::fs::create_dir_all(&work).map_err(|e| format!("cannot create {}: {e}", work.display()))?;
    let file = work.join(format!("{}.mp4", shot.name));
    let hit = word::render(dir, &ask, shot.size, shot.fps, shot.dur, &file)?;
    let made = media::import(dir, &file, shot.name);
    let _ = std::fs::remove_file(&file);
    let m = Media { made: format!("word {}, metal {}, wall {}", ask.text, ask.metal, ask.wall), ..made? };
    let tip = format!("It lands at {hit:.2} s. To place it at 0 with its sound:\n{}\n{}",
        json!({"do": "add", "id": shot.name, "track": "video", "src": shot.name, "in": 0, "start": 0, "dur": (m.dur * 100.0).floor() / 100.0}),
        json!({"do": "add", "id": format!("{}-sound", shot.name), "track": "sound", "src": "landing", "start": ((hit - 0.3).max(0.0) * 100.0).round() / 100.0, "dur": 2.7f64.min(m.dur - (hit - 0.3).max(0.0))}));
    Ok((m, tip))
}

/// Run CPU pre-render lint (`~7-24 ms`), render the 3D MetalRT plate, and import it into `media/`. Also says what to do next, if there is something to say.
pub fn render_and_import(dir: &Path, shot: &Shot<'_>) -> Result<(Media, String), String> {
    if !valid_id(shot.name) {
        return Err(format!("bad source name {:?}: use a-z, 0-9 and -", shot.name));
    }
    if let Some(d) = shot.dur {
        if !(0.1..=120.0).contains(&d) {
            return Err("duration must be between 0.1 and 120 seconds".into());
        }
    }
    for kv in shot.sets {
        check_set(kv)?;
    }
    if shot.film == "word" { return word_shot(dir, shot) }
    let bin = find_bin().ok_or("bloodshot is not installed yet; run install.sh to set up the 3D MetalRT engine")?;
    let target = resolve_target(shot.film)?;

    let work = dir.join(".reel/bloodshot");
    std::fs::create_dir_all(&work).map_err(|e| format!("cannot create {}: {e}", work.display()))?;
    let ext = if shot.transparent { "webm" } else { "mp4" };
    let out_file = work.join(format!("{}.{ext}", shot.name));
    let _ = std::fs::remove_file(&out_file);

    let size_arg = format!("{}x{}", shot.size.0, shot.size.1);
    let fps_arg = shot.fps.to_string();
    let to_arg = shot.dur.map(|d| format!("{d:.3}s"));

    let add_common = |c: &mut Command| {
        c.args(["--size", &size_arg, "--fps", &fps_arg]);
        if let Some(t) = &to_arg {
            c.args(["--to", t]);
        }
        for kv in shot.sets {
            c.args(["--set", kv]);
        }
    };

    match &target {
        Target::Binary(exe) => {
            let mut lint = Command::new(exe);
            lint.args(["--lint", "--json"]);
            add_common(&mut lint);
            run_lint(&mut lint)?;

            let mut render = Command::new(exe);
            add_common(&mut render);
            if shot.transparent {
                render.arg("--transparent");
            }
            render.arg("-o").arg(&out_file);
            media::run(&mut render)?;
        }
        Target::ProjectJson(project) => {
            media::run(Command::new(&bin).args(["project", "validate", "--preflight"]).arg(project))?;
            let mut render = Command::new(&bin);
            render.args(["project", "render"]).arg(project);
            if let Some(d) = shot.dur {
                let frames = ((d * f64::from(shot.fps)).round() as u64).max(1);
                render.args(["--from", "0", "--to", &format!("f{frames}")]);
            }
            render.arg("-o").arg(&out_file);
            media::run(&mut render)?;
        }
    }

    let imported = media::import(dir, &out_file, shot.name);
    let _ = std::fs::remove_file(&out_file);
    imported.map(|m| (m, String::new()))
}

/// Run Bloodshot WCAG 2.3.1 flash, picture-health, and audio QA on a video file.
pub fn qa(video: &Path) -> Result<Value, String> {
    let bin = find_bin().ok_or("bloodshot is not installed yet; run install.sh")?;
    if !video.is_file() {
        return Err(format!("no video at {}", video.display()));
    }
    let out = Command::new(&bin)
        .args(["qa", "--video"])
        .arg(video)
        .args(["--check-audio", "--json"])
        .output()
        .map_err(|e| format!("cannot run bloodshot qa: {e}"))?;
    let text = String::from_utf8_lossy(&out.stdout);
    if let Ok(v) = serde_json::from_str::<Value>(text.trim()) {
        return Ok(v);
    }
    let err = String::from_utf8_lossy(&out.stderr);
    Err(format!("bloodshot qa failed: {}", err.trim()))
}

/// The findings in words. Loudness is advice; the rest are faults.
pub fn in_words(v: &Value) -> String {
    let mut out = vec![];
    for (part, name) in [("picture", "picture"), ("video_audio", "picture with sound"), ("audio", "sound")] {
        for (check, ok) in v[part]["checks"].as_object().into_iter().flatten() {
            if *ok != Value::Bool(false) { continue }
            out.push(match check.as_str() {
                "lufs" => format!("- loudness is {:.1} LUFS; phones and apps play at about -14, so {}", v[part]["integrated_lufs"].as_f64().unwrap_or(0.0), if v[part]["integrated_lufs"].as_f64().unwrap_or(0.0) < -14.0 { "raise the volume" } else { "lower the volume" }),
                "sof_chop" => "- the sound starts suddenly; begin a little before the first word".into(),
                "eof_chop" => "- the sound is cut off at the end; let it run a little longer".into(),
                "clipping" | "true_peak" => "- the sound is too loud in places and will crackle; lower the volume".into(),
                "clicks" => "- there are clicks in the sound".into(),
                other => format!("- the {name} did not pass the {} check", other.replace('_', " ")),
            });
        }
    }
    out.dedup();
    match (out.is_empty(), v["passed"] == true) {
        (true, true) => "Nothing wrong was found in the picture or the sound.".into(),
        (true, false) => "Something did not pass. For all the details: reel qa --json yes".into(),
        _ => out.join("\n"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lint_parser_accepts_clean_and_rejects_defects() {
        assert!(check_lint_json(r#"{"clean":true,"frames":120,"findings":{"total":0}}"#).is_ok());
        let err = check_lint_json(r#"{"clean":false,"findings":{"total":2},"first_defect":{"kind":"overflow","frame":14}}"#).unwrap_err();
        assert!(err.contains("2 defect(s)") && err.contains("overflow"), "{err}");
    }

    #[test]
    fn findings_are_said_in_words() {
        let bad = json!({"passed": false, "picture": {"checks": {"black": true}}, "audio": {"integrated_lufs": -19.2, "checks": {"lufs": false, "eof_chop": false, "dc": true}}});
        let said = in_words(&bad);
        assert!(said.contains("-19.2 LUFS") && said.contains("raise") && said.contains("cut off at the end") && !said.contains("dc"), "{said}");
        assert!(in_words(&json!({"passed": true, "audio": {"checks": {"dc": true}}})).starts_with("Nothing wrong"));
        assert!(in_words(&json!({"passed": false})).contains("--json"));
    }

    #[test]
    fn set_overrides_are_validated() {
        assert!(check_set("glaze=0.4").is_ok());
        assert!(check_set("CUT_MS=1500ms").is_ok());
        assert!(check_set("bad").is_err());
        assert!(check_set("-flag=1").is_err());
        assert!(check_set("k=a\nb").is_err());
    }
}
