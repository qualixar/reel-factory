//! What is wrong with the film as it is now, in words the person can act on.
use crate::{engine::State, fx, model::*};

const SMALL: f64 = 0.05;

pub fn problems(state: &State, media: &[Media]) -> Vec<String> {
    let mut out = vec![];
    let on = |t: Track| { let mut v: Vec<&Clip> = state.clips.values().filter(|c| c.track == t).collect(); v.sort_by(|a, b| a.start.total_cmp(&b.start)); v };
    let videos = on(Track::Video);
    let cover = state.clips.values().any(|c| fx::SETS.contains(&c.fx.as_str()));
    let end = videos.iter().map(|c| c.end()).fold(0.0, f64::max);
    let mut at = 0.0;
    for v in &videos {
        if v.start > at + SMALL { out.push(format!("No picture from {at:.1} to {:.1} s.", v.start)) }
        if v.start < at - SMALL { out.push(format!("Two video clips overlap at {:.1} s.", v.start)) }
        at = f64::max(at, v.end());
    }
    if videos.is_empty() && !state.clips.is_empty() { out.push("There is no video clip yet.".into()) }
    for pair in on(Track::Captions).windows(2) {
        if pair[1].start < pair[0].end() - SMALL { out.push(format!("Two captions at once at {:.1} s.", pair[1].start)) }
    }
    let mut beats: Vec<&Clip> = state.clips.values().filter(|c| fx::of_set(&c.fx) && !fx::SETS.contains(&c.fx.as_str())).collect();
    beats.sort_by(|a, b| a.start.total_cmp(&b.start));
    for pair in beats.windows(2) {
        if pair[1].start < pair[0].end() - SMALL { out.push(format!("The moments {} and {} overlap at {:.1} s.", pair[0].fx, pair[1].fx, pair[1].start)) }
    }
    for (i, b) in beats.iter().enumerate() {
        if !b.fx.starts_with("worlds-") && beats[..i].iter().any(|x| x.fx == b.fx) { out.push(format!("{} is used twice; only the first one plays.", b.fx)) }
    }
    if !beats.is_empty() && !cover { out.push("There are 3D moments but no 3D set for them.".into()) }
    // A set or an end card may run on a little after the last clip; more than that is an empty tail.
    if !videos.is_empty() && state.duration() > end + 3.0 { out.push(format!("The film runs {:.1} s past the last clip.", state.duration() - end)) }
    for c in state.clips.values().filter(|c| matches!(c.track, Track::Video | Track::Sound | Track::Music)) {
        if fx::sound(&c.src).is_none() && !media.iter().any(|m| m.name == c.src) { out.push(format!("{} uses {}, which is gone.", c.id, c.src)) }
    }
    for c in state.clips.values().filter(|c| c.fx == "plate") {
        if !media.iter().any(|m| m.name == c.text && m.width > 0) { out.push(format!("{} uses 3D plate {}, which is gone.", c.id, c.text)) }
    }
    if state.clips.values().any(|c| c.fx == "custom" && !state.scenes.contains_key(&c.id)) { out.push("A scene was announced but never drawn.".into()) }
    if !state.parked.is_empty() { out.push(format!("{} hidden, because the words under {} were cut out.", if state.parked.len() == 1 { "1 piece is".into() } else { format!("{} pieces are", state.parked.len()) }, if state.parked.len() == 1 { "it" } else { "them" })) }
    out
}
