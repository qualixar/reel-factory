//! What an agent knows before it edits: the guide, the person's own rules, and a small plugin that
//! tells their agents this program exists. Its skill only points at `reel guide`, so it cannot go stale.
use crate::{agents, agents::GUIDE, client, engine::write_atomic};
use std::{fs, io::ErrorKind, path::{Path, PathBuf}, process::{Command, Stdio}, time::{Duration, Instant}};

pub const SKILL: &str = include_str!("../plugin/skills/reel-factory/SKILL.md");
const MOST: usize = 20_000;
const MARKET: &str = "qualixar-reel-factory";
const PLUGIN: &str = "reel-factory@qualixar-reel-factory";

/// The plugin and the two lists that offer it, as they are in the repository.
const FILES: &[(&str, &[u8])] = &[
    (".claude-plugin/marketplace.json", include_bytes!("../.claude-plugin/marketplace.json")),
    (".agents/plugins/marketplace.json", include_bytes!("../.agents/plugins/marketplace.json")),
    ("plugin/plugin.json", include_bytes!("../plugin/plugin.json")),
    ("plugin/.claude-plugin/plugin.json", include_bytes!("../plugin/.claude-plugin/plugin.json")),
    ("plugin/.codex-plugin/plugin.json", include_bytes!("../plugin/.codex-plugin/plugin.json")),
    ("plugin/servers.json", include_bytes!("../plugin/servers.json")),
    ("plugin/mcp_config.json", include_bytes!("../plugin/mcp_config.json")),
    ("plugin/skills/reel-factory/SKILL.md", SKILL.as_bytes()),
    ("plugin/assets/logo.png", include_bytes!("../plugin/assets/logo.png")),
];

