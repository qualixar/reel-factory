//! One open project: its edits, its agents and its addresses. `hub` holds all the open ones.
use crate::{agents::Settings, client::Session, compile, engine::{self, Engine, Grant}, fx, hub::Shared, hyperframes, model::*, studio};
use axum::{
    extract::{DefaultBodyLimit, Query, Request, State as Ctx},
    http::{header, HeaderValue, StatusCode},
    middleware::{self, Next},
    response::{
        sse::{Event as Sse, KeepAlive},
        Html, IntoResponse, Response, Sse as SseReply,
    },
    Extension,
    routing::{get, post},
    Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    convert::Infallible,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
        Arc, Mutex, MutexGuard,
    },
    time::{Duration, Instant},
};
use tokio::sync::broadcast;
use tokio_stream::{wrappers::BroadcastStream, Stream, StreamExt};
use tower_http::{services::ServeDir, set_header::SetResponseHeaderLayer};

type Reply = Result<Response, (StatusCode, String)>;

/// An agent the person started from the page, while it works.
pub struct Run {
    /// Only edits that carry this ticket count as this run's. It is torn up the moment the run ends.
    pub ticket: String,
    pub role: String,
    pub tracks: Vec<Track>,
    pub lead: bool,
    pub pid: Option<u32>,
    /// The last edit this agent has been shown.
    seen: AtomicU64,
    pub stop: tokio::sync::mpsc::Sender<()>,
}

impl Run {
    pub fn new(ticket: String, role: String, tracks: Vec<Track>, lead: bool, seen: u64, stop: tokio::sync::mpsc::Sender<()>) -> Self {
        Self { ticket, role, tracks, lead, pid: None, seen: AtomicU64::new(seen), stop }
    }
}

/// Who is asking, as proved by what they carry.
#[derive(Clone, Debug, PartialEq)]
pub enum Caller {
    /// The page, opened by the person.
    Person,
    /// An agent at work on a request.
    Ticket(String),
    /// A command in the project folder.
    Command,
}

pub struct App {
    engine: Mutex<Engine>,
    runs: Mutex<HashMap<String, Run>>,
    /// The request being worked on, if any.
    pub team: Mutex<Option<studio::Team>>,
    pub shared: Arc<Shared>,
    pub id: String,
    pub dir: PathBuf,
    token: String,
    live: broadcast::Sender<String>,
    rendering: AtomicBool,
    /// Imports, cutouts and uploads under way.
    pub busy: AtomicUsize,
    /// Agents waiting for the person's next request.
    listening: AtomicUsize,
    used: Mutex<Instant>,
}

