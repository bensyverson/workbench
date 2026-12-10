//! A block or a batch as text or JSON (the wb run design, section 5, with the rulings' `--json` and cascaded status):
//! both forms are made from the same typed rows.

use super::print::number;
use super::{Batch, Block, Row, Status};
use wb_base::{Value, canonical};

/// A row as text: two spaces, its kind, then what it says.
fn row_text(r: &Row) -> String {
    match r {
        Row::At(t) => format!("@ {}", number(*t)),
        Row::Text { part, line } => format!("  text {part}  {line}"),
        Row::View { pane, line } => format!("  view {pane}  {line}"),
        Row::Pane { pane, line } => format!("  pane {pane}  {line}"),
        Row::Diag(l) => format!("  diag {l}"),
        Row::Name { kind, line, about } if about.is_empty() => format!("  {} {line}", kind.word()),
        Row::Name { kind, line, about } => format!("  {} {line}  # {about}", kind.word()),
        Row::File { path, bytes } => format!("  wrote {path} ({} bytes)", bytes.len()),
        Row::Changed { pane, count } => format!("  view {pane}  {count} nodes changed"),
        Row::Edit { file, line, old, new } => format!("  edit {file}:{line}  {old}  ->  {new}"),
        Row::Read { subject, value } => format!("  read {subject}  {value}"),
        Row::Note(n) => format!("  note {n}"),
        Row::Audio(a) => format!("  audio {}", a.text()),
        Row::Layout(l) => format!("  layout {l}"),
        Row::Warn(w) => format!("  warn {w}"),
        Row::Wall(at) => format!("  wall {at}"),
        Row::Store { field, value } => format!("  store {field} = {value}"),
        Row::Effect { port, request } => format!("  effect {port} {request}"),
        Row::Input { port, value } => format!("  input {port} {value}"),
    }
}

fn row_json(r: &Row) -> Value {
    let o = |kind: &str, fields: Vec<(&str, Value)>| {
        let mut all = vec![("kind", Value::string(kind))];
        all.extend(fields);
        Value::object(all)
    };
    let s = |x: &str| Value::string(x);
    match r {
        Row::At(t) => o("at", vec![("t", Value::Number(*t))]),
        Row::Text { part, line } => o("text", vec![("part", s(part)), ("line", s(line))]),
        Row::View { pane, line } => o("view", vec![("pane", s(pane)), ("line", s(line))]),
        Row::Pane { pane, line } => o("pane", vec![("pane", s(pane)), ("line", s(line))]),
        Row::Diag(l) => o("diag", vec![("line", s(l))]),
        Row::Name { kind, line, about } => o(
            "name",
            vec![("of", s(kind.word())), ("line", s(line)), ("about", s(about))],
        ),
        Row::File { path, bytes } => o(
            "file",
            vec![("path", s(path)), ("bytes", Value::Number(bytes.len() as f64))],
        ),
        Row::Changed { pane, count } => o(
            "changed",
            vec![("pane", s(pane)), ("count", Value::Number(*count as f64))],
        ),
        Row::Edit { file, line, old, new } => o(
            "edit",
            vec![
                ("file", s(file)),
                ("line", Value::Number(*line as f64)),
                ("old", s(old)),
                ("new", s(new)),
            ],
        ),
        Row::Read { subject, value } => o("read", vec![("subject", s(subject)), ("value", s(value))]),
        Row::Note(n) => o("note", vec![("text", s(n))]),
        Row::Wall(at) => o("wall", vec![("at", s(at))]),
        Row::Store { field, value } => o("store", vec![("field", s(field)), ("value", s(value))]),
        Row::Effect { port, request } => o("effect", vec![("port", s(port)), ("request", s(request))]),
        Row::Input { port, value } => o("input", vec![("port", s(port)), ("value", s(value))]),
        Row::Audio(a) => {
            let mut f = vec![
                ("samples", Value::Number(a.samples as f64)),
                ("peak_db", Value::Number(a.peak_db)),
                ("rms_db", Value::Number(a.rms_db)),
            ];
            if let Some(p) = &a.pitch {
                f.push(("hz", Value::Number(p.hz)));
                f.push(("note", s(&p.note)));
                f.push(("cents", Value::Number(p.cents)));
            }
            o("audio", f)
        }
        Row::Layout(l) => o("layout", vec![("line", s(l))]),
        Row::Warn(w) => o("warn", vec![("text", s(w))]),
    }
}

/// A block as text: the command after `> `, its rows, and how it ended.
pub fn block_text(b: &Block) -> String {
    let mut out = format!("> {}\n", b.command);
    for r in &b.rows {
        out.push_str(&row_text(r));
        out.push('\n');
    }
    match &b.status {
        Status::Ok => out.push_str("ok\n"),
        Status::Note(n) => out.push_str(&format!("note: {n}\n")),
        Status::Error { code, message, tip } => {
            out.push_str(&format!("error {code}: {message}\n"));
            if !tip.is_empty() {
                out.push_str(&format!("  tip: {tip}\n"));
            }
        }
        Status::Cascaded { line } => out.push_str(&format!("cascaded: not run (line {line} failed)\n")),
    }
    out
}

/// A block as one JSON object on one line: its command, line, rows, status, and its note or error.
pub fn block_json(b: &Block) -> String {
    let (status, extra): (&str, Option<(&str, Value)>) = match &b.status {
        Status::Ok => ("ok", None),
        Status::Note(n) => ("note", Some(("note", Value::string(n.clone())))),
        Status::Error { code, message, tip } => (
            "error",
            Some((
                "error",
                Value::object([
                    ("code", Value::string(code.clone())),
                    ("message", Value::string(message.clone())),
                    ("tip", Value::string(tip.clone())),
                ]),
            )),
        ),
        Status::Cascaded { line } => ("cascaded", Some(("after", Value::Number(*line as f64)))),
    };
    let mut fields = vec![
        ("command", Value::string(b.command.clone())),
        ("line", b.line.map_or(Value::Null, |n| Value::Number(n as f64))),
        ("rows", Value::Array(b.rows.iter().map(row_json).collect())),
        ("status", Value::string(status)),
    ];
    fields.extend(extra);
    canonical(&Value::object(fields))
}

/// A batch as text: every block, then the summary line.
pub fn batch_text(b: &Batch) -> String {
    let mut out: String = b.blocks.iter().map(block_text).collect();
    let (ok, failed, cascaded) = b.counts();
    out.push_str(&format!("{ok} ok, {failed} failed, {cascaded} cascaded\n"));
    out
}

/// A batch as JSON lines: an object per block, then the summary object.
pub fn batch_json(b: &Batch) -> String {
    let mut out = String::new();
    for bl in &b.blocks {
        out.push_str(&block_json(bl));
        out.push('\n');
    }
    let (ok, failed, cascaded) = b.counts();
    out.push_str(&canonical(&Value::object([
        ("ok", Value::Number(ok as f64)),
        ("failed", Value::Number(failed as f64)),
        ("cascaded", Value::Number(cascaded as f64)),
    ])));
    out.push('\n');
    out
}
