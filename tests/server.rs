//! Runs the real server on free ports. Needs HyperFrames and FFmpeg installed.
use live_editor::{client::*, engine::Engine, hub, media, model::*};
use std::{io::{Read, Write}, net::TcpStream, process::Command, time::Duration};

const T: Duration = Duration::from_secs(5);

async fn ask(s: &Session, method: &'static str, path: &str, body: &str) -> Result<String, String> {
    let (s, path, body) = (s.clone(), path.to_string(), body.to_string());
    tokio::task::spawn_blocking(move || request(&s, method, &path, &body, T)).await.unwrap()
}

async fn raw(port: u16, text: String) -> String {
    tokio::task::spawn_blocking(move || {
        let mut c = TcpStream::connect(("127.0.0.1", port)).unwrap();
        c.write_all(text.as_bytes()).unwrap();
        let mut out = vec![];
        c.read_to_end(&mut out).unwrap();
        String::from_utf8_lossy(&out).to_string()
    }).await.unwrap()
}

/// An app of its own with one project open in it. `s` is what a command in the folder gets, `person` what the page has.
struct Up {
    d: tempfile::TempDir,
    r: hub::Running,
    s: Session,
    person: Session,
}

async fn running() -> Up {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path().canonicalize().unwrap().join("reel one");
    Engine::create(&{ std::fs::create_dir_all(&dir).unwrap(); dir.clone() }, Project::default()).unwrap();
    let r = hub::start(&d.path().join("home"), 0, true).await.unwrap();
    assert_eq!(r.hub.open_dir(&dir).await.unwrap(), "reel-one");
    let s = session(&dir).unwrap();
    let person = Session { token: r.hub.shared.person.clone(), ..s.clone() };
    Up { d, r, s, person }
}

