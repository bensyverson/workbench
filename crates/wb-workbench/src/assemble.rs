//! The composed record, put together from what the checks planned.

use crate::cx::Cx;
use crate::ends::Kind;
use crate::frames::{Conversion, Graph};
use crate::value::Sink;
use crate::wires::Planned;
use bench_check::{DeclInfo, DeclRef, TyKind};
use wb_run::composed::*;
use wb_run::{Clock, PortKind};

fn clock_word(c: &Result<Clock, String>) -> String {
    match c {
        Ok(Clock::Demand) => "demand".to_string(),
        Ok(Clock::Frame) => "frame".to_string(),
        Ok(Clock::Tick(s)) => format!("tick {}", s.text()),
        Ok(Clock::Audio { rate, block }) => format!("audio {block} at {rate}"),
        Err(_) => "unreadable".to_string(),
    }
}

fn parts(cx: &Cx) -> Vec<PartRec> {
    let ck = cx.ck;
    let mut out = Vec::new();
    for (pi, p) in cx.parts.iter().enumerate() {
        let mut ports = Vec::new();
        for pi_ in &p.ports {
            let port = &pi_.port;
            let ty = ck.types.show(port.ty);
            let mut rec = |direction, kind, max: Option<usize>, last, required, names: Vec<String>| {
                ports.push(PortRec {
                    name: port.name.clone(),
                    direction,
                    kind,
                    ty: ty.clone(),
                    max,
                    last,
                    required,
                    names,
                });
            };
            match &port.kind {
                PortKind::EventIn { max, .. } => rec("in", "event", Some(*max), false, false, vec![]),
                PortKind::EventLast { last } => rec("in", "event", Some(*last), true, false, vec![]),
                PortKind::EventOut { max } => rec("out", "event", Some(*max), false, false, vec![]),
                PortKind::Value { default } => rec("in", "value", None, false, default.is_none(), vec![]),
                PortKind::ValueEach { names, optional } => {
                    rec("in", "value-each", None, false, !optional, names.clone())
                }
                PortKind::EventEach { names, limit, last } => {
                    rec("in", "event-each", Some(*limit), *last, false, names.clone())
                }
                PortKind::Time | PortKind::Rng | PortKind::Audio { .. } => {}
            }
        }
        for o in &p.outs {
            ports.push(PortRec {
                name: o.name.clone(),
                direction: "out",
                kind: "value",
                ty: ck.types.show(o.ty),
                max: None,
                last: false,
                required: false,
                names: vec![],
            });
        }
        let frames = ck.part_frames(cx.parts[pi].language.decl).to_vec();
        out.push(PartRec {
            name: p.name.clone(),
            package: p.package.clone(),
            clock: clock_word(&p.clock),
            ports,
            frames,
        });
    }
    out
}

/// A producer before its consumer; a delayed wire is read from the instant before, so it orders nothing.
fn order(cx: &Cx, planned: &[Planned]) -> Vec<String> {
    let n = cx.parts.len();
    let mut indeg = vec![0usize; n];
    let live: Vec<&Planned> = planned.iter().filter(|p| !cx.wb.wires[p.wire].delay).collect();
    for p in &live {
        indeg[p.to.part] += 1;
    }
    let mut done = vec![false; n];
    let mut out = Vec::new();
    while out.len() < n {
        let Some(next) = (0..n).find(|&i| !done[i] && indeg[i] == 0) else {
            // A loop (refused as S115) leaves the rest in the order the file wrote them.
            out.extend((0..n).filter(|&i| !done[i]).map(|i| cx.parts[i].name.clone()));
            break;
        };
        done[next] = true;
        out.push(cx.parts[next].name.clone());
        for p in live.iter().filter(|p| p.from.part == next) {
            indeg[p.to.part] = indeg[p.to.part].saturating_sub(1);
        }
    }
    out
}

fn param_kind(cx: &Cx, d: DeclRef) -> &'static str {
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

/// The `///` doc above a declaration.
fn decl_doc(cx: &Cx, d: DeclRef) -> Option<String> {
    cx.ck
        .file(d.file)
        .parsed
        .file
        .decls
        .get(d.index as usize)
        .and_then(|x| x.head().doc.clone())
}

