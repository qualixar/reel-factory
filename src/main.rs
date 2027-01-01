use live_editor::{bloodshot, client, compile, cutout, engine::{lock, Engine}, fx, hub, mcp, media, model::Project, recipe, server, teach};
use std::{
    io::Read,
    path::{Path, PathBuf},
    process::ExitCode,
    time::Duration,
};

const HELP: &str = "reel: a live video editor for coding agents, on HyperFrames

  reel                                               open Reel Factory in the browser
  reel start <name> [--clip file] [--fps 60]         make a reel from a clip and open it, or open the one of that name
  reel list                                          every reel
  reel open [folder]                                 open one project in it
  reel folder [path]                                 where new reels are kept; give a path to change it
  reel status                                        what is running, and what it costs
  reel quit                                          stop it, and every agent it started
  reel new <folder> [--title T] [--size 1080x1920] [--fps 30]
                                                     start a project
  reel import <file> [--name N]                      add a video or sound, and hear its words
  reel bloodshot word --text REAL [--src S] [--in SECS] [--at SECS] [--dur SECS] [--metal gold|chrome|copper|red]
                [--wall indigo|crimson|ember|slate] [--quality draft|high] [--sound yes]
                                                     the word lands in 3D metal behind the speaker as they say it
  reel bloodshot <scene> [--name N] [--dur S] [--transparent yes|no] [--set K=V]
                                                     render your own Bloodshot scene and bring it in
  reel cutout <source>                               cut the speaker out, so graphics can go behind them
  reel recipe save <name>                            keep how this reel was made, to use on another clip or to share
  reel recipe use <name> | add <file> | list         read a recipe and follow it, take one in, or see them all
  reel do                                            send edits, one JSON object per line on stdin
  reel say <text>                                    tell the person what you are doing
  reel state                                         the timeline as it is now
  reel words <source>                                transcript with times
  reel fx [words]                                    find effects, HyperFrames blocks and sounds
  reel wait [--after N] [--secs 120]                 wait for the person's next request
  reel wait --track captions                         wait until another agent has filled a track
  reel undo                                          take back your last edit
  reel guide                                         how to edit here, and the person's own rules; agents read this first
  reel rules                                         those rules, and the file to write them in
  reel teach [off]                                   tell the agents on this Mac that Reel Factory exists
  reel mcp                                           serve these as MCP tools on stdin and stdout
  reel render [--quality draft|standard|high]        make the MP4
  reel qa [file] [--json yes]                        check a finished video for flashes, picture faults and sound faults
  reel version                                       which version this is

  reel app [--port 4600]                             run it in this terminal, without a browser

Options: --project <folder>   --as <agent>[:<role>]   (or set REEL_AS)
";

struct Args {
    words: Vec<String>,
    flags: Vec<(String, String)>,
}

impl Args {
    fn read() -> Result<Self, String> {
        let (mut words, mut flags) = (vec![], vec![]);
        let mut it = std::env::args().skip(1);
        while let Some(a) = it.next() {
            match a.strip_prefix("--") {
                Some("help") => words.insert(0, "help".into()),
                Some("version") => words.insert(0, "version".into()),
                Some(name) => flags.push((name.to_string(), it.next().ok_or(format!("--{name} needs a value"))?)),
                None => words.push(a),
            }
        }
        Ok(Self { words, flags })
    }
    fn flag(&self, name: &str) -> Option<&str> {
        self.flags.iter().rev().find(|(n, _)| n == name).map(|(_, v)| v.as_str())
    }
    fn flags_of(&self, name: &str) -> Vec<String> {
        self.flags.iter().filter(|(n, _)| n == name).map(|(_, v)| v.clone()).collect()
    }
    fn rest(&self) -> String {
        self.words[1..].join(" ")
    }
    fn project(&self) -> Result<PathBuf, String> {
        let here = std::env::current_dir().map_err(|e| e.to_string())?;
        if let Some(p) = self.flag("project") {
            return client::find_project(&here.join(p));
        }
        client::find_project(&here).or_else(|none| {
            let found = client::only_open(&client::open_list().ok_or(none)?)?;
            eprintln!("using the open project {}", found.display());
            Ok(found)
        })
    }
    fn who(&self) -> String {
        who(&self.flag("as").map(String::from).or_else(|| std::env::var("REEL_AS").ok()).unwrap_or_else(|| "agent".into()))
    }
}

