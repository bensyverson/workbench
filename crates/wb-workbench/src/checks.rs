//! The rules that read a wire's options, a part's clock and a slider: S102, S113, S116, S117, S118,
//! S122, S123 and the param wire's S112 and S201.

use crate::cx::Cx;
use crate::ends::{Kind, resolve_out};
use crate::queue::{clock_text, producer_steps};
use crate::rings::rings;
use crate::value::Sink;
use crate::wires::Planned;
use bench_check::{DeclInfo, DeclRef, TyKind};
use std::collections::BTreeSet;
use wb_run::composed::QueueRec;
use wb_run::{Clock, PortKind};

/// S102 and S116 of one port wire.
pub fn options(cx: &mut Cx, p: &Planned) -> Option<QueueRec> {
    let w = &cx.wb.wires[p.wire];
    let text = format!("{} -> {}", p.from.text, p.to.text);
    if let Some(policy) = &w.overflow {
        if p.to.kind == Kind::Value {
            cx.error(
                w.site,
                "S102",
                format!("`{text}`: `overflow: .{policy}` is on a value wire; only an Event wire has a queue that can overflow"),
                "remove `overflow:`",
            );
            return None;
        }
        if p.to.last {
            cx.error(
                w.site,
                "S102",
                format!(
                    "`{text}`: `overflow: .{policy}` is on a wire into a `last` input; `{}` keeps the latest records by its own declaration, so its queue cannot overflow",
                    p.to.text
                ),
                "remove `overflow:`",
            );
            return None;
        }
    }
    if !p.fits
        || p.from.kind != Kind::Event
        || p.to.kind != Kind::Event
        || p.to.last
        || p.from.max == 0
        || p.to.max == 0
    {
        return None;
    }
    let (Ok(pc), Ok(cc)) = (&cx.parts[p.from.part].clock, &cx.parts[p.to.part].clock) else {
        return None;
    };
    let all: Vec<Clock> = cx.parts.iter().filter_map(|x| x.clock.as_ref().ok().copied()).collect();
    let steps = producer_steps(*pc, *cc, &all);
    let bound = steps * p.from.max as i128;
    // A case with its own limit is held to it, inside the port's total (`[port.case-max]`).
    let max = p.to.case_limit.map_or(p.to.max, |m| m.min(p.to.max));
    let queue = Some(QueueRec {
        bound: bound as usize,
        max,
        steps: steps as usize,
    });
    if bound <= max as i128 {
        return queue;
    }
    let (from, to) = (cx.parts[p.from.part].name.clone(), cx.parts[p.to.part].name.clone());
    let why = format!(
        "{bound} records when {to} steps ({steps} {from} step{} of at most {} each: {from} {}, {to} {}); {} takes at most {} per step",
        if steps == 1 { "" } else { "s" },
        p.from.max,
        clock_text(*pc),
        clock_text(*cc),
        p.to.text,
        max
    );
    match &w.overflow {
        None => cx.error(
            w.site,
            "S116",
            format!("`{text}` can hold {why}, and its delivery is reliable, so records could not all be delivered"),
            format!(
                "add `overflow: .keepLast` (the latest state matters) or `overflow: .keepFirst` (the order of work matters) to the wire, raise `{}`'s max, or push fewer records per step from `{from}`",
                p.to.text
            ),
        ),
        Some(policy) => cx.warn(
            w.site,
            "S116",
            format!("`{text}` can hold {why}; with `overflow: .{policy}` the records past it are dropped by that policy"),
            format!("raise `{}`'s max to keep every record", p.to.text),
        ),
    }
    queue
}

