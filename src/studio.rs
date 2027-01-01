//! What the person can do from the browser alone: choose agents, sign in, ask for a reel, bring in files, save a recording.
use crate::{
    agents::{self, Settings, Step, Task},
    bloodshot as bshot, cutout, hold, media,
    model::*,
    plan::{self, Job},
    server::{token, App, Run},
};
use axum::{
    body::Body,
    extract::{Query, State as Ctx},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    path::{Path, PathBuf},
    process::Stdio,
    sync::{atomic::{AtomicUsize, Ordering}, Arc},
    time::{Duration, Instant},
};
use tokio::{io::{AsyncBufReadExt, AsyncWriteExt, BufReader}, process::Child};
use tokio_stream::StreamExt;

type Reply = Result<Response, (StatusCode, String)>;
const LONGEST_RUN: Duration = Duration::from_secs(20 * 60);
/// Even an agent that thinks hard says something in this time.
const LONGEST_SILENCE: Duration = Duration::from_secs(5 * 60);
const BIGGEST_FILE: u64 = 8_000_000_000;

fn bad(e: impl ToString) -> (StatusCode, String) {
    (StatusCode::BAD_REQUEST, e.to_string())
}
fn reply(v: Value) -> Response {
    axum::Json(v).into_response()
}

pub async fn overview(Ctx(app): Ctx<Arc<App>>, Query(q): Query<Look>) -> Response {
    if q.refresh { app.shared.refresh_offers(true).await; }
    let (a, b, c) = tokio::join!(agents::status(&agents::KINDS[0]), agents::status(&agents::KINDS[1]), agents::status(&agents::KINDS[2]));
    let powers: Vec<Value> = agents::POWERS.iter().map(|(id, about, site)| json!({"id": id, "about": about, "site": site, "installed": agents::power(id).is_some()})).collect();
    let reel = std::env::current_exe().unwrap_or_default();
    let (settings, times) = (app.settings(), plan::load_times(&app.shared.times()));
    let with = |mut v: Value| {
        let id = v["id"].as_str().unwrap_or("").to_string();
        let (model, effort) = settings.pick(&id);
        v["offers"] = json!(settings.offers(&id));
        v["uses"] = json!({"model": model, "effort": effort});
        v["times"] = json!(plan::JOBS.iter().filter_map(|j| Some((format!("{j:?}").to_lowercase(), plan::measured(&times, &id, &model, &effort, &[*j])?.round()))).collect::<std::collections::BTreeMap<_, _>>());
        v
    };
    reply(json!({
        "agents": [with(a), with(b), with(c)], "settings": settings, "powers": powers, "working": app.working(),
        "words": media::whisper_model().is_some(), "reel": reel,
    }))
}

#[derive(Deserialize)]
pub struct Look {
    #[serde(default)]
    refresh: bool,
}

pub async fn save(Ctx(app): Ctx<Arc<App>>, body: String) -> Reply {
    let next: Settings = serde_json::from_str(&body).map_err(bad)?;
    app.shared.save_settings(next).map_err(bad)?;
    Ok(reply(json!({"ok": true})))
}

#[derive(Deserialize)]
pub struct Which {
    agent: String,
}

/// Start the tool's own sign-in and report how it went.
pub async fn login(Ctx(app): Ctx<Arc<App>>, Query(w): Query<Which>) -> Reply {
    let k = agents::kind(&w.agent).ok_or_else(|| bad("no such agent"))?;
    let mut child = agents::login(k).map_err(bad)?.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).kill_on_drop(true).spawn().map_err(bad)?;
    tokio::spawn(async move {
        let ended = tokio::time::timeout(Duration::from_secs(600), child.wait()).await;
        let ok = matches!(ended, Ok(Ok(s)) if s.success());
        app.tell(json!({"type": "login", "agent": k.id, "ok": ok}));
    });
    Ok(reply(json!({"ok": true})))
}