fn who(name: &str) -> String {
    let (agent, role) = name.split_once(':').unwrap_or((name, ""));
    format!("agent={}&role={}", url(agent), url(role))
}

fn url(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

fn call(a: &Args, method: &str, path: &str, body: &str, secs: u64) -> Result<String, String> {
    reach(&a.project()?, method, path, body, secs)
}

/// Ask the project's editor, opening the project in the app first if it is closed.
fn reach(dir: &Path, method: &str, path: &str, body: &str, secs: u64) -> Result<String, String> {
    let ask = || client::ask(dir, method, path, body, Duration::from_secs(secs));
    if std::env::var_os("REEL_TICKET").is_some() { return ask() }
    // A crash leaves the note of an app that is gone, or of one that has started again since.
    if !client::answers(dir) { into_app(&ensure_app()?, dir)?; }
    match ask() {
        Err(e) if e.contains(server::STALE) => { into_app(&ensure_app()?, dir)?; ask() }
        other => other,
    }
}

fn new(a: &Args) -> Result<String, String> {
    let dir = PathBuf::from(a.words.get(1).ok_or("give a folder name")?);
    make(&dir, a.flag("title"), a.flag("size").unwrap_or("1080x1920"), a.flag("fps").unwrap_or("30"))?;
    Ok(format!("made {}", dir.display()))
}

fn make(dir: &Path, title: Option<&str>, size: &str, fps: &str) -> Result<(), String> {
    let (w, h) = size.split_once('x').ok_or("--size looks like 1080x1920")?;
    let side = |s: &str| s.parse::<u32>().ok().filter(|n| (240..=4320).contains(n) && n % 2 == 0).ok_or("size must be even numbers from 240 to 4320");
    let fps = fps.parse().ok().filter(|n| [24, 25, 30, 50, 60].contains(n)).ok_or("--fps must be 24, 25, 30, 50 or 60")?;
    let name = dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let project = Project { title: title.unwrap_or(&name).to_string(), width: side(w)?, height: side(h)?, fps };
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let e = Engine::create(dir, project)?;
    compile::install_assets(dir)?;
    compile::write(dir, &e.state, &e.media)
}

/// From a name and a clip to a reel the person is looking at. Run again, it does only what is missing.
fn start(name: &str, clip: Option<&str>, a: &Args, fps: &str) -> Result<(PathBuf, String), String> {
    if std::env::var_os("REEL_TICKET").is_some() { return Err("you were started to edit one reel; `start` is for other chats".into()) }
    if name.starts_with('.') || name.contains(['/', '\\']) || name.trim().is_empty() { return Err("give a short name, not a path. `reel folder` says where reels are kept".into()) }
    let clip = clip.map(|c| std::path::absolute(c).and_then(|c| c.canonicalize()).map_err(|e| format!("{c}: {e}"))).transpose()?;
    let s = ensure_app()?;
    let dir = Path::new(home_page(&s)?["folder"].as_str().ok_or("no reels folder")?).join(name);
    let mut said = vec![];
    if !dir.join("reel.json").exists() {
        make(&dir, a.flag("title"), a.flag("size").unwrap_or("1080x1920"), fps)?;
        said.push("made a new reel".to_string());
    }
    let page = into_app(&s, &dir)?;
    if let Some(clip) = clip {
        let has = |f: fn(&live_editor::model::Media) -> bool| Engine::look(&dir).map(|e| e.media.iter().any(|m| m.name == "take1" && f(m)));
        if has(|_| true)? { said.push("take1 is here already, so the clip was not brought in again. `reel import` adds another".into()) } else {
            reach(&dir, "POST", "/api/import", &serde_json::json!({"file": clip, "name": "take1"}).to_string(), 1800)?;
            said.push("brought in the clip as take1".into());
        }
        if has(|m| m.width > 0 && m.cutout.is_none())? {
            // A clip with nobody in it is still a clip. The 3D worlds need a person, so say what is missing.
            said.push(match reach(&dir, "POST", "/api/cutout?name=take1", "", 1800) { Ok(_) => "cut the speaker out".into(), Err(e) => format!("no cutout of the speaker, so no 3D worlds: {e}") });
        }
    }
    let show = show(&s, &page, a)?;
    said.push(format!("open at {show}"));
    Ok((dir.clone(), format!("{}\nfolder: {}\n{}", said.join("\n"), dir.display(), state_of(&dir)?)))
}

fn list() -> Result<String, String> {
    let home = home_page(&ensure_app()?)?;
    let all: Vec<String> = home["projects"].as_array().into_iter().flatten().map(|p| format!("{}  {}", p["id"].as_str().unwrap_or(""), p["dir"].as_str().unwrap_or(""))).collect();
    Ok(if all.is_empty() { "no reels yet".into() } else { all.join("\n") })
}

fn home_page(s: &client::Session) -> Result<serde_json::Value, String> {
    serde_json::from_str(&client::request(s, "GET", "/api/home", "", Duration::from_secs(5))?).map_err(|e| e.to_string())
}

fn import(a: &Args) -> Result<String, String> {
    let dir = a.project()?;
    let file = Path::new(a.words.get(1).ok_or("give a file")?);
    if closed(&dir).is_err() {
        let full = file.canonicalize().map_err(|e| format!("{}: {e}", file.display()))?;
        return call(a, "POST", "/api/import", &serde_json::json!({"file": full, "name": a.flag("name").unwrap_or("")}).to_string(), 1800);
    }
    let name = a.flag("name").unwrap_or("take1");
    let _mine = lock(&dir)?;
    let mut e = Engine::open(&dir)?;
    let m = media::import(&dir, file, name)?;
    let line = format!("{}: {:.2}s, {}x{}, {} words", m.name, m.dur, m.width, m.height, m.words.len());
    e.media.retain(|x| x.name != name);
    e.media.push(m);
    e.save_media()?;
    Ok(line)
}

fn bloodshot_shot(a: &Args) -> Result<String, String> {
    let dir = a.project()?;
    let film = a.words.get(1).ok_or("give a shot: `word`, a Bloodshot `.json` project, or a compiled `.blood` scene")?;
    let dur = a.flag("dur").map(|d| d.parse::<f64>().map_err(|_| "bad --dur")).transpose()?;
    let transparent = match a.flag("transparent").unwrap_or("yes") {
        "yes" | "true" | "1" => true,
        "no" | "false" | "0" => false,
        other => return Err(format!("--transparent {other:?}: use yes or no")),
    };
    let mut sets = a.flags_of("set");
    if film == "word" {
        for k in ["text", "src", "in", "at", "metal", "wall", "quality", "sound"] {
            if let Some(v) = a.flag(k) { sets.push(format!("{k}={v}")) }
        }
        live_editor::word::read(&sets)?;
    }
    if closed(&dir).is_err() {
        let body = serde_json::json!({
            "film": film,
            "name": a.flag("name").unwrap_or(""),
            "dur": dur,
            "transparent": transparent,
            "sets": sets,
        }).to_string();
        let reply = call(a, "POST", "/api/bloodshot", &body, 1800)?;
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&reply) {
            if let Some(s) = v["summary"].as_str() {
                return Ok(s.to_string());
            }
        }
        return Ok(reply);
    }
    let _mine = lock(&dir)?;
    let mut e = Engine::open(&dir)?;
    let default_name = studio_source_name(film, &e.media);
    let name = a.flag("name").unwrap_or(&default_name);
    let p = &e.state.project;
    let (m, tip) = bloodshot::render_and_import(&dir, &bloodshot::Shot {
        film,
        name,
        size: (p.width, p.height),
        fps: p.fps,
        dur,
        transparent,
        sets: &sets,
    })?;
    let line = format!("{}: {:.2}s, {}x{} ({})\n{tip}", m.name, m.dur, m.width, m.height, m.file).trim_end().to_string();
    e.media.retain(|x| x.name != m.name);
    e.media.push(m);
    e.save_media()?;
    compile::write(&dir, &e.state, &e.media)?;
    Ok(line)
}

