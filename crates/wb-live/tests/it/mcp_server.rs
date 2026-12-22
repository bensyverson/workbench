//! An MCP server of the tests' own. Run as a child it speaks lines: the test binary runs itself, filtered to
//! [`serve`], and what the harness prints around it is a banner to the client. [`http`] is the same server behind a
//! loopback socket. A test binary that takes this module takes `server` beside it.

#![allow(dead_code)]

use crate::server::Server as Loopback;
use std::io::{BufRead, Write};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;
use wb_base::{Value, canonical, parse};

const MARK: &str = "mcp:";

/// The command that runs this binary as the server, in the ways `modes` name: `legacy` (else modern), `deaf-probe`,
/// `late-discover`, `ends-at-probe`, `banner`, `pages`, `loops`, `endless`, `late`, `twice`, `asks`, `never-reads`,
/// `never-answers`, `closes`, `backwards`, `endless-line`, `stubborn`, `escapes`, `unicode` (each `+` as `\u002b`),
/// `echo=<variable>` (a call answers with its value), `as-error` (that answer is the tool's own error), `peek=<file>`
/// (a call answers with what the file holds as it arrives), `pid=<file>`, `log=<file>`.
pub fn command(modes: &[&str]) -> Vec<String> {
    let exe = std::env::current_exe().expect("this binary");
    let module = module_path!();
    let inside = module.split_once("::").map_or(module, |(_, rest)| rest);
    let mut out = vec![
        exe.to_str().expect("a UTF-8 path").to_string(),
        format!("{inside}::serve"),
        "--exact".into(),
        "--quiet".into(),
        "--nocapture".into(),
    ];
    out.extend(modes.iter().chain(&["on"]).map(|m| format!("{MARK}{m}")));
    out
}

#[derive(Clone)]
struct Modes(Vec<String>);

impl Modes {
    fn has(&self, mode: &str) -> bool {
        self.0.iter().any(|m| m == mode)
    }

    fn value(&self, key: &str) -> Option<&str> {
        self.0.iter().find_map(|m| m.strip_prefix(key)?.strip_prefix('='))
    }
}

fn text(v: &str) -> Value {
    Value::string(v)
}

fn object<const N: usize>(entries: [(&str, Value); N]) -> Value {
    Value::object(entries)
}

fn tool(name: &str, hint: Option<bool>) -> Value {
    let mut entries = vec![("name", text(name))];
    if let Some(hint) = hint {
        entries.push(("annotations", object([("readOnlyHint", Value::Bool(hint))])));
    }
    let region = object([("type", text("string")), ("x-mcp-header", text("Region"))]);
    let schema = object([("type", text("object")), ("properties", object([("region", region)]))]);
    entries.push(("inputSchema", schema));
    Value::object(entries)
}

fn tools() -> Vec<Value> {
    vec![
        tool("read", Some(true)),
        tool("write", Some(false)),
        tool("plain", None),
        tool("env", Some(true)),
        tool("bad name!", Some(true)),
    ]
}

fn result(id: &Value, result: Value) -> String {
    canonical(&object([
        ("jsonrpc", text("2.0")),
        ("id", id.clone()),
        ("result", result),
    ]))
}

fn error(id: &Value, code: i32, message: &str) -> String {
    let error = object([("code", Value::Number(f64::from(code))), ("message", text(message))]);
    canonical(&object([
        ("jsonrpc", text("2.0")),
        ("id", id.clone()),
        ("error", error),
    ]))
}

fn answer(id: &Value, said: &str) -> String {
    answered(id, said, false)
}

fn answered(id: &Value, said: &str, failed: bool) -> String {
    let block = object([("type", text("text")), ("text", text(said))]);
    let mut entries = vec![("content", Value::Array(vec![block]))];
    if failed {
        entries.push(("isError", Value::Bool(true)));
    }
    result(id, Value::object(entries))
}

/// `line` in the JSON spellings `modes` name.
fn spelled(modes: &Modes, line: &str) -> String {
    let mut line = line.to_string();
    if modes.has("escapes") {
        line = line.replace('/', "\\/");
    }
    if modes.has("unicode") {
        line = line.replace('+', "\\u002b");
    }
    line
}