#[derive(Deserialize)]
pub struct Ask {
    #[serde(default)]
    text: String,
    agents: Vec<String>,
    #[serde(default)]
    at: Option<f64>,
    /// Start the film again instead of changing it.
    #[serde(default)]
    again: bool,
}

/// One request at work: who is on it, and what is still owed.
pub struct Team {
    request: String,
    build: bool,
    members: Vec<plan::Member>,
    /// Who has which jobs now.
    parts: Vec<(String, Vec<Job>)>,
    /// Jobs that were started and did not arrive, and by whom. Nobody gets the same job twice.
    tried: Vec<(Job, String)>,
    /// Jobs waiting for an agent that is still busy.
    waiting: Vec<Job>,
}

/// The split for a request, decided the same way for the preview and for the real thing.
fn decide(app: &App, a: &Ask) -> Result<(bool, Vec<plan::Member>, plan::Split), String> {
    let mut ids = a.agents.clone();
    ids.sort();
    ids.dedup();
    if let Some(no) = ids.iter().find(|id| agents::kind(id).is_none()) { return Err(format!("no agent {no:?}")) }
    let (settings, times) = (app.settings(), plan::load_times(&app.shared.times()));
    let team: Vec<plan::Member> = ids.iter().map(|id| settings.member(id)).collect();
    let secs = |id: &str, jobs: &[Job]| { let (m, e) = settings.pick(id); plan::measured(&times, id, &m, &e, jobs).unwrap_or_else(|| plan::guess(id, jobs)) };
    let build = a.again || app.contents().1 == 0;
    let split = if team.is_empty() { plan::Split::default() } else if build { plan::split(&team, &plan::JOBS, &secs) } else { plan::change(&team, &a.text, &secs) };
    Ok((build, team, split))
}

fn told(split: &plan::Split, build: bool) -> Value {
    let part = |(id, jobs): &(String, Vec<Job>)| json!({"agent": id, "jobs": jobs, "does": jobs.iter().map(|j| j.name()).collect::<Vec<_>>().join(", ")});
    json!({"ok": true, "build": build, "parts": split.parts.iter().map(part).collect::<Vec<_>>(), "nobody": split.nobody.iter().map(|j| j.name()).collect::<Vec<_>>(), "idle": split.idle})
}

/// Who would do what, before the person sends.
pub async fn preview(Ctx(app): Ctx<Arc<App>>, body: String) -> Reply {
    let a: Ask = serde_json::from_str(&body).map_err(bad)?;
    let (build, _, split) = decide(&app, &a).map_err(bad)?;
    Ok(reply(told(&split, build)))
}

/// The person's request: written in the log, then handed to the agents they chose.
pub async fn ask(Ctx(app): Ctx<Arc<App>>, body: String) -> Reply {
    let a: Ask = serde_json::from_str(&body).map_err(bad)?;
    if a.text.trim().is_empty() { return Err(bad("write what you want first")) }
    let (build, members, split) = decide(&app, &a).map_err(bad)?;
    {
        // Checked and taken in one step, so two requests at the same moment cannot both start.
        let mut team = app.team();
        if team.is_some() { return Err(bad("your last request is still being worked on; stop it or wait for it to finish")) }
        *team = Some(Team { request: a.text.trim().into(), build, members, parts: split.parts.clone(), tried: vec![], waiting: vec![] });
    }
    if let Err(e) = lay_out(&app, &a, build && !split.parts.is_empty()) {
        *app.team() = None;
        return Err(bad(e));
    }
    for (id, jobs) in &split.parts { launch(&app, id, jobs); }
    settle(&app);
    Ok(reply(told(&split, build)))
}

