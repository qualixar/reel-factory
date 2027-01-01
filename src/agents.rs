//! Start the person's own agents (Claude Code, Codex, Antigravity) from the editor.
//! Each uses the sign-in it already has. Each may run only the `reel` command; nothing is switched to "allow everything".
use crate::{model::*, plan};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::process::Command;

pub const GUIDE: &str = include_str!("../skills/live-editor/SKILL.md");

pub struct Kind {
    pub id: &'static str,
    pub label: &'static str,
    bin: &'static str,
    pub site: &'static str,
    /// Used until the tool has told us what it offers.
    models: &'static [&'static str],
}

pub const KINDS: &[Kind] = &[
    Kind { id: "claude", label: "Claude Code", bin: "claude", site: "https://code.claude.com", models: &["opus", "sonnet", "haiku", "fable"] },
    Kind { id: "codex", label: "Codex", bin: "codex", site: "https://developers.openai.com/codex", models: &["gpt-6.3-astra"] },
    Kind { id: "antigravity", label: "Antigravity", bin: "agy", site: "https://antigravity.google", models: &["gemini-4-neon"] },
];

pub fn kind(id: &str) -> Option<&'static Kind> {
    KINDS.iter().find(|k| k.id == id)
}

/// Craft skills and render engines an agent can lean on when it draws its own scenes.
pub const POWERS: &[(&str, &str, &str)] = &[
    ("bloodshot", "3D MetalRT cinema in Blood, with 24 ms QA", "https://github.com/anomalyco/bloodshot"),
    ("brief2mp4", "Motion graphics in many art styles", "https://github.com/qualixar/brief2mp4"),
    ("brief2motion", "Web-grade motion, shaders and type", "https://github.com/qualixar/brief2motion"),
    ("zoomin", "3D dives inside how things work", "https://github.com/qualixar/zoomin"),
];

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Choice {
    pub on: bool,
    /// Empty: the newest one the tool offers.
    pub model: String,
    /// How hard it thinks. Empty: the model's own setting.
    #[serde(default)]
    pub effort: String,
    /// What it may do: "auto" (anything), "cuts", "graphics" or "sound".
    pub role: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Settings {
    pub agents: BTreeMap<String, Choice>,
    pub powers: BTreeMap<String, bool>,
    /// What each tool offers, as last asked. Kept in its own file.
    #[serde(skip)]
    pub offers: BTreeMap<String, Vec<Offer>>,
}

/// A model a tool offers, and how hard it can be asked to think.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Offer {
    pub id: String,
    pub name: String,
    pub efforts: Vec<String>,
    /// The effort the tool itself starts with, if it says.
    #[serde(default)]
    pub usual: String,
}

impl Default for Settings {
    fn default() -> Self {
        let agents = KINDS.iter().map(|k| (k.id.to_string(), Choice { on: true, model: String::new(), effort: String::new(), role: "auto".into() })).collect();
        Self { agents, powers: POWERS.iter().map(|p| (p.0.to_string(), true)).collect(), offers: BTreeMap::new() }
    }
}

const ROLES: &[&str] = &["auto", "everything", "cuts", "graphics", "sound"];
const EFFORTS: &[&str] = &["none", "minimal", "low", "medium", "high", "xhigh", "max"];

impl Settings {
    /// The offers for a tool, or what we know without asking it.
    pub fn offers(&self, id: &str) -> Vec<Offer> {
        self.offers.get(id).filter(|o| !o.is_empty()).cloned().unwrap_or_else(|| kind(id).map_or(vec![], |k| k.models.iter().map(|m| known(k.id, m)).collect()))
    }

