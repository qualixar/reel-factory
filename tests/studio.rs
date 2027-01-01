//! Agents, settings, uploads and MCP, without starting any real agent.
use live_editor::{agents::*, mcp, model::Media, plan::*, studio};
use serde_json::json;
use std::path::Path;

fn members(list: &[(&str, &str)]) -> Vec<Member> { list.iter().map(|(id, role)| Member { id: id.to_string(), may: may(role) }).collect() }

#[test]
fn every_choice_of_settings_gives_each_job_one_owner_or_says_nobody() {
    let roles = ["auto", "everything", "cuts", "graphics", "sound"];
    let agents = ["claude", "codex", "antigravity"];
    let mut seen = 0;
    for on in 1..8usize { for a in roles { for b in roles { for c in roles {
        let team = members(&agents.iter().zip([a, b, c]).enumerate().filter(|(i, _)| on & (1 << i) != 0).map(|(_, (id, r))| (*id, r)).collect::<Vec<_>>());
        let s = split(&team, &JOBS, &|id, j| guess(id, j));
        seen += 1;
        for j in JOBS {
            let owners = s.parts.iter().filter(|(_, l)| l.contains(&j)).count();
            let able = team.iter().any(|m| m.may.contains(&j));
            assert_eq!(owners, usize::from(able), "{team:?} {s:?}");
            assert_eq!(s.nobody.contains(&j), !able);
        }
        for (id, l) in &s.parts { assert!(!l.is_empty() && l.iter().all(|j| team.iter().find(|m| m.id == *id).unwrap().may.contains(j))); }
        assert_eq!(s.parts.len() + s.idle.len(), team.len());
    } } } }
    assert_eq!(seen, 7 * 125);
}

#[test]
fn the_split_is_sensible_and_steady() {
    let any = |ids: &[&str]| members(&ids.iter().map(|i| (*i, "auto")).collect::<Vec<_>>());
    let who = |s: Split| s.parts;
    let all = any(&["antigravity", "claude", "codex"]);
    let usual = vec![("antigravity".to_string(), vec![Job::Cuts]), ("claude".into(), vec![Job::Graphics]), ("codex".into(), vec![Job::Sound])];
    assert_eq!(who(split(&all, &JOBS, &|i, j| guess(i, j))), usual);
    // All three on "Everything" is the same team, not three films on top of each other.
    assert_eq!(who(split(&members(&[("antigravity", "everything"), ("claude", "everything"), ("codex", "everything")]), &JOBS, &|i, j| guess(i, j))), usual);
    // A few seconds either way changes nothing; a much slower agent loses the long job.
    assert_eq!(who(split(&all, &JOBS, &|i, j| guess(i, j) + if i == "claude" { 6.0 } else { 0.0 })), usual);
    let slow = |i: &str, j: &[Job]| if i == "claude" && j.contains(&Job::Graphics) { 400.0 } else { guess(i, j) };
    assert!(split(&all, &JOBS, &slow).parts.iter().all(|(i, l)| i != "claude" || !l.contains(&Job::Graphics)));
    assert_eq!(who(split(&any(&["codex"]), &JOBS, &|i, j| guess(i, j))), vec![("codex".to_string(), JOBS.to_vec())]);
    // Two that may only cut: one does it, the other is told it has nothing, and the gaps are named.
    let s = split(&members(&[("claude", "cuts"), ("codex", "cuts")]), &JOBS, &|i, j| guess(i, j));
    assert_eq!((s.parts.len(), s.idle.len(), s.nobody), (1, 1, vec![Job::Graphics, Job::Sound]));
}

#[test]
fn a_change_goes_to_one_agent_that_may_do_all_of_it() {
    let g = |i: &str, j: &[Job]| guess(i, j);
    let all = members(&[("antigravity", "auto"), ("claude", "auto"), ("codex", "auto")]);
    assert_eq!(change(&all, "make the title bigger", &g).parts, vec![("claude".to_string(), vec![Job::Graphics])]);
    assert_eq!(change(&all, "the music is too loud, lower the volume", &g).parts, vec![("codex".to_string(), vec![Job::Sound])]);
    assert_eq!(change(&all, "make it better", &g).parts.len(), 1);
    let both = change(&members(&[("claude", "graphics"), ("codex", "sound")]), "bigger title and a whoosh", &g);
    assert_eq!(both.parts.len(), 2, "no single agent may do both, so both do their own");
}