/// Note the request. For a new film, put a first cut and captions down at once, so nobody waits for them.
fn lay_out(app: &App, a: &Ask, build: bool) -> Result<(), String> {
    app.record(HUMAN, false, vec![Op::Note { text: a.text.trim().into(), at: a.at }])?;
    if !build { return Ok(()) }
    let old: Vec<Op> = app.clip_ids().into_iter().map(|id| Op::Remove { id }).collect();
    if !old.is_empty() { app.record(EDITOR, true, old)?; }
    let media = app.contents().0;
    let Some(cut) = hold::first_cut(&a.text, &media) else { return Ok(()) };
    let src = if let Op::Add { clip } = &cut { clip.src.clone() } else { String::new() };
    let mut ops = vec![Op::Say { text: "The first cut is in. Your agents have started.".into() }, cut];
    if media.iter().any(|m| m.name == src && !m.words.is_empty()) { ops.push(Op::Captions { src, fx: "caption-clean".into(), max: 0 }); }
    app.record(EDITOR, true, ops).map(|_| ())
}

fn launch(app: &Arc<App>, id: &str, jobs: &[Job]) {
    if let Err(e) = start(app, id, jobs) {
        app.tell(json!({"type": "run", "agent": id, "state": "failed", "text": e}));
        owe(app, id, jobs);
    }
}

/// These jobs did not arrive from this agent. Somebody else gets them.
fn owe(app: &App, id: &str, jobs: &[Job]) {
    if let Some(t) = app.team().as_mut() {
        t.parts.retain(|p| p.0 != id);
        for j in jobs {
            t.tried.push((*j, id.into()));
            if !t.waiting.contains(j) { t.waiting.push(*j); }
        }
    }
}

/// Give owed jobs to the next agent that may do them, and close the request when nothing is left.
fn settle(app: &Arc<App>) {
    loop {
        let busy = app.working();
        let (mut next, mut lost): (Vec<(String, Vec<Job>)>, Vec<Job>) = (vec![], vec![]);
        {
            let mut team = app.team();
            let Some(t) = team.as_mut() else { return };
            for j in std::mem::take(&mut t.waiting) {
                let able: Vec<&plan::Member> = t.members.iter().filter(|m| m.may.contains(&j) && !t.tried.contains(&(j, m.id.clone()))).collect();
                match able.iter().find(|m| !busy.contains(&m.id)) {
                    Some(m) => match next.iter_mut().find(|n| n.0 == m.id) { Some(n) => n.1.push(j), None => next.push((m.id.clone(), vec![j])) },
                    None if able.is_empty() => lost.push(j),
                    None => t.waiting.push(j),
                }
            }
            t.parts.extend(next.iter().cloned());
            if next.is_empty() && lost.is_empty() && busy.is_empty() && t.waiting.is_empty() {
                *team = None;
                drop(team);
                app.tell(json!({"type": "team", "state": "done", "problems": app.problems()}));
                return;
            }
        }
        for j in &lost { app.tell(json!({"type": "team", "state": "lost", "text": format!("Nobody could do the {}. Choose another agent, or ask for it again.", j.name())})); }
        for (id, jobs) in &next {
            let names = jobs.iter().map(|j| j.name()).collect::<Vec<_>>().join(", ");
            app.tell(json!({"type": "team", "state": "taken", "agent": id, "text": format!("{} takes over the {names}", agents::kind(id).map_or("", |k| k.label))}));
            launch(app, id, jobs);
        }
        if next.is_empty() && lost.is_empty() { return }
    }
}

