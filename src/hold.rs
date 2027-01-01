//! What a graphic or a sound holds on to, so it stays on its word when the cut changes.
use crate::{engine::State, model::*};

const NEAR: f64 = 0.05;

/// To a tenth of a millisecond, so the log reads back exactly.
fn tidy(n: f64) -> f64 {
    (n * 10_000.0).round() / 10_000.0
}

fn videos(state: &State) -> Vec<&Clip> {
    let mut v: Vec<&Clip> = state.clips.values().filter(|c| c.track == Track::Video).collect();
    v.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.id.cmp(&b.id)));
    v
}

fn last_end(videos: &[&Clip]) -> f64 {
    videos.iter().map(|c| c.end()).fold(0.0, f64::max)
}

/// What `clip` holds on to, read from the cut its author was looking at.
pub fn of(seen: &State, clip: &Clip) -> Option<Hold> {
    let videos = videos(seen);
    if clip.track == Track::Video || videos.is_empty() {
        return None;
    }
    let end = last_end(&videos);
    let at = videos.iter().max_by(|a, b| a.end().total_cmp(&b.end())).map(|v| Last { src: v.src.clone(), t: tidy(v.from + v.dur), clip: v.id.clone() });
    if clip.start <= NEAR && clip.end() >= end * 0.8 {
        return Some(Hold::Whole { tail: tidy(clip.end() - end), at });
    }
    if let Some(v) = videos.iter().rev().find(|v| clip.start >= v.start && clip.start < v.end()) {
        return Some(Hold::Word { src: v.src.clone(), t: tidy(v.from + clip.start - v.start), clip: v.id.clone() });
    }
    (clip.start >= end - 1e-6).then(|| Hold::End { after: tidy(clip.start - end), at })
}

/// Where that end is now. Footage added behind it does not move what was already planned there;
/// trimming or splitting the clip does.
fn end_of(videos: &[&Clip], at: Option<&Last>) -> f64 {
    let Some(l) = at else { return last_end(videos) };
    let same = |v: &&&Clip| v.src == l.src;
    videos.iter().filter(same).find(|v| v.id == l.clip && (v.from + v.dur - l.t).abs() < 0.002)
        .or_else(|| videos.iter().filter(same).find(|v| v.from < l.t - 1e-6 && l.t <= v.from + v.dur + 0.002))
        .map_or_else(|| last_end(videos), |v| v.start + l.t - v.from)
}

/// Where a clip belongs now: start and length. `None` when its moment has been cut out.
fn place(videos: &[&Clip], clip: &Clip, hold: &Hold, media: &[Media]) -> Option<(f64, f64)> {
    match hold {
        Hold::End { after, at } => Some(((end_of(videos, at.as_ref()) + after).max(0.0), clip.dur)),
        Hold::Whole { tail, at } => {
            // Something planned to run well past the footage keeps its length when footage is put under it.
            let end = if *tail > 3.0 { end_of(videos, at.as_ref()) } else { last_end(videos) };
            let most = media.iter().find(|m| m.name == clip.src).map_or(f64::MAX, |m| m.dur - clip.from);
            Some((0.0, (end + tail).min(most).max(0.5)))
        }
        Hold::Word { src, t, clip: home } => {
            let at = |v: &&&Clip| v.src == *src && *t >= v.from - 1e-6 && *t < v.from + v.dur;
            let time = |v: &Clip| v.start + t - v.from;
            // The same piece of video if it still has the word, else the closest other one that does.
            let found = videos.iter().filter(at).min_by(|a, b| {
                let far = |v: &Clip| (v.id != *home, (time(v) - clip.start).abs());
                let ((x, p), (y, q)) = (far(a), far(b));
                x.cmp(&y).then(p.total_cmp(&q))
            })?;
            Some((time(found).max(0.0), clip.dur))
        }
    }
}

/// Put everything back on its moment. Clips whose moment is gone are parked, and return if it does.
pub fn reflow(state: &mut State, media: &[Media]) {
    let moved: Vec<(String, Option<(f64, f64)>)> = {
        let videos = videos(state);
        if videos.is_empty() {
            return;
        }
        state.clips.values().chain(state.parked.values()).filter_map(|c| Some((c.id.clone(), place(&videos, c, c.hold.as_ref()?, media)))).collect()
    };
    for (id, to) in moved {
        let Some(mut c) = state.clips.remove(&id).or_else(|| state.parked.remove(&id)) else { continue };
        match to {
            Some((start, dur)) => {
                (c.start, c.dur) = (tidy(start), tidy(dur));
                state.clips.insert(id, c);
            }
            None => { state.parked.insert(id, c); }
        }
    }
}

/// Where the talking really starts. A word or two and then a long silence, right at the beginning, is a false start.
fn first_word(words: &[Word]) -> Option<&Word> {
    let again = (1..=2).find(|i| words.len() > i + 4 && words[*i].s - words[i - 1].e >= 0.9 && words[*i].s < words[0].s + 3.0);
    words.get(again.unwrap_or(0))
}

/// The first cut: the source as spoken, without the silence before the first word and after the last.
pub fn first_cut(request: &str, media: &[Media]) -> Option<Op> {
    let asked = request.to_lowercase();
    let named = |m: &Media| asked.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-')).any(|w| w == m.name);
    let m = media.iter().filter(|m| m.width > 0).max_by(|a, b| {
        let rank = |m: &Media| (!m.words.is_empty() && named(m), m.words.len());
        rank(a).cmp(&rank(b)).then(b.name.cmp(&a.name))
    })?;
    let (from, to) = match (first_word(&m.words), m.words.last()) {
        (Some(a), Some(b)) => ((a.s - 0.25).max(0.0), (b.e + 0.35).min(m.dur)),
        _ => (0.0, m.dur),
    };
    let clip = Clip { id: "v1".into(), track: Track::Video, start: 0.0, dur: tidy((to - from).clamp(0.5, 90.0)), src: m.name.clone(), from: tidy(from), ..Clip::blank() };
    Some(Op::Add { clip })
}
