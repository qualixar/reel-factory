//! The one running app. Every project is a page in it, opened when asked for and let go when nobody uses it.
//! Two addresses: the editor, and the film. Scenes are code an agent wrote, so they never share an address with the controls.
use crate::{
    agents::{self, Offer, Settings},
    client, compile,
    engine::{write_atomic, Engine},
    hyperframes,
    model::Project,
    server::{self, token, write_private, Open},
};
use axum::{
    extract::{Request, State as Ctx},
    http::{header, StatusCode, Uri},
    response::{Html, IntoResponse, Redirect, Response},
    Router,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, OnceLock},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tokio::sync::{Notify, OnceCell};
use tower::ServiceExt;

/// A project nobody uses is let go after this long, and the app itself after the second one.
const PROJECT_REST: Duration = Duration::from_secs(10 * 60);
const APP_REST: Duration = Duration::from_secs(30 * 60);
const DAY_MS: u64 = 24 * 3600 * 1000;

/// What every open project needs from the app.
pub struct Shared {
    /// What proves a browser page was opened by the person.
    pub person: String,
    /// Part of every film address, so no other page or program can guess one.
    pub film_key: String,
    pub dist: PathBuf,
    pub home: PathBuf,
    ports: OnceLock<(u16, u16)>,
    settings: Mutex<Settings>,
    blocks: OnceCell<Vec<hyperframes::Block>>,
}

fn locked<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

#[derive(Serialize, Deserialize, Default)]
struct Offers {
    at: u64,
    offers: BTreeMap<String, Vec<Offer>>,
}

impl Shared {
    pub fn port(&self) -> u16 {
        self.ports.get().map_or(0, |p| p.0)
    }
    pub fn film_port(&self) -> u16 {
        self.ports.get().map_or(0, |p| p.1)
    }
    pub fn settings(&self) -> Settings {
        locked(&self.settings).clone()
    }
    pub fn save_settings(&self, mut next: Settings) -> Result<(), String> {
        next.save(&self.home.join("settings.json"))?;
        let mut own = locked(&self.settings);
        next.offers = std::mem::take(&mut own.offers);
        *own = next;
        Ok(())
    }
    pub fn times(&self) -> PathBuf {
        self.home.join("times.json")
    }
    /// Notes of agents at work, so a crash cannot leave any behind.
    pub fn running(&self) -> PathBuf {
        self.home.join("running")
    }
    pub async fn blocks(&self) -> &[hyperframes::Block] {
        self.blocks.get_or_init(|| async { hyperframes::catalog().await.unwrap_or_else(|e| { eprintln!("{e}"); vec![] }) }).await
    }
    /// Ask every tool which models it offers, unless it was asked today.
    pub async fn refresh_offers(&self, now: bool) {
        let file = self.home.join("models.json");
        let kept: Offers = std::fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        let fresh = now_ms().saturating_sub(kept.at) < DAY_MS;
        locked(&self.settings).offers = kept.offers;
        if fresh && !now { return }
        let [a, b, c] = [&agents::KINDS[0], &agents::KINDS[1], &agents::KINDS[2]];
        let (x, y, z) = tokio::join!(agents::ask_offers(a), agents::ask_offers(b), agents::ask_offers(c));
        let offers: BTreeMap<String, Vec<Offer>> = [(a, x), (b, y), (c, z)].into_iter().filter(|(_, o)| !o.is_empty()).map(|(k, o)| (k.id.to_string(), o)).collect();
        locked(&self.settings).offers = offers.clone();
        if let Ok(t) = serde_json::to_string(&Offers { at: now_ms(), offers }) {
            if let Err(e) = write_atomic(&file, &t) { eprintln!("{e}"); }
        }
    }
}

/// A project this computer knows about.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Known {
    pub id: String,
    pub dir: PathBuf,
    /// When it was last opened, in milliseconds since 1970.
    pub opened: u64,
}

pub struct Hub {
    pub shared: Arc<Shared>,
    open: tokio::sync::Mutex<BTreeMap<String, Open>>,
    known: Mutex<Vec<Known>>,
    used: Mutex<Instant>,
    quit: Notify,
    _lock: std::fs::File,
}

/// Another program puts this file in a project it made only for its own work, so the person does not see it among their reels.
pub const SCRATCH: &str = ".reel/scratch";