fn start(app: &Arc<App>, id: &str, jobs: &[Job]) -> Result<(), String> {
    let k = agents::kind(id).ok_or("no such agent")?;
    let reel = std::env::current_exe().map_err(|e| e.to_string())?;
    let (request, build, alone, others, may) = {
        let team = app.team();
        let t = team.as_ref().ok_or("the request has ended")?;
        let others: Vec<String> = t.parts.iter().filter(|p| p.0 != id).map(|(o, jobs)| format!("{o} does {}", jobs.iter().map(|j| j.name()).collect::<Vec<_>>().join(", "))).collect();
        (t.request.clone(), t.build, t.parts.len() <= 1, others, t.members.iter().find(|m| m.id == id).map(|m| m.may.clone()).unwrap_or_default())
    };
    let settings = app.settings();
    let (model, effort) = settings.pick(id);
    let (ticket, role) = (token()?, agents::role(jobs));
    // Alone on a request it may touch all its settings allow; beside others, only its own jobs.
    let tracks: Vec<Track> = if alone { &may } else { jobs }.iter().flat_map(|j| j.tracks()).copied().collect();
    let since = app.last_seq();
    let timeline = app.view(None);
    let rules = crate::teach::rules()?;
    let task = Task { dir: &app.dir, request: &request, jobs, others: &others, media: &app.contents().0, timeline: &timeline, build, ticket: &ticket, settings: &settings, reel: &reel, rules: &rules };
    let (mut c, stdin) = agents::command(k, &task)?;
    c.stdout(Stdio::piped()).stderr(Stdio::piped()).stdin(if stdin.is_some() { Stdio::piped() } else { Stdio::null() });
    let (stop, stopped) = tokio::sync::mpsc::channel::<()>(1);
    // The ticket must be good before the agent can use it.
    app.runs().insert(id.into(), Run::new(ticket.clone(), role.clone(), tracks, alone, since, stop));
    let child = match c.spawn() {
        Ok(c) => c,
        Err(e) => { app.revoke(id, &ticket); return Err(format!("{} did not start: {e}", k.label)) }
    };
    let pid = child.id();
    if let (Some(r), Some(p)) = (app.runs().get_mut(id), pid) {
        r.pid = Some(p);
        let note = std::fs::create_dir_all(app.shared.running()).and_then(|_| std::fs::write(app.shared.running().join(p.to_string()), format!("{}\n{}", reel.display(), app.dir.display())));
        if let Err(e) = note { eprintln!("cannot note {id} as running: {e}"); }
    }
    app.tell(json!({"type": "run", "agent": id, "role": role, "state": "working", "text": "Starting"}));
    let run = Watch { app: app.clone(), id: id.into(), jobs: jobs.to_vec(), ticket, build, since, model, effort };
    tokio::spawn(run.follow(child, stdin, stopped));
    Ok(())
}

/// Follows one agent from start to end.
struct Watch {
    app: Arc<App>,
    id: String,
    jobs: Vec<Job>,
    ticket: String,
    build: bool,
    since: u64,
    model: String,
    effort: String,
}

enum End {
    Done(String),
    Stopped,
    Failed(String),
}

impl Watch {
    async fn follow(self, mut child: Child, stdin: Option<String>, stopped: tokio::sync::mpsc::Receiver<()>) {
        let began = Instant::now();
        let pid = child.id();
        let end = self.listen(&mut child, stdin, stopped).await;
        // First the right to edit goes, then the program, then the job moves on. So two never hold one job.
        self.app.revoke(&self.id, &self.ticket);
        quit(&mut child, pid).await;
        if let Some(p) = pid { let _ = std::fs::remove_file(self.app.shared.running().join(p.to_string())); }
        self.hand_in(end, began.elapsed());
        settle(&self.app);
    }

