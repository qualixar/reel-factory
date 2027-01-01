//! Render deterministic 3D MetalRT plates and run picture/audio QA with `bloodshot`.
//! Installed alongside `reel` by `install.sh`, so agents can verify a shot on the CPU
//! in milliseconds (`--lint --json`) and layer straight-alpha VP9 WebM 3D props onto the timeline.
use crate::{media, model::{valid_id, Media}};
use serde_json::Value;
use std::{
    path::{Path, PathBuf},
    process::Command,
};

const BUILTIN_FILMS: &[&str] = &["celadon", "copper_relay"];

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
    /// `"celadon"`, `"copper_relay"`, a `.json` `bloodshot project` file, or a compiled `.blood` scene binary.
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
    Builtin(String),
    ProjectJson(PathBuf),
    Binary(PathBuf),
}

fn resolve_target(film: &str) -> Result<Target, String> {
    if BUILTIN_FILMS.contains(&film) {
        return Ok(Target::Builtin(film.to_string()));
    }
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
        "unknown Bloodshot film {film:?}: use `celadon`, `copper_relay`, a `.json` Bloodshot project, or a compiled `.blood` scene executable"
    ))
}

/// Run CPU pre-render lint (`~7-24 ms`), render the 3D MetalRT plate, and import it into `media/`.
pub fn render_and_import(dir: &Path, shot: &Shot<'_>) -> Result<Media, String> {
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
        Target::Builtin(name) => {
            let mut lint = Command::new(&bin);
            lint.args(["demo", name, "--lint", "--json"]);
            add_common(&mut lint);
            run_lint(&mut lint)?;

            let mut render = Command::new(&bin);
            render.args(["demo", name]);
            add_common(&mut render);
            if shot.transparent {
                render.arg("--transparent");
            }
            render.arg("-o").arg(&out_file);
            media::run(&mut render)?;
        }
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
    imported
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
    fn set_overrides_are_validated() {
        assert!(check_set("glaze=0.4").is_ok());
        assert!(check_set("CUT_MS=1500ms").is_ok());
        assert!(check_set("bad").is_err());
        assert!(check_set("-flag=1").is_err());
        assert!(check_set("k=a\nb").is_err());
    }
}