fn studio_source_name(film: &str, taken: &[live_editor::model::Media]) -> String {
    let base = Path::new(film).file_name().and_then(|s| s.to_str()).unwrap_or(film);
    live_editor::studio::source_id(base, taken)
}

fn qa_video(a: &Args) -> Result<String, String> {
    let video = match a.words.get(1) {
        Some(f) => PathBuf::from(f),
        None => {
            let dir = a.project()?;
            let mut renders: Vec<PathBuf> = std::fs::read_dir(dir.join("renders"))
                .ok()
                .into_iter()
                .flatten()
                .flatten()
                .map(|f| f.path())
                .filter(|p| p.extension().is_some_and(|e| e == "mp4" || e == "webm" || e == "mov"))
                .collect();
            renders.sort_by_key(|f| std::fs::metadata(f).and_then(|m| m.modified()).ok());
            renders.pop().ok_or("no rendered video yet; run `reel render` or pass a file path")?
        }
    };
    let found = bloodshot::qa(&video)?;
    if a.flag("json") == Some("yes") { return serde_json::to_string_pretty(&found).map_err(|e| e.to_string()) }
    Ok(format!("{}\n{}", video.display(), bloodshot::in_words(&found)))
}

/// An error while the project is open in the app, which then has to do the work.
fn closed(dir: &Path) -> Result<(), String> {
    lock(dir).map(|_| ())
}

