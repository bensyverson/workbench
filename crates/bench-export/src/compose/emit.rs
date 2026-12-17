//! The workbench's header and unit: the schedule as C. Each wire is typed (one item type, one `make` from the
//! producer's record or `out` value, one `eq` for a value wire), each consumer has a fixed array of what
//! waits for it, and an instant is the loop `wb-run`'s `instant` is: flush, step, send.

use super::copy::{Copier, case_fields, fields_of, members};
use super::{ComposeError, Ctx, PartCtx, fail};
use crate::header::Proto;
use bench_check::{Checked, TyKind};
use std::collections::BTreeSet;
use std::fmt::Write;
use wb_run::composed::{Composed, WireRec};
use wb_run::{Port, PortKind};

type Res<T> = Result<T, ComposeError>;

const NONE: &str = "0xffffffffu";

/// One wire, as C.
pub(super) struct WireC {
    pub(super) from: usize,
    pub(super) to: usize,
    pub(super) event: bool,
    pub(super) delay: bool,
    /// `Some(true)` keepLast, `Some(false)` keepFirst.
    pub(super) keep_last: Option<bool>,
    /// The consumer's give or set, and the types of its arguments after the run.
    pub(super) func: String,
    pub(super) arg_tys: Vec<String>,
    pub(super) make: String,
    pub(super) eq: Option<String>,
    /// The producer's side: how the item's source is read (C statements and its type).
    pub(super) read: Read,
    /// The consumer's input as the part's own functions address it: its port among the step's ports, and a
    /// union's case (`NONE` for the port).
    pub(super) port: u32,
    pub(super) sel: String,
    pub(super) cap: usize,
    pub(super) leaves: usize,
}

pub(super) enum Read {
    /// An event output: `<p>_<port>_count` and `_at`, the record's C type.
    Event { count: String, at: String, ty: String },
    /// An `out` field of the state: `<p>_state`, its C type and the member.
    Value { state: String, ty: String, member: String },
}

pub(super) fn handle<'s>(text: &'s str, word: &str) -> Option<(&'s str, &'s str)> {
    let (part, rest) = text.split_once('.')?;
    let rest = rest.strip_prefix(word)?.strip_prefix('.')?;
    Some((part, rest))
}

pub(super) fn proto<'a>(p: &'a PartCtx, name: &str) -> Option<&'a Proto> {
    p.session.header.protos.iter().find(|x| x.name == name)
}

/// A port's place among the ports the C run holds (everything but `Time`, `Rng` and `WallTime`).
pub(super) fn bs_index<'a>(p: &'a PartCtx, port: &str) -> Option<(u32, &'a Port)> {
    p.lang
        .ports
        .iter()
        .filter(|x| !matches!(x.kind, PortKind::Time | PortKind::Rng | PortKind::Wall { .. }))
        .enumerate()
        .find(|(_, x)| x.name == port)
        .map(|(k, x)| (k as u32, x))
}

fn leaves_of(make: &str) -> usize {
    make.lines().filter(|l| l.contains(" = ")).count()
}

impl Ctx {
    fn index(&self, name: &str) -> Option<usize> {
        self.parts.iter().position(|p| p.name == name)
    }
}

/// The member of a state's C struct that holds the `out` field `index`.
fn state_member(ck: &Checked, p: &PartCtx, index: usize) -> Option<String> {
    let fs = fields_of(ck, p.lang.state_ty?)?;
    members(&fs.iter().map(|f| f.0.clone()).collect::<Vec<_>>())
        .get(index)
        .cloned()
}