fn open_lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    // A panic while holding a lock cannot leave half a change: state is swapped in whole.
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl App {
    fn engine(&self) -> MutexGuard<'_, Engine> {
        open_lock(&self.engine)
    }
    pub fn runs(&self) -> MutexGuard<'_, HashMap<String, Run>> {
        open_lock(&self.runs)
    }
    pub fn team(&self) -> MutexGuard<'_, Option<studio::Team>> {
        open_lock(&self.team)
    }
    pub fn working(&self) -> Vec<String> {
        self.runs().keys().cloned().collect()
    }
    /// End a run's right to edit. Anything it sends from now on is refused.
    pub fn revoke(&self, id: &str, ticket: &str) -> bool {
        // Edits are checked while the engine is held, so none can slip in between.
        let _hold = self.engine();
        let mut runs = self.runs();
        let same = runs.get(id).is_some_and(|r| r.ticket == ticket);
        if same { runs.remove(id); }
        same
    }
    /// Whether the folder on disk is still the one this opened.
    pub fn is_current(&self) -> bool {
        crate::client::session(&self.dir).is_ok_and(|s| s.token == self.token)
    }
    pub fn halt(&self, id: &str) -> bool {
        self.runs().get(id).is_some_and(|r| r.stop.try_send(()).is_ok())
    }
    pub fn settings(&self) -> Settings {
        self.shared.settings()
    }
    pub fn touch(&self) {
        *open_lock(&self.used) = Instant::now();
    }
    pub fn viewers(&self) -> usize {
        self.live.receiver_count()
    }
    /// Nobody is looking, nothing is running, and it has been quiet for `quiet`.
    pub fn idle(&self, quiet: Duration) -> bool {
        self.viewers() == 0 && self.runs().is_empty() && self.team().is_none() && self.busy.load(Ordering::SeqCst) == 0
            && !self.rendering.load(Ordering::SeqCst) && self.listening.load(Ordering::SeqCst) == 0 && open_lock(&self.used).elapsed() >= quiet
    }
    fn caller(&self, token: &str) -> Option<Caller> {
        if token.is_empty() { return None }
        if token == self.shared.person { return Some(Caller::Person) }
        if token == self.token { return Some(Caller::Command) }
        self.runs().values().any(|r| r.ticket == token).then(|| Caller::Ticket(token.into()))
    }
    /// What an agent has added or changed on these tracks since edit `since`.
    pub fn made(&self, agent: &str, tracks: &[Track], since: u64) -> usize {
        let e = self.engine();
        let on = |id: &str| e.state.clips.get(id).or(e.state.parked.get(id)).is_some_and(|c| tracks.contains(&c.track));
        e.events.iter().filter(|x| x.seq > since && x.agent == agent).filter(|x| match &x.op {
            Op::Add { clip } => tracks.contains(&clip.track),
            Op::Set { id, .. } | Op::Scene { id, .. } => on(id),
            _ => false,
        }).count()
    }
    pub fn last_seq(&self) -> u64 {
        self.engine().events.last().map_or(0, |e| e.seq)
    }
    pub fn clip_ids(&self) -> Vec<String> {
        let e = self.engine();
        e.state.clips.keys().chain(e.state.parked.keys()).cloned().collect()
    }
    /// The timeline in words, for an agent. It counts as shown to them.
    pub fn view(&self, caller: Option<&Caller>) -> String {
        let e = self.engine();
        if let Some(Caller::Ticket(t)) = caller {
            if let Some(r) = self.runs().values().find(|r| r.ticket == *t) {
                r.seen.store(e.events.last().map_or(0, |e| e.seq), Ordering::SeqCst);
            }
        }
        e.describe()
    }
    pub fn problems(&self) -> Vec<String> {
        let e = self.engine();
        crate::check::problems(&e.state, &e.media)
    }

    pub fn contents(&self) -> (Vec<Media>, usize) {
        let e = self.engine();
        (e.media.clone(), e.state.clips.len())
    }
    pub fn project_spec(&self) -> Project {
        self.engine().state.project.clone()
    }
    /// Add a source or replace the one of the same name, then refresh the page.
    pub fn add_media(&self, m: Media) -> Result<(), String> {
        let mut e = self.engine();
        e.media.retain(|x| x.name != m.name);
        e.media.push(m);
        e.save_media()?;
        compile::write(&self.dir, &e.state, &e.media)?;
        self.tell(json!({"type": "reload"}));
        Ok(())
    }
    /// Log edits by the editor or the person, rebuild the film and tell the page.
    pub fn record(&self, agent: &str, lead: bool, ops: Vec<Op>) -> Result<Vec<Event>, String> {
        self.submit(&mut self.engine(), &Grant { agent, role: "", lead, tracks: None, seen: None }, ops)
    }

    fn submit(&self, e: &mut Engine, g: &Grant, ops: Vec<Op>) -> Result<Vec<Event>, String> {
        let events = e.submit_with(g, ops)?;
        compile::write(&self.dir, &e.state, &e.media)?;
        // Sent while the lock is held, so the page gets edits in log order.
        self.tell(json!({"type": "edits", "events": events, "clips": e.state.clips, "parked": e.state.parked, "scenes": e.state.scenes.keys().collect::<Vec<_>>(), "duration": e.state.duration()}));
        Ok(events)
    }

    /// Edits from whoever holds `caller`. Names are taken from the proof, never from what was claimed.
    fn record_for(&self, caller: &Caller, who: &Who, ops: Vec<Op>) -> Result<Vec<Event>, String> {
        let mut e = self.engine();
        match caller {
            Caller::Person => self.submit(&mut e, &Grant { agent: HUMAN, role: "", lead: true, tracks: None, seen: None }, ops),
            Caller::Command if [HUMAN, EDITOR].contains(&who.agent.as_str()) => Err(format!("{:?} is taken; use your own name with --as", who.agent)),
            Caller::Command if self.runs().contains_key(&who.agent) => Err(format!("{} is at work on a request from the page; use another name with --as", who.agent)),
            Caller::Command => self.submit(&mut e, &Grant { agent: &who.agent, role: &who.role, lead: false, tracks: None, seen: None }, ops),
            Caller::Ticket(t) => {
                let (agent, role, tracks, lead, seen) = {
                    let runs = self.runs();
                    let (id, r) = runs.iter().find(|(_, r)| r.ticket == *t).ok_or("this job has ended; stop here")?;
                    (id.clone(), r.role.clone(), r.tracks.clone(), r.lead, r.seen.load(Ordering::SeqCst))
                };
                // Whoever makes the cut always works on the cut as it is.
                let seen = (!tracks.contains(&Track::Video)).then_some(seen);
                self.submit(&mut e, &Grant { agent: &agent, role: &role, lead, tracks: Some(&tracks), seen }, ops)
            }
        }
    }

    pub fn tell(&self, v: Value) {
        // No listeners is normal: nobody has the page open.
        let _ = self.live.send(v.to_string());
    }
}