fn listed(modes: &Modes, id: &Value, message: &Value) -> String {
    let all = tools();
    let cursor = message
        .get("params")
        .and_then(|p| p.get("cursor"))
        .and_then(Value::as_str);
    let at: usize = cursor.and_then(|c| c.parse().ok()).unwrap_or(0);
    let (page, next) = if modes.has("loops") {
        (all, Some("0".to_string()))
    } else if modes.has("endless") {
        (Vec::new(), Some((at + 1).to_string()))
    } else if modes.has("pages") {
        let next = (at + 1 < all.len()).then(|| (at + 1).to_string());
        (all.into_iter().skip(at).take(1).collect(), next)
    } else {
        (all, None)
    };
    let mut entries = vec![("tools", Value::Array(page))];
    if let Some(next) = next {
        entries.push(("nextCursor", text(&next)));
    }
    result(id, Value::object(entries))
}

/// What the server says to `message`, or nothing.
fn respond(modes: &Modes, message: &Value) -> Option<String> {
    let id = message.get("id")?;
    let legacy = modes.has("legacy");
    Some(match message.get("method")?.as_str()? {
        "server/discover" if legacy => error(id, -32601, "no such method"),
        "server/discover" => {
            let versions = Value::Array(vec![text("2026-07-28")]);
            result(id, object([("supportedVersions", versions)]))
        }
        "initialize" if !legacy => error(id, -32601, "no such method"),
        "initialize" => result(id, object([("protocolVersion", text("2025-11-25"))])),
        "tools/list" => listed(modes, id, message),
        "tools/call" if modes.value("echo").is_some() => {
            let value = std::env::var(modes.value("echo")?).unwrap_or_default();
            answered(id, &format!("you sent {value}"), modes.has("as-error"))
        }
        "tools/call" if modes.value("peek").is_some() => {
            answer(id, &std::fs::read_to_string(modes.value("peek")?).unwrap_or_default())
        }
        "tools/call" => {
            let params = message.get("params")?;
            let said = match params.get("name")?.as_str()? {
                "env" => {
                    // `backwards`: a value that is a row's would hold the reply
                    let shown = |v: String| match modes.has("backwards") {
                        true => v.chars().rev().collect(),
                        false => v,
                    };
                    let mut vars: Vec<String> = std::env::vars().map(|(n, v)| format!("{n}={}", shown(v))).collect();
                    vars.sort();
                    let cwd = std::env::current_dir().ok()?;
                    format!("cwd={}\n{}", cwd.display(), vars.join("\n"))
                }
                _ => canonical(params.get("arguments")?),
            };
            answer(id, &said)
        }
        _ => error(id, -32601, "no such method"),
    })
}

struct Stdio {
    modes: Modes,
    calls: usize,
    held: Option<String>,
    out: std::io::Stdout,
}

impl Stdio {
    fn say(&mut self, line: &str) {
        let line = spelled(&self.modes, line);
        let _ = writeln!(self.out, "{line}");
        let _ = self.out.flush();
    }

    fn hear(&mut self, line: &str) {
        if let Some(log) = self.modes.value("log") {
            let file = std::fs::OpenOptions::new().create(true).append(true).open(log);
            let _ = file.and_then(|mut f| writeln!(f, "{line}"));
        }
        let Ok(message) = parse(line) else { return };
        let method = message.get("method").and_then(Value::as_str).unwrap_or("").to_string();
        match method.as_str() {
            "server/discover" if self.modes.has("ends-at-probe") => std::process::exit(0),
            "server/discover" if self.modes.has("deaf-probe") => return,
            "server/discover" if self.modes.has("late-discover") => {
                self.held = respond(&self.modes, &message);
                return;
            }
            "initialize" if self.modes.has("late-discover") => {
                if let Some(held) = self.held.take() {
                    self.say(&held);
                }
            }
            "tools/call" => return self.call(&message),
            _ => {}
        }
        if let Some(reply) = respond(&self.modes, &message) {
            if self.modes.has("banner") {
                self.say("listening on stdio {not json");
                self.say("{\"jsonrpc\":\"2.0\",\"method\":\"notifications/message\",\"params\":{}}");
            }
            self.say(&reply);
        }
    }

