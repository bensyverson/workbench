//! What the page shows, as rows (`print`, `diagnostics`, `names`), and a block or a batch as text or JSON (the wb run
//! design, section 5, with the rulings' `--json` and cascaded status): both forms are made from the same typed rows.

use super::codes::{DIAGNOSTIC_ERROR, NO_RUN, UNRESOLVED};
use super::host::Host;
use super::{Batch, Block, NameKind, Row, Status};
use crate::live_bench::PaneShows;
use crate::page;
use wb_base::{Severity, Value, canonical};
use wb_ui::dom::{DomNode, Kind};

/// The panes the kit draws in every page, by the name `print pane=` and `show pane=` take, and their hosts.
pub(crate) const FIXED: &[(&str, u32)] = &[
    ("editor", page::EDITOR_HOST),
    ("run", page::RUN_HOST),
    ("diagnostics", page::DIAG_HOST),
    ("timeline", page::TIMELINE_HOST),
    ("debugger", page::DEBUGGER_HOST),
];

/// What one view pane of the run shows, for `print` and `names`.
enum Shown<'a> {
    /// Rendered trees (a view, a panel, a stack's layers).
    Trees(Vec<&'a DomNode>),
    /// A part's `text` hook (a workbench's text pane), or every part's (`.text`).
    Text(Option<&'a str>),
    /// What the kit drew as rows (the params form, `.controls`, `.state`): read from the mirror.
    Drawn,
}

/// The run's view panes, in the page's order: each one's name, its host and what it shows.
fn panes(host: &Host) -> Vec<(String, u32, Shown<'_>)> {
    if let Some(live) = host.run.live() {
        return live
            .views()
            .iter()
            .enumerate()
            .map(|(i, v)| {
                let shown = match live.view_dom(i) {
                    Some(d) => Shown::Trees(vec![d]),
                    None => Shown::Drawn,
                };
                (v.name.clone(), page::view_host(i), shown)
            })
            .collect();
    }
    if let Some(bench) = host.run.bench() {
        return bench
            .views()
            .iter()
            .enumerate()
            .map(|(i, name)| {
                let shown = match bench.pane_shows(i) {
                    Some(PaneShows::Layers(ls)) => Shown::Trees(ls.into_iter().filter_map(|(_, _, d)| d).collect()),
                    Some(PaneShows::Part(p)) => Shown::Text(Some(p)),
                    Some(PaneShows::Texts) => Shown::Text(None),
                    _ => Shown::Drawn,
                };
                (name.clone(), page::view_host(i), shown)
            })
            .collect();
    }
    Vec::new()
}

/// The run's view panes by name, and the host each is drawn in.
pub(crate) fn view_hosts(host: &Host) -> Vec<(String, u32)> {
    panes(host).into_iter().map(|(n, id, _)| (n, id)).collect()
}

/// The `text` rows of `part` (a single Program's part is its open `let`), or of every part when `None`.
pub(crate) fn text_rows(host: &mut Host, part: Option<&str>, rows: &mut Vec<Row>) -> Result<(), Status> {
    let parts: Vec<String> = match (host.run.live(), host.run.bench()) {
        (Some(l), _) => vec![l.program().to_owned()],
        (None, Some(b)) => match part {
            Some(p) => vec![p.to_owned()],
            None => b.part_names().to_vec(),
        },
        (None, None) => Vec::new(),
    };
    for p in parts {
        let text = match host.run.live_mut() {
            Some(l) => l.text_hook(),
            None => host
                .run
                .bench_mut()
                .map_or_else(|| Err("no run".into()), |b| b.text_hook(&p)),
        };
        match text {
            Ok(t) => rows.extend(t.lines().map(|l| Row::Text {
                part: p.clone(),
                line: l.to_owned(),
            })),
            Err(why) => {
                return Err(Status::error(
                    NO_RUN,
                    format!("part `{p}`'s text hook could not be read: {why}"),
                    "run `diagnostics` to see the run's stop",
                ));
            }
        }
    }
    Ok(())
}

/// `print [pane=<p>]`: the text hooks and every view pane, or the one pane named.
pub(crate) fn print(host: &mut Host, pane: Option<&str>, rows: &mut Vec<Row>) -> Status {
    let has_run = host.run.live().is_some() || host.run.bench().is_some();
    let Some(name) = pane else {
        if has_run && let Err(e) = text_rows(host, None, rows) {
            return e;
        }
        let mut out = Vec::new();
        for (name, id, shown) in panes(host) {
            match shown {
                Shown::Trees(trees) => view_rows(&name, &trees, &mut out),
                // the text panes said their parts' text above
                Shown::Text(_) => {}
                Shown::Drawn => out.extend(mirror_rows(host, &name, id)),
            }
        }
        rows.extend(out);
        return Status::Ok;
    };
    let program = host.run.live().map(|l| l.program().to_owned());
    if program.as_deref() == Some(name)
        || host
            .run
            .bench()
            .is_some_and(|b| b.part_names().iter().any(|p| p == name))
    {
        return match text_rows(host, Some(name), rows) {
            Ok(()) => Status::Ok,
            Err(e) => e,
        };
    }
    let mut out = Vec::new();
    let mut found = false;
    let mut text_of: Option<Option<String>> = None;
    for (n, id, shown) in panes(host) {
        if n != name {
            continue;
        }
        found = true;
        match shown {
            Shown::Trees(trees) => view_rows(&n, &trees, &mut out),
            Shown::Text(p) => text_of = Some(p.map(str::to_owned)),
            Shown::Drawn => out.extend(mirror_rows(host, &n, id)),
        }
    }
    if let Some(part) = text_of {
        return match text_rows(host, part.as_deref(), rows) {
            Ok(()) => Status::Ok,
            Err(e) => e,
        };
    }
    if !found && let Some((n, id)) = FIXED.iter().find(|(n, _)| *n == name) {
        out.extend(mirror_rows(host, n, *id));
        found = true;
    }
    if !found {
        let mut known: Vec<String> = panes(host).into_iter().map(|(n, _, _)| n).collect();
        known.extend(FIXED.iter().map(|(n, _)| (*n).to_owned()));
        return Status::error(
            UNRESOLVED,
            format!("no pane `{name}`"),
            format!("the panes are {}; `names` lists them", known.join(", ")),
        );
    }
    rows.extend(out);
    Status::Ok
}

fn view_rows(pane: &str, trees: &[&DomNode], out: &mut Vec<Row>) {
    for t in trees {
        out.extend(wb_commands::view_rows(t).into_iter().map(|line| Row::View {
            pane: pane.to_owned(),
            line,
        }));
    }
}

fn mirror_rows(host: &Host, pane: &str, id: u32) -> Vec<Row> {
    host.mirror
        .lines(id)
        .into_iter()
        .map(|line| Row::Pane {
            pane: pane.to_owned(),
            line,
        })
        .collect()
}

/// `diagnostics`: the page's Diagnostics rows exactly, as it prints them to the console; an error row fails the command.
pub(crate) fn diagnostics(host: &mut Host, rows: &mut Vec<Row>) -> Status {
    let list = host.editor.diagnostics();
    rows.extend(list.iter().map(|e| Row::Diag(e.console_line())));
    let errors = list.iter().filter(|e| e.severity == Severity::Error).count();
    if errors == 0 {
        return Status::Ok;
    }
    Status::error(
        DIAGNOSTIC_ERROR,
        format!(
            "the Diagnostics list has {errors} error{}",
            if errors == 1 { "" } else { "s" }
        ),
        "fix each error row above; `wb help <code>` explains a code",
    )
}

/// `names`: everything a command can name, as a line ready to run.
pub(crate) fn names(host: &mut Host, rows: &mut Vec<Row>) -> Status {
    let mut name = |kind: NameKind, line: String, about: String| rows.push(Row::Name { kind, line, about });
    for (n, _, _) in panes(host) {
        name(NameKind::Pane, format!("show pane={}", quoted(&n)), String::new());
    }
    for (n, _) in FIXED {
        name(NameKind::Pane, format!("show pane={n}"), String::new());
    }
    if let Some(l) = host.run.live() {
        name(
            NameKind::Program,
            format!("open name={}", quoted(l.program())),
            "open now".into(),
        );
    }
    let (controls, sliders) = match (host.run.live(), host.run.bench()) {
        (Some(l), _) => (l.controls().to_vec(), l.sliders()),
        (None, Some(b)) => (b.controls().to_vec(), b.sliders()),
        (None, None) => (Vec::new(), Vec::new()),
    };
    for c in &controls {
        name(
            NameKind::Control,
            format!("control name={}", quoted(&c.name)),
            c.kind.name().to_owned(),
        );
    }
    for s in &sliders {
        name(
            NameKind::Param,
            // no value: the range's low end is not where the param stands, and a param may have no range
            format!("set param={} value=<number>", quoted(&s.name)),
            format!(
                "{}{}",
                s.range.map_or_else(
                    || "range unknown".to_owned(),
                    |(lo, hi)| format!("{}...{}", number(lo), number(hi))
                ),
                if s.int { " whole" } else { "" }
            ),
        );
    }
    let actions = match host.run.live_mut() {
        Some(l) => l.actions(),
        None => host.run.bench_mut().map(|b| b.actions()).unwrap_or_default(),
    };
    for a in actions {
        let n = if a.part.is_empty() {
            a.name
        } else {
            format!("{}.{}", a.part, a.name)
        };
        name(NameKind::Action, format!("action name={}", quoted(&n)), a.label);
    }
    for (pane, _, shown) in panes(host) {
        if let Shown::Trees(trees) = shown {
            for t in trees {
                elements(t, &pane, &mut |line, about| {
                    rows.push(Row::Name {
                        kind: NameKind::Element,
                        line,
                        about,
                    })
                });
            }
        }
    }
    Status::Ok
}

/// Every element of a view's tree that takes a gesture: addressed by its key path, an unkeyed one by its place among its
/// siblings, with its landed point when its attributes give one and its label.
fn elements(root: &DomNode, view: &str, out: &mut dyn FnMut(String, String)) {
    fn walk(n: &DomNode, path: &str, out: &mut dyn FnMut(String, String)) {
        let mut place = 0;
        for k in &n.kids {
            if k.tag().is_none() {
                continue;
            }
            let seg = k.key.clone().unwrap_or_else(|| place.to_string());
            place += 1;
            let p = format!("{path}/{seg}");
            if k.holds.is_none()
                && let Some(g) = &k.gestures
            {
                let verb = if g.drag.is_some() { "drag" } else { "press" };
                let el = format!("el={}", quoted(&p));
                let line = match verb {
                    "drag" => format!("drag {el} by=0,0"),
                    _ => format!("press {el}"),
                };
                let mut about = Vec::new();
                if let Some(at) = landed(k) {
                    about.push(format!("at {at}"));
                }
                if let Some(l) = label(k) {
                    about.push(format!("label {}", quote_always(&l)));
                }
                out(line, about.join(" "));
            }
            walk(k, &p, out);
        }
    }
    walk(root, view, out);
}

/// Where an element landed, from the attributes its landing wrote: an SVG shape's center, or a box's left and top.
fn landed(n: &DomNode) -> Option<String> {
    let num = |k: &str| {
        n.attrs
            .get(k)
            .and_then(|v| v.trim_end_matches("px").parse::<f64>().ok())
    };
    if let (Some(x), Some(y)) = (num("cx"), num("cy")) {
        return Some(format!("{},{}", number(x), number(y)));
    }
    if let (Some(x), Some(y)) = (num("x"), num("y")) {
        let (w, h) = (num("width").unwrap_or(0.0), num("height").unwrap_or(0.0));
        return Some(format!("{},{}", number(x + w / 2.0), number(y + h / 2.0)));
    }
    let style = n.attrs.get("style")?;
    let read = |k: &str| {
        style.split(';').find_map(|d| {
            let (name, v) = d.split_once(':')?;
            (name.trim() == k).then(|| v.trim().trim_end_matches("px").parse::<f64>().ok())?
        })
    };
    Some(format!("{},{}", number(read("left")?), number(read("top")?)))
}

/// What a person reads on an element: its own text, else its `aria-label` or `title`.
fn label(n: &DomNode) -> Option<String> {
    fn text(n: &DomNode, out: &mut String) {
        match &n.kind {
            Kind::Text(t) => out.push_str(t),
            Kind::Element { .. } => n.kids.iter().for_each(|k| text(k, out)),
        }
    }
    let mut t = String::new();
    text(n, &mut t);
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    if !t.is_empty() {
        return Some(t);
    }
    n.attrs.get("aria-label").or_else(|| n.attrs.get("title")).cloned()
}

/// A value as a line writes it: bare, or quoted when it holds a space, `=`, a quote or a backslash.
fn quoted(v: &str) -> String {
    if !v.is_empty() && !v.contains([' ', '=', '"', '\\', '#']) {
        return v.to_owned();
    }
    quote_always(v)
}

fn quote_always(v: &str) -> String {
    format!("\"{}\"", v.replace('\\', "\\\\").replace('"', "\\\""))
}

/// A number as a person writes it: no trailing zeros.
fn number(x: f64) -> String {
    let s = format!("{x:.6}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.into() }
}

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
        Row::Note(n) => format!("  note {n}"),
        Row::Audio(a) => format!("  audio {}", a.text()),
        Row::Layout(l) => format!("  layout {l}"),
        Row::Warn(w) => format!("  warn {w}"),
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
        Row::Note(n) => o("note", vec![("text", s(n))]),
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