#[test]
fn times_come_from_this_computer() {
    let d = tempfile::tempdir().unwrap();
    let f = d.path().join("times.json");
    for secs in [90.0, 10.0, 50.0, 40.0, 60.0, 45.0] { add_time(&f, Time { agent: "claude".into(), model: "opus".into(), effort: "low".into(), jobs: vec![Job::Graphics], secs }).unwrap(); }
    let t = load_times(&f);
    assert_eq!(measured(&t, "claude", "opus", "low", &[Job::Graphics]), Some(45.0), "the middle of the last five");
    assert_eq!(measured(&t, "claude", "opus", "high", &[Job::Graphics]), None);
}

#[test]
fn models_and_efforts_come_from_the_tools() {
    let codex = read_codex(r#"{"models":[{"slug":"old","display_name":"Old","visibility":"list","priority":9,"default_reasoning_level":"medium","supported_reasoning_levels":[{"effort":"low"}]},{"slug":"new","display_name":"New","visibility":"list","priority":1,"default_reasoning_level":"low","supported_reasoning_levels":[{"effort":"low"},{"effort":"max"},{"effort":"persistent"}]},{"slug":"x","visibility":"hide"}]}"#);
    assert_eq!((codex.len(), codex[0].id.as_str(), codex[0].efforts.join(",")), (2, "new", "low,max".to_string()));
    let agy = read_antigravity("Fetching available models...\ngemini-5-pro-high\tGemini Pro (High)\ngemini-5-pro-low\tGemini Pro (Low)\ngemini-orchestrator\tOrchestrator (Carbon)\n");
    assert_eq!((agy.len(), agy[0].name.as_str(), agy[0].efforts.join(",")), (2, "Gemini Pro", "low,high".to_string()));
    assert_eq!((agy[1].name.as_str(), agy[1].efforts.len()), ("Orchestrator (Carbon)", 0));
    let mut s = Settings::default();
    s.offers.insert("codex".into(), codex);
    s.offers.insert("antigravity".into(), agy);
    assert_eq!(s.pick("codex"), ("new".into(), "".into()), "nothing chosen means the newest");
    assert_eq!(s.pick("antigravity"), ("gemini-5-pro".into(), "low".into()));
    let c = s.agents.get_mut("codex").unwrap();
    (c.model, c.effort) = ("gone".into(), "max".into());
    assert_eq!(s.pick("codex"), ("new".into(), "max".into()), "a model that is gone gives way to the newest");
    let c = s.agents.get_mut("claude").unwrap();
    c.model = "claude-opus-5-6".into();
    assert_eq!(s.pick("claude").0, "claude-opus-5-6", "Claude Code takes any name");
}

#[test]
fn settings_are_checked_and_kept() {
    let d = tempfile::tempdir().unwrap();
    let file = d.path().join("deep/settings.json");
    let mut s = Settings::default();
    s.agents.get_mut("claude").unwrap().model = "opus".into();
    s.powers.insert("zoomin".into(), false);
    s.save(&file).unwrap();
    assert_eq!(Settings::load(&file), s);
    for bad in ["--dangerously-skip-permissions", "a b", "x;rm", "$(x)"] {
        s.agents.get_mut("claude").unwrap().model = bad.into();
        assert!(s.save(&file).is_err(), "{bad}");
    }
    std::fs::write(&file, "{broken").unwrap();
    assert_eq!(Settings::load(&file), Settings::default());
}

#[test]
fn agents_may_only_run_reel() {
    let s = Settings::default();
    let job = Task { dir: Path::new("/tmp"), request: "bigger title", jobs: &JOBS, others: &[], media: &[], timeline: "TIMELINE", build: false, ticket: "secret", settings: &s, reel: Path::new("/opt/reel"), rules: "Keep my pauses." };
    for k in KINDS {
        let text = prompt(k, &job);
        assert!(text.contains("bigger title") && (text.contains("/opt/reel <command> --as") || k.id == "claude" && text.contains("\"as\": \"claude:everything\"")) && text.contains("TIMELINE") && text.trim_end().ends_with("Keep my pauses.") && !text.contains("secret"));
        let Ok((c, _)) = command(k, &job) else { continue }; // not installed here
        let args: Vec<String> = c.as_std().get_args().map(|a| a.to_string_lossy().to_string()).collect();
        assert!(!args.iter().any(|a| a.contains("dangerously") || a.contains("bypass") || a == "danger-full-access"), "{}: {args:?}", k.id);
        match k.id {
            "claude" => assert!(args.contains(&"mcp__reel__edit".to_string()) && !args.iter().any(|a| a.contains("Bash") || a.contains("render")) && args.iter().any(|a| a.contains("\"/opt/reel\""))),
            "codex" => assert!(args.contains(&"workspace-write".to_string())),
            _ => assert!(args.iter().any(|a| a.contains("command(/opt/reel)"))),
        }
    }
}

#[test]
fn what_agents_print_becomes_plain_steps() {
    let claude = r#"{"type":"assistant","message":{"content":[{"type":"tool_use","input":{"command":"reel do --as claude:x <<'EOF'"}}]}}"#;
    assert_eq!(read("claude", claude), Some(Step::Doing("Sending edits".into())));
    assert_eq!(read("claude", r#"{"type":"assistant","message":{"content":[{"type":"tool_use","name":"mcp__reel__edit","input":{"edits":[]}}]}}"#), Some(Step::Doing("Sending edits".into())));
    assert_eq!(read("claude", r#"{"type":"result","is_error":true,"result":"limit reached"}"#), Some(Step::Failed("limit reached".into())));
    assert_eq!(read("codex", r#"{"type":"item.completed","item":{"type":"agent_message","text":"Done."}}"#), Some(Step::Said("Done.".into())));
    assert_eq!(read("antigravity", r#"{"event":"step_update","step_update":{"step_type":"tool","state":"ACTIVE","tool_info":{"parameters":{"CommandLine":"/x/reel wait --track captions"}}}}"#), Some(Step::Doing("Waiting for the others".into())));
    assert_eq!(read("antigravity", r#"{"event":"result","result":{"status":"SUCCESS","response":"All set."}}"#), Some(Step::Said("All set.".into())));
    assert_eq!(read("claude", "not json"), None);
}

#[test]
fn file_names_become_safe_names() {
    assert_eq!(studio::source_id("My Clip (2).MOV", &[]), "my-clip-2");
    assert_eq!(studio::source_id("20261230.mp4", &[]), "clip-20261230");
    let taken = [Media { name: "take".into(), ..Media::default() }];
    assert_eq!(studio::source_id("take.mp4", &taken), "take-2");
    assert_eq!(studio::safe_name("../../etc/passwd").unwrap(), "passwd");
    assert!(studio::safe_name(".ssh").is_err() && studio::safe_name("..").is_err());
}

#[test]
fn mcp_speaks_the_protocol() {
    let call = |name: &str, a: &serde_json::Value| mcp::act(name, a, |w| format!("agent={w}"), |u| u.replace(' ', "+")).map(|x| format!("{x:?}"));
    let ask = |v: serde_json::Value| mcp::answer(&v.to_string(), &call);
    let hello = ask(json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26"}})).unwrap();
    assert_eq!(hello["result"]["protocolVersion"], "2025-03-26");
    assert!(ask(json!({"jsonrpc":"2.0","method":"notifications/initialized"})).is_none());
    assert_eq!(ask(json!({"jsonrpc":"2.0","id":2,"method":"tools/list"})).unwrap()["result"]["tools"].as_array().unwrap().len(), 9);
    // Some agents load every tool into every chat. Four characters are about one token.
    let paid: usize = mcp::tools().as_array().unwrap().iter().map(|t| t["name"].to_string().len() + t["description"].to_string().len() + t["inputSchema"].to_string().len()).sum();
    assert!(paid < 2200, "the MCP tools cost {paid} characters in every chat");
    let edit = ask(json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"edit","arguments":{"as":"claude","edits":[{"do":"undo"}]}}})).unwrap();
    assert!(edit["result"]["content"][0]["text"].as_str().unwrap().contains("/api/do?agent=claude") && edit["result"]["isError"] == false);
    assert_eq!(ask(json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"edit","arguments":{}}})).unwrap()["result"]["isError"], true);
    assert_eq!(mcp::answer("{nope", &call).unwrap()["error"]["code"], -32700);
}