struct Host {
    name: &'static str,
    /// The folder that shows this agent is here, and where it looks for skills.
    sign: &'static str,
    skills: &'static str,
    /// Its own program, and how that takes a plugin in and out. `{at}` is our folder.
    bin: &'static str,
    add: &'static [&'static [&'static str]],
    drop: &'static [&'static [&'static str]],
}

const HOSTS: &[Host] = &[
    Host { name: "Claude Code", sign: ".claude", skills: ".claude/skills", bin: "claude",
        add: &[&["plugin", "marketplace", "add", "{at}"], &["plugin", "install", PLUGIN]],
        drop: &[&["plugin", "uninstall", PLUGIN], &["plugin", "marketplace", "remove", MARKET]] },
    Host { name: "Codex", sign: ".codex", skills: ".codex/skills", bin: "codex",
        add: &[&["plugin", "marketplace", "add", "{at}"], &["plugin", "add", PLUGIN]],
        drop: &[&["plugin", "remove", PLUGIN], &["plugin", "marketplace", "remove", MARKET]] },
    Host { name: "Antigravity", sign: ".gemini", skills: ".gemini/config/skills", bin: "agy",
        add: &[&["plugin", "install", "{at}/plugin"]],
        drop: &[&["plugin", "uninstall", "reel-factory"]] },
    Host { name: "Hermes", sign: ".hermes", skills: ".hermes/skills", bin: "", add: &[], drop: &[] },
];

pub fn rules_file() -> Result<PathBuf, String> {
    Ok(client::app_home()?.join("rules.md"))
}

/// The person's own rules. None written is fine; a file that cannot be used is not.
pub fn rules() -> Result<String, String> {
    let file = rules_file()?;
    match fs::read_to_string(&file) {
        Ok(t) if t.len() > MOST => Err(format!("{}: keep it under {MOST} characters, every agent reads all of it", file.display())),
        Ok(t) => Ok(t.trim().into()),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(format!("{}: {e}", file.display())),
    }
}

/// The guide, and after it the rules, because the last word wins.
pub fn guide(rules: &str) -> String {
    if rules.is_empty() { return GUIDE.into() }
    format!("{}\n\n# This person's own rules\nWhere they differ from the guide above, these win.\n\n{rules}\n", GUIDE.trim_end())
}

/// Run an agent's own program to its end, but not for ever.
fn run(bin: &Path, args: &[&str], at: &Path) -> Result<(), String> {
    let args: Vec<String> = args.iter().map(|a| a.replace("{at}", &at.to_string_lossy())).collect();
    let mut child = Command::new(bin).args(&args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|e| e.to_string())?;
    let end = Instant::now() + Duration::from_secs(90);
    loop {
        match child.try_wait().map_err(|e| e.to_string())? {
            Some(s) if s.success() => return Ok(()),
            Some(s) => return Err(format!("`{} {}` ended with {s}", bin.display(), args.join(" "))),
            None if Instant::now() > end => { let _ = child.kill(); let _ = child.wait(); return Err(format!("`{} {}` did not finish", bin.display(), args.join(" "))) }
            None => std::thread::sleep(Duration::from_millis(50)),
        }
    }
}

/// Is the skill file there, and is it ours?
fn ours(file: &Path) -> Result<Option<bool>, String> {
    match fs::read_to_string(file) {
        Ok(t) => Ok(Some(t.contains("made-by: reel teach"))),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{}: {e}", file.display())),
    }
}

fn forget(file: &Path) -> Result<(), String> {
    if ours(file)? != Some(true) { return Ok(()) }
    fs::remove_file(file).map_err(|e| format!("{}: {e}", file.display()))?;
    // Anything else in the folder is the person's, so only an empty one goes.
    if let Some(d) = file.parent() { let _ = fs::remove_dir(d); }
    Ok(())
}

fn teach_one(h: &Host, home: &Path, at: &Path) -> Result<String, String> {
    let file = home.join(h.skills).join("reel-factory/SKILL.md");
    if ours(&file)? == Some(false) { return Ok(format!("left alone, {} is not ours", file.display())) }
    let mut why = String::new();
    if let Some(bin) = (!h.bin.is_empty()).then(|| agents::find(h.bin)).flatten() {
        // Out first, so an older copy never stays. That it was not there is no error.
        for step in h.drop { let _ = run(&bin, step, at); }
        match h.add.iter().try_for_each(|step| run(&bin, step, at)) {
            // A plugin and a loose copy would both be listed, and both paid for, in every chat.
            Ok(()) => { forget(&file)?; return Ok("plugin installed, with its skill and MCP tools".into()) }
            Err(e) => why = format!(" (the plugin did not install: {e})"),
        }
    }
    fs::create_dir_all(file.parent().unwrap_or(home)).map_err(|e| format!("{}: {e}", file.display()))?;
    write_atomic(&file, SKILL)?;
    Ok(format!("skill installed{why}"))
}

pub fn teach(home: &Path, on: bool) -> Result<String, String> {
    let here: Vec<&Host> = HOSTS.iter().filter(|h| home.join(h.sign).is_dir()).collect();
    if here.is_empty() { return Err("no agent found. Install Claude Code, Codex or Antigravity first".into()) }
    let at = client::app_home()?.join("plugin");
    // This folder is only ever ours. A file left from an older version would be installed again with the new ones.
    match fs::remove_dir_all(&at) { Err(e) if e.kind() != ErrorKind::NotFound => return Err(format!("{}: {e}", at.display())), _ => {} }
    for (name, text) in FILES.iter().filter(|_| on) {
        let file = at.join(name);
        fs::create_dir_all(file.parent().unwrap_or(&at)).map_err(|e| format!("{}: {e}", file.display()))?;
        fs::write(&file, text).map_err(|e| format!("{}: {e}", file.display()))?;
    }
    // Each agent's program takes seconds and touches only its own settings, so they go side by side.
    let said: Vec<Result<String, String>> = std::thread::scope(|s| {
        let all: Vec<_> = here.iter().map(|h| { let at = &at; s.spawn(move || {
            if on { return teach_one(h, home, at) }
            if let Some(bin) = (!h.bin.is_empty()).then(|| agents::find(h.bin)).flatten() { for step in h.drop { let _ = run(&bin, step, at); } }
            forget(&home.join(h.skills).join("reel-factory/SKILL.md")).map(|()| "forgotten".into())
        }) }).collect();
        all.into_iter().map(|t| t.join().unwrap_or_else(|_| Err("stopped unexpectedly".into()))).collect()
    });
    let bad = said.iter().any(Result::is_err);
    let text = here.iter().zip(said).map(|(h, r)| format!("{}: {}", h.name, r.unwrap_or_else(|e| format!("failed, {e}")))).collect::<Vec<_>>().join("\n");
    if bad { Err(text) } else if on { Ok(text + "\nStart a new chat in each agent to use it.") } else { Ok(text) }
}
