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
    /// `None` where the run kept no hash at the step (`--hash-every`).
    pub(super) hash: Option<String>,
    pub(super) text: String,
    pub(super) outputs: Vec<(String, Value)>,
    pub(super) emitted: Vec<(String, Value)>,
    /// What has no JSON form and so is in neither list above: `out <name>: <why>`, `emit <port>: <why>`.
    pub(super) unshown: Vec<String>,
}

/// What `read_outputs` read, for a [`Snapshot`].
pub(super) struct Outputs {
    pub(super) outputs: Vec<(String, Value)>,
    pub(super) emitted: Vec<(String, Value)>,
    pub(super) unshown: Vec<String>,
}

/// A run's value outputs, and the records its event outputs sent from the `emitted_from`th on, as JSON; what does not
/// convert is named in the third list, never dropped or turned into a `null`.
pub(super) fn read_outputs(run: &Run, ck: &Checked, emitted_from: usize) -> Outputs {
    let (mut outputs, mut unshown) = (Vec::new(), Vec::new());
    for (n, _) in run.outputs() {
        match run.output_value(&n) {
            Ok(v) => outputs.push((n, v)),
            Err(why) => unshown.push(format!("out {n}: {why}")),
        }
    }
    let mut emitted = Vec::new();
    let sent = run.emitted();
    for e in &sent[emitted_from.min(sent.len())..] {
        let item = run.ports().iter().find(|p| p.name == e.port).map(|p| p.item);
        match item.map_or_else(|| Err("no such port".to_string()), |ty| val_to_json(ck, ty, &e.record)) {
            Ok(v) => emitted.push((e.port.clone(), v)),
            Err(why) => unshown.push(format!("emit {}: {why}", e.port)),
        }
    }
    Outputs {
        outputs,
        emitted,
        unshown,
    }
}

pub(super) fn snapshot(
    run: &mut Run,
    ck: &Checked,
    hash: Option<&[u8; 32]>,
    emitted_from: usize,
) -> Result<Snapshot, RunError> {
    let text = run.text()?;
    let read = read_outputs(run, ck, emitted_from);
    Ok(Snapshot {
        hash: hash.map(hex),
        text,
        outputs: read.outputs,
        emitted: read.emitted,
        unshown: read.unshown,
    })
}

pub(super) fn snapshot_json(s: &Snapshot) -> Vec<(&'static str, Value)> {
    let pairs = |v: &[(String, Value)]| Value::object(v.iter().map(|(n, x)| (n.as_str(), x.clone())));
    let mut fields = vec![
        ("hash", s.hash.clone().map_or(Value::Null, Value::string)),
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
    ];
    if !s.unshown.is_empty() {
        fields.push((
            "unshown",
            Value::Array(s.unshown.iter().cloned().map(Value::string).collect()),
        ));
    }
    fields
}

/// A snapshot's hash as a row shows it.
pub(super) fn hash_text(s: &Snapshot) -> &str {
    s.hash.as_deref().unwrap_or("-")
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
    for u in &s.unshown {
        let (what, why) = u.split_once(": ").unwrap_or((u, ""));
        out.push_str(&format!("  {what} is not shown: {why}\n"));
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

/// The event outputs of `run` that pushed a request, each shown with `prefix` before its name.
pub(crate) fn pushed_requests(run: &Run, prefix: &str) -> Vec<(String, &'static str)> {
    let mut ports = run.request_ports();
    ports.retain(|(port, _)| run.emitted().iter().any(|e| &e.port == port));
    ports.into_iter().map(|(p, r)| (format!("{prefix}{p}"), r)).collect()
}

/// The row that says a play performed none of the requests `pushed` (`[host.headless]`), empty when there is none.
pub(crate) fn unperformed_note(file: &str, pushed: &[(String, &'static str)]) -> String {
    let mut kinds: Vec<&str> = pushed.iter().map(|(_, r)| *r).collect();
    kinds.sort_unstable();
    kinds.dedup();
    if kinds.is_empty() {
        return String::new();
    }
    let each: Vec<String> = kinds
        .iter()
        .map(|kind| {
            let ports: Vec<String> = pushed
                .iter()
                .filter(|(_, r)| r == kind)
                .map(|(p, _)| format!("`{p}`"))
                .collect();
            format!("`{kind}` on {}", ports.join(", "))
        })
        .collect();
    let called: Vec<&str> = [("Fetch", "a `Fetch`"), ("Ask", "an `Ask`"), ("Invoke", "an `Invoke`")]
        .into_iter()
        .filter(|(kind, _)| kinds.contains(kind))
        .map(|(_, words)| words)
        .collect();
    let simulated = match called.split_last() {
        None => String::new(),
        Some((one, [])) => format!(" ({one} is simulated there)"),
        Some((last, rest)) => format!(" ({} and {last} are simulated there)", rest.join(", ")),
    };
    format!(
        "note: not performed here: {}. `wb run {file}` performs requests{simulated}.\n",
        each.join("; ")
    )
}
