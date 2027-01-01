//! Everything we ask of HyperFrames itself: its blocks, its checks and its renderer.
use crate::{fx, model::*};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{path::Path, process::Stdio};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, BufReader},
    process::Command,
};

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Block {
    pub name: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default, rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub duration: Option<f64>,
    #[serde(default)]
    pub dimensions: Option<Value>,
}

fn hyperframes(dir: &Path) -> Command {
    let mut c = Command::new("hyperframes");
    c.current_dir(dir).stdin(Stdio::null()).kill_on_drop(true);
    c
}

/// The public registry: about 450 blocks and components, Apache-2.0.
pub async fn catalog() -> Result<Vec<Block>, String> {
    let out = hyperframes(Path::new(".")).args(["catalog", "--json"]).output().await.map_err(|e| format!("cannot run hyperframes: {e}"))?;
    serde_json::from_slice(&out.stdout).map_err(|e| format!("hyperframes catalog: {e}"))
}

/// Blocks matching every word, best matches first.
pub fn search<'a>(all: &'a [Block], query: &str, limit: usize) -> Vec<&'a Block> {
    let words: Vec<String> = query.to_lowercase().split_whitespace().map(String::from).collect();
    let score = |b: &Block| -> Option<usize> {
        let (name, rest) = (format!("{} {}", b.name, b.title).to_lowercase(), format!("{} {}", b.description, b.tags.join(" ")).to_lowercase());
        words.iter().try_fold(0, |sum, w| if name.contains(w) { Some(sum + 3) } else if rest.contains(w) { Some(sum + 1) } else { None })
    };
    let mut hits: Vec<(usize, &Block)> = all.iter().filter(|b| b.kind == "block").filter_map(|b| score(b).map(|s| (s, b))).collect();
    hits.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.name.cmp(&b.1.name)));
    hits.into_iter().take(limit).map(|(_, b)| b).collect()
}

/// Read `attr="123"` from the first place it appears.
fn number_attr(html: &str, attr: &str) -> Option<f64> {
    let at = html.find(&format!("{attr}=\""))? + attr.len() + 2;
    html[at..].split('"').next()?.parse().ok()
}

/// Install the blocks a batch needs and fit each one to the frame.
pub async fn prepare(dir: &Path, project: &Project, ops: &mut [Op]) -> Result<(), String> {
    for op in ops.iter_mut() {
        let Op::Add { clip } = op else { continue };
        let Some(name) = fx::block(&clip.fx).map(String::from) else { continue };
        let file = dir.join(format!("compositions/{name}.html"));
        if !file.exists() {
            let out = hyperframes(dir).args(["add", &name, "--json", "--no-clipboard"]).output().await.map_err(|e| format!("cannot run hyperframes: {e}"))?;
            if !file.exists() {
                let text = String::from_utf8_lossy(&out.stdout).chars().take(300).collect::<String>();
                return Err(format!("HyperFrames has no usable block {name:?}: {text}"));
            }
        }
        let html = std::fs::read_to_string(&file).map_err(|e| e.to_string())?;
        fit(clip, project, number_attr(&html, "data-width").unwrap_or(1920.0), number_attr(&html, "data-height").unwrap_or(1080.0));
    }
    Ok(())
}

/// Scale a block to the frame's width and centre it, unless the agent placed it.
fn fit(clip: &mut Clip, project: &Project, w: f64, h: f64) {
    let scale = clip.num("scale", (f64::from(project.width) / w).min(f64::from(project.height) / h));
    let mut put = |k: &str, v: f64| {
        clip.params.entry(k).or_insert(json!((v * 1000.0).round() / 1000.0));
    };
    put("width", w);
    put("height", h);
    put("scale", scale);
    put("x", (f64::from(project.width) - w * scale) / 2.0);
    put("y", (f64::from(project.height) - h * scale) / 2.0);
}

/// The last percentage on a line of renderer output.
fn percent(line: &str) -> Option<u8> {
    let end = line.rfind('%')?;
    let digits: String = line[..end].chars().rev().take_while(|c| c.is_ascii_digit() || *c == '.').collect::<Vec<_>>().into_iter().rev().collect();
    digits.parse::<f64>().ok().filter(|p| (0.0..=100.0).contains(p)).map(|p| p as u8)
}

/// Render the whole project. `progress` gets 0 to 100.
pub async fn render(dir: &Path, out: &str, quality: &str, progress: impl Fn(u8)) -> Result<(), String> {
    let fps = crate::engine::Engine::look(dir)?.project.fps.to_string();
    let mut child = hyperframes(dir)
        .args(["render", ".", "-o", out, "--quality", quality, "--fps", &fps])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("cannot run hyperframes: {e}"))?;
    let stderr = child.stderr.take().ok_or("no error stream")?;
    let errors = tokio::spawn(async move {
        let mut s = String::new();
        let _ = BufReader::new(stderr).read_to_string(&mut s).await;
        s
    });
    let mut reader = BufReader::new(child.stdout.take().ok_or("no output stream")?);
    let (mut chunk, mut tail) = (vec![], String::new());
    while reader.read_until(b'\r', &mut chunk).await.map_err(|e| e.to_string())? > 0 {
        let text = String::from_utf8_lossy(&chunk).to_string();
        text.lines().filter_map(percent).for_each(&progress);
        tail = text;
        chunk.clear();
    }
    let status = child.wait().await.map_err(|e| e.to_string())?;
    if status.success() && dir.join(out).exists() {
        return Ok(());
    }
    let err = errors.await.unwrap_or_default();
    let all = format!("{tail}\n{err}");
    Err(format!("render failed: {}", all.lines().rev().filter(|l| !l.trim().is_empty()).take(4).collect::<Vec<_>>().join(" / ")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_progress() {
        assert_eq!(percent("  ██████ 42% capturing"), Some(42));
        assert_eq!(percent("done 7.6%"), Some(7));
        assert_eq!(percent("no number here"), None);
    }

    #[test]
    fn a_wide_block_is_scaled_and_centred_but_agents_can_override() {
        let mut c: Clip = serde_json::from_value(json!({"id":"b","track":"graphics","start":0,"dur":2,"fx":"block:x"})).unwrap();
        fit(&mut c, &Project::default(), 1920.0, 1080.0);
        assert_eq!((c.num("scale", 0.0), c.num("x", -1.0)), (0.563, 0.0));
        assert!((c.num("y", 0.0) - 656.25).abs() < 0.01);
        let mut c: Clip = serde_json::from_value(json!({"id":"b","track":"graphics","start":0,"dur":2,"fx":"block:x","params":{"y":10}})).unwrap();
        fit(&mut c, &Project::default(), 1080.0, 1920.0);
        assert_eq!((c.num("scale", 0.0), c.num("y", -1.0)), (1.0, 10.0));
    }

    #[test]
    fn search_needs_every_word_and_ranks_names_first() {
        let b = |n: &str, d: &str| Block { name: n.into(), title: String::new(), description: d.into(), kind: "block".into(), tags: vec![], duration: None, dimensions: None };
        let all = [b("other", "a chart"), b("chart-pop", "bars"), b("z", "nothing")];
        let names: Vec<_> = search(&all, "chart", 9).iter().map(|b| b.name.clone()).collect();
        assert_eq!(names, ["chart-pop", "other"]);
        assert!(search(&all, "chart missing", 9).is_empty());
    }
}