fn cut_out(a: &Args) -> Result<String, String> {
    let dir = a.project()?;
    let name = a.words.get(1).map_or("take1", String::as_str);
    if closed(&dir).is_err() {
        return call(a, "POST", &format!("/api/cutout?name={}", url(name)), "", 1800);
    }
    let _mine = lock(&dir)?;
    let mut e = Engine::open(&dir)?;
    let m = e.media.iter_mut().find(|m| m.name == name).ok_or(format!("no source {name:?}"))?;
    let cut = cutout::make(&dir, m)?;
    let line = format!("{name}: speaker cut out, face seen in {} places", cut.faces.len());
    m.cutout = Some(cut);
    e.save_media()?;
    Ok(line)
}

fn words(a: &Args) -> Result<String, String> {
    words_of(&a.project()?, a.words.get(1).ok_or("give a source name")?)
}

fn words_of(dir: &Path, name: &str) -> Result<String, String> {
    let e = Engine::look(dir)?;
    let m = e.media.iter().find(|m| m.name == name).ok_or(format!("no source {name:?}"))?;
    let list: Vec<String> = m.words.iter().map(|w| format!("{:.2}-{:.2} {}", w.s, w.e, w.w)).collect();
    Ok(format!("{} ({:.2}s)\n{}", m.name, m.dur, list.join("\n")))
}

fn effects(a: &Args) -> Result<String, String> {
    let v: serde_json::Value = serde_json::from_str(&call(a, "GET", &format!("/api/fx?q={}", url(&a.rest())), "", 30)?).map_err(|e| e.to_string())?;
    let list = |k: &str| v[k].as_array().cloned().unwrap_or_default();
    let s = |v: &serde_json::Value, k: &str| v[k].as_str().unwrap_or("").to_string();
    let mut out = String::from("Built in (fx):\n");
    for f in list("own") {
        out += &format!("  {:<13} {}  [{}]{}\n", s(&f, "name"), s(&f, "about"), s(&f, "params"), if f["captions"] == true { " captions track" } else { "" });
    }
    out += &format!("HyperFrames blocks (fx \"block:<name>\"), {} in all:\n", v["totalBlocks"]);
    for b in list("blocks") {
        out += &format!("  {:<28} {:.110}\n", s(&b, "name"), s(&b, "description"));
    }
    let sounds: Vec<String> = fx::sounds().iter().map(|s| format!("{} {}s", s.name, s.dur)).collect();
    Ok(out + &format!("Sounds (src): {}", sounds.join(", ")))
}