    async fn listen(&self, child: &mut Child, stdin: Option<String>, mut stopped: tokio::sync::mpsc::Receiver<()>) -> End {
        if let (Some(mut pipe), Some(text)) = (child.stdin.take(), stdin) {
            // Beside the reading, so a tool that talks before it listens cannot block us.
            tokio::spawn(async move { let _ = pipe.write_all(text.as_bytes()).await; });
        }
        let errors = child.stderr.take().map(|e| tokio::spawn(async move {
            let (mut last, mut lines) = (String::new(), BufReader::new(e).lines());
            while let Ok(Some(l)) = lines.next_line().await { if !l.trim().is_empty() { last = l; } }
            last
        }));
        let Some(out) = child.stdout.take() else { return End::Failed("it gave no output".into()) };
        let (mut said, mut lines) = (String::new(), BufReader::new(out).lines());
        let over = tokio::time::Instant::now() + LONGEST_RUN;
        loop {
            tokio::select! {
                line = tokio::time::timeout(LONGEST_SILENCE, lines.next_line()) => match line {
                    Err(_) => return End::Failed(format!("nothing was heard from it for {} minutes", LONGEST_SILENCE.as_secs() / 60)),
                    Ok(Ok(Some(l))) => match agents::read(&self.id, &l) {
                        Some(Step::Doing(t)) => self.app.tell(json!({"type": "run", "agent": self.id, "state": "working", "text": t})),
                        Some(Step::Said(t)) => said = t,
                        Some(Step::Failed(t)) => return End::Failed(t),
                        None => {}
                    },
                    Ok(_) => break,
                },
                _ = stopped.recv() => return End::Stopped,
                _ = tokio::time::sleep_until(over) => return End::Failed(format!("it ran for {} minutes, so it was stopped", LONGEST_RUN.as_secs() / 60)),
            }
        }
        // Its output is closed; it gets a moment to leave by itself.
        let ok = matches!(tokio::time::timeout(Duration::from_secs(10), child.wait()).await, Ok(Ok(s)) if s.success());
        if ok { return End::Done(said) }
        let last = match errors { Some(e) => tokio::time::timeout(Duration::from_secs(2), e).await.ok().and_then(Result::ok).unwrap_or_default(), None => String::new() };
        End::Failed(if last.is_empty() { "it ended early".into() } else { last })
    }

    fn hand_in(&self, end: End, took: Duration) {
        let tell = |state: &str, text: &str| self.app.tell(json!({"type": "run", "agent": self.id, "state": state, "text": text.chars().take(600).collect::<String>()}));
        match end {
            End::Stopped => { self.leave(); tell("stopped", "Stopped") }
            End::Failed(why) => { tell("failed", &why); owe(&self.app, &self.id, &self.owed(false)) }
            End::Done(said) => {
                let owed = self.owed(said.to_uppercase().contains("NOTHING NEEDED"));
                if owed.is_empty() {
                    self.leave();
                    tell("done", &said);
                    if self.build {
                        let t = plan::Time { agent: self.id.clone(), model: self.model.clone(), effort: self.effort.clone(), jobs: self.jobs.clone(), secs: (took.as_secs_f64() * 10.0).round() / 10.0 };
                        if let Err(e) = plan::add_time(&self.app.shared.times(), t) { eprintln!("{e}"); }
                    }
                } else {
                    let names = owed.iter().map(|j| j.name()).collect::<Vec<_>>().join(", ");
                    tell("failed", &format!("It finished without adding any {names}. {said}"));
                    owe(&self.app, &self.id, &owed);
                }
            }
        }
    }

    /// Jobs with nothing to show. The cut is never owed: a first one is there already.
    fn owed(&self, on_purpose: bool) -> Vec<Job> {
        if on_purpose || !self.build { return vec![] }
        self.jobs.iter().copied().filter(|j| *j != Job::Cuts && self.app.made(&self.id, j.tracks(), self.since) == 0).collect()
    }

    fn leave(&self) {
        if let Some(t) = self.app.team().as_mut() { t.parts.retain(|p| p.0 != self.id); }
    }
}

/// Ask the tool and everything it started to end, then make sure.
async fn quit(child: &mut Child, pid: Option<u32>) {
    #[cfg(unix)]
    if let Some(pid) = pid {
        crate::hub::kill_group(pid, "-TERM");
        let _ = tokio::time::timeout(Duration::from_secs(3), child.wait()).await;
        crate::hub::kill_group(pid, "-KILL");
    }
    let _ = child.kill().await;
}

pub async fn stop(Ctx(app): Ctx<Arc<App>>, Query(w): Query<Which>) -> Response {
    reply(json!({"ok": app.halt(&w.agent)}))
}

#[derive(Deserialize)]
pub struct Named {
    name: String,
}

/// A file name that is only a name.
pub fn safe_name(name: &str) -> Result<String, String> {
    let n = name.rsplit(['/', '\\']).next().unwrap_or("").trim();
    if n.is_empty() || n.starts_with('.') || n.len() > 160 || n.chars().any(char::is_control) {
        return Err(format!("cannot use the file name {name:?}"));
    }
    Ok(n.into())
}