    /// The model and effort to start this agent with. A model that is gone gives way to the newest one.
    pub fn pick(&self, id: &str) -> (String, String) {
        let (offers, blank) = (self.offers(id), Choice { on: true, model: String::new(), effort: String::new(), role: "auto".into() });
        let c = self.agents.get(id).unwrap_or(&blank);
        let Some(first) = offers.first() else { return (c.model.clone(), c.effort.clone()) };
        // Claude Code gives no list, so any name the person typed there stands. So does one typed before a tool was asked.
        let own_name = !c.model.is_empty() && (id == "claude" || !self.offers.contains_key(id));
        let m = match offers.iter().find(|o| o.id == c.model) {
            Some(m) => m,
            None if own_name => return (c.model.clone(), c.effort.clone()),
            None => first,
        };
        let effort = if m.efforts.contains(&c.effort) { c.effort.clone() } else if id == "antigravity" { usual(m) } else { String::new() };
        (m.id.clone(), effort)
    }

    pub fn member(&self, id: &str) -> plan::Member {
        plan::Member { id: id.into(), may: may(self.agents.get(id).map_or("auto", |c| c.role.as_str())) }
    }

    pub fn check(&self) -> Result<(), String> {
        for (id, c) in &self.agents {
            let k = kind(id).ok_or(format!("no agent {id:?}"))?;
            let plain = c.model.len() <= 60 && c.model.chars().all(|c| c.is_ascii_alphanumeric() || "-_.:/[]".contains(c)) && !c.model.starts_with('-');
            if !plain {
                return Err(format!("{} model name can use letters, numbers and - _ . : /", k.label));
            }
            if !c.effort.is_empty() && !EFFORTS.contains(&c.effort.as_str()) {
                return Err(format!("effort must be one of {}", EFFORTS.join(", ")));
            }
            if !ROLES.contains(&c.role.as_str()) {
                return Err(format!("role must be one of {}", ROLES.join(", ")));
            }
        }
        match self.powers.keys().find(|p| !POWERS.iter().any(|x| x.0 == p.as_str())) {
            Some(p) => Err(format!("no skill {p:?}")),
            None => Ok(()),
        }
    }

    pub fn load(file: &Path) -> Self {
        let mut all = Self::default();
        if let Some(own) = std::fs::read_to_string(file).ok().and_then(|t| serde_json::from_str::<Settings>(&t).ok()).filter(|s| s.check().is_ok()) {
            all.agents.extend(own.agents.into_iter().map(|(id, mut c)| {
                // Antigravity names the effort inside the model; here they are two choices.
                if let Some((m, e)) = c.model.clone().rsplit_once('-').filter(|(_, e)| id == "antigravity" && EFFORTS.contains(e)) {
                    (c.model, c.effort) = (m.into(), e.into());
                }
                if c.role == "everything" { c.role = "auto".into(); }
                (id, c)
            }));
            all.powers.extend(own.powers);
        }
        all
    }

    pub fn save(&self, file: &Path) -> Result<(), String> {
        self.check()?;
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        crate::engine::write_atomic(file, &serde_json::to_string_pretty(self).map_err(|e| e.to_string())?)
    }
}

fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default()
}

/// The program, looked for on PATH and in the places these installers use.
pub fn find(bin: &str) -> Option<PathBuf> {
    let on_path = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect::<Vec<_>>()).unwrap_or_default();
    let usual = [home().join(".reel/tools/bin"), home().join(".local/bin"), home().join(".blood/bin"), home().join(".claude/local"), PathBuf::from("/opt/homebrew/bin"), PathBuf::from("/usr/local/bin")];
    on_path.into_iter().chain(usual).map(|d| d.join(bin)).find(|p| p.is_file())
}

pub fn power(name: &str) -> Option<PathBuf> {
    if name == "bloodshot" {
        if let Some(bin) = crate::bloodshot::find_bin() {
            return Some(bin);
        }
    }
    [".claude/skills", ".agents/skills", ".codex/skills", ".gemini/config/skills", ".gemini/antigravity-cli/skills"].iter().map(|d| home().join(d).join(name).join("SKILL.md")).find(|p| p.is_file())
}

async fn output(bin: &Path, args: &[&str]) -> Option<(bool, String)> {
    let run = Command::new(bin).args(args).stdin(Stdio::null()).kill_on_drop(true).output();
    let out = tokio::time::timeout(Duration::from_secs(25), run).await.ok()?.ok()?;
    Some((out.status.success(), String::from_utf8_lossy(&out.stdout).to_string()))
}

