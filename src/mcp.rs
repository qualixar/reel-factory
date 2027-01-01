//! `reel mcp`: the editor as MCP tools over stdin and stdout, for any app that speaks MCP.
use serde_json::{json, Value};
use std::io::{BufRead, Write};

const VERSIONS: &[&str] = &["2025-06-18", "2025-03-26", "2024-11-05"];

fn tool(name: &str, about: &str, fields: Value, needed: &[&str], reads: bool) -> Value {
    json!({"name": name, "description": about, "inputSchema": {"type": "object", "properties": fields, "required": needed, "additionalProperties": false}, "annotations": {"readOnlyHint": reads, "destructiveHint": false, "openWorldHint": false}})
}

pub fn tools() -> Value {
    // Every word here is paid for in each chat of an agent that loads all tools at once, so it stays short. The guide has the rest.
    let text = json!({"type": "string"});
    json!([
        tool("guide", "How to edit here, and the person's own rules. Read first.", json!({}), &[], true),
        tool("start", "Make a reel from a clip, or open the one of that name.", json!({"name": text, "clip": {"type": "string", "description": "file path"}, "fps": {"type": "integer"}}), &["name"], false),
        tool("state", "Sources and every clip on the timeline.", json!({}), &[], true),
        tool("words", "What a source says, with times.", json!({"source": text}), &["source"], true),
        tool("effects", "Find effects, blocks and sounds.", json!({"search": text}), &[], true),
        tool("edit", "Send edits from the guide. All land or none.", json!({"edits": {"type": "array", "items": {"type": "object"}}, "as": {"type": "string", "description": "agent:role"}}), &["edits", "as"], false),
        tool("say", "Tell the person what you are doing.", json!({"text": text, "as": text}), &["text", "as"], false),
        tool("wait", "Wait for the person's next note, or for a track to fill.", json!({"after": {"type": "integer"}, "track": {"type": "string", "enum": ["video", "graphics", "captions", "sound", "music"]}, "seconds": {"type": "integer", "minimum": 1, "maximum": 600}}), &[], true),
        tool("render", "Make the MP4.", json!({"quality": {"type": "string", "enum": ["draft", "standard", "high"]}}), &[], false),
    ])
}

/// What a tool call becomes: the same commands the `reel` program takes.
#[derive(Debug, PartialEq)]
pub enum Act {
    Guide,
    /// name, clip, frames a second
    Start(String, Option<String>, Option<u64>),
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
        "start" => Act::Start(need("name")?.into(), a["clip"].as_str().filter(|c| !c.is_empty()).map(String::from), a["fps"].as_u64()),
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
