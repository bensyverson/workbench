//! `wb show`: a composed workbench as rows (parts, ports, wires with their plan, params, edges,
//! frames, the clock) or, with `--json`, the composed record's own JSON.

use crate::bench::plural;
use crate::help;
use crate::wb_args::{Verb, parse};
use crate::wb_file::{Pick, compose_file, file_warnings, finding_rows, load, refused};
use crate::{Host, Output};
use wb_run::composed::{Composed, ParamWireRec, PartRec, PortRec, WireRec};

fn numbers(xs: &[f64]) -> String {
    let items: Vec<String> = xs
        .iter()
        .map(|x| wb_base::canonical(&wb_base::Value::Number(*x)))
        .collect();
    format!("[{}]", items.join(", "))
}

fn port_row(part: &PartRec, p: &PortRec) -> String {
    let mut s = format!(
        "  {} {}.{}.{}  {}  {}",
        p.direction, part.name, p.direction, p.name, p.kind, p.ty
    );
    if let Some(n) = p.max {
        s.push_str(&format!("  {} {n}", if p.last { "last" } else { "max" }));
    }
    if !p.names.is_empty() {
        s.push_str(&format!("  names {}", p.names.join(", ")));
    }
    if p.required {
        s.push_str("  required");
    }
    s.push('\n');
    s
}

fn wire_rows(w: &WireRec) -> String {
    let mut s = format!("wire {} -> {}  {}", w.from, w.to, w.kind);
    if w.delay {
        s.push_str("  delay");
    }
    if let Some(o) = &w.overflow {
        s.push_str(&format!("  overflow {o}"));
    }
    s.push_str(&format!("\n  types {} -> {}\n", w.from_type, w.to_type));
    for (from, to) in &w.renames {
        s.push_str(&format!("  rename {from} -> {to}\n"));
    }
    for set in &w.sets {
        s.push_str(&format!("  set {} = {}\n", set.field, set.text));
    }
    for c in &w.conversions {
        s.push_str(&format!("  convert {}\n", c.text));
    }
    if let Some(q) = &w.queue {
        s.push_str(&format!(
            "  queue bound {}, the consumer takes {} a step, {} between its steps\n",
            q.bound,
            q.max,
            plural(q.steps, "producer step")
        ));
    }
    s
}

fn param_wire_row(w: &ParamWireRec) -> String {
    format!("paramwire {} -> {}\n", w.from, w.param)
}

/// The record as rows.
pub(crate) fn rows(r: &Composed) -> String {
    let mut s = format!("workbench {}  clock {}\n", r.workbench, r.clock);
    for p in &r.parts {
        s.push_str(&format!("part {}  {}  clock {}\n", p.name, p.package, p.clock));
        for port in &p.ports {
            s.push_str(&port_row(p, port));
        }
        if !p.frames.is_empty() {
            s.push_str(&format!("  frames {}\n", p.frames.join(", ")));
        }
    }
    for w in &r.wires {
        s.push_str(&wire_rows(w));
    }
    for w in &r.param_wires {
        s.push_str(&param_wire_row(w));
    }
    for p in &r.params {
        s.push_str(&format!(
            "param {}  {}  read by {}\n",
            p.name,
            p.kind,
            p.read_by.join(", ")
        ));
    }
    for e in &r.edges {
        s.push_str(&format!(
            "edge {} -> {}  scale {}  offset {}\n",
            e.from,
            e.to,
            numbers(&e.scale),
            numbers(&e.offset)
        ));
    }
    s.push_str(&format!("order {}\n", r.order.join(", ")));
    s.push_str(&format!(
        "{}, {}, {}, {}\n",
        plural(r.parts.len(), "part"),
        plural(r.wires.len() + r.param_wires.len(), "wire"),
        plural(r.params.len(), "param"),
        plural(r.edges.len(), "edge"),
    ));
    s
}

pub(crate) fn show_verb(args: &[&str], host: &dyn Host) -> Output {
    let a = match parse(Verb::Show, args) {
        Ok(a) => a,
        Err(o) => return o,
    };
    if a.help {
        return Output::ok(help::WB_SHOW_HELP);
    }
    let file = a.file.unwrap_or_default();
    let loaded = match load(Verb::Show, file, a.json, host) {
        Ok(l) => l,
        Err(o) => return o,
    };
    let composed = match compose_file(Verb::Show, file, &loaded, Pick::One(a.workbench), a.json, host) {
        Ok(c) => c,
        Err(o) => return o,
    };
    let (name, composition) = composed.workbenches.first().expect("one workbench picked");
    let Some(record) = &composition.record else {
        return refused(Verb::Show, file, name, &loaded, &composed, host);
    };
    if a.json {
        return Output::ok(record.to_text());
    }
    // A warning is a finding worth seeing, ahead of the rows it is about.
    let (findings, _, _) = finding_rows(
        &loaded.checked,
        host,
        &loaded.text,
        composition,
        &composed.warnings,
        &file_warnings(&loaded.checked),
    );
    let links = crate::book_check::link_rows(file, &loaded.checked, host);
    Output::ok(format!("{findings}{}{links}", rows(record)))
}