fn known(agent: &str, model: &str) -> Offer {
    let efforts = |l: &[&str]| l.iter().map(|e| e.to_string()).collect();
    match agent {
        // Claude Code has no list, but these names always mean the newest of each.
        "claude" => Offer { id: model.into(), name: format!("{}{} (latest)", model[..1].to_uppercase(), &model[1..]), efforts: if model == "haiku" { vec![] } else { efforts(&["low", "medium", "high", "xhigh", "max"]) }, usual: String::new() },
        "antigravity" => Offer { id: model.into(), name: model.into(), efforts: efforts(&["low", "medium", "high"]), usual: "medium".into() },
        _ => Offer { id: model.into(), name: model.into(), efforts: efforts(&["low", "medium", "high"]), usual: "low".into() },
    }
}

fn usual(m: &Offer) -> String {
    let has = |e: &str| m.efforts.iter().any(|x| x == e);
    if has(&m.usual) { m.usual.clone() } else if has("medium") { "medium".into() } else { m.efforts.first().cloned().unwrap_or_default() }
}

/// `codex debug models`. Left out: hidden models, and the efforts made for jobs that last hours.
pub fn read_codex(text: &str) -> Vec<Offer> {
    let Ok(v) = serde_json::from_str::<Value>(text) else { return vec![] };
    let mut list: Vec<&Value> = v["models"].as_array().into_iter().flatten().filter(|m| m["visibility"] == "list").collect();
    list.sort_by_key(|m| m["priority"].as_i64().unwrap_or(i64::MAX));
    list.iter().filter_map(|m| Some(Offer {
        id: m["slug"].as_str()?.into(),
        name: m["display_name"].as_str().unwrap_or(m["slug"].as_str()?).into(),
        efforts: m["supported_reasoning_levels"].as_array().into_iter().flatten().filter_map(|e| e["effort"].as_str()).filter(|e| EFFORTS.contains(e)).map(String::from).collect(),
        usual: m["default_reasoning_level"].as_str().unwrap_or("").into(),
    })).collect()
}

/// `agy models`: a name and a title on each line. `-high` and the like at the end is the effort.
pub fn read_antigravity(text: &str) -> Vec<Offer> {
    let mut out: Vec<Offer> = vec![];
    for (id, title) in text.lines().filter_map(|l| l.split_once('\t')) {
        let (id, title) = (id.trim(), title.trim());
        let (base, effort) = id.rsplit_once('-').filter(|(_, e)| EFFORTS.contains(e)).map_or((id, None), |(b, e)| (b, Some(e.to_string())));
        match out.iter_mut().find(|o| o.id == base) {
            Some(o) => o.efforts.extend(effort),
            None => out.push(Offer { id: base.into(), name: title.rsplit_once(" (").filter(|_| effort.is_some()).map_or(title, |p| p.0).into(), efforts: effort.into_iter().collect(), usual: "medium".into() }),
        }
    }
    for o in &mut out {
        o.efforts.sort_by_key(|e| EFFORTS.iter().position(|x| x == e));
    }
    out
}

/// Ask a tool what it offers now.
pub async fn ask_offers(k: &Kind) -> Vec<Offer> {
    let Some(bin) = find(k.bin) else { return vec![] };
    let list = match k.id {
        "codex" => output(&bin, &["debug", "models"]).await.map(|(_, t)| read_codex(&t)),
        "antigravity" => output(&bin, &["models"]).await.map(|(_, t)| read_antigravity(&t)),
        _ => None,
    };
    list.filter(|l| !l.is_empty()).unwrap_or_else(|| k.models.iter().map(|m| known(k.id, m)).collect())
}