/// The `unit:` text of the `param(…)` a constant is made by.
fn decl_unit(cx: &Cx, d: DeclRef) -> Option<String> {
    let file = cx.ck.file(d.file);
    let Some(bench_syntax::ast::Decl::Const { value, .. }) = file.parsed.file.decls.get(d.index as usize) else {
        return None;
    };
    let ast = &file.parsed.ast;
    let bench_syntax::ast::ExprKind::Call { args, .. } = &ast[*value].kind else {
        return None;
    };
    let unit = args.iter().find(|a| a.label.as_deref() == Some("unit"))?;
    match &ast[unit.value].kind {
        bench_syntax::ast::ExprKind::String(parts) => match parts.as_slice() {
            [bench_syntax::ast::StringPart::Text { value, .. }] => Some(value.clone()),
            _ => None,
        },
        _ => None,
    }
}

/// The `curve:` of the `param(…)` a constant is made by (`[param.curve]`).
fn decl_curve(cx: &Cx, d: DeclRef) -> ParamCurve {
    let file = cx.ck.file(d.file);
    let Some(bench_syntax::ast::Decl::Const { value, .. }) = file.parsed.file.decls.get(d.index as usize) else {
        return ParamCurve::Linear;
    };
    let ast = &file.parsed.ast;
    let bench_syntax::ast::ExprKind::Call { args, .. } = &ast[*value].kind else {
        return ParamCurve::Linear;
    };
    let curve = args.iter().find(|a| a.label.as_deref() == Some("curve"));
    match curve.map(|a| &ast[a.value].kind) {
        Some(bench_syntax::ast::ExprKind::Dot { name, .. }) if name == "log" => ParamCurve::Log,
        _ => ParamCurve::Linear,
    }
}

fn decl_name(cx: &Cx, d: DeclRef) -> String {
    cx.ck
        .file(d.file)
        .parsed
        .file
        .decls
        .get(d.index as usize)
        .map(|x| x.head().name.clone())
        .unwrap_or_default()
}

pub fn assemble(
    cx: &Cx,
    planned: &[Planned],
    conversions: &[Vec<Conversion>],
    queues: &[Option<QueueRec>],
    graph: &Graph,
    page: Option<Cell>,
    page_controls: crate::pagectl::PageCtl,
) -> Composed {
    let wb = cx.wb;
    let wires = planned
        .iter()
        .zip(conversions)
        .zip(queues)
        .map(|((p, convs), queue)| {
            let w = &wb.wires[p.wire];
            WireRec {
                from: p.from.text.clone(),
                to: p.to.text.clone(),
                kind: if p.from.kind == Kind::Event { "event" } else { "value" },
                from_type: cx.ck.types.show(p.from.ty),
                to_type: cx.ck.types.show(p.to.ty),
                delay: w.delay,
                overflow: w.overflow.clone(),
                renames: p.renames.clone(),
                sets: p.sets.clone(),
                conversions: convs
                    .iter()
                    .map(|c| ConvRec {
                        field: c.field.clone(),
                        kind: c.kind.to_string(),
                        rate: c.rate,
                        from: c.from.clone(),
                        to: c.to.clone(),
                        scale: c.aff.scale.clone(),
                        offset: c.aff.offset.clone(),
                        text: c.text.clone(),
                    })
                    .collect(),
                queue: queue.clone(),
            }
        })
        .collect();
    let mut param_wires = Vec::new();
    let mut slider_decls: Vec<DeclRef> = Vec::new();
    for p in &cx.parts {
        for d in &p.holds {
            if !slider_decls.contains(d) {
                slider_decls.push(*d);
            }
        }
    }
    for w in &wb.wires {
        if let Sink::Param { name, decl } = &w.to {
            param_wires.push(ParamWireRec {
                from: w.from.port_only().text(),
                param: name.clone(),
            });
            if !slider_decls.contains(decl) {
                slider_decls.push(*decl);
            }
        }
    }
    let params = slider_decls
        .iter()
        .map(|d| ParamRec {
            name: decl_name(cx, *d),
            kind: param_kind(cx, *d),
            doc: decl_doc(cx, *d),
            unit: decl_unit(cx, *d),
            curve: decl_curve(cx, *d),
            read_by: cx
                .parts
                .iter()
                .filter(|p| p.holds.contains(d))
                .map(|p| p.name.clone())
                .collect(),
        })
        .collect();
    let edges = graph
        .edges
        .iter()
        .filter(|e| e.by == ".edge")
        .map(|e| EdgeRec {
            from: graph.nodes[e.from].name.clone(),
            to: graph.nodes[e.to].name.clone(),
            scale: e.scale.clone(),
            offset: e.offset.clone(),
        })
        .collect();
    Composed {
        workbench: wb.name.clone(),
        parts: parts(cx),
        order: order(cx, planned),
        wires,
        param_wires,
        params,
        edges,
        clock: wb.clock.0.clone(),
        page,
        page_controls: page_controls.controls,
        hidden: page_controls.hidden,
    }
}