/// A source id from a file name: `My Clip (2).MOV` becomes `my-clip-2`.
pub fn source_id(name: &str, taken: &[Media]) -> String {
    let stem = name.rsplit_once('.').map_or(name, |p| p.0).to_lowercase();
    let mut id: String = stem.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    while id.contains("--") { id = id.replace("--", "-"); }
    id = id.trim_matches('-').chars().take(30).collect();
    if !id.starts_with(|c: char| c.is_ascii_lowercase()) { id = format!("clip-{id}").trim_end_matches('-').into(); }
    let free = |id: &str| !taken.iter().any(|m| m.name == id);
    if free(&id) { return id; }
    (2..).map(|n| format!("{id}-{n}")).find(|i| free(i)).unwrap_or(id)
}

/// Counts work under way, so the project is not put away in the middle of it.
struct Busy<'a>(&'a AtomicUsize);
impl<'a> Busy<'a> {
    fn new(app: &'a App) -> Self { app.busy.fetch_add(1, Ordering::SeqCst); Self(&app.busy) }
}
impl Drop for Busy<'_> {
    fn drop(&mut self) { self.0.fetch_sub(1, Ordering::SeqCst); }
}

async fn store(body: Body, to: &Path) -> Result<(), String> {
    let part = to.with_extension("part");
    let mut f = tokio::fs::File::create(&part).await.map_err(|e| e.to_string())?;
    let (mut stream, mut size) = (body.into_data_stream(), 0u64);
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| format!("the upload stopped: {e}"))?;
        size += chunk.len() as u64;
        if size > BIGGEST_FILE { return Err("files can be up to 8 GB".into()); }
        f.write_all(&chunk).await.map_err(|e| e.to_string())?;
    }
    f.flush().await.map_err(|e| e.to_string())?;
    tokio::fs::rename(&part, to).await.map_err(|e| e.to_string())
}

/// Bring a file into the project while the editor is open.
async fn bring_in(app: &Arc<App>, file: PathBuf, name: &str) -> Result<Value, String> {
    let id = source_id(name, &app.contents().0);
    app.tell(json!({"type": "job", "state": "running", "text": format!("Bringing in {name}")}));
    let (dir, source) = (app.dir.clone(), id.clone());
    let result = tokio::task::spawn_blocking(move || media::import(&dir, &file, &source)).await.map_err(|e| e.to_string())?;
    let done = result.and_then(|m| { let v = json!({"name": m.name, "dur": m.dur, "words": m.words.len()}); app.add_media(m).map(|_| v) });
    match &done {
        Ok(_) => app.tell(json!({"type": "job", "state": "done", "text": format!("{id} is ready")})),
        Err(e) => app.tell(json!({"type": "job", "state": "failed", "text": e})),
    }
    done
}

pub async fn upload(Ctx(app): Ctx<Arc<App>>, Query(q): Query<Named>, body: Body) -> Reply {
    let _busy = Busy::new(&app);
    let name = safe_name(&q.name).map_err(bad)?;
    let ending = name.rsplit_once('.').map_or(String::new(), |p| p.1.to_lowercase());
    if crate::fx::PICTURES.contains(&ending.as_str()) {
        store(body, &app.dir.join("images").join(&name)).await.map_err(bad)?;
        app.tell(json!({"type": "job", "state": "done", "text": format!("{name} is in your pictures")}));
        return Ok(reply(json!({"ok": true, "picture": name})));
    }
    let file = app.dir.join(".reel").join(format!("upload-{}.{ending}", source_id(&name, &[])));
    store(body, &file).await.map_err(bad)?;
    let done = bring_in(&app, file.clone(), &name).await;
    let _ = tokio::fs::remove_file(&file).await;
    Ok(reply(done.map_err(bad)?))
}

#[derive(Deserialize)]
pub struct Local {
    file: PathBuf,
    #[serde(default)]
    name: String,
}