/// Installed and signed in? Only a yes or no leaves here, never account details.
pub async fn status(k: &Kind) -> Value {
    let Some(bin) = find(k.bin) else { return json!({"id": k.id, "label": k.label, "site": k.site, "installed": false, "signedIn": false}) };
    let signed = match k.id {
        "claude" => output(&bin, &["auth", "status"]).await.is_some_and(|(_, t)| serde_json::from_str::<Value>(&t).is_ok_and(|v| v["loggedIn"] == true)),
        "codex" => output(&bin, &["login", "status"]).await.is_some_and(|(ok, _)| ok),
        _ => output(&bin, &["login", "--status"]).await.is_some_and(|(ok, _)| ok),
    };
    json!({"id": k.id, "label": k.label, "site": k.site, "installed": true, "signedIn": signed})
}

/// The tool's own sign-in, which opens the person's browser. This editor never sees a password or key.
pub fn login(k: &Kind) -> Result<Command, String> {
    let bin = find(k.bin).ok_or(format!("{} is not installed", k.label))?;
    let mut c = Command::new(bin);
    c.args(if k.id == "claude" { &["auth", "login"][..] } else { &["login"][..] });
    Ok(c)
}

/// The jobs an agent's setting lets it do.
pub fn may(role: &str) -> Vec<plan::Job> {
    match role {
        "cuts" => vec![plan::Job::Cuts],
        "graphics" => vec![plan::Job::Graphics],
        "sound" => vec![plan::Job::Sound],
        _ => plan::JOBS.to_vec(),
    }
}

fn part(job: plan::Job, build: bool) -> &'static str {
    match (job, build) {
        (plan::Job::Cuts, true) => "CUTS and CAPTIONS. A first cut and captions are on the timeline already, so the others have started. Improve them only where it helps: tighten long pauses, drop mistakes, pick a caption style. If the request asks for the worlds, the billboard city or the factory, keep one uncut take, and under the part after the last word put a second clip of it with params mute true. If the first cut is right, leave it. Be quick.",
        (plan::Job::Graphics, true) => "GRAPHICS: titles, pictures, scenes and the 3D set. Start at once. What you place stays on its word if the cut changes, so do not wait for anyone.",
        (plan::Job::Sound, true) => "SOUND and MUSIC. If a source is a song, place it on the music track at once. Then `reel wait --track graphics`, read the state once, and put sounds on what you see there.",
        (plan::Job::Cuts, false) => "cuts and captions",
        (plan::Job::Graphics, false) => "graphics",
        (plan::Job::Sound, false) => "sound and music",
    }
}

pub struct Task<'a> {
    pub dir: &'a Path,
    pub request: &'a str,
    pub jobs: &'a [plan::Job],
    /// Who else is at work, in words.
    pub others: &'a [String],
    pub media: &'a [Media],
    /// The timeline as it is now, one clip on each line.
    pub timeline: &'a str,
    /// A new film, not a change to one.
    pub build: bool,
    /// Proof, in this agent's own programs, of what it may touch.
    pub ticket: &'a str,
    pub settings: &'a Settings,
    pub reel: &'a Path,
    /// The person's own rules, from `teach::rules`.
    pub rules: &'a str,
}

/// Everything the agent needs in one message, so it does not spend turns looking around.
pub fn prompt(k: &Kind, job: &Task) -> String {
    let mut sources = String::new();
    for m in job.media {
        let about = match (m.width > 0, m.cutout.is_some()) { (false, _) => "sound", (_, true) => "video, speaker cut out", _ => "video" };
        sources += &format!("- {}: {about}, {:.2}s\n", m.name, m.dur);
        let words: Vec<String> = m.words.iter().take(500).map(|w| format!("{:.2}-{:.2} {}", w.s, w.e, w.w)).collect();
        if !words.is_empty() {
            sources += &format!("  words: {}\n", words.join(" | "));
        }
    }
    let effects: String = crate::fx::ALL.iter().map(|f| format!("- {}: {} [{}]\n", f.name, f.about, f.params)).collect();
    let sounds: Vec<String> = crate::fx::sounds().iter().map(|s| format!("{} {}s", s.name, s.dur)).collect();
    let skills: Vec<String> = POWERS.iter().filter(|p| job.settings.powers.get(p.0) == Some(&true)).filter_map(|p| Some(format!("- {}: {}. Read {}", p.0, p.1, power(p.0)?.display()))).collect();
    let parts: Vec<&str> = job.jobs.iter().map(|j| part(*j, job.build)).collect();
    let mine = if job.build { parts.join("\n") } else { format!("a change to a film that exists, about: {}. Change only what was asked.", parts.join(", ")) };
    format!(
        "You are editing a video in Qualixar Reel Factory while the person watches it change.\n\nThe person asks:\n<request>\n{}\n</request>\n\nYour part: {mine}\n{}\n\n{}\nFinish with one short, plain sentence for the person. If your part needs nothing at all, make no edits and answer exactly: NOTHING NEEDED\n\nThe timeline now:\n{}\n\nSources:\n{sources}\nEffects (fx):\n{effects}Sounds (src): {}\n{}\n{}",
        job.request,
        if job.others.is_empty() { "You work alone.".into() } else { format!("Working beside you: {}. The editor refuses edits outside your own part.", job.others.join("; ")) },
        reach(k, job),
        job.timeline,
        sounds.join(", "),
        if skills.is_empty() { String::new() } else { format!("\nCraft skills for scenes you draw yourself (fx \"custom\"). Read one only if you draw a scene, and take its craft, not its export steps:\n{}\n", skills.join("\n")) },
        crate::teach::guide(job.rules),
    )
}