/// S113: every input with no default, and every input of a port per declared name, needs a wire.
pub fn required(cx: &mut Cx) {
    let fed: BTreeSet<String> = cx
        .wb
        .wires
        .iter()
        .filter_map(|w| match &w.to {
            Sink::Port(h) => Some(h.port_only().text()),
            Sink::Param { .. } => None,
        })
        .collect();
    let mut missing = Vec::new();
    for (pi, part) in cx.parts.iter().enumerate() {
        for port in &part.ports {
            let base = format!("{}.in.{}", part.name, port.port.name);
            match &port.port.kind {
                PortKind::Value { default: None } if !fed.contains(&base) => missing.push((pi, base, String::new())),
                PortKind::ValueEach { names, optional: false } => {
                    for n in names {
                        let t = format!("{base}.{n}");
                        if !fed.contains(&t) {
                            missing.push((pi, t, " (an input per declared name is required)".to_string()));
                        }
                    }
                }
                _ => {}
            }
        }
    }
    for (pi, text, note) in missing {
        let site = cx.wb.parts.get(pi).and_then(|p| p.1);
        cx.error(
            site,
            "S113",
            format!("`{text}` has no default and no wire{note}"),
            format!("wire a value output into `{text}`"),
        );
    }
}

/// S122 and S123: the workbench's clock against its parts'.
pub fn clock(cx: &mut Cx) {
    let (word, site) = (cx.wb.clock.0.clone(), cx.wb.clock.1);
    match word.as_str() {
        "audio" => cx.error(
            site,
            "S122",
            "`.clock(.audio)`: an audio clock is designed and not built",
            "use `.clock(.display)` or `.clock(.none)`",
        ),
        "none" => {
            let ticking: Vec<(String, Clock)> = cx
                .parts
                .iter()
                .filter_map(|p| match &p.clock {
                    Ok(c @ (Clock::Tick(_) | Clock::Frame)) => Some((p.name.clone(), *c)),
                    _ => None,
                })
                .collect();
            for (name, c) in ticking {
                cx.error(
                    site,
                    "S123",
                    format!(
                        "`.clock(.none)` beside part `{name}`, which {}: a run with no clock steps only when an input arrives, so `{name}` would never step on its own",
                        clock_text(c)
                    ),
                    "use `.clock(.display)`, or a part that waits for input",
                );
            }
        }
        _ => {}
    }
}

fn param_base(cx: &Cx, d: DeclRef) -> &'static str {
    match cx.ck.decl(d) {
        Some(DeclInfo::Const { ty }) => match cx.ck.types.kind(*ty) {
            TyKind::Record(r) => match cx.ck.file(r.file).parsed.file.decls.get(r.index as usize) {
                Some(decl) if decl.head().name == "ParamInt" => "int",
                _ => "f64",
            },
            _ => "f64",
        },
        _ => "f64",
    }
}

