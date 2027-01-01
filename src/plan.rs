//! Who does what. In one request every job has one owner at most, whatever the settings say.
use crate::model::Track;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Job {
    Cuts,
    Graphics,
    Sound,
}

pub const JOBS: [Job; 3] = [Job::Cuts, Job::Graphics, Job::Sound];

impl Job {
    pub fn tracks(self) -> &'static [Track] {
        match self {
            Job::Cuts => &[Track::Video, Track::Captions],
            Job::Graphics => &[Track::Graphics],
            Job::Sound => &[Track::Sound, Track::Music],
        }
    }
    pub fn name(self) -> &'static str {
        match self { Job::Cuts => "cuts and captions", Job::Graphics => "graphics", Job::Sound => "sound" }
    }
    /// Best first, when time does not decide.
    fn taste(self, agent: &str) -> usize {
        let order = match self {
            Job::Cuts => ["antigravity", "claude", "codex"],
            Job::Graphics => ["claude", "codex", "antigravity"],
            Job::Sound => ["codex", "antigravity", "claude"],
        };
        order.iter().position(|a| *a == agent).unwrap_or(order.len())
    }
}

/// An agent the person chose, and the jobs their settings let it do.
#[derive(Clone, Debug, PartialEq)]
pub struct Member {
    pub id: String,
    pub may: Vec<Job>,
}

#[derive(Serialize, Clone, Debug, PartialEq, Default)]
pub struct Split {
    /// Agent and its jobs.
    pub parts: Vec<(String, Vec<Job>)>,
    /// Jobs that no chosen agent may do.
    pub nobody: Vec<Job>,
    /// Chosen agents with nothing to do.
    pub idle: Vec<String>,
}

/// Times closer than this count as equal, so the split does not flip between two runs.
const ABOUT_THE_SAME: f64 = 15.0;

/// The best split. Everyone the person chose gets work if possible; then the soonest finish; then taste.
/// Three agents and three jobs make 27 ways at most, so every one is tried.
pub fn split(team: &[Member], jobs: &[Job], secs: &dyn Fn(&str, &[Job]) -> f64) -> Split {
    let (jobs, nobody): (Vec<Job>, Vec<Job>) = jobs.iter().partition(|j| team.iter().any(|m| m.may.contains(j)));
    let mut best: Option<((usize, u64, usize), Vec<usize>)> = None;
    for n in 0..team.len().pow(jobs.len() as u32) {
        let mut rest = n;
        let who: Vec<usize> = jobs.iter().map(|_| { let w = rest % team.len(); rest /= team.len(); w }).collect();
        if who.iter().zip(&jobs).any(|(w, j)| !team[*w].may.contains(j)) {
            continue;
        }
        let of = |w: usize| -> Vec<Job> { jobs.iter().zip(&who).filter(|(_, x)| **x == w).map(|(j, _)| *j).collect() };
        let loads: Vec<Vec<Job>> = (0..team.len()).map(of).collect();
        let idle = loads.iter().filter(|l| l.is_empty()).count();
        // They work side by side, so the film is done when the slowest one is.
        let finish = loads.iter().zip(team).filter(|(l, _)| !l.is_empty()).map(|(l, m)| secs(&m.id, l)).fold(0.0, f64::max);
        let taste = jobs.iter().zip(&who).map(|(j, w)| j.taste(&team[*w].id)).sum();
        let cost = (idle, (finish / ABOUT_THE_SAME).round() as u64, taste);
        if best.as_ref().is_none_or(|(b, _)| cost < *b) {
            best = Some((cost, who));
        }
    }
    let who = best.map(|b| b.1).unwrap_or_default();
    let load = |i: usize| -> Vec<Job> { jobs.iter().zip(&who).filter(|(_, w)| **w == i).map(|(j, _)| *j).collect() };
    let (busy, idle): (Vec<usize>, Vec<usize>) = (0..team.len()).partition(|i| !load(*i).is_empty());
    Split { parts: busy.iter().map(|i| (team[*i].id.clone(), load(*i))).collect(), nobody, idle: idle.iter().map(|i| team[*i].id.clone()).collect() }
}

/// The jobs a change is about, from the words in it. None named means it could be any of them.
pub fn about(request: &str) -> Vec<Job> {
    let text = request.to_lowercase();
    let words: Vec<&str> = text.split(|c: char| !c.is_alphanumeric() && c != '\'').collect();
    let says = |list: &[&str]| words.iter().any(|w| list.iter().any(|k| w == k || w.strip_suffix('s') == Some(k)));
    let mut out = vec![];
    if says(&["cut", "trim", "shorter", "longer", "pause", "silence", "caption", "subtitle", "zoom", "crop"]) { out.push(Job::Cuts) }
    if says(&["title", "graphic", "picture", "image", "scene", "billboard", "factory", "3d", "text", "logo", "color", "colour", "animation", "counter", "card", "line", "headline"]) { out.push(Job::Graphics) }
    if says(&["sound", "music", "volume", "louder", "quieter", "whoosh", "song", "beat", "sfx"]) { out.push(Job::Sound) }
    if out.is_empty() { JOBS.to_vec() } else { out }
}

/// A change to a film that exists goes to one agent if one may do all of it, so nobody trips over anybody.
pub fn change(team: &[Member], request: &str, secs: &dyn Fn(&str, &[Job]) -> f64) -> Split {
    let jobs = about(request);
    let able = team.iter().filter(|m| jobs.iter().all(|j| m.may.contains(j)));
    match able.min_by_key(|m| (jobs.iter().map(|j| j.taste(&m.id)).sum::<usize>(), Job::Graphics.taste(&m.id))) {
        Some(m) => Split { parts: vec![(m.id.clone(), jobs)], nobody: vec![], idle: team.iter().filter(|x| x.id != m.id).map(|x| x.id.clone()).collect() },
        None => split(team, &jobs, secs),
    }
}

/// How long a finished run took, kept so the next split is based on this computer and not on guesses.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Time {
    pub agent: String,
    pub model: String,
    pub effort: String,
    pub jobs: Vec<Job>,
    pub secs: f64,
}

pub fn load_times(file: &Path) -> Vec<Time> {
    std::fs::read_to_string(file).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

pub fn add_time(file: &Path, t: Time) -> Result<(), String> {
    let mut all = load_times(file);
    all.push(t);
    let from = all.len().saturating_sub(300);
    crate::engine::write_atomic(file, &serde_json::to_string(&all[from..]).map_err(|e| e.to_string())?)
}

/// The middle of the last five runs like this one, if there are any.
pub fn measured(times: &[Time], agent: &str, model: &str, effort: &str, jobs: &[Job]) -> Option<f64> {
    let mut last: Vec<f64> = times.iter().rev().filter(|t| t.agent == agent && t.model == model && t.effort == effort && t.jobs == jobs).take(5).map(|t| t.secs).collect();
    last.sort_by(f64::total_cmp);
    last.get(last.len() / 2).copied()
}

/// Before anything is measured: about what these took on 1 January 2027.
pub fn guess(agent: &str, jobs: &[Job]) -> f64 {
    let start = match agent { "claude" => 15.0, "antigravity" => 35.0, _ => 30.0 };
    start + jobs.iter().map(|j| if *j == Job::Graphics { 30.0 } else { 15.0 }).sum::<f64>()
}