/// A place in an address, made from a folder name.
pub fn slug(name: &str) -> String {
    let mut s: String = name.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    while s.contains("--") { s = s.replace("--", "-"); }
    let s: String = s.trim_matches('-').chars().take(40).collect();
    if s.is_empty() { "reel".into() } else { s }
}

impl Hub {
    fn known(&self) -> MutexGuard<'_, Vec<Known>> {
        locked(&self.known)
    }

    fn remember(&self, dir: &Path) -> Result<String, String> {
        let mut all = self.known();
        let id = match all.iter().find(|k| k.dir == dir) {
            Some(k) => k.id.clone(),
            None => {
                let base = slug(&dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default());
                let free = |id: &String| !all.iter().any(|k| k.id == *id);
                std::iter::once(base.clone()).chain((2..).map(|n| format!("{base}-{n}"))).find(free).unwrap_or(base)
            }
        };
        all.retain(|k| k.dir != dir);
        all.insert(0, Known { id: id.clone(), dir: dir.into(), opened: now_ms() });
        write_atomic(&self.shared.home.join("projects.json"), &serde_json::to_string_pretty(&*all).map_err(|e| e.to_string())?)?;
        Ok(id)
    }

    /// Open a project by folder, or find that it is open already.
    pub async fn open_dir(&self, dir: &Path) -> Result<String, String> {
        let dir = client::find_project(&dir.canonicalize().map_err(|e| format!("{}: {e}", dir.display()))?)?;
        let id = self.remember(&dir)?;
        self.reach(&id).await.map(|_| id)
    }

    /// The pages of a project, opening it if it is closed.
    async fn reach(&self, id: &str) -> Result<(Router, Router), String> {
        let mut open = self.open.lock().await;
        // Its folder was deleted and made again, as programs do with temporary folders. What is open is the old one.
        if open.get(id).is_some_and(|o| !o.app.is_current()) {
            if let Some(old) = open.remove(id) { stop_agents(&old.app); }
        }
        if let Some(o) = open.get(id) {
            o.app.touch();
            return Ok((o.screen.clone(), o.film.clone()));
        }
        let dir = self.known().iter().find(|k| k.id == id).map(|k| k.dir.clone()).ok_or("no such project")?;
        let (o, _) = server::open(&dir, id, self.shared.clone())?;
        if let Err(e) = client::note_open(&self.shared.home.join("open"), &dir, id) { eprintln!("could not note {id} as open: {e}"); }
        let routes = (o.screen.clone(), o.film.clone());
        open.insert(id.into(), o);
        Ok(routes)
    }

    /// Let a project go. Every edit is on disk already. `force` also stops the agents at work in it.
    pub async fn close(&self, id: &str, force: bool) -> Result<(), String> {
        let mut open = self.open.lock().await;
        let Some(o) = open.get(id) else { return Ok(()) };
        if !force && !o.app.runs().is_empty() { return Err("agents are still working in it; stop them first".into()) }
        stop_agents(&o.app);
        open.remove(id);
        let _ = std::fs::remove_file(self.shared.home.join("open").join(id));
        Ok(())
    }

    /// Close what has been idle for `project`. True when the app itself has had nothing to do for `app`.
    pub async fn rest(&self, project: Duration, app: Duration) -> bool {
        let idle: Vec<String> = self.open.lock().await.iter().filter(|(_, o)| o.app.idle(project)).map(|(id, _)| id.clone()).collect();
        for id in idle {
            if let Err(e) = self.close(&id, false).await { eprintln!("{id}: {e}"); }
        }
        self.open.lock().await.is_empty() && locked(&self.used).elapsed() >= app
    }

    pub async fn overview(&self) -> Value {
        let open = self.open.lock().await;
        let projects: Vec<Value> = self.known().iter().filter(|k| k.dir.join("reel.json").exists() && !k.dir.join(SCRATCH).exists()).map(|k| {
            let title = std::fs::read_to_string(k.dir.join("reel.json")).ok().and_then(|t| serde_json::from_str::<Project>(&t).ok()).map(|p| p.title);
            let o = open.get(&k.id);
            json!({"id": k.id, "title": title, "dir": k.dir, "opened": k.opened, "open": o.is_some(), "viewers": o.map_or(0, |o| o.app.viewers()), "working": o.map_or(vec![], |o| o.app.working())})
        }).collect();
        json!({"projects": projects, "memory": memory(), "port": self.shared.port(), "filmPort": self.shared.film_port(), "folder": self.new_folder(), "picker": cfg!(target_os = "macos"), "welcomed": self.shared.home.join("welcomed").exists(), "version": env!("CARGO_PKG_VERSION"), "projectRest": PROJECT_REST.as_secs() / 60, "appRest": APP_REST.as_secs() / 60})
    }

    /// Where new reels go: the folder the person chose, else in the films folder. Never a guess from what was open last,
    /// which once could be another program's temporary folder.
    fn new_folder(&self) -> PathBuf {
        if let Some(chosen) = std::fs::read_to_string(self.shared.home.join("folder")).ok().map(|t| PathBuf::from(t.trim())).filter(|d| d.is_dir()) { return chosen }
        let user = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
        user.join(if cfg!(target_os = "macos") { "Movies" } else { "Videos" }).join("Reel Factory")
    }

    /// Remember where new reels go. It has to be a folder that exists and can be written to.
    pub fn set_folder(&self, dir: &Path) -> Result<PathBuf, String> {
        if !dir.is_absolute() { return Err("give the whole path, starting with /".into()) }
        let dir = dir.canonicalize().map_err(|e| format!("{}: {e}", dir.display()))?;
        if !dir.is_dir() { return Err(format!("{} is not a folder", dir.display())) }
        let probe = dir.join(format!(".reel-{}", std::process::id()));
        std::fs::write(&probe, "").map_err(|e| format!("Reel Factory cannot write in {}: {e}", dir.display()))?;
        let _ = std::fs::remove_file(&probe);
        write_atomic(&self.shared.home.join("folder"), &dir.to_string_lossy())?;
        Ok(dir)
    }

    async fn create(&self, title: &str) -> Result<String, String> {
        let title = title.trim();
        if title.is_empty() || title.chars().count() > 80 { return Err("give it a name of up to 80 letters".into()) }
        let (folder, base) = (self.new_folder(), slug(title));
        let dir = std::iter::once(base.clone()).chain((2..).map(|n| format!("{base}-{n}"))).map(|n| folder.join(n)).find(|d| !d.exists()).ok_or("no free folder name")?;
        std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let e = Engine::create(&dir, Project { title: title.into(), ..Project::default() })?;
        compile::install_assets(&dir)?;
        compile::write(&dir, &e.state, &e.media)?;
        self.open_dir(&dir).await
    }

    pub async fn shut(&self) {
        let mut open = self.open.lock().await;
        for (id, o) in open.iter() {
            stop_agents(&o.app);
            let _ = std::fs::remove_file(self.shared.home.join("open").join(id));
        }
        open.clear();
        let _ = std::fs::remove_file(self.shared.home.join("app.json"));
    }
}