fn bad(e: impl ToString) -> (StatusCode, String) {
    (StatusCode::BAD_REQUEST, e.to_string())
}

fn reply(v: Value) -> Response {
    ([(header::CONTENT_TYPE, "application/json")], v.to_string()).into_response()
}

pub const STALE: &str = "not allowed: this job has ended, or the editor was started again";

/// What a command or an agent may call. Everything else is for the person.
const OPEN_TO_COMMANDS: &[&str] = &["/api/state", "/api/view", "/api/do", "/api/fx", "/api/wait", "/api/files", "/api/render", "/api/import", "/api/cutout", "/api/bloodshot"];
const OPEN_TO_AGENTS: &[&str] = &["/api/state", "/api/view", "/api/do", "/api/fx", "/api/wait", "/api/files"];

/// The hub has checked the address and the page. This checks what the caller carries.
/// Say no, after hearing the request out. Hanging up in the middle of it would lose the reason on the way back.
pub async fn refuse(req: Request, why: &'static str) -> Response {
    let _ = axum::body::to_bytes(req.into_body(), 1_000_000).await;
    (StatusCode::FORBIDDEN, why).into_response()
}

async fn guard(Ctx(app): Ctx<Arc<App>>, mut req: Request, next: Next) -> Response {
    let query = req.uri().query().unwrap_or("");
    let given = req.headers().get("x-reel-token").and_then(|v| v.to_str().ok()).or_else(|| query.split('&').find_map(|q| q.strip_prefix("token="))).unwrap_or("").to_string();
    let path = req.uri().path().to_string();
    let Some(caller) = app.caller(&given) else { return refuse(req, STALE).await };
    let may = match caller { Caller::Person => true, Caller::Command => OPEN_TO_COMMANDS.contains(&path.as_str()), Caller::Ticket(_) => OPEN_TO_AGENTS.contains(&path.as_str()) };
    if !may {
        return refuse(req, "only the person can do that, in the editor").await;
    }
    app.touch();
    req.extensions_mut().insert(caller);
    next.run(req).await
}

#[derive(Deserialize)]
struct Who {
    #[serde(default)]
    agent: String,
    #[serde(default)]
    role: String,
}

async fn view(Ctx(app): Ctx<Arc<App>>, Extension(caller): Extension<Caller>) -> String {
    app.view(Some(&caller))
}

async fn edit(Ctx(app): Ctx<Arc<App>>, Extension(caller): Extension<Caller>, Query(who): Query<Who>, body: String) -> Reply {
    let mut ops = parse_ops(&body).map_err(bad)?;
    let project = app.engine().project.clone();
    hyperframes::prepare(&app.dir, &project, &mut ops).await.map_err(bad)?;
    let events = app.record_for(&caller, &who, ops).map_err(bad)?;
    let ids: Vec<&str> = events.iter().filter_map(|e| if let Op::Add { clip } = &e.op { Some(clip.id.as_str()) } else { None }).collect();
    let hidden: Vec<String> = app.engine().state.parked.keys().filter(|k| ids.contains(&k.as_str())).cloned().collect();
    let mut out = json!({"ok": true, "edits": events.len(), "last": events.last().map(|e| e.seq), "added": ids});
    if !hidden.is_empty() { out["hidden"] = json!(hidden); out["why"] = json!("the words under these were cut from the film; read the state and place them again"); }
    Ok(reply(out))
}

async fn state(Ctx(app): Ctx<Arc<App>>) -> Response {
    let e = app.engine();
    reply(json!({
        "project": e.project, "clips": e.state.clips, "parked": e.state.parked, "scenes": e.state.scenes.keys().collect::<Vec<_>>(), "duration": e.state.duration(),
        "media": e.media, "events": e.events, "filmPort": app.shared.film_port(), "filmBase": format!("/f/{}/{}", app.shared.film_key, app.id), "problems": crate::check::problems(&e.state, &e.media), "fx": fx::ALL, "sounds": fx::sounds(),
        "listening": app.listening.load(Ordering::Relaxed),
    }))
}

