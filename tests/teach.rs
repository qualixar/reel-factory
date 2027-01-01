//! `reel teach`, `reel guide` and the person's own rules. Each test has a home folder of its own.
use std::{path::Path, process::Command};

fn reel(home: &Path, args: &[&str]) -> (bool, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_reel")).args(args).current_dir(home).env("HOME", home).env("PATH", format!("{}:/usr/bin:/bin", home.join("bin").display())).env_remove("REEL_HOME").output().unwrap();
    (o.status.success(), String::from_utf8_lossy(&[o.stdout, o.stderr].concat()).into_owned())
}

fn home(agents: &[&str]) -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    for a in agents { std::fs::create_dir_all(d.path().join(a)).unwrap() }
    d
}

const CLAUDE: &str = ".claude/skills/reel-factory/SKILL.md";
const CODEX: &str = ".codex/skills/reel-factory/SKILL.md";
const ANTIGRAVITY: &str = ".gemini/config/skills/reel-factory/SKILL.md";

#[test]
fn teaches_the_agents_that_are_here_and_no_others() {
    let h = home(&[".claude", ".gemini", ".hermes"]);
    let (ok, said) = reel(h.path(), &["teach"]);
    assert!(ok && said.contains("Claude Code") && said.contains("Antigravity") && !said.contains("Codex:"), "{said}");
    let skill = std::fs::read_to_string(h.path().join(CLAUDE)).unwrap();
    assert!(skill.starts_with("---\nname: reel-factory\ndescription: "), "{skill}");
    assert!(skill.contains("reel guide"));
    assert_eq!(skill, std::fs::read_to_string(h.path().join(ANTIGRAVITY)).unwrap());
    assert_eq!(skill, std::fs::read_to_string(h.path().join(".hermes/skills/reel-factory/SKILL.md")).unwrap());
    assert!(!h.path().join(".codex").exists(), "no folder is made for an agent the person does not have");
    assert!(reel(h.path(), &["teach"]).0, "a second time changes nothing and is no error");
}

#[test]
fn keeps_a_skill_the_person_changed() {
    let h = home(&[".codex"]);
    reel(h.path(), &["teach"]);
    std::fs::write(h.path().join(CODEX), "my own words").unwrap();
    let (ok, said) = reel(h.path(), &["teach"]);
    assert!(ok && said.contains("left alone"), "{said}");
    reel(h.path(), &["teach", "off"]);
    assert_eq!(std::fs::read_to_string(h.path().join(CODEX)).unwrap(), "my own words");
}

#[test]
fn off_takes_back_only_what_it_wrote() {
    let h = home(&[".claude/skills/other"]);
    reel(h.path(), &["teach"]);
    let (ok, _) = reel(h.path(), &["teach", "off"]);
    assert!(ok && !h.path().join(".claude/skills/reel-factory").exists() && h.path().join(".claude/skills/other").is_dir());
}

#[test]
fn says_so_when_there_is_no_agent() {
    let (ok, said) = reel(home(&[]).path(), &["teach"]);
    assert!(!ok && said.contains("Claude Code, Codex or Antigravity"), "{said}");
}

#[test]
fn the_guide_ends_with_the_persons_rules() {
    let h = home(&[".reel"]);
    let (ok, plain) = reel(h.path(), &["guide"]);
    assert!(ok && plain.contains("# Qualixar Reel Factory") && !plain.contains("This person's own rules"), "{plain}");
    std::fs::write(h.path().join(".reel/rules.md"), "Keep my pauses.\n").unwrap();
    let (_, ruled) = reel(h.path(), &["guide"]);
    let at = |t: &str| ruled.find(t).unwrap_or_else(|| panic!("no {t:?} in the guide"));
    assert!(at("This person's own rules") > at("## Your own scene") && ruled.trim_end().ends_with("Keep my pauses."));
    assert!(reel(h.path(), &["rules"]).1.contains("Keep my pauses."));
}

#[test]
fn a_rules_file_that_cannot_be_read_is_an_error_not_silence() {
    let h = home(&[".reel"]);
    std::fs::write(h.path().join(".reel/rules.md"), [0xff, 0xfe, 0x00]).unwrap();
    let (ok, said) = reel(h.path(), &["guide"]);
    assert!(!ok && said.contains("rules.md"), "{said}");
}

#[test]
fn a_new_reel_can_be_60_frames_a_second() {
    let h = home(&[]);
    assert!(reel(h.path(), &["new", "a", "--fps", "60"]).0);
    assert!(std::fs::read_to_string(h.path().join("a/reel.json")).unwrap().contains("\"fps\": 60"));
    assert!(std::fs::read_to_string(h.path().join("a/index.html")).unwrap().contains("data-fps=\"60\""));
    assert!(!reel(h.path(), &["new", "b", "--fps", "500"]).0);
}