/// The wires that end in a slider: S102, S112, S117, S118 and S201.
pub fn param_wires(cx: &mut Cx) {
    let mut fed: Vec<DeclRef> = Vec::new();
    let mut edges: Vec<(usize, usize, usize)> = Vec::new();
    for (i, w) in cx.wb.wires.iter().enumerate() {
        let Sink::Param { name, decl } = &w.to else { continue };
        let Some(out) = resolve_out(&cx.parts, &w.from) else {
            continue;
        };
        let text = format!("{} -> {name}", out.text);
        for (set, what) in [(w.delay, "delay"), (w.overflow.is_some(), "overflow")] {
            if set {
                cx.error(
                    w.site,
                    "S102",
                    format!("`{text}`: a param wire takes no `{what}:`; it is applied between instants, only when the value changes"),
                    format!("remove `{what}:`"),
                );
            }
        }
        if out.kind == Kind::Event {
            cx.error(
                w.site,
                "S201",
                format!(
                    "`{text}`: a param wire takes a value output, and `{}` is an Event ({}): a slider holds one value",
                    out.text,
                    cx.ck.types.show(out.ty)
                ),
                "wire a value output (a state's `out` field), or wire the Event to an input",
            );
            continue;
        }
        let base = param_base(cx, *decl);
        let shown = cx.ck.types.show(out.ty);
        if shown != base {
            cx.error(
                w.site,
                "S201",
                format!(
                    "`{text}`: `{}` is {shown} and the slider `{name}` holds {base}",
                    out.text
                ),
                format!("wire a value output of type {base}"),
            );
            continue;
        }
        if fed.contains(decl) {
            cx.error(
                w.site,
                "S112",
                format!("`{text}`: the slider `{name}` is wired twice"),
                "a slider takes one wire",
            );
            continue;
        }
        fed.push(*decl);
        if cx.parts[out.part].holds.contains(decl) {
            cx.error(
                w.site,
                "S117",
                format!(
                    "`{text}`: part `{}` reads the slider `{name}` and feeds it: each rebuild would change the output that sets the next",
                    cx.parts[out.part].name
                ),
                "feed the slider from another part",
            );
            continue;
        }
        if let Ok(c @ (Clock::Tick(_) | Clock::Frame)) = &cx.parts[out.part].clock {
            cx.warn(
                w.site,
                "S118",
                format!(
                    "`{text}`: part `{}` {}, so the slider `{name}` changes often, and each change rebuilds the parts that read it",
                    cx.parts[out.part].name,
                    clock_text(*c)
                ),
                "feed the slider from a part that steps on demand",
            );
        }
        for (pi, part) in cx.parts.iter().enumerate() {
            if part.holds.contains(decl) {
                edges.push((out.part, pi, i));
            }
        }
    }
    let pairs: Vec<(usize, usize)> = edges.iter().map(|e| (e.0, e.1)).collect();
    for path in rings(cx.parts.len(), &pairs) {
        let names: Vec<String> = path.iter().map(|&i| cx.parts[i].name.clone()).collect();
        let site = edges
            .iter()
            .find(|e| e.0 == path[0] && e.1 == path[1])
            .and_then(|e| cx.wb.wires[e.2].site);
        cx.error(
            site,
            "S117",
            format!(
                "the param wires loop: {}: each rebuild would change the output that sets the next",
                names.join(" -> ")
            ),
            "break the loop: feed one slider from a part outside it",
        );
    }
}

/// S116 across the cases of one union input: its cases share one queue, so the wires into them together
/// can hold more than the port's total `max` though each alone fits.
pub fn shared(cx: &mut Cx, planned: &[Planned], queues: &[Option<QueueRec>]) {
    let mut groups: Vec<((usize, String), Vec<usize>)> = Vec::new();
    for (i, p) in planned.iter().enumerate() {
        if queues[i].is_none() || p.to.case.is_none() {
            continue;
        }
        let key = (p.to.part, p.to.port.clone());
        match groups.iter_mut().find(|(k, _)| *k == key) {
            Some((_, v)) => v.push(i),
            None => groups.push((key, vec![i])),
        }
    }
    for ((part, port), members) in groups {
        let total = planned[members[0]].to.max as i128;
        let sum: i128 = members
            .iter()
            .filter_map(|&i| queues[i].as_ref())
            .map(|q| q.bound as i128)
            .sum();
        if members.len() < 2 || sum <= total {
            continue;
        }
        let last = *members.last().unwrap_or(&members[0]);
        let w = &cx.wb.wires[planned[last].wire];
        let names: Vec<String> = members.iter().map(|&i| format!("`{}`", planned[i].from.text)).collect();
        let all_dropping = members.iter().all(|&i| cx.wb.wires[planned[i].wire].overflow.is_some());
        let consumer = cx.parts[part].name.clone();
        let msg = format!(
            "the wires {} into the cases of `{consumer}.in.{port}` can hold {sum} records together when {consumer} steps; the cases share one queue, and `{consumer}.in.{port}` takes at most {total} per step",
            names.join(", ")
        );
        if all_dropping {
            cx.warn(
                w.site,
                "S116",
                msg,
                format!("raise `{consumer}.in.{port}`'s max to keep every record"),
            );
        } else {
            cx.error(
                w.site,
                "S116",
                format!("{msg}, and the delivery is reliable, so records could not all be delivered"),
                format!("add `overflow: .keepLast` or `overflow: .keepFirst` to each wire, raise `{consumer}.in.{port}`'s max, or push fewer records per step"),
            );
        }
    }
}
