//! `reel mcp`: the editor as MCP tools over stdin and stdout, for any app that speaks MCP.
use serde_json::{json, Value};
use std::io::{BufRead, Write};

const VERSIONS: &[&str] = &["2025-06-18", "2025-03-26", "2024-11-05"];

fn tool(name: &str, about: &str, fields: Value, needed: &[&str], reads: bool) -> Value {
    json!({"name": name, "description": about, "inputSchema": {"type": "object", "properties": fields, "required": needed, "additionalProperties": false}, "annotations": {"readOnlyHint": reads, "destructiveHint": false, "openWorldHint": false}})
}

pub fn tools() -> Value {
    let who = json!({"type": "string", "description": "Your name and role, such as claude:graphics"});
    let text = |d: &str| json!({"type": "string", "description": d});
    json!([
        tool("guide", "How to edit a video here. Read this first.", json!({}), &[], true),
        tool("state", "The sources and every clip on the timeline.", json!({}), &[], true),
        tool("words", "What is said in a source, with times.", json!({"source": text("Source name, such as take1")}), &["source"], true),
        tool("effects", "Find effects, HyperFrames blocks and sounds.", json!({"search": text("Words to look for; empty lists the built-in ones")}), &[], true),
        tool("edit", "Send edits. All of them land, or none do.", json!({"edits": {"type": "array", "items": {"type": "object"}, "description": "Edits as the guide describes, such as {\"do\":\"add\", ...}"}, "as": who}), &["edits", "as"], false),
        tool("say", "Tell the person, in one sentence, what you are doing.", json!({"text": text("The sentence"), "as": who}), &["text", "as"], false),
        tool("wait", "Wait for the person's next request, or for another agent to fill a track.", json!({"after": {"type": "integer", "description": "Only requests after this edit number"}, "track": {"type": "string", "enum": ["video", "graphics", "captions", "sound", "music"]}, "seconds": {"type": "integer", "minimum": 1, "maximum": 600}}), &[], true),
        tool("render", "Make the MP4.", json!({"quality": {"type": "string", "enum": ["draft", "standard", "high"]}}), &[], false),
    ])
}

/// What a tool call becomes: the same commands the `reel` program takes.
#[derive(Debug, PartialEq)]
pub enum Act {
    Guide,
    State,
    Words(String),
    /// method, path, body, seconds to wait
    Ask(&'static str, String, String, u64),
}

pub fn act(name: &str, a: &Value, who: impl Fn(&str) -> String, url: impl Fn(&str) -> String) -> Result<Act, String> {
    let s = |k: &str| a[k].as_str().unwrap_or("");
    let need = |k: &str| a[k].as_str().filter(|t| !t.trim().is_empty()).ok_or(format!("{k} is needed"));
    Ok(match name {
        "guide" => Act::Guide,
        "state" => Act::State,
        "words" => Act::Words(need("source")?.into()),
        "effects" => Act::Ask("GET", format!("/api/fx?q={}", url(s("search"))), String::new(), 30),
        "edit" => Act::Ask("POST", format!("/api/do?{}", who(need("as")?)), a["edits"].as_array().ok_or("edits must be a list")?.iter().map(Value::to_string).collect::<Vec<_>>().join("\n"), 120),
        "say" => Act::Ask("POST", format!("/api/do?{}", who(need("as")?)), json!({"do": "say", "text": need("text")?}).to_string(), 10),
        "wait" => {
            let secs = a["seconds"].as_u64().unwrap_or(60).clamp(1, 600);
            let track = if s("track").is_empty() { String::new() } else { format!("&track={}", url(s("track"))) };
            Act::Ask("GET", format!("/api/wait?after={}&secs={secs}{track}", a["after"].as_u64().unwrap_or(0)), String::new(), secs + 10)
        }
        "render" => Act::Ask("POST", format!("/api/render?quality={}", if s("quality").is_empty() { "draft" } else { s("quality") }), String::new(), 1800),
        other => return Err(format!("no tool {other:?}")),
    })
}

/// Answer one message. Notifications get no answer.
pub fn answer(line: &str, call: &dyn Fn(&str, &Value) -> Result<String, String>) -> Option<Value> {
    let Ok(m) = serde_json::from_str::<Value>(line) else {
        return Some(json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": "not valid JSON"}}));
    };
    let id = m.get("id").filter(|i| !i.is_null())?.clone();
    let p = &m["params"];
    let result = match m["method"].as_str().unwrap_or("") {
        "initialize" => {
            let asked = p["protocolVersion"].as_str().unwrap_or("");
            let version = VERSIONS.iter().find(|v| **v == asked).unwrap_or(&VERSIONS[0]);
            json!({"protocolVersion": version, "capabilities": {"tools": {}}, "serverInfo": {"name": "reel-factory", "title": "Qualixar Reel Factory", "version": env!("CARGO_PKG_VERSION")}, "instructions": "Edit a video live in Qualixar Reel Factory while the person watches. Call guide first."})
        }
        "ping" => json!({}),
        "tools/list" => json!({"tools": tools()}),
        "tools/call" => {
            let (text, failed) = match call(p["name"].as_str().unwrap_or(""), &p["arguments"]) { Ok(t) => (t, false), Err(t) => (t, true) };
            json!({"content": [{"type": "text", "text": text}], "isError": failed})
        }
        other => return Some(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": format!("no method {other:?}")}})),
    };
    Some(json!({"jsonrpc": "2.0", "id": id, "result": result}))
}

pub fn serve(call: &dyn Fn(&str, &Value) -> Result<String, String>) -> Result<(), String> {
    let mut out = std::io::stdout().lock();
    for line in std::io::stdin().lock().lines() {
        let line = line.map_err(|e| e.to_string())?;
        if line.trim().is_empty() { continue; }
        if let Some(v) = answer(&line, call) {
            writeln!(out, "{v}").and_then(|_| out.flush()).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}