const MCP_TOOLS: &[&str] = &["mcp__reel__state", "mcp__reel__words", "mcp__reel__effects", "mcp__reel__edit", "mcp__reel__say", "mcp__reel__wait"];

/// A short name for a set of jobs, shown beside the agent.
pub fn role(jobs: &[plan::Job]) -> String {
    match jobs {
        [_, _, _] => "everything".into(),
        some => some.iter().map(|j| format!("{j:?}").to_lowercase()).collect::<Vec<_>>().join("-"),
    }
}

/// How this agent reaches the editor.
fn reach(k: &Kind, job: &Task) -> String {
    let who = format!("{}:{}", k.id, role(job.jobs));
    if k.id == "claude" {
        return format!("Work only through the reel tools. Where the guide below shows a command, use the tool of that name: `reel do` is the tool `edit` (put the JSON lines in the list `edits`), `reel fx` is `effects`, and `say`, `state`, `words` and `wait` are themselves (`--track` is `track`). Always pass \"as\": \"{who}\". Do not render.");
    }
    format!("Run every command in your shell as `{} <command> --as {who}`; the guide below writes it as `reel`. It is the only program you may run. Do not render, and do not edit files.", job.reel.display())
}

/// The exact program to start. The prompt goes in on stdin, or as an argument where the tool needs that.
pub fn command(k: &Kind, job: &Task) -> Result<(Command, Option<String>), String> {
    let bin = find(k.bin).ok_or(format!("{} is not installed", k.label))?;
    let text = prompt(k, job);
    let (model, effort) = job.settings.pick(k.id);
    let skills: Vec<PathBuf> = POWERS.iter().filter(|p| job.settings.powers.get(p.0) == Some(&true)).filter_map(|p| power(p.0)?.parent().map(Path::to_path_buf)).collect();
    let reel = job.reel.display().to_string();
    let mut c = Command::new(bin);
    c.current_dir(job.dir).env("REEL_TICKET", job.ticket).env_remove("CLAUDECODE").env_remove("CLAUDE_CODE_ENTRYPOINT").kill_on_drop(true);
    #[cfg(unix)]
    c.process_group(0);
    let stdin = match k.id {
        "claude" => {
            c.args(["-p", "--output-format", "stream-json", "--verbose", "--model", &model, "--setting-sources", "project", "--strict-mcp-config", "--no-session-persistence", "--tools", if skills.is_empty() { "" } else { "Read" }]);
            // No shell: Claude Code refuses commands full of JSON, so it gets the editor as tools.
            c.arg("--mcp-config").arg(json!({"mcpServers": {"reel": {"command": reel, "args": ["mcp", "--project", job.dir]}}}).to_string());
            c.arg("--allowedTools").args(MCP_TOOLS).arg("Read");
            if !effort.is_empty() { c.args(["--effort", &effort]); }
            for s in &skills { c.arg("--add-dir").arg(s); }
            Some(text)
        }
        "codex" => {
            c.args(["exec", "--json", "--ephemeral", "--skip-git-repo-check", "--ignore-user-config", "-s", "workspace-write", "-c", "approval_policy=\"never\"", "-m", &model]);
            if !effort.is_empty() { c.arg("-c").arg(format!("model_reasoning_effort=\"{effort}\"")); }
            c.arg("-C").arg(job.dir).arg("-");
            Some(text)
        }
        _ => {
            let reads: Vec<String> = skills.iter().map(|s| format!("read_file({})", s.display())).collect();
            let allow: Vec<String> = [format!("command({reel})")].into_iter().chain(reads).collect();
            c.arg("-p").arg(text).args(["--output-format", "stream-json", "--model", &if effort.is_empty() { model } else { format!("{model}-{effort}") }, "--settings"]).arg(json!({"permissions": {"allow": allow}}).to_string());
            for s in &skills { c.arg("--add-dir").arg(s); }
            None
        }
    };
    Ok((c, stdin))
}