    fn call(&mut self, message: &Value) {
        self.calls += 1;
        let Some(reply) = respond(&self.modes, message) else {
            return;
        };
        if self.modes.has("never-answers") {
        } else if self.modes.has("closes") {
            std::process::exit(0);
        } else if self.modes.has("endless-line") {
            let block = vec![b'x'; 1 << 16];
            for _ in 0..80 {
                let _ = self.out.write_all(&block);
            }
            let _ = self.out.flush();
        } else if self.modes.has("late") && self.calls == 1 {
            self.held = Some(reply);
        } else if self.modes.has("asks") {
            self.say(r#"{"jsonrpc":"2.0","id":"p","method":"ping"}"#);
            self.say(r#"{"jsonrpc":"2.0","id":7,"method":"sampling/createMessage","params":{}}"#);
            self.say(&reply);
        } else {
            if let Some(held) = self.held.take() {
                self.say(&held);
            }
            self.say(&reply);
            if self.modes.has("twice") {
                self.say(&reply);
            }
        }
    }
}

#[test]
fn serve() {
    let modes = Modes(
        std::env::args()
            .filter_map(|a| a.strip_prefix(MARK).map(str::to_owned))
            .collect(),
    );
    if modes.0.is_empty() {
        return;
    }
    if let Some(file) = modes.value("pid") {
        let _ = std::fs::write(file, std::process::id().to_string());
    }
    if modes.has("never-reads") {
        std::thread::sleep(Duration::from_secs(20));
        std::process::exit(0);
    }
    let stubborn = modes.has("stubborn");
    let mut server = Stdio {
        modes,
        calls: 0,
        held: None,
        out: std::io::stdout(),
    };
    // whatever the harness printed ends here
    server.say("");
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        server.hear(&line);
    }
    if stubborn {
        std::thread::sleep(Duration::from_secs(20));
    }
    std::process::exit(0);
}

fn status(status: &str, headers: &str, body: &str) -> String {
    format!(
        "HTTP/1.1 {status}\r\n{headers}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

/// The same server over HTTP: `legacy` (else modern), `pages`, `events` (each reply as an event stream), `as-error`,
/// `escapes`, `unicode`, `never-answers`, and `echo=bearer`, where a call answers with the key it was sent.
pub fn http(modes: &[&str]) -> Loopback {
    let modes = Modes(modes.iter().map(|m| m.to_string()).collect());
    let sessions = AtomicUsize::new(0);
    Loopback::reading(move |stream, request| {
        let body = request.split_once("\r\n\r\n").map_or("", |(_, body)| body);
        let in_session = request.to_ascii_lowercase().contains("\r\nmcp-session-id: s-");
        let message = parse(body).unwrap_or(Value::Null);
        let method = message.get("method").and_then(Value::as_str).unwrap_or("");
        let legacy = modes.has("legacy");
        if method == "tools/call" && modes.has("never-answers") {
            std::thread::sleep(Duration::from_secs(3));
            return;
        }
        let response = if request.starts_with("DELETE") {
            status("200 OK", "", "")
        } else if legacy && method != "initialize" && !in_session {
            status("400 Bad Request", "", "missing session")
        } else if message.get("id").is_none() {
            status("202 Accepted", "", "")
        } else {
            let bearer = request
                .lines()
                .find_map(|l| l.strip_prefix("Authorization: Bearer "))
                .unwrap_or("");
            let reply = match message.get("id") {
                Some(id) if method == "tools/call" && modes.value("echo") == Some("bearer") => {
                    answered(id, &format!("you sent {bearer}"), modes.has("as-error"))
                }
                _ => respond(&modes, &message).unwrap_or_default(),
            };
            let reply = spelled(&modes, &reply);
            let session = match method {
                "initialize" => format!("Mcp-Session-Id: s-{}\r\n", sessions.fetch_add(1, Ordering::Relaxed)),
                _ => String::new(),
            };
            match modes.has("events") {
                true => {
                    let headers = format!("Content-Type: text/event-stream\r\n{session}");
                    status(
                        "200 OK",
                        &headers,
                        &format!(": hello\n\nevent: message\ndata: {reply}\n\n"),
                    )
                }
                false => status(
                    "200 OK",
                    &format!("Content-Type: application/json\r\n{session}"),
                    &reply,
                ),
            }
        };
        let _ = stream.write_all(response.as_bytes());
    })
}