/// Files of one kind in a project folder, by name.
fn files(dir: &Path, kinds: &[&str]) -> Vec<Value> {
    let mut found: Vec<(String, u64)> = std::fs::read_dir(dir).into_iter().flatten().flatten()
        .filter(|f| f.path().extension().and_then(|e| e.to_str()).is_some_and(|e| kinds.contains(&e.to_lowercase().as_str())))
        .filter_map(|f| Some((f.file_name().to_string_lossy().to_string(), f.metadata().ok()?.len()))).collect();
    found.sort();
    found.into_iter().map(|(name, size)| json!({"name": name, "size": size})).collect()
}

async fn folder(Ctx(app): Ctx<Arc<App>>) -> Response {
    reply(json!({
        "folder": app.dir, "images": files(&app.dir.join("images"), fx::PICTURES),
        "renders": files(&app.dir.join("renders"), &["mp4", "webm", "mov"]), "scenes": files(&app.dir.join("scenes"), &["html"]),
    }))
}

/// Show the project folder in the system's file browser.
async fn open_folder(Ctx(app): Ctx<Arc<App>>) -> Reply {
    let tool = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
    let done = tokio::process::Command::new(tool).arg(&app.dir).status().await;
    done.map(|_| reply(json!({"ok": true}))).map_err(|e| bad(format!("cannot open the folder: {e}")))
}

async fn live(Ctx(app): Ctx<Arc<App>>) -> SseReply<impl Stream<Item = Result<Sse, Infallible>>> {
    let stream = BroadcastStream::new(app.live.subscribe()).map(|m| {
        // A page that fell behind is told to load everything again.
        Ok(Sse::default().data(m.unwrap_or_else(|_| json!({"type": "reload"}).to_string())))
    });
    SseReply::new(stream).keep_alive(KeepAlive::default())
}

#[derive(Deserialize)]
struct Search {
    #[serde(default)]
    q: String,
    #[serde(default)]
    limit: Option<usize>,
}

async fn effects(Ctx(app): Ctx<Arc<App>>, Query(s): Query<Search>) -> Response {
    let q = s.q.to_lowercase();
    let own: Vec<_> = fx::ALL.iter().filter(|f| q.split_whitespace().all(|w| f.name.contains(w) || f.about.to_lowercase().contains(w))).collect();
    let all = app.shared.blocks().await;
    let blocks = hyperframes::search(all, &q, s.limit.unwrap_or(12).min(300));
    reply(json!({"own": own, "blocks": blocks, "totalBlocks": all.iter().filter(|b| b.kind == "block").count(), "sounds": fx::sounds()}))
}

#[derive(Deserialize)]
struct After {
    #[serde(default)]
    after: u64,
    /// Wait for clips on this track instead of a note.
    #[serde(default)]
    track: Option<Track>,
    #[serde(default)]
    secs: u64,
}

struct Listening(Arc<App>);
impl Listening {
    fn new(app: &Arc<App>) -> Self {
        let n = app.listening.fetch_add(1, Ordering::Relaxed) + 1;
        app.tell(json!({"type": "listening", "n": n}));
        Self(app.clone())
    }
}
impl Drop for Listening {
    fn drop(&mut self) {
        let n = self.0.listening.fetch_sub(1, Ordering::Relaxed) - 1;
        self.0.tell(json!({"type": "listening", "n": n}));
    }
}

/// Hold the line until the person asks for something, or until another agent fills a track.
async fn wait(Ctx(app): Ctx<Arc<App>>, Query(a): Query<After>) -> Response {
    let _here = a.track.is_none().then(|| Listening::new(&app));
    let mut rx = app.live.subscribe();
    let end = tokio::time::Instant::now() + Duration::from_secs(a.secs.clamp(1, 600));
    loop {
        if let Some(track) = a.track {
            let n = app.engine().state.clips.values().filter(|c| c.track == track).count();
            if n > 0 {
                return reply(json!({"track": track, "clips": n}));
            }
        }
        let notes = if a.track.is_none() { app.engine().notes_after(a.after) } else { vec![] };
        if !notes.is_empty() {
            return reply(json!({"notes": notes, "last": notes.last().map(|n| n.seq)}));
        }
        match tokio::time::timeout_at(end, rx.recv()).await {
            Ok(Ok(_) | Err(broadcast::error::RecvError::Lagged(_))) => {}
            _ => return reply(json!({"notes": [], "last": a.after})),
        }
    }
}