/// End every agent of a project, and what those started, now.
fn stop_agents(app: &server::App) {
    for (id, r) in app.runs().drain() {
        if let Some(pid) = r.pid {
            eprintln!("stopping {id}");
            kill_group(pid, "-KILL");
            let _ = std::fs::remove_file(app.shared.running().join(pid.to_string()));
        }
    }
}

pub fn kill_group(pid: u32, signal: &str) {
    let _ = std::process::Command::new("kill").args([signal, "--", &format!("-{pid}")]).stderr(std::process::Stdio::null()).status();
}

/// Agents left by an app that crashed. Only a process that still looks like ours is ended.
fn sweep(running: &Path) {
    for f in std::fs::read_dir(running).into_iter().flatten().flatten() {
        let (name, mark) = (f.file_name().to_string_lossy().to_string(), std::fs::read_to_string(f.path()).unwrap_or_default());
        if let (Ok(pid), false) = (name.parse::<u32>(), mark.is_empty()) {
            let line = std::process::Command::new("ps").args(["-o", "command=", "-p", &name]).output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
            if mark.lines().any(|m| !m.is_empty() && line.contains(m)) { kill_group(pid, "-KILL"); }
        }
        let _ = std::fs::remove_file(f.path());
    }
}

/// Memory of this program in megabytes.
fn memory() -> f64 {
    let out = std::process::Command::new("ps").args(["-o", "rss=", "-p", &std::process::id().to_string()]).output();
    let kb: f64 = out.ok().and_then(|o| String::from_utf8_lossy(&o.stdout).trim().parse().ok()).unwrap_or(0.0);
    (kb / 102.4).round() / 10.0
}