pub(super) fn wire_c(ck: &Checked, ctx: &Ctx, wire: &WireRec) -> Res<WireC> {
    let text = format!("{} -> {}", wire.from, wire.to);
    let (Some((from, port)), Some((to, address))) = (handle(&wire.from, "out"), handle(&wire.to, "in")) else {
        return fail(format!("the wire `{text}` names no ports"));
    };
    let (Some(fi), Some(ti)) = (ctx.index(from), ctx.index(to)) else {
        return fail(format!("the wire `{text}` names no parts"));
    };
    let (prod, cons) = (&ctx.parts[fi], &ctx.parts[ti]);
    let event = wire.kind == "event";
    // the consumer: its input, the give or set, the fields of the record it takes
    let (in_port, cport) = {
        let base = address.split('.').next().unwrap_or(address);
        let by_case =
            cons.lang.ports.iter().find(
                |p| matches!(&p.kind, PortKind::EventIn { cases: Some(cs), .. } if cs.iter().any(|c| c == address)),
            );
        let p = by_case
            .or_else(|| cons.lang.ports.iter().find(|p| p.name == base))
            .ok_or_else(|| {
                ComposeError(format!(
                    "the wire `{text}` ends at `{address}`, which `{to}` has no input for"
                ))
            })?;
        (p, by_case.is_some())
    };
    if address.contains('.') {
        return fail(format!(
            "the wire `{text}` ends at a port per declared name, which the C run does not give"
        ));
    }
    let (k, _) =
        bs_index(cons, &in_port.name).ok_or_else(|| ComposeError(format!("no input `{address}` in `{to}`")))?;
    let (sel, cfields, fname) = if cport {
        let PortKind::EventIn { cases: Some(cs), .. } = &in_port.kind else {
            return fail(format!("the wire `{text}`: `{address}` is no case"));
        };
        let i = cs.iter().position(|c| c == address).unwrap_or(0);
        (
            format!("{i}u"),
            case_fields(ck, in_port.item, address),
            format!("{to}_give_{}_{address}", in_port.name),
        )
    } else if event {
        (
            NONE.to_string(),
            fields_of(ck, in_port.item),
            format!("{to}_give_{}", in_port.name),
        )
    } else {
        (
            NONE.to_string(),
            fields_of(ck, in_port.item),
            format!("{to}_set_{}", in_port.name),
        )
    };
    let Some(fp) = proto(cons, &fname) else {
        return fail(format!(
            "the wire `{text}`: `{to}` has no function `{fname}` to carry it"
        ));
    };
    let arg_tys: Vec<String> = fp.params[1..].iter().map(|a| a.ty.clone()).collect();
    // the producer: what it sends and how that is read
    let (pty, read) = if event {
        let Some((_, pp)) = bs_index(prod, port) else {
            return fail(format!(
                "the wire `{text}` starts at `{port}`, which `{from}` has no output for"
            ));
        };
        let at = format!("{from}_{port}_at");
        let Some(atp) = proto(prod, &at) else {
            return fail(format!(
                "the wire `{text}`: `{from}` has no `{at}` to read its records with"
            ));
        };
        (
            pp.item,
            Read::Event {
                count: format!("{from}_{port}_count"),
                at,
                ty: atp.ret.clone(),
            },
        )
    } else {
        let Some(out) = prod.lang.outputs.iter().find(|o| o.name == port) else {
            return fail(format!(
                "the wire `{text}` starts at `{port}`, which `{from}` has no `out` field for"
            ));
        };
        let state = format!("{from}_state");
        let Some(sp) = proto(prod, &state) else {
            return fail(format!("the wire `{text}`: `{from}` has no `{state}`"));
        };
        let member = state_member(ck, prod, out.index).ok_or_else(|| {
            ComposeError(format!(
                "the wire `{text}`: the state of `{from}` has no member for `{port}`"
            ))
        })?;
        (
            out.ty,
            Read::Value {
                state,
                ty: sp.ret.clone(),
                member,
            },
        )
    };
    let cp = Copier {
        ck,
        wire,
        text: text.clone(),
    };
    let mut make = String::new();
    let src_root = "s";
    match (cfields, fields_of(ck, pty)) {
        (Some(cf), Some(pf)) => {
            if cf.len() != arg_tys.len() {
                return fail(format!(
                    "the wire `{text}`: `{fname}` takes {} arguments, its record has {} fields",
                    arg_tys.len(),
                    cf.len()
                ));
            }
            let pm = members(&pf.iter().map(|f| f.0.clone()).collect::<Vec<_>>());
            for (j, (name, cty)) in cf.iter().enumerate() {
                let dst = format!("it->a{j}");
                if let Some(set) = wire.sets.iter().find(|s| s.field == *name) {
                    cp.assign_set(&mut make, &dst, *cty, set)?;
                    continue;
                }
                let src_name = wire
                    .renames
                    .iter()
                    .find(|(_, c)| c == name)
                    .map_or(name.as_str(), |(p, _)| p.as_str());
                let Some(pi) = pf.iter().position(|f| f.0 == src_name) else {
                    return fail(format!(
                        "the wire `{text}` has no field `{src_name}` in its producer for the consumer's `{name}`"
                    ));
                };
                cp.copy(&mut make, &dst, *cty, &format!("{src_root}.{}", pm[pi]), pf[pi].1, name)?;
            }
        }
        (None, None) if arg_tys.len() == 1 => {
            cp.copy(&mut make, "it->a0", in_port.item, src_root, pty, "")?;
        }
        _ => return fail(format!("the wire `{text}` joins a record and a bare value")),
    }
    let eq = if event {
        None
    } else {
        let mut terms = Vec::new();
        match fields_of(ck, in_port.item) {
            Some(cf) => {
                for (j, (_, t)) in cf.iter().enumerate() {
                    cp.same(&format!("a->a{j}"), &format!("b->a{j}"), *t, &mut terms);
                }
            }
            None => cp.same("a->a0", "b->a0", in_port.item, &mut terms),
        }
        Some(if terms.is_empty() {
            "1".to_string()
        } else {
            terms.join(" && ")
        })
    };
    let from_max = prod
        .lang
        .ports
        .iter()
        .find(|p| p.name == port)
        .and_then(|p| match p.kind {
            PortKind::EventOut { max } => Some(max),
            _ => None,
        })
        .unwrap_or(1)
        .max(1);
    let cap = if event { from_max } else { 1 } * if wire.delay { 2 } else { 1 };
    let leaves = leaves_of(&make);
    Ok(WireC {
        from: fi,
        to: ti,
        event,
        delay: wire.delay,
        keep_last: match wire.overflow.as_deref() {
            Some("keepLast") => Some(true),
            Some("keepFirst") => Some(false),
            _ => None,
        },
        func: fname,
        arg_tys,
        make,
        eq,
        read,
        port: k,
        sel,
        cap,
        leaves,
    })
}

