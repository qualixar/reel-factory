//! Tiny HTTP client for the `reel` command. Plain sockets keep each command near 3 ms.
use serde::{Deserialize, Serialize};
use std::{
    io::{Read, Write},
    net::TcpStream,
    path::{Path, PathBuf},
    time::Duration,
};

/// Written by the running editor so commands in the same project can find it.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Session {
    pub port: u16,
    pub token: String,
    /// The project's place in the app, such as `/p/my-reel`.
    #[serde(default)]
    pub base: String,
}

pub fn session_file(dir: &Path) -> PathBuf {
    dir.join(".reel/session.json")
}

/// The project folder: the given one, or the nearest parent with a `reel.json`.
pub fn find_project(start: &Path) -> Result<PathBuf, String> {
    start.ancestors().find(|d| d.join("reel.json").exists()).map(Path::to_path_buf).ok_or_else(|| "no project here (run `reel new <folder>` or pass --project)".into())
}

/// Where the app keeps its own things: settings, known projects, and where it is running.
pub fn app_home() -> Result<PathBuf, String> {
    if let Some(own) = std::env::var_os("REEL_HOME") { return Ok(own.into()) }
    std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(|h| Path::new(&h).join(".reel")).ok_or("no home folder".into())
}

/// Where open projects are noted, so a command run from another folder still finds the only one.
pub fn open_list() -> Option<PathBuf> {
    app_home().ok().map(|h| h.join("open"))
}

/// The running app, as the person: its port and key. `None` when it is not running.
pub fn app(home: &Path) -> Option<Session> {
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(home.join("app.json")).ok()?).ok()?;
    let s = Session { port: u16::try_from(v["port"].as_u64()?).ok()?, token: std::fs::read_to_string(home.join("key")).ok()?, base: String::new() };
    // A port that answers proves nothing by itself; only our own app knows the key.
    request(&s, "GET", "/api/home", "", Duration::from_secs(3)).is_ok().then_some(s)
}

/// Note this project as open, and drop the notes of editors that are gone.
pub fn note_open(list: &Path, dir: &Path, name: &str) -> std::io::Result<()> {
    std::fs::create_dir_all(list)?;
    for (note, project) in open_notes(list) {
        if !answers(&project) {
            std::fs::remove_file(note)?;
        }
    }
    std::fs::write(list.join(name), dir.to_string_lossy().as_bytes())
}

/// The one open project. With none or several open, say so instead of guessing.
pub fn only_open(list: &Path) -> Result<PathBuf, String> {
    let mut open: Vec<PathBuf> = open_notes(list).into_iter().map(|(_, p)| p).filter(|p| answers(p)).collect();
    open.sort();
    open.dedup();
    match open.as_slice() {
        [] => Err("no project here, and no editor is open (run `reel new <folder>`, then `reel open <folder>`)".into()),
        [one] => Ok(one.clone()),
        many => Err(format!("no project here, and several editors are open; pass --project with one of:\n{}", many.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join("\n"))),
    }
}

fn open_notes(list: &Path) -> Vec<(PathBuf, PathBuf)> {
    let notes = std::fs::read_dir(list).into_iter().flatten().flatten().map(|e| e.path());
    notes.filter_map(|n| std::fs::read_to_string(&n).ok().map(|p| (n, PathBuf::from(p)))).collect()
}

/// A sandbox that blocks connections cannot tell, so there the editor counts as running.
pub fn answers(dir: &Path) -> bool {
    session(dir).is_ok_and(|s| match TcpStream::connect(("127.0.0.1", s.port)) {
        Ok(_) => true,
        Err(e) => e.kind() == std::io::ErrorKind::PermissionDenied,
    })
}

pub fn session(dir: &Path) -> Result<Session, String> {
    let text = std::fs::read_to_string(session_file(dir)).map_err(|_| "this project is not open; run `reel open` in its folder".to_string())?;
    serde_json::from_str(&text).map_err(|e| format!("session file: {e}"))
}

