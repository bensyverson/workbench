//! `wb bench play`'s answers: one snapshot of the run (hash, `text`, outputs, emitted records) as
//! rows or JSON, and a failure with its remedy.

use crate::{Exit, Output};
use bench_check::Checked;
use bench_eval::json::val_to_json;
use wb_base::{Value, canonical};
use wb_run::{Clock, PortKind, Run, RunError, hex};

pub(super) fn clock_text(c: Clock) -> String {
    match c {
        Clock::Tick(p) => format!("tick {}s", p.text()),
        Clock::Frame => "frame".to_string(),
        Clock::Demand => "demand".to_string(),
        Clock::Audio { rate, block } => format!("audio {block} samples at {rate} Hz"),
    }
}

/// What the Program takes, so a refused input can say what to send.
pub(super) fn inputs_line(run: &Run) -> String {
    let (mut events, mut values) = (Vec::new(), Vec::new());
    for p in run.ports() {
        match &p.kind {
            PortKind::EventIn { cases: Some(cases), .. } => events.extend(cases.iter().cloned()),
            PortKind::EventIn { .. } | PortKind::EventLast { .. } => events.push(p.name.clone()),
            PortKind::Value { .. } => values.push(p.name.clone()),
            PortKind::EventEach { names, .. } => events.extend(names.iter().map(|n| format!("{}.{n}", p.name))),
            PortKind::ValueEach { names, .. } => values.extend(names.iter().map(|n| format!("{}.{n}", p.name))),
            _ => {}
        }
    }
    let params: Vec<String> = run.params().iter().map(|p| p.name.clone()).collect();
    let list = |kind: &str, v: &[String]| (!v.is_empty()).then(|| format!("{kind}: {}", v.join(", ")));
    let parts: Vec<String> = [list("event", &events), list("value", &values), list("param", &params)]
        .into_iter()
        .flatten()
        .collect();
    if parts.is_empty() {
        "The Program takes no inputs.".to_string()
    } else {
        format!("The Program's inputs are (kind: name) {}.", parts.join("; "))
    }
}

/// What one instant (or `init`) left: the hash, the `text` hook, the value outputs and what the
/// event outputs sent at it.
pub(super) struct Snapshot {
    pub(super) hash: String,
    pub(super) text: String,
    pub(super) outputs: Vec<(String, Value)>,
    pub(super) emitted: Vec<(String, Value)>,
}

pub(super) fn snapshot(
    run: &mut Run,
    ck: &Checked,
    hash: &[u8; 32],
    emitted_from: usize,
) -> Result<Snapshot, RunError> {
    let text = run.text()?;
    let names: Vec<String> = run.outputs().into_iter().map(|(n, _)| n).collect();
    let outputs = names
        .into_iter()
        .filter_map(|n| run.output_json(&n).map(|v| (n, v)))
        .collect();
    let emitted = run.emitted()[emitted_from..]
        .iter()
        .map(|e| {
            let item = run.ports().iter().find(|p| p.name == e.port).map(|p| p.item);
            let v = item
                .and_then(|ty| val_to_json(ck, ty, &e.record).ok())
                .unwrap_or(Value::Null);
            (e.port.clone(), v)
        })
        .collect();
    Ok(Snapshot {
        hash: hex(hash),
        text,
        outputs,
        emitted,
    })
}

pub(super) fn snapshot_json(s: &Snapshot) -> Vec<(&'static str, Value)> {
    let pairs = |v: &[(String, Value)]| Value::object(v.iter().map(|(n, x)| (n.as_str(), x.clone())));
    vec![
        ("hash", Value::string(s.hash.clone())),
        ("text", Value::string(s.text.clone())),
        ("outputs", pairs(&s.outputs)),
        (
            "emitted",
            Value::Array(
                s.emitted
                    .iter()
                    .map(|(p, r)| Value::object([("port", Value::string(p.clone())), ("record", r.clone())]))
                    .collect(),
            ),
        ),
    ]
}

pub(super) fn snapshot_rows(s: &Snapshot) -> String {
    let mut out = String::new();
    if !s.text.is_empty() {
        out.push_str("  text\n");
        for l in s.text.lines() {
            out.push_str(&format!("    {l}\n"));
        }
    }
    for (n, v) in &s.outputs {
        out.push_str(&format!("  out {n} = {}\n", canonical(v)));
    }
    for (p, r) in &s.emitted {
        out.push_str(&format!("  emit {p} {}\n", canonical(r)));
    }
    out
}

pub(super) fn error_json(e: &RunError, extra: Option<(&'static str, Value)>) -> Value {
    let mut f = vec![
        ("code", Value::string(e.code)),
        ("message", Value::string(e.message.clone())),
        ("T", e.t.map_or(Value::Null, |t| Value::string(t.text()))),
    ];
    f.extend(extra);
    Value::object(f)
}

pub(super) fn at(e: &RunError) -> String {
    e.t.map_or(String::new(), |t| format!(" at {}", t.text()))
}

/// A run that could not go on: the text for stderr (with what to do next) or the JSON document.
pub(super) fn failure(
    json: bool,
    e: &RunError,
    remedy: &str,
    extra: Option<(&'static str, Value)>,
    exit: Exit,
) -> Output {
    if json {
        let doc = Value::object([("ok", Value::Bool(false)), ("error", error_json(e, extra))]);
        return Output {
            stdout: canonical(&doc) + "\n",
            stderr: String::new(),
            exit,
        };
    }
    Output::fail(exit, format!("{}{}: {}. {remedy}\n", e.code, at(e), e.message))
}