#[derive(Deserialize)]
struct Quality {
    #[serde(default)]
    quality: String,
}

async fn render(Ctx(app): Ctx<Arc<App>>, Query(q): Query<Quality>) -> Reply {
    let quality = match q.quality.as_str() {
        "" | "draft" => "draft",
        "standard" => "standard",
        "high" => "high",
        other => return Err(bad(format!("quality {other:?}: use draft, standard or high"))),
    };
    if app.engine().state.clips.is_empty() {
        return Err(bad("nothing to render yet"));
    }
    if app.rendering.swap(true, Ordering::SeqCst) {
        return Err(bad("a render is already running"));
    }
    let started = std::time::Instant::now();
    let file = format!("renders/reel-{}.mp4", app.engine().events.last().map_or(0, |e| e.seq));
    app.tell(json!({"type": "render", "state": "running", "percent": 0, "file": file}));
    let result = hyperframes::render(&app.dir, &file, quality, |p| app.tell(json!({"type": "render", "state": "running", "percent": p, "file": file}))).await;
    app.rendering.store(false, Ordering::SeqCst);
    let secs = (started.elapsed().as_secs_f64() * 10.0).round() / 10.0;
    match result {
        Ok(()) => {
            app.tell(json!({"type": "render", "state": "done", "percent": 100, "file": file, "secs": secs}));
            Ok(reply(json!({"ok": true, "file": app.dir.join(&file), "secs": secs})))
        }
        Err(e) => {
            app.tell(json!({"type": "render", "state": "failed", "error": e}));
            Err((StatusCode::INTERNAL_SERVER_ERROR, e))
        }
    }
}

async fn page(Ctx(app): Ctx<Arc<App>>) -> Html<String> {
    Html(include_str!("../assets/ui/index.html").replace("{{token}}", &app.shared.person))
}

pub fn screen(app: Arc<App>) -> Router {
    let api = Router::new()
        .route("/api/state", get(state))
        .route("/api/view", get(view))
        .route("/api/files", get(folder))
        .route("/api/open", post(open_folder))
        .route("/api/studio", get(studio::overview))
        .route("/api/settings", post(studio::save))
        .route("/api/login", post(studio::login))
        .route("/api/plan", post(studio::preview))
        .route("/api/ask", post(studio::ask))
        .route("/api/stop", post(studio::stop))
        .route("/api/upload", post(studio::upload).layer(DefaultBodyLimit::disable()))
        .route("/api/import", post(studio::import))
        .route("/api/bloodshot", post(studio::bloodshot))
        .route("/api/cutout", post(studio::cut_out))
        .route("/api/recording", post(studio::recording).layer(DefaultBodyLimit::disable()))
        .route("/api/live", get(live))
        .route("/api/do", post(edit))
        .route("/api/fx", get(effects))
        .route("/api/wait", get(wait))
        .route("/api/render", post(render))
        .layer(middleware::from_fn_with_state(app.clone(), guard));
    // The hub shows the page only to a browser the person opened it in.
    Router::new().route("/", get(page)).merge(api).with_state(app)
}

/// Files from the installed HyperFrames that the preview needs, if they can be found.
pub fn hyperframes_dist() -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    let bin = std::env::split_paths(&path).map(|d| d.join("hyperframes")).find(|p| p.exists())?;
    let real = std::fs::canonicalize(bin).ok()?;
    real.ancestors().map(|d| d.join("dist")).find(|d| d.join("hyperframe.runtime.iife.js").exists())
}

/// The film page, with the HyperFrames runtime added for live preview.
async fn film_index(Ctx(dir): Ctx<PathBuf>) -> Response {
    match std::fs::read_to_string(dir.join("index.html")) {
        Ok(t) => Html(t.replacen("<head>", "<head>\n<script src=\"_hf/hyperframe.runtime.iife.js\"></script>", 1)).into_response(),
        Err(_) => (StatusCode::NOT_FOUND, "no film yet").into_response(),
    }
}