const UI: &[(&str, &str, &str)] = &[
    ("/ui/style.css", "text/css", include_str!("../assets/ui/style.css")),
    ("/ui/home.js", "text/javascript", include_str!("../assets/ui/home.js")),
    ("/ui/app.js", "text/javascript", include_str!("../assets/ui/app.js")),
    ("/ui/store.js", "text/javascript", include_str!("../assets/ui/store.js")),
    ("/ui/timeline.js", "text/javascript", include_str!("../assets/ui/timeline.js")),
    ("/ui/stage.js", "text/javascript", include_str!("../assets/ui/stage.js")),
    ("/ui/cursors.js", "text/javascript", include_str!("../assets/ui/cursors.js")),
    ("/ui/studio.js", "text/javascript", include_str!("../assets/ui/studio.js")),
    ("/ui/layout.js", "text/javascript", include_str!("../assets/ui/layout.js")),
    ("/ui/library.js", "text/javascript", include_str!("../assets/ui/library.js")),
    ("/ui/panels.js", "text/javascript", include_str!("../assets/ui/panels.js")),
];
const LOCKED: &str = "<!doctype html><meta charset=utf-8><title>Reel Factory</title><body style=\"background:#07080d;color:#eef;font:18px system-ui;display:grid;place-items:center;height:100vh;margin:0\"><p style=\"max-width:30em;text-align:center\">This browser has not been let in yet.<br>Run <b>reel</b> in a terminal once. It opens this page signed in, and this browser is remembered.</p>";

fn head<'a>(req: &'a Request, name: &str) -> &'a str {
    req.headers().get(name).and_then(|v| v.to_str().ok()).unwrap_or("")
}

/// Only this computer, by one of its own names. Stops web pages that point their own name at it.
fn local(req: &Request) -> bool {
    let host = head(req, "host").rsplit_once(':').map_or("", |h| h.0);
    ["127.0.0.1", "localhost"].contains(&host)
}

fn json_reply(r: Result<Value, String>) -> Response {
    match r {
        Ok(v) => axum::Json(v).into_response(),
        Err(e) => (StatusCode::BAD_REQUEST, e).into_response(),
    }
}

/// The Mac's own folder window. Nothing if the person cancels.
async fn ask_folder(start: &Path) -> Result<Option<PathBuf>, String> {
    if !cfg!(target_os = "macos") { return Err("type the folder's path".into()) }
    let from = if start.is_dir() { " default location (POSIX file (item 1 of args))" } else { "" };
    let script = format!("on run args\nactivate\nPOSIX path of (choose folder with prompt \"Where should your reels live?\"{from})\nend run");
    let out = tokio::process::Command::new("osascript").arg("-e").arg(script).arg(start).output().await.map_err(|e| format!("cannot open the folder window: {e}"))?;
    if out.status.success() { return Ok(Some(PathBuf::from(String::from_utf8_lossy(&out.stdout).trim()))) }
    let said = String::from_utf8_lossy(&out.stderr).to_string();
    if said.contains("-128") { Ok(None) } else { Err(format!("the folder window did not open: {}", said.trim())) }
}

/// The same request with the first part of its address taken off.
fn inside(req: Request, rest: &str) -> Request {
    let (mut parts, body) = req.into_parts();
    let query = parts.uri.query().map(|q| format!("?{q}")).unwrap_or_default();
    parts.uri = format!("/{rest}{query}").parse::<Uri>().unwrap_or_default();
    Request::from_parts(parts, body)
}

async fn pass(r: Router, req: Request) -> Response {
    r.oneshot(req).await.unwrap_or_else(|e| match e {})
}

