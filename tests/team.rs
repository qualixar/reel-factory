//! A request from the page, with stand-in agents: small scripts named like the real tools. No model is called.
use live_editor::{client::*, engine::Engine, hub, model::*};
use serde_json::{json, Value};
use std::{os::unix::fs::PermissionsExt, path::Path, time::{Duration, Instant}};

const REEL: &str = env!("CARGO_BIN_EXE_reel");
const PILL: &str = r#"{"do":"add","id":"g1","track":"graphics","start":4.2,"dur":1,"fx":"pill","text":"real"}"#;

fn tool(dir: &Path, name: &str, script: &str) {
    let f = dir.join(name);
    std::fs::write(&f, format!("#!/bin/sh\n{script}\n")).unwrap();
    std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o755)).unwrap();
}

async fn ask(s: &Session, method: &'static str, path: &str, body: &str) -> Result<String, String> {
    let (s, path, body) = (s.clone(), path.to_string(), body.to_string());
    tokio::task::spawn_blocking(move || request(&s, method, &path, &body, Duration::from_secs(60))).await.unwrap()
}

async fn until(what: &str, mut ok: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(120);
    while !ok() { assert!(Instant::now() < end, "waited too long for: {what}"); tokio::time::sleep(Duration::from_millis(50)).await; }
}

