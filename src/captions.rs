//! Caption clips from a transcript, following the cuts on the video track.
use crate::{engine::State, model::*};
use serde_json::{json, Map, Value};

const MAX_GAP: f64 = 0.55;
const HOLD: f64 = 0.25;

/// A transcript word placed on the edited timeline.
#[derive(Clone, Debug, PartialEq)]
struct Placed {
    w: String,
    s: f64,
    e: f64,
    cut_end: f64,
}

fn place(src: &str, state: &State, words: &[Word]) -> Vec<Placed> {
    let mut cuts: Vec<&Clip> = state.clips.values().filter(|c| c.track == Track::Video && c.src == src && c.params.get("mute").and_then(Value::as_bool) != Some(true)).collect();
    cuts.sort_by(|a, b| a.start.total_cmp(&b.start));
    let mut out = vec![];
    for cut in cuts {
        let (lo, hi) = (cut.from, cut.from + cut.dur);
        for w in words.iter().filter(|w| (w.s + w.e) / 2.0 >= lo && (w.s + w.e) / 2.0 < hi) {
            let at = |t: f64| (t.clamp(lo, hi) - lo) + cut.start;
            out.push(Placed { w: w.w.clone(), s: at(w.s), e: at(w.e), cut_end: cut.end() });
        }
    }
    out
}

/// Split into phrases at pauses, cuts and punctuation, then share each phrase out evenly,
/// so a caption is never one stray word left over from the last.
fn group(words: &[Placed], max: usize) -> Vec<Vec<Placed>> {
    let mut phrases: Vec<Vec<Placed>> = vec![];
    for w in words {
        let joins = phrases.last().and_then(|p| p.last()).is_some_and(|last| {
            w.s - last.e < MAX_GAP && !last.w.ends_with(['.', '?', '!', ',']) && last.cut_end == w.cut_end
        });
        match phrases.last_mut() {
            Some(p) if joins => p.push(w.clone()),
            _ => phrases.push(vec![w.clone()]),
        }
    }
    phrases.iter().flat_map(|p| share(p, max)).collect()
}

fn share(phrase: &[Placed], max: usize) -> Vec<Vec<Placed>> {
    let parts = phrase.len().div_ceil(max);
    (0..parts).map(|i| phrase[i * phrase.len() / parts..(i + 1) * phrase.len() / parts].to_vec()).collect()
}

fn round(n: f64) -> f64 {
    (n * 1000.0).round() / 1000.0
}

pub fn from_transcript(src: &str, fx: &str, max: usize, state: &State, media: &[Media]) -> Result<Vec<Op>, String> {
    let m = media.iter().find(|m| m.name == src).ok_or_else(|| format!("no source {src:?}"))?;
    if m.words.is_empty() {
        return Err(format!("{src} has no transcript"));
    }
    let placed = place(src, state, &m.words);
    if placed.is_empty() {
        return Err(format!("put {src} on the video track first; captions follow its cuts"));
    }
    let groups = group(&placed, if max == 0 { 3 } else { max.min(8) });
    let starts: Vec<f64> = groups.iter().map(|g| g[0].s).collect();
    let fx = if fx.is_empty() { "caption-pop" } else { fx };
    // Captions made earlier from this source go; ones the person changed stay, and nothing is put on top of them.
    let of_source = |c: &Clip| c.track == Track::Captions && c.params.get("auto").and_then(Value::as_str) == Some(src);
    let all = || state.clips.values().chain(state.parked.values());
    let mut ops: Vec<Op> = all().filter(|c| of_source(c) && !c.kept).map(|c| Op::Remove { id: c.id.clone() }).collect();
    let taken = |id: &str| all().any(|c| c.id == id && !(of_source(c) && !c.kept));
    let covered = |g: &[Placed]| { let mid = (g[0].s + g[g.len() - 1].e) / 2.0; state.clips.values().any(|c| c.track == Track::Captions && c.kept && mid >= c.start && mid < c.end()) };
    let mut ids = (1..).map(|n| format!("cap-{n}")).filter(|id| !taken(id));
    for (i, g) in groups.iter().enumerate().filter(|(_, g)| !covered(g)) {
        let id = ids.next().unwrap_or_default();
        ops.push(to_add(id, g, starts.get(i + 1).copied(), fx, src, max));
    }
    Ok(ops)
}

/// The same captions for the cut as it is now: every source that has them, in its own style.
pub fn again(state: &State, media: &[Media]) -> Vec<Op> {
    let mut styles: Vec<(String, String, usize)> = vec![];
    for c in state.clips.values().filter(|c| c.track == Track::Captions && !c.kept) {
        let Some(src) = c.params.get("auto").and_then(Value::as_str) else { continue };
        if !styles.iter().any(|s| s.0 == src) {
            styles.push((src.into(), c.fx.clone(), c.num("max", 0.0) as usize));
        }
    }
    styles.iter().flat_map(|(src, fx, max)| {
        from_transcript(src, fx, *max, state, media).unwrap_or_else(|_| {
            // Nothing of this source is left in the film.
            state.clips.values().filter(|c| !c.kept && c.params.get("auto").and_then(Value::as_str) == Some(src)).map(|c| Op::Remove { id: c.id.clone() }).collect()
        })
    }).collect()
}

fn to_add(id: String, g: &[Placed], next: Option<f64>, fx: &str, src: &str, max: usize) -> Op {
    let (start, last) = (g[0].s, &g[g.len() - 1]);
    let end = (last.e + HOLD).min(next.unwrap_or(f64::MAX)).max(start + 0.12).min(last.cut_end).max(start + 0.04);
    let words: Vec<_> = g.iter().map(|w| json!([w.w, round(w.s - start), round(w.e - start)])).collect();
    let clip = Clip {
        id,
        track: Track::Captions,
        start: round(start),
        dur: round(end - start),
        text: g.iter().map(|w| w.w.as_str()).collect::<Vec<_>>().join(" "),
        fx: fx.into(),
        params: Map::from_iter([("words".to_string(), json!(words)), ("auto".to_string(), json!(src)), ("max".to_string(), json!(max))]),
        ..Clip::blank()
    };
    Op::Add { clip }
}