/// From the app if it is open there, so it knows what this agent has seen; from the folder if not.
fn state_of(dir: &Path) -> Result<String, String> {
    match client::ask(dir, "GET", "/api/view", "", Duration::from_secs(20)) {
        Ok(t) => Ok(t),
        Err(e) if std::env::var_os("REEL_TICKET").is_some() => Err(e),
        Err(_) => Ok(Engine::look(dir)?.describe()),
    }
}

fn tools(a: &Args) -> Result<String, String> {
    // An agent's tools may run in any folder, so the reel that `start` opened is the one meant from then on.
    let current = std::cell::RefCell::new(None::<PathBuf>);
    let project = || match (&*current.borrow(), a.flag("project")) { (Some(d), None) => Ok(d.clone()), _ => a.project().map_err(|e| format!("{e}. Use the tool `start` with the reel's name")) };
    mcp::serve(&|name, input| match mcp::act(name, input, who, url)? {
        mcp::Act::Guide => Ok(format!("These tools stand for the `reel` commands in this guide: start, state, words, effects (reel fx), edit (reel do), say, wait, render.\n\n{}", teach::guide(&teach::rules()?))),
        mcp::Act::Start(name, clip, fps) => {
            let (dir, said) = start(&name, clip.as_deref(), a, &fps.unwrap_or(30).to_string())?;
            *current.borrow_mut() = Some(dir);
            Ok(said)
        }
        mcp::Act::State => state_of(&project()?),
        mcp::Act::Words(source) => words_of(&project()?, &source),
        mcp::Act::Ask(method, path, body, secs) => reach(&project()?, method, &path, &body, secs),
    })?;
    Ok(String::new())
}

/// Run the app here until it is told to stop, or nobody has used it for a while.
fn app(a: &Args) -> Result<String, String> {
    let asked = a.flag("port");
    let port = asked.unwrap_or("4600").parse().map_err(|_| "bad port")?;
    let home = client::app_home()?;
    let rt = tokio::runtime::Runtime::new().map_err(|e| e.to_string())?;
    rt.block_on(async {
        let r = hub::start(&home, port, asked.is_some()).await?;
        println!("Reel Factory: http://127.0.0.1:{}", r.port);
        let mut ended = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).map_err(|e| e.to_string())?;
        tokio::select! {
            _ = r.until_done() => {}
            _ = ended.recv() => r.hub.shut().await,
            _ = tokio::signal::ctrl_c() => r.hub.shut().await,
        }
        Ok::<(), String>(())
    })?;
    Ok("stopped".into())
}

/// The running app, started in the background if it is not there.
fn ensure_app() -> Result<client::Session, String> {
    use std::os::unix::process::CommandExt;
    let home = client::app_home()?;
    if let Some(s) = client::app(&home) { return Ok(s) }
    std::fs::create_dir_all(&home).map_err(|e| e.to_string())?;
    let log_file = home.join("log.txt");
    let log = std::fs::File::create(&log_file).map_err(|e| e.to_string())?;
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut child = std::process::Command::new(me).arg("app").stdin(std::process::Stdio::null()).stdout(log.try_clone().map_err(|e| e.to_string())?).stderr(log).process_group(0).spawn().map_err(|e| e.to_string())?;
    for _ in 0..100 {
        std::thread::sleep(Duration::from_millis(100));
        if let Some(s) = client::app(&home) { return Ok(s) }
        if let Ok(Some(_)) = child.try_wait() { break }
    }
    Err(format!("Reel Factory did not start: {}", std::fs::read_to_string(log_file).unwrap_or_default().trim()))
}