pub fn film(dir: &Path, dist: &Path) -> Router {
    let no_store = SetResponseHeaderLayer::overriding(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    let open = SetResponseHeaderLayer::overriding(header::ACCESS_CONTROL_ALLOW_ORIGIN, HeaderValue::from_static("*"));
    let mut r = Router::new().route("/index.html", get(film_index)).with_state(dir.to_path_buf()).nest_service("/_hf", ServeDir::new(dist));
    for d in ["assets", "media", "images", "scenes", "compositions", "renders"] {
        r = r.nest_service(&format!("/{d}"), ServeDir::new(dir.join(d)));
    }
    r.layer(no_store).layer(open)
}

/// Written whole and readable by the owner only.
pub fn write_private(path: &Path, text: &str) -> Result<(), String> {
    use std::{io::Write, os::unix::fs::OpenOptionsExt};
    let part = path.with_extension("new");
    let _ = std::fs::remove_file(&part);
    let fail = |e: std::io::Error| format!("cannot write {}: {e}", path.display());
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&part).map_err(fail)?;
    f.write_all(text.as_bytes()).and_then(|_| std::fs::rename(&part, path)).map_err(fail)
}

/// Answer requests left in the project folder. Each goes through the same door, and the same checks, as any other.
async fn read_mail(app: std::sync::Weak<App>, session: Session) {
    let Some(box_) = app.upgrade().map(|a| crate::client::mailbox(&a.dir)) else { return };
    let mut last = Instant::now();
    loop {
        // Quick while somebody is writing, slow while nobody is.
        let Some(quick) = app.upgrade().map(|a| !a.runs().is_empty() || last.elapsed() < Duration::from_secs(20)) else { return };
        tokio::time::sleep(Duration::from_millis(if quick { 30 } else { 500 })).await;
        let Ok(list) = std::fs::read_dir(&box_) else { continue };
        for path in list.flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e == "ask")) {
            last = Instant::now();
            let text = std::fs::read_to_string(&path).unwrap_or_default();
            let _ = std::fs::remove_file(&path);
            let Ok(l) = serde_json::from_str::<crate::client::Letter>(&text) else { continue };
            let as_sent = Session { token: l.token, ..session.clone() };
            tokio::task::spawn_blocking(move || {
                let answer = crate::client::request(&as_sent, &l.method, &l.path, &l.body, Duration::from_secs(l.secs.clamp(1, 1800)));
                let part = path.with_extension("reply");
                let sent = std::fs::write(&part, json!(answer).to_string()).and_then(|_| std::fs::rename(&part, path.with_extension("answer")));
                if let Err(e) = sent { eprintln!("cannot answer {}: {e}", path.display()); }
            });
        }
    }
}

fn open_mailbox(dir: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let path = crate::client::mailbox(dir);
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).and_then(|_| std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700))).map_err(|e| format!("mailbox: {e}"))
}

/// A project that is open. Dropping it lets the project go.
pub struct Open {
    pub app: Arc<App>,
    pub screen: Router,
    pub film: Router,
    _lock: std::fs::File,
}

impl Drop for Open {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(crate::client::session_file(&self.app.dir));
    }
}

/// Open one project. Nothing in its folder is touched until it is ours alone.
pub fn open(dir: &Path, id: &str, shared: Arc<Shared>) -> Result<(Open, Session), String> {
    if !dir.join("reel.json").exists() { return Err(format!("no project in {}", dir.display())) }
    let lock = engine::lock(dir)?;
    let engine = Engine::open(dir)?;
    compile::install_assets(dir)?;
    compile::write(dir, &engine.state, &engine.media)?;
    std::fs::create_dir_all(dir.join("images")).map_err(|e| format!("images folder: {e}"))?;
    open_mailbox(dir)?;
    let session = Session { port: shared.port(), token: token()?, base: format!("/p/{id}") };
    write_private(&crate::client::session_file(dir), &serde_json::to_string(&session).map_err(|e| e.to_string())?)?;
    let films = film(dir, &shared.dist);
    let app = Arc::new(App {
        engine: Mutex::new(engine), runs: Mutex::new(HashMap::new()), team: Mutex::new(None), shared, id: id.into(), dir: dir.to_path_buf(), token: session.token.clone(),
        live: broadcast::channel(1024).0, rendering: AtomicBool::new(false), busy: AtomicUsize::new(0), listening: AtomicUsize::new(0), used: Mutex::new(Instant::now()),
    });
    tokio::spawn(read_mail(Arc::downgrade(&app), session.clone()));
    Ok((Open { screen: screen(app.clone()), film: films, app, _lock: lock }, session))
}

/// A name nobody can guess.
pub fn token() -> Result<String, String> {
    use std::io::Read;
    let mut b = [0u8; 24];
    std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut b)).map_err(|e| format!("no random source: {e}"))?;
    Ok(b.iter().map(|x| format!("{x:02x}")).collect())
}