async fn door(Ctx(hub): Ctx<Arc<Hub>>, req: Request) -> Response {
    let origin = head(&req, "origin");
    if !local(&req) || !(origin.is_empty() || origin == format!("http://{}", head(&req, "host"))) {
        return server::refuse(req, "not allowed").await;
    }
    *locked(&hub.used) = Instant::now();
    let person = hub.shared.person.as_str();
    let (path, query) = (req.uri().path().to_string(), req.uri().query().unwrap_or("").to_string());
    let asked = |k: &str| query.split('&').find_map(|q| q.strip_prefix(&format!("{k}="))).unwrap_or("").to_string();
    if let Some((_, kind, text)) = UI.iter().find(|u| u.0 == path) {
        return ([(header::CONTENT_TYPE, *kind), (header::CACHE_CONTROL, "no-store")], *text).into_response();
    }
    if path == "/enter" {
        if asked("key") != person { return (StatusCode::FORBIDDEN, Html(LOCKED)).into_response() }
        let to = asked("to").replace("%2F", "/");
        let to = if to.starts_with('/') && !to.starts_with("//") { to } else { "/".into() };
        return ([(header::SET_COOKIE, format!("reel_key={person}; Path=/; HttpOnly; SameSite=Strict; Max-Age=31536000"))], Redirect::to(&to)).into_response();
    }
    let let_in = head(&req, "cookie").split(';').any(|c| c.trim().strip_prefix("reel_key=") == Some(person));
    if let Some(rest) = path.strip_prefix("/p/") {
        let Some((id, rest)) = rest.split_once('/') else { return Redirect::to(&format!("{path}/")).into_response() };
        // The page carries the key, so it goes only to a browser that has it. Its calls are checked one by one inside.
        if rest.is_empty() && !let_in { return (StatusCode::FORBIDDEN, Html(LOCKED)).into_response() }
        return match hub.reach(id).await {
            Ok((screen, _)) => pass(screen, inside(req, rest)).await,
            Err(e) => (StatusCode::NOT_FOUND, e).into_response(),
        };
    }
    let person_asks = head(&req, "x-reel-token") == person;
    match path.as_str() {
        "/" if let_in => Html(include_str!("../assets/ui/home.html").replace("{{token}}", person)).into_response(),
        "/" => (StatusCode::FORBIDDEN, Html(LOCKED)).into_response(),
        p if p.starts_with("/api/") && !person_asks => server::refuse(req, "not allowed").await,
        "/api/home" => axum::Json(hub.overview().await).into_response(),
        "/api/close" => json_reply(hub.close(&asked("id"), false).await.map(|_| json!({"ok": true}))),
        "/api/welcomed" => json_reply(write_atomic(&hub.shared.home.join("welcomed"), "yes").map(|_| json!({"ok": true}))),
        "/api/folder" => {
            #[derive(Deserialize)]
            struct Want { #[serde(default)] dir: PathBuf }
            let body = axum::body::to_bytes(req.into_body(), 64_000).await.unwrap_or_default();
            let want = serde_json::from_slice::<Want>(&body).map(|w| w.dir).unwrap_or_default();
            let picked = if want.as_os_str().is_empty() { ask_folder(&hub.new_folder()).await } else { Ok(Some(want)) };
            json_reply(picked.and_then(|p| p.map(|d| hub.set_folder(&d)).transpose()).map(|d| json!({"folder": d.unwrap_or_else(|| hub.new_folder())})))
        }
        "/api/quit" => { hub.quit.notify_one(); axum::Json(json!({"ok": true})).into_response() }
        "/api/projects" => {
            #[derive(Deserialize)]
            struct Want { #[serde(default)] dir: PathBuf, #[serde(default)] title: String }
            let body = axum::body::to_bytes(req.into_body(), 64_000).await.unwrap_or_default();
            json_reply(match serde_json::from_slice::<Want>(&body) {
                Ok(w) if w.dir.as_os_str().is_empty() => hub.create(&w.title).await,
                Ok(w) => hub.open_dir(&w.dir).await,
                Err(e) => Err(e.to_string()),
            }.map(|id| json!({"id": id, "path": format!("/p/{id}/")})))
        }
        _ => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn films(Ctx(hub): Ctx<Arc<Hub>>, req: Request) -> Response {
    if !local(&req) { return StatusCode::FORBIDDEN.into_response() }
    let path = req.uri().path().to_string();
    let Some((id, rest)) = path.strip_prefix(&format!("/f/{}/", hub.shared.film_key)).and_then(|r| r.split_once('/')) else { return StatusCode::NOT_FOUND.into_response() };
    match hub.reach(id).await {
        Ok((_, film)) => pass(film, inside(req, rest)).await,
        Err(e) => (StatusCode::NOT_FOUND, e).into_response(),
    }
}

/// Two addresses side by side. If another program has them, the next pair is tried, unless this one was asked for by name.
async fn listen(port: u16, only: bool) -> Result<(tokio::net::TcpListener, tokio::net::TcpListener), String> {
    let bind = |p: u16| tokio::net::TcpListener::bind(("127.0.0.1", p));
    let tries: Vec<u16> = if only || port == 0 { vec![port] } else { (0..20).map(|n| port + n * 10).collect() };
    let mut last = String::new();
    for p in tries {
        match (bind(p).await, bind(if p == 0 { 0 } else { p + 1 }).await) {
            (Ok(a), Ok(b)) => return Ok((a, b)),
            (a, b) => last = format!("port {p} is taken by another program ({})", a.err().or(b.err()).map(|e| e.to_string()).unwrap_or_default()),
        }
    }
    Err(last)
}

pub struct Running {
    pub hub: Arc<Hub>,
    pub port: u16,
    pub film_port: u16,
}

impl Running {
    /// An address that lets this browser in.
    pub fn enter(&self, to: &str) -> String {
        format!("http://127.0.0.1:{}/enter?key={}&to={to}", self.port, self.hub.shared.person)
    }
    /// Until the person quits, or nobody has used the app for a while.
    pub async fn until_done(&self) {
        loop {
            tokio::select! {
                _ = self.hub.quit.notified() => break,
                _ = tokio::time::sleep(Duration::from_secs(20)) => if self.hub.rest(PROJECT_REST, APP_REST).await { break },
            }
        }
        self.hub.shut().await;
    }
}

fn person_key(home: &Path) -> Result<String, String> {
    let file = home.join("key");
    if let Some(k) = std::fs::read_to_string(&file).ok().filter(|k| k.len() == 48) { return Ok(k) }
    let k = token()?;
    write_private(&file, &k)?;
    Ok(k)
}

/// Start the app. `home` is where it keeps its own things. `only`: use this port or fail.
pub async fn start(home: &Path, port: u16, only: bool) -> Result<Running, String> {
    let dist = server::hyperframes_dist().ok_or("HyperFrames is not installed (npm install -g hyperframes)")?;
    std::fs::create_dir_all(home).map_err(|e| format!("{}: {e}", home.display()))?;
    let lock = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(home.join("app.lock")).map_err(|e| e.to_string())?;
    lock.try_lock().map_err(|_| "Reel Factory is already running".to_string())?;
    let shared = Arc::new(Shared { person: person_key(home)?, film_key: token()?, dist, home: home.into(), ports: OnceLock::new(), settings: Mutex::new(Settings::load(&home.join("settings.json"))), blocks: OnceCell::new() });
    sweep(&shared.running());
    let _ = std::fs::remove_dir_all(home.join("open"));
    let (main, side) = listen(port, only).await?;
    let at = |l: &tokio::net::TcpListener| l.local_addr().map(|a| a.port()).map_err(|e| e.to_string());
    let (port, film_port) = (at(&main)?, at(&side)?);
    let _ = shared.ports.set((port, film_port));
    let known = std::fs::read_to_string(home.join("projects.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let hub = Arc::new(Hub { shared: shared.clone(), open: Default::default(), known: Mutex::new(known), used: Mutex::new(Instant::now()), quit: Notify::new(), _lock: lock });
    let (a, b) = (Router::new().fallback(door).with_state(hub.clone()), Router::new().fallback(films).with_state(hub.clone()));
    tokio::spawn(async move { if let Err(e) = axum::serve(main, a).await { eprintln!("editor: {e}"); } });
    tokio::spawn(async move { if let Err(e) = axum::serve(side, b).await { eprintln!("films: {e}"); } });
    write_private(&home.join("app.json"), &json!({"port": port, "filmPort": film_port, "pid": std::process::id(), "version": env!("CARGO_PKG_VERSION")}).to_string())?;
    tokio::spawn(async move { shared.refresh_offers(false).await; shared.blocks().await; });
    Ok(Running { hub, port, film_port })
}