fn into_app(s: &client::Session, dir: &Path) -> Result<String, String> {
    let dir = dir.canonicalize().map_err(|e| format!("{}: {e}", dir.display()))?;
    let v: serde_json::Value = serde_json::from_str(&client::request(s, "POST", "/api/projects", &serde_json::json!({"dir": dir}).to_string(), Duration::from_secs(30))?).map_err(|e| e.to_string())?;
    Ok(v["path"].as_str().unwrap_or("/").into())
}

fn open(a: &Args, project: bool) -> Result<String, String> {
    let here = std::env::current_dir().map_err(|e| e.to_string())?;
    let dir = match a.words.get(1) { Some(d) => Some(client::find_project(&here.join(d))?), None if project => Some(a.project()?), None => client::find_project(&here).ok() };
    let s = ensure_app()?;
    let to = match dir { Some(d) => into_app(&s, &d)?, None => "/".into() };
    show(&s, &to, a)
}

/// Show a page of the app to the person, and say its address.
fn show(s: &client::Session, to: &str, a: &Args) -> Result<String, String> {
    let show = format!("http://127.0.0.1:{}{to}", s.port);
    let enter = format!("http://127.0.0.1:{}/enter?key={}&to={}", s.port, s.token, url(to));
    if a.flag("browser") != Some("no") {
        let tool = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
        std::process::Command::new(tool).arg(enter).status().map_err(|e| format!("cannot open a browser: {e}. Go to {show}"))?;
    }
    Ok(show)
}

fn status() -> Result<String, String> {
    let Some(s) = client::app(&client::app_home()?) else { return Ok("Reel Factory is not running. Nothing is open.".into()) };
    let v = home_page(&s)?;
    let open: Vec<String> = v["projects"].as_array().into_iter().flatten().filter(|p| p["open"] == true).map(|p| format!("  {}  {} tab(s), {} agent(s) at work  {}", p["id"].as_str().unwrap_or(""), p["viewers"], p["working"].as_array().map_or(0, Vec::len), p["dir"].as_str().unwrap_or(""))).collect();
    Ok(format!("Reel Factory: http://127.0.0.1:{} (films on {}), {} MB\n{}", v["port"], v["filmPort"], v["memory"], if open.is_empty() { "  no project open".into() } else { open.join("\n") }))
}

fn folder(a: &Args) -> Result<String, String> {
    let s = ensure_app()?;
    let Some(to) = a.words.get(1) else {
        let v = home_page(&s)?;
        return Ok(v["folder"].as_str().unwrap_or("").into());
    };
    let to = std::env::current_dir().map_err(|e| e.to_string())?.join(to);
    std::fs::create_dir_all(&to).map_err(|e| format!("{}: {e}", to.display()))?;
    client::request(&s, "POST", "/api/folder", &serde_json::json!({"dir": to}).to_string(), Duration::from_secs(10))?;
    Ok(format!("New reels go in {}", to.display()))
}

fn quit_app() -> Result<String, String> {
    let Some(s) = client::app(&client::app_home()?) else { return Ok("It was not running.".into()) };
    client::request(&s, "POST", "/api/quit", "", Duration::from_secs(10))?;
    Ok("stopped".into())
}

fn recipes(a: &Args) -> Result<String, String> {
    let shelf = recipe::folder()?;
    let name = || a.words.get(2).map(String::as_str).ok_or("give the recipe's name");
    match a.words.get(1).map_or("list", String::as_str) {
        "save" => recipe::save(&shelf, &a.project()?, name()?),
        "show" | "use" => recipe::show(&shelf, name()?),
        "add" => recipe::add(&shelf, Path::new(a.words.get(2).ok_or("give the recipe file")?)),
        "list" => Ok(recipe::list(&shelf)),
        other => Err(format!("recipe {other:?}: use save, use, add or list")),
    }
}