/// A request left as a file, for agents whose sandbox blocks local connections (Codex does).
#[derive(Serialize, Deserialize, Debug)]
pub struct Letter {
    pub token: String,
    pub method: String,
    pub path: String,
    pub body: String,
    pub secs: u64,
}

pub fn mailbox(dir: &Path) -> PathBuf {
    dir.join(".reel/mail")
}

/// Ask the editor, by connection if allowed and through the project folder if not.
pub fn ask(dir: &Path, method: &str, path: &str, body: &str, wait: Duration) -> Result<String, String> {
    let mut s = session(dir)?;
    // An agent started from the page carries a ticket for its own job.
    if let Ok(ticket) = std::env::var("REEL_TICKET") { s.token = ticket; }
    match TcpStream::connect(("127.0.0.1", s.port)) {
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => by_mail(dir, &s, method, path, body, wait),
        _ => request(&s, method, path, body, wait),
    }
}

pub fn by_mail(dir: &Path, s: &Session, method: &str, path: &str, body: &str, wait: Duration) -> Result<String, String> {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let name = mailbox(dir).join(format!("{now}-{}", std::process::id()));
    let letter = Letter { token: s.token.clone(), method: method.into(), path: path.into(), body: body.into(), secs: wait.as_secs() };
    let text = serde_json::to_string(&letter).map_err(|e| e.to_string())?;
    let fail = |e: std::io::Error| format!("this sandbox blocks the editor, and its folder is not writable: {e}");
    std::fs::write(name.with_extension("part"), text).map_err(fail)?;
    std::fs::rename(name.with_extension("part"), name.with_extension("ask")).map_err(fail)?;
    let end = std::time::Instant::now() + wait;
    while std::time::Instant::now() < end {
        if let Ok(text) = std::fs::read_to_string(name.with_extension("answer")) {
            let _ = std::fs::remove_file(name.with_extension("answer"));
            return serde_json::from_str::<Result<String, String>>(&text).map_err(|e| e.to_string())?;
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    let _ = std::fs::remove_file(name.with_extension("ask"));
    Err("the editor did not answer; is Reel Factory running?".into())
}

pub fn request(s: &Session, method: &str, path: &str, body: &str, wait: Duration) -> Result<String, String> {
    let mut c = TcpStream::connect(("127.0.0.1", s.port)).map_err(|_| "Reel Factory is not running; start it with `reel`".to_string())?;
    c.set_read_timeout(Some(wait)).map_err(|e| e.to_string())?;
    let head = format!(
        "{method} {}{path} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nX-Reel-Token: {}\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n",
        s.base, s.port, s.token, body.len()
    );
    c.write_all(head.as_bytes()).and_then(|_| c.write_all(body.as_bytes())).map_err(|e| format!("cannot reach the editor: {e}"))?;
    let mut raw = Vec::new();
    c.read_to_end(&mut raw).map_err(|e| format!("no answer from the editor: {e}"))?;
    let text = String::from_utf8_lossy(&raw);
    let (head, body) = text.split_once("\r\n\r\n").ok_or("unreadable answer from the editor")?;
    let chunked = head.to_lowercase().contains("transfer-encoding: chunked");
    let body = if chunked { unchunk(body) } else { body.to_string() };
    if head.starts_with("HTTP/1.1 200") {
        Ok(body)
    } else {
        Err(body)
    }
}

fn unchunk(mut rest: &str) -> String {
    let mut out = String::new();
    while let Some((size, tail)) = rest.split_once("\r\n") {
        let n = usize::from_str_radix(size.trim(), 16).unwrap_or(0);
        if n == 0 || !tail.is_char_boundary(n.min(tail.len())) {
            break;
        }
        out += &tail[..n.min(tail.len())];
        rest = tail.get(n + 2..).unwrap_or("");
    }
    out
}