// One test, because the stand-ins are found on this program's PATH.
#[tokio::test(flavor = "multi_thread")]
async fn a_request_survives_bad_agents() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path().canonicalize().unwrap();
    let (bin, dir) = (root.join("bin"), root.join("film"));
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::create_dir_all(&dir).unwrap();
    let path = std::env::var("PATH").unwrap();
    std::env::set_var("PATH", format!("{}:{path}", bin.display()));
    std::env::remove_var("REEL_TICKET");

    let mut e = Engine::create(&dir, Project::default()).unwrap();
    let w = |w: &str, s: f64, e: f64| Word { w: w.into(), s, e };
    e.media.push(Media { name: "take1".into(), file: "take1.mp4".into(), dur: 10.0, width: 1920, height: 1080, has_audio: true, words: vec![w("every", 1.0, 1.3), w("real", 5.2, 5.5), w("clip", 5.5, 5.9)], ..Media::default() });
    e.save_media().unwrap();
    drop(e);
    let here = dir.display();
    let send = |who: &str, edit: &str| format!("printf '%s' '{edit}' | {REEL} do --project {here} --as {who} > {here}/{who}.out 2>&1");
    // Claude says it is done but adds nothing. Codex does sound, and claims to be the person. Antigravity trims the cut.
    tool(&bin, "claude", r#"echo '{"type":"assistant","message":{"content":[{"type":"text","text":"All done."}]}}'"#);
    tool(&bin, "codex", &format!("case \"$1\" in debug) exit 1;; login) exit 0;; esac\nT=$(cat)\ncase \"$T\" in *'Your part: GRAPHICS'*) {};; *) {}; {};; esac",
        send("graphics", PILL), send("you", r#"{"do":"add","id":"s1","track":"sound","start":4.2,"dur":0.4,"src":"ding"}"#), send("steal", r#"{"do":"remove","id":"v1"}"#)));
    tool(&bin, "agy", &format!("case \"$1\" in models|login) exit 0;; esac\n{}", send("cuts", r#"{"do":"set","id":"v1","in":3.0,"dur":3.2}"#)));

    let r = hub::start(&root.join("home"), 0, true).await.unwrap();
    r.hub.open_dir(&dir).await.unwrap();
    let me = Session { token: r.hub.shared.person.clone(), ..session(&dir).unwrap() };
    let want = json!({"text": "make an ad", "agents": ["claude", "codex", "antigravity"]}).to_string();

    let plan: Value = serde_json::from_str(&ask(&me, "POST", "/api/plan", &want).await.unwrap()).unwrap();
    assert_eq!(plan["parts"].as_array().unwrap().len(), 3);
    assert_eq!(Engine::look(&dir).unwrap().events.len(), 0, "looking at the plan starts nothing");
    let began = Instant::now();
    let (one, two) = tokio::join!(ask(&me, "POST", "/api/ask", &want), ask(&me, "POST", "/api/ask", &want));
    assert!(one.is_ok() != two.is_ok(), "two requests at the same moment: one starts, one is told to wait");
    let first = Engine::look(&dir).unwrap();
    assert!(began.elapsed() < Duration::from_secs(10) && first.state.clips.contains_key("v1") && first.state.clips.contains_key("cap-1"), "a first cut with captions is there at once");

    until("the request to finish", || { let s = std::fs::read_to_string(root.join("home/running")).is_err(); s && Engine::look(&dir).unwrap().state.clips.contains_key("g1") }).await;
    for _ in 0..1000 { if ask(&me, "POST", "/api/ask", r#"{"text":"","agents":[]}"#).await.is_err() && std::fs::read_dir(root.join("home/running")).unwrap().count() == 0 { break } tokio::time::sleep(Duration::from_millis(50)).await; }
    let done = Engine::look(&dir).unwrap();
    let c = &done.state.clips;
    assert_eq!(c["g1"].by, "codex", "Codex took over the graphics that Claude never made");
    assert_eq!(c["s1"].by, "codex", "the ticket names the agent, not the name it claimed");
    assert!(std::fs::read_to_string(dir.join("steal.out")).unwrap().contains("video is not your part"));
    assert_eq!((c["v1"].from, c["v1"].by.as_str()), (3.0, "reel"), "Antigravity owns the cut, so it may change the first one");
    // Codex placed the sound at 4.2 s of the first cut, so it follows its word to 1.95 s of the new one.
    assert_eq!(c["s1"].start, 1.95);
    // By the time it took over the graphics it had been shown the new cut, so there 4.2 s means 4.2 s.
    assert_eq!(c["g1"].start, 4.2);

    // An agent that hangs is stopped with everything it started, and its ticket is worthless at once.
    tool(&bin, "claude", &format!("echo $REEL_TICKET > {here}/ticket\nsleep 600 &\necho $! > {here}/child\necho '{{\"type\":\"assistant\",\"message\":{{\"content\":[{{\"type\":\"text\",\"text\":\"Thinking\"}}]}}}}'\nsleep 600"));
    let again = json!({"text": "make the title bigger", "agents": ["claude"]}).to_string();
    ask(&me, "POST", "/api/ask", &again).await.unwrap();
    until("the slow agent", || std::fs::read_to_string(dir.join("child")).is_ok_and(|t| t.ends_with('\n'))).await;
    let ticket = std::fs::read_to_string(dir.join("ticket")).unwrap().trim().to_string();
    let theirs = Session { token: ticket, ..me.clone() };
    ask(&theirs, "POST", "/api/do", r#"{"do":"set","id":"g1","text":"mine"}"#).await.unwrap();
    assert!(ask(&theirs, "POST", "/api/ask", &again).await.unwrap_err().contains("only the person"));
    assert!(ask(&me, "POST", "/api/stop?agent=claude", "").await.unwrap().contains("true"));
    until("its ticket to end", || request(&theirs, "POST", "/api/do", PILL, Duration::from_secs(5)).is_err_and(|e| e.contains("this job has ended"))).await;
    let child = std::fs::read_to_string(dir.join("child")).unwrap().trim().to_string();
    until("its child to end", || !std::process::Command::new("kill").args(["-0", &child]).stderr(std::process::Stdio::null()).status().unwrap().success()).await;
    // Start again: the old film goes, a first cut is back, and a job nobody can do is given up, not tried for ever.
    until("the request to end", || request(&me, "GET", "/api/home", "", Duration::from_secs(5)).is_err() && std::fs::read_dir(root.join("home/running")).unwrap().count() == 0).await;
    let fresh = json!({"text": "once more", "agents": ["codex"], "again": true}).to_string();
    let end = Instant::now() + Duration::from_secs(90);
    while let Err(e) = ask(&me, "POST", "/api/ask", &fresh).await { assert!(e.contains("still being worked on") && Instant::now() < end, "{e}"); tokio::time::sleep(Duration::from_millis(50)).await; }
    let now = Engine::look(&dir).unwrap();
    assert!(!now.state.clips.contains_key("g1") && now.state.clips["v1"].from == 0.75);
    until("the sound", || Engine::look(&dir).unwrap().state.clips.contains_key("s1")).await;
    let end = Instant::now() + Duration::from_secs(90);
    while let Err(e) = ask(&me, "POST", "/api/ask", &json!({"text": "louder music", "agents": ["codex"]}).to_string()).await { assert!(e.contains("still being worked on") && Instant::now() < end, "{e}"); tokio::time::sleep(Duration::from_millis(50)).await; }
    r.hub.shut().await;
}