fn rules() -> Result<String, String> {
    let (file, text) = (teach::rules_file()?, teach::rules()?);
    Ok(if text.is_empty() { format!("No rules yet. Write them, in plain words, in {}", file.display()) } else { format!("{text}\n\nChange them in {}", file.display()) })
}

fn teach_agents(a: &Args) -> Result<String, String> {
    let on = match a.words.get(1).map(String::as_str) { None => true, Some("off") => false, Some(x) => return Err(format!("teach {x:?}: use `reel teach` or `reel teach off`")) };
    teach::teach(Path::new(&std::env::var_os("HOME").ok_or("no home folder")?), on)
}

fn run() -> Result<String, String> {
    let a = Args::read()?;
    let body = |text: String, kind: &str| serde_json::json!({"do": kind, "text": text}).to_string();
    match a.words.first().map_or("", String::as_str) {
        "" => open(&a, false),
        "open" | "serve" => open(&a, true),
        "app" => app(&a),
        "status" => status(),
        "folder" => folder(&a),
        "quit" => quit_app(),
        "start" => start(a.words.get(1).ok_or("give the reel a name")?, a.flag("clip"), &a, a.flag("fps").unwrap_or("30")).map(|r| r.1),
        "list" => list(),
        "new" => new(&a),
        "import" => import(&a),
        "bloodshot" => bloodshot_shot(&a),
        "cutout" => cut_out(&a),
        "recipe" => recipes(&a),
        "words" => words(&a),
        "fx" => effects(&a),
        "state" => state_of(&a.project()?),
        "mcp" => tools(&a),
        "guide" => Ok(teach::guide(&teach::rules()?)),
        "rules" => rules(),
        "teach" => teach_agents(&a),
        "do" => {
            let mut text = String::new();
            std::io::stdin().read_to_string(&mut text).map_err(|e| e.to_string())?;
            call(&a, "POST", &format!("/api/do?{}", a.who()), &text, 120)
        }
        "say" => call(&a, "POST", &format!("/api/do?{}", a.who()), &body(a.rest(), "say"), 10),
        "undo" => call(&a, "POST", &format!("/api/do?{}", a.who()), "{\"do\":\"undo\"}", 10),
        "wait" => {
            let secs: u64 = a.flag("secs").unwrap_or("120").parse().map_err(|_| "bad --secs")?;
            let track = a.flag("track").map(|t| format!("&track={}", url(t))).unwrap_or_default();
            call(&a, "GET", &format!("/api/wait?after={}&secs={secs}{track}", a.flag("after").unwrap_or("0")), "", secs + 10)
        }
        "render" => call(&a, "POST", &format!("/api/render?quality={}", a.flag("quality").unwrap_or("draft")), "", 1800),
        "qa" => qa_video(&a),
        "version" => Ok(format!("reel {}", env!("CARGO_PKG_VERSION"))),
        "helper-name" => Ok(cutout::helper_name()),
        "help" => Ok(HELP.trim_end().into()),
        other => Err(format!("unknown command {other:?}\n\n{HELP}")),
    }
}

/// Put our own tools, then the usual install places, after what is on PATH. An app opened from the Dock starts with almost none.
fn find_tools() {
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else { return };
    let mut all: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    for d in [".local/bin", ".reel/tools/bin", ".reel/tools/node/bin", ".blood/bin"].map(|d| home.join(d)).into_iter().chain(["/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from)) {
        if !all.contains(&d) { all.push(d) }
    }
    // Nothing else runs yet, so changing the environment is safe.
    if let Ok(path) = std::env::join_paths(all) { std::env::set_var("PATH", path) }
    // HyperFrames counts its use by default. Nobody agreed to that here, so it stays off unless the person says otherwise.
    if std::env::var_os("DO_NOT_TRACK").is_none() { std::env::set_var("DO_NOT_TRACK", "1") }
}

fn main() -> ExitCode {
    find_tools();
    match run() {
        Ok(text) => {
            println!("{text}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