/// The same for `reel import` while the editor runs.
pub async fn import(Ctx(app): Ctx<Arc<App>>, body: String) -> Reply {
    let _busy = Busy::new(&app);
    let l: Local = serde_json::from_str(&body).map_err(bad)?;
    let name = if l.name.is_empty() { l.file.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default() } else { l.name };
    Ok(reply(bring_in(&app, l.file, &name).await.map_err(bad)?))
}

pub async fn cut_out(Ctx(app): Ctx<Arc<App>>, Query(q): Query<Named>) -> Reply {
    let _busy = Busy::new(&app);
    let m = app.contents().0.into_iter().find(|m| m.name == q.name).ok_or_else(|| bad(format!("no source {:?}", q.name)))?;
    app.tell(json!({"type": "job", "state": "running", "text": format!("Cutting the speaker out of {}", m.name)}));
    let (dir, copy) = (app.dir.clone(), m.clone());
    let cut = tokio::task::spawn_blocking(move || cutout::make(&dir, &copy)).await.map_err(bad)?;
    match cut.and_then(|c| app.add_media(Media { cutout: Some(c), ..m })) {
        Ok(()) => { app.tell(json!({"type": "job", "state": "done", "text": format!("{} is cut out", q.name)})); Ok(reply(json!({"ok": true}))) }
        Err(e) => { app.tell(json!({"type": "job", "state": "failed", "text": e})); Err(bad(e)) }
    }
}

/// A recording of the editor made in the browser, kept with the exports.
pub async fn recording(Ctx(app): Ctx<Arc<App>>, Query(q): Query<Named>, body: Body) -> Reply {
    let _busy = Busy::new(&app);
    let name = safe_name(&q.name).map_err(bad)?;
    if !name.ends_with(".webm") && !name.ends_with(".mp4") { return Err(bad("a recording is a .webm or .mp4 file")); }
    store(body, &app.dir.join("renders").join(&name)).await.map_err(bad)?;
    Ok(reply(json!({"ok": true, "file": format!("renders/{name}")})))
}

#[derive(Deserialize)]
pub struct BloodshotAsk {
    film: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    dur: Option<f64>,
    #[serde(default = "default_true")]
    transparent: bool,
    #[serde(default)]
    sets: Vec<String>,
}

fn default_true() -> bool {
    true
}

/// Render a 3D MetalRT plate with Bloodshot while the project is open and bring it into `media/`.
pub async fn bloodshot(Ctx(app): Ctx<Arc<App>>, body: String) -> Reply {
    let _busy = Busy::new(&app);
    let req: BloodshotAsk = serde_json::from_str(&body).map_err(bad)?;
    let (taken, _) = app.contents();
    let id = if req.name.is_empty() { source_id(&req.film, &taken) } else { req.name };
    let (size, fps) = {
        let p = app.project_spec();
        ((p.width, p.height), p.fps)
    };
    app.tell(json!({"type": "job", "state": "running", "text": format!("Rendering Bloodshot 3D plate {id}")}));
    let (dir, film, source, dur, transparent, sets) = (app.dir.clone(), req.film, id.clone(), req.dur, req.transparent, req.sets);
    let rendered = tokio::task::spawn_blocking(move || {
        bshot::render_and_import(&dir, &bshot::Shot { film: &film, name: &source, size, fps, dur, transparent, sets: &sets })
    }).await.map_err(bad)?;
    match rendered.and_then(|(m, tip)| {
        let summary = format!("{}: {:.2}s, {}x{} ({})\n{tip}", m.name, m.dur, m.width, m.height, m.file).trim_end().to_string();
        let v = json!({"name": m.name, "file": m.file, "dur": m.dur, "width": m.width, "height": m.height, "summary": summary});
        app.add_media(m).map(|_| v)
    }) {
        Ok(v) => {
            app.tell(json!({"type": "job", "state": "done", "text": format!("{id} 3D plate is ready")}));
            Ok(reply(v))
        }
        Err(e) => {
            app.tell(json!({"type": "job", "state": "failed", "text": e}));
            Err(bad(e))
        }
    }
}