/// A param wire: the producer's `out` number, and the sliders' readers.
pub(super) struct ParamC {
    pub(super) from: usize,
    pub(super) state: String,
    pub(super) ty: String,
    pub(super) member: String,
    pub(super) readers: Vec<(usize, usize)>,
    /// The slider the wire moves.
    pub(super) slider: String,
}

pub(super) fn param_c(ck: &Checked, ctx: &Ctx, composed: &Composed, w: &wb_run::composed::ParamWireRec) -> Res<ParamC> {
    let Some((from, port)) = handle(&w.from, "out") else {
        return fail(format!("the param wire from `{}` names no output", w.from));
    };
    let fi = ctx
        .index(from)
        .ok_or_else(|| ComposeError(format!("no part `{from}`")))?;
    let prod = &ctx.parts[fi];
    let out = prod.lang.outputs.iter().find(|o| o.name == port).ok_or_else(|| {
        ComposeError(format!(
            "the param wire from `{}`: `{from}` has no `out` field `{port}`",
            w.from
        ))
    })?;
    if !matches!(
        ck.types.kind(out.ty),
        TyKind::Float(_) | TyKind::Int(_) | TyKind::Range { .. }
    ) {
        return fail(format!(
            "the param wire from `{}` carries a value that is no number",
            w.from
        ));
    }
    let state = format!("{from}_state");
    let ty = proto(prod, &state)
        .ok_or_else(|| ComposeError(format!("`{from}` has no `{state}`")))?
        .ret
        .clone();
    let member = state_member(ck, prod, out.index)
        .ok_or_else(|| ComposeError("no member for the param wire's output".into()))?;
    let rec = composed.params.iter().find(|p| p.name == w.param);
    let readers = rec
        .map(|p| {
            p.read_by
                .iter()
                .filter_map(|r| {
                    let ri = ctx.index(r)?;
                    let slot = ctx.parts[ri].sliders.iter().position(|s| *s == w.param)?;
                    Some((ri, slot))
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(ParamC {
        from: fi,
        state,
        ty,
        member,
        readers,
        slider: w.param.clone(),
    })
}

/// The public names a person calls on a part's inputs: the gives and sets no wire feeds.
pub(super) fn open_inputs(ctx: &Ctx, composed: &Composed, i: usize) -> Vec<Proto> {
    let p = &ctx.parts[i];
    let wired: BTreeSet<String> = composed
        .wires
        .iter()
        .filter_map(|w| handle(&w.to, "in").filter(|(to, _)| *to == p.name))
        .filter_map(|(_, a)| {
            let base = a.split('.').next().unwrap_or(a);
            p.lang
                .ports
                .iter()
                .find(|x| {
                    matches!(&x.kind, PortKind::EventIn { cases: Some(cs), .. } if cs.iter().any(|c| c == a))
                        || x.name == base
                })
                .map(|x| x.name.clone())
        })
        .collect();
    let mut out = Vec::new();
    for port in &p.lang.ports {
        if wired.contains(&port.name) {
            continue;
        }
        let names: Vec<String> = match &port.kind {
            PortKind::EventIn { cases: Some(cs), .. } => cs.iter().map(|c| format!("give_{}_{c}", port.name)).collect(),
            PortKind::EventIn { .. } | PortKind::EventLast { .. } => vec![format!("give_{}", port.name)],
            PortKind::Value { .. } => vec![format!("set_{}", port.name)],
            _ => Vec::new(),
        };
        for n in names {
            if let Some(pr) = proto(p, &format!("{}_{n}", p.name)) {
                out.push(pr.clone());
            }
        }
    }
    // the part's `to:` places: `<w>_adjust_<part>_<control>`
    for (func, ..) in p.session.header.adjustable() {
        if let Some(pr) = proto(p, func) {
            out.push(pr.clone());
        }
    }
    out
}

pub(super) fn sliders_open(composed: &Composed) -> Vec<&wb_run::composed::ParamRec> {
    composed
        .params
        .iter()
        .filter(|p| !composed.param_wires.iter().any(|w| w.param == p.name))
        .collect()
}

/// The part's name with the workbench's, for a public function.
pub(super) fn public(w: &str, part: &str, func: &str) -> String {
    let rest = func.strip_prefix(&format!("{part}_")).unwrap_or(func);
    let (verb, tail) = rest.split_once('_').unwrap_or((rest, ""));
    format!("{w}_{verb}_{part}_{tail}")
}

pub(super) fn params_text(p: &Proto, run: &str) -> String {
    let mut s = format!("{run} *run");
    for a in &p.params[1..] {
        let _ = write!(s, ", {} {}", a.ty, a.name);
    }
    s
}

pub(super) fn args_text(p: &Proto) -> String {
    p.params[1..].iter().map(|a| format!(", {}", a.name)).collect()
}

/// The wires and param wires, planned once for the header and the unit.
pub(super) struct Plan {
    pub(super) wires: Vec<WireC>,
    pub(super) params: Vec<ParamC>,
}

pub(super) fn plan(ck: &Checked, ctx: &Ctx, composed: &Composed) -> Res<Plan> {
    let wires = composed
        .wires
        .iter()
        .map(|w| wire_c(ck, ctx, w))
        .collect::<Res<Vec<_>>>()?;
    let params = composed
        .param_wires
        .iter()
        .map(|w| param_c(ck, ctx, composed, w))
        .collect::<Res<Vec<_>>>()?;
    Ok(Plan { wires, params })
}

/// `<w>.h`.
pub(super) fn header(composed: &Composed, ctx: &Ctx, plan: &Plan) -> (String, Vec<Proto>) {
    let mut protos: Vec<Proto> = Vec::new();
    let w = &composed.workbench;
    let up = w.to_uppercase();
    let mut h = String::new();
    let _ = writeln!(
        h,
        "/* {w}.h: the workbench `{w}` as C. Generated by `wb export c`; do not edit."
    );
    h.push_str(" *\n * One run holds one run of each part (a part is a Program: read it with its own header, below) and the\n * schedule that joins them. `step` runs the next instant: every part due at it, in wire order, each wire's\n * records copied as typed values. The first instant is 0 and steps every part; after it an instant is a\n * millisecond past the one before, and only one something is due for runs (else WB_IDLE). A part that traps\n * stops alone: `step` answers WB_OK and `<w>_stopped_<part>` says which. The inputs no wire feeds are\n * `give_`, `set_` and `adjust_` functions below, stamped by the instant that takes them. */\n");
    let _ = writeln!(h, "#ifndef {up}_H\n#define {up}_H\n\n#include \"wb.h\"");
    for p in &ctx.parts {
        let _ = writeln!(h, "#include \"{}.h\"", p.name);
    }
    let mins: u64 = ctx.parts.iter().map(|p| p.session.header.memory_min).sum();
    let _ = writeln!(
        h,
        "\n/* The least buffer that opens: each part's own minimum and the schedule's run object. Give more: the\n * rest is shared between the parts. */\n#define {up}_MEMORY_MIN {}u\n#define {up}_PARTS {}u\n",
        mins + overhead(ctx, plan),
        ctx.parts.len()
    );
    // open shares what is past the minimums equally, so each part has the most any one of them needs
    let adjust = ctx
        .parts
        .iter()
        .map(|p| p.session.header.memory.adjust)
        .max()
        .unwrap_or(0)
        * ctx.parts.len() as u64;
    if adjust > 0 {
        let _ = writeln!(
            h,
            "/* What adjusting a part can need past {up}_MEMORY_MIN: give open both and any one place may take any value\n * of its type. A part that needs more than it has traps and stops. */\n#define {up}_MEMORY_ADJUST {adjust}u\n"
        );
    }
    let _ = writeln!(h, "typedef struct {w}_run {w}_run;\n");
    let _ = writeln!(
        h,
        "wb_status {w}_open(void *buffer, size_t size, const wb_host *host, const wb_options *options, {w}_run **run);"
    );
    let _ = writeln!(
        h,
        "/* The next instant: WB_OK, or WB_IDLE when nothing is due. */\nwb_status {w}_step({w}_run *run);"
    );
    let _ = writeln!(h, "wb_status {w}_close({w}_run *run);");
    let _ = writeln!(
        h,
        "/* When the last instant ran, in whole milliseconds of the workbench's time (0 before the first). */\nuint64_t {w}_instant_ms(const {w}_run *run);\n"
    );
    for p in &ctx.parts {
        let n = &p.name;
        let _ = writeln!(h, "/* part `{n}` */");
        let _ = writeln!(h, "{} *{w}_part_{n}(const {w}_run *run);", p.session.header.run_ty);
        let _ = writeln!(
            h,
            "/* whether `{n}` stepped in the last instant */\nbool {w}_stepped_{n}(const {w}_run *run);"
        );
        let _ = writeln!(
            h,
            "/* whether a trap stopped `{n}`: `{n}_trap({w}_part_{n}(run))` says which */\nbool {w}_stopped_{n}(const {w}_run *run);"
        );
    }
    h.push('\n');
    for (i, p) in ctx.parts.iter().enumerate() {
        for f in open_inputs(ctx, composed, i) {
            let name = public(w, &p.name, &f.name);
            let _ = writeln!(h, "wb_status {name}({});", params_text(&f, &format!("{w}_run")));
            let mut params = vec![crate::header::Param {
                ty: format!("{w}_run *"),
                name: "run".into(),
            }];
            params.extend(f.params[1..].iter().cloned());
            protos.push(Proto {
                ret: "wb_status".into(),
                name,
                params,
                doc: None,
            });
        }
    }
    for s in sliders_open(composed) {
        let _ = writeln!(h, "wb_status {w}_adjust_{}({w}_run *run, double value);", s.name);
        protos.push(Proto {
            ret: "wb_status".into(),
            name: format!("{w}_adjust_{}", s.name),
            params: vec![
                crate::header::Param {
                    ty: format!("{w}_run *"),
                    name: "run".into(),
                },
                crate::header::Param {
                    ty: "double".into(),
                    name: "value".into(),
                },
            ],
            doc: None,
        });
    }
    let _ = writeln!(h, "\n#endif");
    (h, protos)
}

/// An upper bound of the schedule's run object, in bytes: what waits for each consumer, what each value wire
/// last sent, and the fixed members (a test holds it against `sizeof`).
fn overhead(ctx: &Ctx, plan: &Plan) -> u64 {
    let item = |w: &WireC| 8 * w.leaves as u64 + 16;
    let widest = plan.wires.iter().map(item).max().unwrap_or(0).max(16);
    let waiting: u64 = (0..ctx.parts.len())
        .map(|i| pend_cap(plan, i) as u64 * (24 + widest))
        .sum();
    let last: u64 = plan.wires.iter().filter(|w| !w.event).map(|w| item(w) + 8).sum();
    4096 + 64 * ctx.parts.len() as u64 + waiting + last + 16 * plan.params.len() as u64
}

/// How many deliveries can wait for consumer `i` at once.
pub(super) fn pend_cap(plan: &Plan, i: usize) -> usize {
    let w: usize = plan.wires.iter().filter(|w| w.to == i).map(|w| w.cap).sum();
    let p: usize = plan
        .params
        .iter()
        .map(|p| 2 * p.readers.iter().filter(|(r, _)| *r == i).count())
        .sum();
    (w + p).max(1)
}
