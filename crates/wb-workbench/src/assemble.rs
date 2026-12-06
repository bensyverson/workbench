//! The composed record, put together from what the checks planned.

use crate::cx::Cx;
use crate::ends::Kind;
use crate::frames::{Conversion, Graph, frame_decl};
use crate::record::*;
use crate::value::Sink;
use crate::wires::Planned;
use bench_check::{DeclInfo, DeclRef, TyKind};
use bench_syntax::ast::Decl;
use wb_run::{Clock, PortKind};

fn clock_word(c: &Result<Clock, String>) -> String {
    match c {
        Ok(Clock::Demand) => "demand".to_string(),
        Ok(Clock::Frame) => "frame".to_string(),
        Ok(Clock::Tick(s)) => format!("tick {}", s.text()),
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
                PortKind::Time | PortKind::Rng => {}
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
        // The frames the part's package declares, then the ones its file imports by name.
        let file = ck.file(p.language.decl.file);
        let mut frames: Vec<String> = file
            .parsed
            .file
            .decls
            .iter()
            .filter_map(|d| match d {
                Decl::Frame { head, .. } => Some(head.name.clone()),
                _ => None,
            })
            .collect();
        for u in &file.parsed.file.uses {
            for n in u.names.iter().flatten() {
                if frame_decl(cx, pi, &n.name).is_some() && !frames.contains(&n.name) {
                    frames.push(n.name.clone());
                }
            }
        }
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
        page: wb.show.as_ref().map(|(c, _)| c.clone()),
    }
}