#[derive(Debug, PartialEq)]
pub enum Step {
    /// What it is doing now.
    Doing(String),
    /// Its last words.
    Said(String),
    Failed(String),
}

/// One line of an agent's output as something worth showing, if it is.
pub fn read(id: &str, line: &str) -> Option<Step> {
    let v: Value = serde_json::from_str(line).ok()?;
    let s = |v: &Value| v.as_str().map(str::trim).filter(|t| !t.is_empty()).map(String::from);
    match id {
        "claude" => match v["type"].as_str()? {
            "assistant" => v["message"]["content"].as_array()?.iter().rev().find_map(|b| match b["type"].as_str()? {
                "tool_use" => Some(Step::Doing(doing(s(&b["name"]).filter(|n| n.starts_with("mcp__reel__")).map(|n| n.replace("mcp__reel__edit", "reel do").replace("mcp__reel__effects", "reel fx").replace("mcp__reel__", "reel ")).or(s(&b["input"]["command"])).or(s(&b["input"]["file_path"]))?))),
                "text" => Some(Step::Said(s(&b["text"])?)),
                _ => None,
            }),
            "result" if v["is_error"] == true => Some(Step::Failed(s(&v["result"]).unwrap_or("it stopped with an error".into()))),
            _ => None,
        },
        "codex" => match (v["type"].as_str()?, v["item"]["type"].as_str().unwrap_or("")) {
            ("item.started", "command_execution") => Some(Step::Doing(doing(s(&v["item"]["command"])?))),
            ("item.completed", "agent_message") => Some(Step::Said(s(&v["item"]["text"])?)),
            ("turn.failed", _) => Some(Step::Failed(s(&v["error"]["message"]).unwrap_or("the turn failed".into()))),
            ("error", _) => Some(Step::Failed(s(&v["message"])?)),
            _ => None,
        },
        _ => {
            let step = &v["step_update"];
            if v["event"] == "result" {
                return if v["result"]["status"] == "SUCCESS" { Some(Step::Said(s(&v["result"]["response"])?)) } else { Some(Step::Failed(s(&v["result"]["error"]).unwrap_or("it stopped with an error".into()))) };
            }
            let p = &step["tool_info"]["parameters"];
            (step["step_type"] == "tool" && step["state"] == "ACTIVE").then(|| Some(Step::Doing(doing(s(&p["CommandLine"]).or(s(&p["AbsolutePath"]))?)))).flatten()
        }
    }
}

/// A command in plain words.
fn doing(command: String) -> String {
    let has = |w: &str| command.contains(&format!("reel {w}"));
    let text = [("do", "Sending edits"), ("say", "Talking to you"), ("wait", "Waiting for the others"), ("state", "Checking the timeline"), ("words", "Reading your words"), ("fx", "Looking for effects")];
    if let Some((_, t)) = text.iter().find(|(w, _)| has(w)) {
        return (*t).into();
    }
    if command.contains("SKILL.md") { "Reading a skill".into() } else { "Working".into() }
}