impl Up {
    fn dir(&self) -> std::path::PathBuf { self.d.path().canonicalize().unwrap().join("reel one") }
    fn film(&self, path: &str) -> String { format!("/f/{}/reel-one/{path}", self.r.hub.shared.film_key) }
    async fn get(&self, port: u16, path: &str, extra: &str) -> String { raw(port, format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n{extra}Connection: close\r\n\r\n")).await }
}

const PILL: &str = r#"{"do":"add","track":"graphics","start":0,"dur":2,"fx":"pill","text":"hi"}"#;

#[tokio::test(flavor = "multi_thread")]
async fn edits_arrive_and_the_film_updates() {
    let up = running().await;
    let s = up.s.clone();
    let ok = ask(&s, "POST", "/api/do?agent=claude&role=titles", PILL).await.unwrap();
    assert!(ok.contains("\"added\":[\"c1\"]"), "{ok}");
    let state = ask(&s, "GET", "/api/state", "").await.unwrap();
    assert!(state.contains("\"role\":\"titles\"") && state.contains("\"title-rise\""));
    let film = up.get(up.r.film_port, &up.film("index.html"), "").await;
    assert!(film.contains("hyperframe.runtime.iife.js") && film.contains("id=\"c1\""));
    assert!(ask(&s, "POST", "/api/do?agent=claude", "{\"do\":\"fly\"}").await.unwrap_err().contains("must be add"));
}

#[tokio::test(flavor = "multi_thread")]
async fn strangers_are_kept_out() {
    let up = running().await;
    let port = up.r.port;
    let post = |host: &str, extra: &str| format!("POST /p/reel-one/api/do?agent=x HTTP/1.1\r\nHost: {host}:{port}\r\n{extra}Connection: close\r\nContent-Length: {}\r\n\r\n{PILL}", PILL.len());
    let token = format!("X-Reel-Token: {}\r\n", up.s.token);
    for (host, extra) in [
        ("127.0.0.1", String::new()),
        ("evil.example", token.clone()),
        ("127.0.0.1", format!("{token}Origin: https://evil.example\r\n")),
        ("127.0.0.1", format!("{token}Origin: http://127.0.0.1:{}\r\n", up.r.film_port)),
    ] {
        let out = raw(port, post(host, &extra)).await;
        assert!(out.starts_with("HTTP/1.1 403"), "{host} {extra}: {out}");
    }
    assert!(raw(port, post("127.0.0.1", &token)).await.starts_with("HTTP/1.1 200"));
    // Your footage: only for someone who knows the address nobody can guess.
    std::fs::write(up.dir().join("media/a.txt"), "footage").unwrap();
    let film = up.r.film_port;
    assert!(up.get(film, &up.film("media/a.txt"), "").await.contains("footage"));
    for path in ["/media/a.txt", "/f/wrong/reel-one/media/a.txt", &up.film("media/../reel.json"), &up.film("media/%2e%2e/reel.json")] {
        assert!(!up.get(film, path, "").await.starts_with("HTTP/1.1 200"), "{path}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_page_and_its_key_go_only_to_the_persons_browser() {
    let up = running().await;
    let (port, key) = (up.r.port, up.person.token.clone());
    for path in ["/", "/p/reel-one/", "/enter?key=wrong&to=/"] {
        let out = up.get(port, path, "").await;
        assert!(out.starts_with("HTTP/1.1 403") && !out.contains(&key), "{path}: {out}");
    }
    let enter = up.get(port, &format!("/enter?key={key}&to=%2Fp%2Freel-one%2F"), "").await;
    assert!(enter.starts_with("HTTP/1.1 303") && enter.contains("location: /p/reel-one/") && enter.contains("HttpOnly; SameSite=Strict"), "{enter}");
    assert!(up.get(port, &format!("/enter?key={key}&to=//evil.example"), "").await.contains("location: /\r\n"));
    let cookie = format!("Cookie: a=b; reel_key={key}\r\n");
    for path in ["/", "/p/reel-one/"] { assert!(up.get(port, path, &cookie).await.contains(&key), "{path}"); }
    // The cookie opens pages. It does not make edits, so another page cannot use it to.
    let forged = raw(port, format!("POST /p/reel-one/api/do HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n{cookie}Connection: close\r\nContent-Length: 2\r\n\r\n[]")).await;
    assert!(forged.starts_with("HTTP/1.1 403"));
}

#[tokio::test(flavor = "multi_thread")]
async fn nobody_can_pass_as_the_person() {
    let up = running().await;
    for name in ["you", "reel"] {
        assert!(ask(&up.s, "POST", &format!("/api/do?agent={name}"), PILL).await.unwrap_err().contains("is taken"));
    }
    for (path, body) in [("/api/ask", r#"{"text":"x","agents":[]}"#), ("/api/settings", "{}"), ("/api/open", ""), ("/api/studio", "")] {
        assert!(ask(&up.s, if path == "/api/studio" { "GET" } else { "POST" }, path, body).await.unwrap_err().contains("only the person"), "{path}");
    }
    ask(&up.person, "POST", "/api/do?agent=claude", PILL).await.unwrap();
    assert_eq!(Engine::look(&up.dir()).unwrap().events[0].agent, "you", "the proof decides, not the claim");
}

#[tokio::test(flavor = "multi_thread")]
async fn many_reels_share_one_app_and_rest_when_unused() {
    let up = running().await;
    let two = up.d.path().canonicalize().unwrap().join("Reel One");
    let two = if two.exists() { up.d.path().canonicalize().unwrap().join("reel-one") } else { two };
    std::fs::create_dir_all(&two).unwrap();
    Engine::create(&two, Project::default()).unwrap();
    assert_eq!(up.r.hub.open_dir(&two).await.unwrap(), "reel-one-2", "two folders of one name get two places");
    let other = session(&two).unwrap();
    assert_eq!(other.port, up.s.port);
    assert!(ask(&Session { base: other.base.clone(), ..up.s.clone() }, "POST", "/api/do?agent=x", PILL).await.is_err(), "one project's key does not open another");
    ask(&other, "POST", "/api/do?agent=x", PILL).await.unwrap();

    // Used a moment ago: nothing closes.
    assert!(!up.r.hub.rest(Duration::from_secs(60), Duration::ZERO).await);
    assert!(session(&two).is_ok());
    // A tab is open on the first one, so only the second is let go.
    let mut tab = TcpStream::connect(("127.0.0.1", up.r.port)).unwrap();
    tab.write_all(format!("GET /p/reel-one/api/live?token={} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n\r\n", up.person.token, up.r.port).as_bytes()).unwrap();
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(!up.r.hub.rest(Duration::ZERO, Duration::ZERO).await);
    assert!(session(&two).is_err() && session(&up.dir()).is_ok());
    drop(live_editor::engine::lock(&two).unwrap());
    // The tab closes, and then the app itself has nothing to stay for.
    drop(tab);
    for _ in 0..200 { if up.r.hub.rest(Duration::ZERO, Duration::ZERO).await { break } ask(&up.person, "GET", "/api/wait?after=0&secs=1", "").await.ok(); tokio::time::sleep(Duration::from_millis(100)).await; }
    assert!(up.r.hub.rest(Duration::ZERO, Duration::ZERO).await);
    // Asking for a page opens it again, with every edit there.
    up.r.hub.open_dir(&two).await.unwrap();
    assert!(ask(&session(&two).unwrap(), "GET", "/api/state", "").await.unwrap().contains("\"c1\""));
    up.r.hub.shut().await;
    assert!(session(&two).is_err() && !up.d.path().join("home/app.json").exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn only_one_app_runs_at_a_time() {
    let up = running().await;
    assert!(hub::start(&up.d.path().join("home"), 0, true).await.err().unwrap().contains("already running"));
    let taken = hub::start(&up.d.path().join("other"), up.r.port, true).await.err().unwrap();
    assert!(taken.contains("taken by another program"), "{taken}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_waiting_agent_hears_the_person() {
    let up = running().await;
    let (s, r) = (up.s.clone(), Session { ..up.person.clone() });
    let waiting = tokio::spawn(async move { ask(&s, "GET", "/api/wait?after=0&secs=4", "").await });
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(ask(&r, "GET", "/api/state", "").await.unwrap().contains("\"listening\":1"));
    ask(&r, "POST", "/api/do?agent=you", r#"{"do":"note","text":"bigger title"}"#).await.unwrap();
    assert!(waiting.await.unwrap().unwrap().contains("bigger title"));
    let none = ask(&r, "GET", "/api/wait?after=1&secs=1", "").await.unwrap();
    assert!(none.contains("\"notes\":[]"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_sandboxed_agent_gets_through_by_mail_with_the_same_checks() {
    let up = running().await;
    let (dir, good) = (up.dir(), up.s.clone());
    let bad = Session { token: "wrong".into(), ..good.clone() };
    let post = move |s: Session, body: &'static str| {
        let dir = dir.clone();
        tokio::task::spawn_blocking(move || by_mail(&dir, &s, "POST", "/api/do?agent=codex", body, T))
    };
    assert!(post(good.clone(), PILL).await.unwrap().unwrap().contains("c1"));
    assert!(post(good, "{oops").await.unwrap().unwrap_err().contains("line 1"));
    assert!(post(bad, PILL).await.unwrap().unwrap_err().contains("not allowed"));
    assert_eq!(std::fs::read_dir(mailbox(&up.dir())).unwrap().count(), 0, "nothing left behind");
}

#[tokio::test(flavor = "multi_thread")]
async fn one_agent_can_wait_for_another() {
    let up = running().await;
    let (s, r) = (up.s.clone(), up.s.clone());
    let waiting = tokio::spawn(async move { ask(&s, "GET", "/api/wait?track=graphics&secs=4", "").await });
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(ask(&r, "GET", "/api/state", "").await.unwrap().contains("\"listening\":0"), "not waiting for the person");
    ask(&r, "POST", "/api/do?agent=claude", PILL).await.unwrap();
    assert!(waiting.await.unwrap().unwrap().contains("\"clips\":1"));
}

#[tokio::test(flavor = "multi_thread")]
async fn three_agents_at_once_lose_nothing() {
    let up = running().await;
    let r = up.s.clone();
    let jobs: Vec<_> = ["claude", "codex", "antigravity"].into_iter().flat_map(|a| (0..20).map(move |_| a)).map(|a| {
        let s = r.clone();
        tokio::spawn(async move { ask(&s, "POST", &format!("/api/do?agent={a}"), PILL).await })
    }).collect();
    for j in jobs {
        j.await.unwrap().unwrap();
    }
    let e = Engine::look(&up.dir()).unwrap();
    assert_eq!((e.events.len(), e.state.clips.len()), (60, 60));
    assert!(e.events.windows(2).all(|w| w[1].seq == w[0].seq + 1));
}

#[test]
fn a_real_video_is_brought_in() {
    let d = tempfile::tempdir().unwrap();
    Engine::create(d.path(), Project::default()).unwrap();
    let src = d.path().join("in.mov");
    let made = Command::new("ffmpeg").args(["-v", "error", "-f", "lavfi", "-i", "testsrc=size=640x360:rate=30:duration=2", "-f", "lavfi", "-i", "sine=440:duration=2", "-shortest"]).arg(&src).status().unwrap();
    assert!(made.success());
    let m = media::import(d.path(), &src, "clip").unwrap();
    assert!((m.dur - 2.0).abs() < 0.1 && m.has_audio && (m.width, m.height) == (640, 360));
    assert!(m.strip == 4 && d.path().join("media/clip-strip.jpg").exists() && (45..=52).contains(&m.peaks.len()));
    assert!(media::import(d.path(), &d.path().join("none.mov"), "x").is_err());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_command_from_another_folder_finds_the_only_open_editor() {
    let list = tempfile::tempdir().unwrap();
    assert!(only_open(list.path()).unwrap_err().contains("no editor is open"));
    let a = running().await;
    note_open(list.path(), &a.dir(), "a").unwrap();
    assert_eq!(only_open(list.path()).unwrap(), a.dir());
    // A note left by an editor that is gone is ignored, then cleaned up.
    std::fs::write(list.path().join("gone"), "/nowhere").unwrap();
    assert_eq!(only_open(list.path()).unwrap(), a.dir());
    let b = running().await;
    note_open(list.path(), &b.dir(), "b").unwrap();
    assert!(!list.path().join("gone").exists());
    let several = only_open(list.path()).unwrap_err();
    assert!(several.contains("--project") && several.contains(&*b.dir().to_string_lossy()), "{several}");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_library_lists_what_is_in_the_folder() {
    let up = running().await;
    std::fs::write(up.dir().join("images/cat.png"), b"12345").unwrap();
    std::fs::write(up.dir().join("images/readme.txt"), b"no").unwrap();
    let text = ask(&up.s, "GET", "/api/files", "").await.unwrap();
    assert!(text.contains("cat.png") && text.contains("\"size\":5") && !text.contains("readme"), "{text}");
}

#[tokio::test]
async fn a_folder_deleted_and_made_again_opens_afresh() {
    let up = running().await;
    let dir = up.d.path().canonicalize().unwrap().join("work");
    let make = |title: &str| {
        std::fs::create_dir_all(&dir).unwrap();
        Engine::create(&dir, Project { title: title.into(), ..Project::default() }).unwrap();
    };
    make("one");
    up.r.hub.open_dir(&dir).await.unwrap();
    let first = session(&dir).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    make("two");
    assert!(session(&dir).is_err(), "the new folder is not open yet");
    up.r.hub.open_dir(&dir).await.unwrap();
    let again = session(&dir).unwrap();
    assert_ne!(first.token, again.token);
    assert!(ask(&again, "GET", "/api/state", "").await.unwrap().contains("two"));
}

#[tokio::test]
async fn the_person_chooses_where_reels_live() {
    let up = running().await;
    let root = up.d.path().canonicalize().unwrap();
    let mine = root.join("My Reels");
    std::fs::create_dir(&mine).unwrap();
    let want = |d: &std::path::Path| serde_json::json!({"dir": d}).to_string();
    // The app's own pages sit at the top, outside any project.
    let app = Session { base: String::new(), ..up.person.clone() };
    let home = |t: String| serde_json::from_str::<serde_json::Value>(&t).unwrap();
    let before = home(ask(&app, "GET", "/api/home", "").await.unwrap());
    assert!(before["folder"].as_str().unwrap().ends_with("Reel Factory"), "until they choose, it is the films folder, never beside what was opened last: {before}");
    // A project another program made for its own work stays out of the person's list.
    assert_eq!(before["projects"].as_array().unwrap().len(), 1);
    std::fs::write(up.dir().join(".reel/scratch"), "").unwrap();
    assert!(home(ask(&app, "GET", "/api/home", "").await.unwrap())["projects"].as_array().unwrap().is_empty());
    std::fs::remove_file(up.dir().join(".reel/scratch")).unwrap();
    assert!(ask(&Session { token: up.s.token.clone(), ..app.clone() }, "POST", "/api/folder", &want(&mine)).await.is_err(), "an agent's key cannot move the folder");
    for bad in ["relative/path", "/no/such/folder", "/System"] {
        assert!(ask(&app, "POST", "/api/folder", &want(std::path::Path::new(bad))).await.is_err(), "{bad}");
    }
    ask(&app, "POST", "/api/folder", &want(&mine)).await.unwrap();
    assert!(ask(&app, "GET", "/api/home", "").await.unwrap().contains("My Reels"));
    ask(&app, "POST", "/api/projects", r#"{"title":"Launch day"}"#).await.unwrap();
    assert!(mine.join("launch-day/reel.json").exists(), "a new reel goes in the chosen folder");
    assert!(up.dir().join("reel.json").exists(), "the old ones stay");
    // A folder that has gone away is not used.
    std::fs::rename(&mine, root.join("Moved")).unwrap();
    let home: serde_json::Value = serde_json::from_str(&ask(&app, "GET", "/api/home", "").await.unwrap()).unwrap();
    assert_ne!(home["folder"].as_str().unwrap(), mine.to_str().unwrap());
}