/// Stand-ins for the agents' own programs. They note how they were called.
fn program(home: &Path, name: &str, ends: u8) {
    use std::os::unix::fs::PermissionsExt;
    let f = home.join("bin").join(name);
    std::fs::create_dir_all(f.parent().unwrap()).unwrap();
    std::fs::write(&f, format!("#!/bin/sh\necho \"{name} $*\" >> {}/calls\nexit {ends}\n", home.display())).unwrap();
    std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o755)).unwrap();
}

#[test]
fn a_plugin_takes_the_place_of_the_loose_skill() {
    let h = home(&[".claude", ".codex", ".gemini"]);
    reel(h.path(), &["teach"]);
    assert!(h.path().join(CLAUDE).exists(), "without the agent's program, the skill alone goes in");
    for p in ["claude", "codex", "agy"] { program(h.path(), p, 0) }
    let old = h.path().join(".reel/plugin/plugin/.mcp.json");
    std::fs::write(&old, "{}").unwrap();
    let (ok, said) = reel(h.path(), &["teach"]);
    assert!(ok && said.matches("plugin installed").count() == 3, "{said}");
    assert!(!old.exists(), "a file of an older version stays behind");
    for f in [CLAUDE, CODEX, ANTIGRAVITY] { assert!(!h.path().join(f).exists(), "{f} would be listed twice") }
    let calls = std::fs::read_to_string(h.path().join("calls")).unwrap();
    for c in ["claude plugin install reel-factory@qualixar-reel-factory", "codex plugin add reel-factory@qualixar-reel-factory"] { assert!(calls.contains(c), "{calls}") }
    assert!(calls.contains(".reel/plugin/plugin\n"), "{calls}");
    for f in [".claude-plugin/marketplace.json", ".agents/plugins/marketplace.json", "plugin/servers.json", "plugin/mcp_config.json", "plugin/assets/logo.png"] { assert!(h.path().join(".reel/plugin").join(f).is_file(), "{f}") }
}

#[test]
fn a_plugin_that_fails_leaves_the_skill_and_says_why() {
    let h = home(&[".claude"]);
    program(h.path(), "claude", 3);
    let (ok, said) = reel(h.path(), &["teach"]);
    assert!(ok && said.contains("skill installed (the plugin did not install"), "{said}");
    assert!(h.path().join(CLAUDE).exists());
}

#[test]
fn the_skill_is_found_and_costs_little() {
    let about = live_editor::teach::SKILL.lines().find_map(|l| l.strip_prefix("description: ")).unwrap();
    assert!(about.len() <= 160, "some agents cut it there: {}", about.len());
    for word in ["video", "reel", "short", "clip"] { assert!(about[..80].contains(word), "{word} comes too late") }
}

#[test]
fn every_manifest_has_this_version() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    for f in ["plugin/plugin.json", "plugin/.claude-plugin/plugin.json", "plugin/.codex-plugin/plugin.json", ".claude-plugin/marketplace.json"] {
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(root.join(f)).unwrap()).unwrap();
        let at = if v["version"].is_string() { &v["version"] } else { &v["plugins"][0]["version"] };
        assert_eq!(at, env!("CARGO_PKG_VERSION"), "{f}");
    }
    // The badge is a fixed picture, because the live one sometimes says "invalid" on GitHub.
    let readme = std::fs::read_to_string(root.join("README.md")).unwrap();
    assert!(readme.contains(concat!("badge/release-v", env!("CARGO_PKG_VERSION"), "-")), "the release badge in README.md");
}

#[test]
fn start_makes_a_reel_and_opens_it_again() {
    let h = home(&[]);
    let reels = h.path().join("reels");
    assert!(reel(h.path(), &["folder", reels.to_str().unwrap()]).0);
    let (ok, said) = reel(h.path(), &["start", "one", "--fps", "60", "--browser", "no"]);
    assert!(ok && said.contains("made a new reel") && reels.join("one/reel.json").is_file(), "{said}");
    let (ok, said) = reel(h.path(), &["start", "one", "--browser", "no"]);
    assert!(ok && !said.contains("made a new reel"), "{said}");
    assert!(reel(h.path(), &["list"]).1.contains("one"));
    for bad in ["../out", "/tmp/out", ".hidden"] { assert!(!reel(h.path(), &["start", bad, "--browser", "no"]).0, "{bad}") }
    assert!(!reel(h.path(), &["start", "two", "--clip", "no-such.mov", "--browser", "no"]).0 && !reels.join("two").exists(), "a wrong path leaves nothing behind");
    reel(h.path(), &["quit"]);
}
