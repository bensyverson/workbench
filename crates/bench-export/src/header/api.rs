//! The functions of a Program's header: `open`, `step`, `text`, `state`, `builder`, `trap`, `close`,
//! and one set per port (design decisions 2 to 6), with the comments the Program itself supports.

use super::ctypes::{CTy, Gen, Param, Proto, Res, comment};
use super::ports::{port_label, record_doc, union_cases};
use super::text::{banner, memory_doc, open_doc, render, state_doc, step_doc, text_doc, text_hook_doc};
use super::{
    EVENT_QUEUE_CAP, Header, HeaderError, MemoryNeed, RUN_OBJECT_BASE, RUN_OBJECT_PER_PORT, STEP_ALLOWANCE, TargetRead,
};
use crate::adjust::{self, Seg, Target, Targets};
use bench_check::{Checked, DeclInfo, DeclRef, TyKind};
use bench_eval::{Outcome, Program as EvalProgram};
use bench_ir::Ty;
use bench_lir::lower::entry_abi;
use bench_lir::session::HookSession;
use bench_lir::{LirSession, align_up, layout::layout};
use std::rc::Rc;
use wb_run::{Clock, Language, Port, PortEffect, PortKind};

/// What the Program's `clock` says, for the comment on `step`.
pub enum ClockNote {
    Tick(String),
    Frame,
    Demand,
}

/// Refuses what has no C form, by name, before anything is written.
pub fn refuse_what_has_no_form(ck: &Checked, lang: &Language) -> Res<()> {
    for p in &lang.ports {
        if matches!(p.kind, PortKind::Audio { .. }) {
            return Err(HeaderError::new(
                format!("the audio output `{}`", p.name),
                "has no C form yet: an audio port is written block by block into the host's device, which the C export has no host slot for",
            ));
        }
    }
    if let Some(t) = lang.state_ty
        && !matches!(ck.types.kind(t), TyKind::Record(_))
    {
        return Err(HeaderError::new(
            "the state",
            "is not a record, so it has no named fields to export",
        ));
    }
    if lang.state_ty.is_none() {
        return Err(HeaderError::new(
            "the Program",
            "has no `init` hook, so it has no state to export (a workbench composition is exported whole by the compose leaf, not as one Program)",
        ));
    }
    Ok(())
}

fn hooks_of(lang: &Language) -> Vec<&'static str> {
    ["clock", "init", "step", "text"]
        .into_iter()
        .filter(|h| lang.info.hooks.iter().any(|x| x.name == *h))
        .collect()
}

/// What `<P>_MEMORY_MIN` is made of (see [`MemoryNeed`]): bench-lir's footprint, the interpreter's memory
/// after `init` (the C run's `open` ends at the same place: the lowering and the allocator are one), the run
/// object and the ports' queues from the layout of each port's record.
///
/// A Program with adjustable places is also measured with each at the extremes of its type, one at a time; the
/// second answer names the place that set the number. When `init` runs again (`reinit`) the old state is held
/// while the new one is made, so what `init` builds is counted twice.
pub(crate) fn memory_need(
    ck: &Checked,
    eval: &mut EvalProgram<'_>,
    program: &str,
    lang: &Language,
    targets: &Targets,
    reinit: bool,
) -> Res<(MemoryNeed, Option<String>)> {
    let hooks = hooks_of(lang);
    let no = |what: &str, e: String| HeaderError::new(format!("`{program}`"), format!("{what}: {e}"));
    // the extremes are built by the interpreter before the lowering borrows its constants
    let mut extremes = Vec::new();
    let eval_built = eval.program_value(program).cloned();
    if let Some(built) = eval_built.clone() {
        for t in &targets.live {
            for v in eval.target_extremes(&built, &t.address).unwrap_or_default() {
                if let Ok(p) = eval.with_target(program, &built, &t.address, &v) {
                    extremes.push((t.control.clone(), v, p));
                }
            }
        }
        // a param's extremes are set through the interpreter, which a place's probes cannot reach (a
        // Param place is refused there), so each end is built and measured the same way
        for pa in &targets.params {
            let Some(&decl) = ck.const_order.get(pa.id) else {
                continue;
            };
            let (lo, hi) = pa.range.unwrap_or((pa.build, pa.build));
            for v in [lo, hi] {
                let val = if pa.int {
                    bench_rt::Val::Int(v as i64)
                } else {
                    bench_rt::Val::F64(v)
                };
                if let Ok(trial) = EvalProgram::new_with_params(ck, bench_rt::Budget::default(), &[(decl, val)])
                    && let Some(p) = trial.program_value(program).cloned()
                {
                    extremes.push((pa.name.clone(), wb_base::Value::Number(v), p));
                }
            }
        }
    }
    let mut ir = bench_ir::lower_program_with(ck, program, &hooks, eval)
        .map_err(|e| no("does not lower, so its memory cannot be read", e.message))?;
    let carried = if reinit { adjust::carried(lang) } else { Vec::new() };
    let added = adjust::add(&mut ir, &targets.live, &carried).map_err(|e| no("cannot be adjusted", e))?;
    let entries = added.entries(&hooks);
    let lir = bench_lir::lower::lower(&ir, &entries).map_err(|e| {
        no(
            "does not lower to memory form, so its memory cannot be read",
            e.to_string(),
        )
    })?;
    let footprint = bench_lir::footprint::footprint(&ir, &lir, &entries)
        .map(|f| f.total())
        .map_err(|e| no("has no footprint", e.to_string()))?;

    // the slots of the queues, from the step's own calling convention
    let mut queues = 0u64;
    if let Some((_, fid)) = ir.entries.iter().find(|(n, _)| n == "step")
        && let Ok(abi) = entry_abi(&ir, *fid)
    {
        for (i, port) in lang.ports.iter().enumerate() {
            let (slots, value) = match &port.kind {
                PortKind::EventIn { .. } => (u64::from(EVENT_QUEUE_CAP), false),
                PortKind::EventLast { last } => (*last as u64 + 1, false),
                PortKind::Value { .. } => (2, true),
                _ => continue,
            };
            let Some((ty, _)) = abi.params.get(2 + i) else { continue };
            let item = match (value, ir.types.get(*ty)) {
                (true, _) => *ty,
                (false, Some(Ty::List { elem, .. })) => *elem,
                _ => continue,
            };
            if let Ok(l) = layout(&ir.types, item) {
                // size classes are powers of two from 16 bytes, and a block of 4 KiB or more takes a chunk
                // of its own, leaving the rest of the one before it (up to 4 KiB) unused
                let slot = u64::from(align_up(l.size.max(1), 8));
                let block = |n: u64| {
                    let b = n.next_power_of_two().max(16);
                    if b >= 4096 { b + 4096 } else { b }
                };
                queues += if value { 2 * block(slot) } else { block(slots * slot) };
            }
        }
    }

    // what init builds: the interpreter's memory after it ran (the footprint when it cannot run here)
    let ir = Rc::new(ir);
    let ran = |p: Option<&bench_rt::Val>| -> Option<u64> {
        let lir = bench_lir::lower::lower(&ir, &entries).ok()?;
        let mut sess = LirSession::open_lowered(ir.clone(), lir, &entries).ok()?;
        if let Some(p) = p
            && !sess.set_builder(p)
        {
            return None;
        }
        let done = sess.call("init", vec![], bench_rt::Budget::default(), Some(ck));
        done.result.ok()?;
        Some(u64::from(sess.memory_len()))
    };
    let init = ran(None).unwrap_or(footprint).max(footprint);
    // a probe writes `p` once more than `open` does, so what a place adds is measured against the built
    // values probed the same way
    let base = match extremes.is_empty() {
        true => None,
        false => eval_built.as_ref().and_then(|p| ran(Some(p))),
    };
    let (mut grow, mut set_by) = (0, None);
    for (control, value, p) in &extremes {
        if let (Some(n), Some(base)) = (ran(Some(p)), base)
            && n.saturating_sub(base) > grow
        {
            grow = n - base;
            set_by = Some(format!("`{control}` at {}", wb_base::canonical(value)));
        }
    }
    let again = if reinit && (!targets.live.is_empty() || !targets.params.is_empty()) {
        init + grow - footprint
    } else {
        0
    };
    let adjust = grow + again;
    let nports = lang
        .ports
        .iter()
        .filter(|p| {
            matches!(
                p.kind,
                PortKind::EventIn { .. }
                    | PortKind::EventLast { .. }
                    | PortKind::Value { .. }
                    | PortKind::EventOut { .. }
            )
        })
        .count() as u64;
    let ntargets = targets.live.len() as u64;
    // each adjusted value is held in a block of its own (16 bytes, the smallest size class, or a vector's 32)
    queues += ntargets * 32;
    Ok((
        MemoryNeed {
            footprint,
            init,
            run_object: RUN_OBJECT_BASE + (nports + ntargets) * RUN_OBJECT_PER_PORT,
            queues,
            step: STEP_ALLOWANCE,
            adjust,
        },
        set_by,
    ))
}

/// The Program's clock, read by running its `clock` hook (a Program with `step` and no `clock` is on
/// demand, `[decide.default-clock]`).
pub fn clock(ck: &Checked, eval: &mut EvalProgram<'_>, program: &str, lang: &Language) -> Res<ClockNote> {
    if !lang.has_clock {
        return Ok(ClockNote::Demand);
    }
    let Some(p) = eval.program_value(program).cloned() else {
        return Ok(ClockNote::Demand);
    };
    let run = eval.hook_of(lang.info.decl, "clock", vec![p]).map_err(|e| {
        HeaderError::new(
            format!("`{program}`"),
            format!("has a `clock` that does not run: {e:?}"),
        )
    })?;
    let Outcome::Value(v) = run.outcome else {
        return Err(HeaderError::new(format!("`{program}`"), "has a `clock` that fails"));
    };
    match wb_run::clock_of(ck, &v).map_err(|e| HeaderError::new(format!("`{program}`"), e.message))? {
        Clock::Tick(s) => Ok(ClockNote::Tick(s.text())),
        Clock::Frame => Ok(ClockNote::Frame),
        Clock::Demand => Ok(ClockNote::Demand),
        Clock::Audio { .. } => Err(HeaderError::new(
            format!("`{program}`'s audio clock"),
            "has no C form yet: a step per block of samples needs a host audio slot",
        )),
    }
}

/// Writes the whole header.
pub fn build(
    g: &mut Gen<'_>,
    eval: &mut EvalProgram<'_>,
    program: &str,
    lang: &Language,
    (memory, set_by): (MemoryNeed, Option<String>),
    clock: &ClockNote,
    targets: Targets,
) -> Res<Header> {
    let ck = g.ck;
    let p = g.prefix.clone();
    let up = p.to_uppercase();
    // the names the header fixes are claimed first, so a Bench name that spells one moves, not they
    let guard = g.globals.claim(&format!("{up}_H"));
    let mem_macro = g.globals.claim(&format!("{up}_MEMORY_MIN"));
    let adjust_macro = (memory.adjust > 0).then(|| g.globals.claim(&format!("{up}_MEMORY_ADJUST")));
    let run_c = g.global("run")?;
    let run_ptr = format!("{run_c} *");
    let run_const = format!("const {run_c} *");

    // the fixed functions' names, before any type can take one
    let mut fixed_names = std::collections::HashMap::new();
    for n in ["open", "step", "text", "state", "builder", "trap", "close"] {
        fixed_names.insert(n, g.global(n)?);
    }
    let has_step = lang.step.is_some() || !targets.live.is_empty();
    let has_text = lang.has_text;
    let wall: Option<&Port> = lang.ports.iter().find(|p| matches!(p.kind, PortKind::Wall { .. }));
    let kept_names: Vec<String> = lang.kept.iter().map(|k| k.name.clone()).collect();

    let open = g.fixed(
        "wb_status",
        &fixed_names["open"],
        &[
            ("void *", "buffer"),
            ("size_t", "size"),
            ("const wb_host *", "host"),
            ("const wb_options *", "options"),
            (&format!("{run_c} **"), "run"),
        ],
        open_doc(&p, &up, &kept_names),
    )?;
    let step = if has_step {
        let mut params = vec![(run_ptr.as_str(), "run")];
        if let Some(w) = wall {
            params.push(("wb_WallTime", if w.name == "run" { "now" } else { w.name.as_str() }));
        }
        Some(g.fixed(
            "wb_status",
            &fixed_names["step"],
            &params,
            match lang.step {
                Some(_) => {
                    let mut doc = step_doc(clock, wall, !kept_names.is_empty());
                    if !targets.live.is_empty() {
                        doc.push_str(adjusted_step_doc(clock));
                    }
                    doc
                }
                None => init_only_step_doc(!kept_names.is_empty()),
            },
        )?)
    } else {
        None
    };
    let text = if has_text {
        Some(g.fixed(
            "wb_status",
            &fixed_names["text"],
            &[(run_ptr.as_str(), "run"), ("wb_text *", "text")],
            text_doc(text_hook_doc(ck, lang).as_deref()),
        )?)
    } else {
        None
    };

    // types the header always has: the state, and the builder when it has fields
    let state_ty = lang.state_ty.expect("refused earlier");
    let state = g.cty(state_ty)?;
    let builder: Option<CTy> = match ck.decl(lang.info.root) {
        Some(DeclInfo::Record { fields }) if !fields.is_empty() => Some(g.builder_record(lang.info.root)?),
        _ => None,
    };
    let state_proto = g.fixed(
        &state.c,
        &fixed_names["state"],
        &[(run_const.as_str(), "run")],
        state_doc(lang.step.is_some()),
    )?;
    let builder_proto = match &builder {
        Some(b) => Some(g.fixed(
            &b.c,
            &fixed_names["builder"],
            &[(run_const.as_str(), "run")],
            if targets.live.is_empty() {
                "The builder values the Program was exported with (the Program's `let`; they cannot change in a run)."
                    .into()
            } else {
                format!("The builder values in force: the Program's `let`, with what `{p}_adjust_*` set.")
            },
        )?),
        None => None,
    };
    let trap = g.fixed(
        "wb_trap",
        &fixed_names["trap"],
        &[(run_const.as_str(), "run")],
        "Where the run trapped; kind WB_TRAP_NONE when it has not.".into(),
    )?;
    let close = g.fixed(
        "wb_status",
        &fixed_names["close"],
        &[(run_ptr.as_str(), "run")],
        "Ends the run and finishes its record. The buffer is the caller's again.".into(),
    )?;

    // the ports
    let mut inputs: Vec<Proto> = Vec::new();
    let mut outputs: Vec<Proto> = Vec::new();
    let mut requests: Vec<String> = Vec::new();
    for (i, port) in lang.ports.iter().enumerate() {
        let label = port_label(ck, lang, i, port);
        let lead = |what: &str| match &label {
            Some(l) => {
                let l = l.split_whitespace().collect::<Vec<_>>().join(" ");
                let l = l.trim_end_matches('.');
                let mut kind = what.chars();
                let kind: String = kind
                    .next()
                    .map(|c| c.to_uppercase().chain(kind).collect())
                    .unwrap_or_default();
                format!("{}: {l}. {kind}.", port.name)
            }
            None => format!("{}: {what}.", port.name),
        };
        let mut item_doc = record_doc(ck, port.item);
        if matches!(port.kind, PortKind::EventIn { .. } | PortKind::EventLast { .. })
            && crate::session::is_host(ck, port.item, "File")
        {
            let entries = crate::session::file_accept_entries(ck, eval, program, &port.name);
            if !entries.is_empty() {
                // a C comment cannot hold `/*` or `*/`: a media family `type/*` reads `type/<any>`
                let list = entries
                    .iter()
                    .map(|e| format!("`{}`", e.replace("/*", "/<any>").replace("*/", "* /")))
                    .collect::<Vec<_>>()
                    .join(", ");
                let note = format!(
                    "This Program takes only a file matching one of {list} (a `.` entry: the name ends with it; another: the media type, or the type the name implies, equals it, `type/<any>` for a whole family; case ignored); any other file answers WB_REFUSED."
                );
                item_doc = Some(match item_doc {
                    Some(d) => format!("{}\n{note}", d.trim()),
                    None => note,
                });
            }
        }
        let with_item = |s: String| match &item_doc {
            Some(d) => format!("{s}\n{}", d.trim()),
            None => s,
        };
        match &port.kind {
            PortKind::Time | PortKind::Rng | PortKind::Wall { .. } | PortKind::Audio { .. } => {}
            PortKind::EventIn { max, cases, .. } => {
                if matches!(port.effect, Some(PortEffect::Outcome(_))) {
                    continue;
                }
                let limit = if *max > 0 {
                    format!("Up to {max} a step; the rest wait for the steps after.")
                } else {
                    "The rest wait for the steps after.".to_string()
                };
                let doc = with_item(format!("{} {limit}", lead("an event input")));
                match cases {
                    Some(cs) => {
                        for c in cs {
                            g.input(
                                "give",
                                &port.name,
                                Some(c),
                                port.item,
                                format!("{doc}\nThe case `{c}`."),
                                &mut inputs,
                            )?;
                        }
                    }
                    None => g.input("give", &port.name, None, port.item, doc, &mut inputs)?,
                }
            }
            PortKind::EventLast { last } => {
                let doc = with_item(format!(
                    "{} The step sees the latest {last} given.",
                    lead("an event input")
                ));
                match union_cases(ck, port.item) {
                    Some(cs) => {
                        for c in cs {
                            g.input(
                                "give",
                                &port.name,
                                Some(&c),
                                port.item,
                                format!("{doc}\nThe case `{c}`."),
                                &mut inputs,
                            )?;
                        }
                    }
                    None => g.input("give", &port.name, None, port.item, doc, &mut inputs)?,
                }
            }
            PortKind::Value { .. } => {
                let doc = format!(
                    "{} Holds from the next step on, until set again; before the first set the step sees the port's default.",
                    lead("a value input")
                );
                g.input("set", &port.name, None, port.item, with_item(doc), &mut inputs)?;
            }
            PortKind::ValueEach { names, .. } => {
                for n in names {
                    let doc = format!(
                        "{} for the name `{n}`. Holds from the next step on, until set again.",
                        lead("a value input")
                    );
                    g.input(
                        "set",
                        &format!("{}_{n}", port.name),
                        None,
                        port.item,
                        with_item(doc),
                        &mut inputs,
                    )?;
                }
            }
            PortKind::EventEach { names, limit, last } => {
                for n in names {
                    let how = if *last {
                        format!("The step sees the latest {limit} given.")
                    } else {
                        format!("Up to {limit} a step; the rest wait for the steps after.")
                    };
                    let doc = format!("{} for the name `{n}`. {how}", lead("an event input"));
                    g.input(
                        "give",
                        &format!("{}_{n}", port.name),
                        None,
                        port.item,
                        with_item(doc),
                        &mut inputs,
                    )?;
                }
            }
            PortKind::EventOut { max } => {
                if let Some(PortEffect::Request(e)) = port.effect {
                    requests.push(e.request.to_string());
                    continue;
                }
                let item = g.cty(port.item)?;
                let count = g.global(&format!("{}_count", port.name))?;
                let at = g.global(&format!("{}_at", port.name))?;
                let doc = with_item(format!(
                    "{} What the last step pushed (none after a step that answered WB_IDLE), valid until the next step.{}",
                    lead("an event output"),
                    if *max > 0 {
                        format!(" Up to {max} a step.")
                    } else {
                        String::new()
                    }
                ));
                outputs.push(Proto {
                    ret: "uint32_t".into(),
                    name: count,
                    params: vec![Param {
                        ty: run_const.clone(),
                        name: "run".into(),
                    }],
                    doc: Some(doc),
                });
                outputs.push(Proto {
                    ret: item.c,
                    name: at,
                    params: vec![
                        Param {
                            ty: run_const.clone(),
                            name: "run".into(),
                        },
                        Param {
                            ty: "uint32_t".into(),
                            name: "i".into(),
                        },
                    ],
                    doc: None,
                });
            }
        }
    }

    // ---- the adjusts ----
    let mut adjusts: Vec<Proto> = Vec::new();
    for t in &targets.live {
        let mut ty = strip(ck, t.ty);
        let optional = match ck.types.kind(ty) {
            TyKind::Optional(inner) => {
                ty = strip(ck, *inner);
                true
            }
            _ => false,
        };
        let c = if matches!(ck.types.kind(ty), TyKind::String) {
            "const char *".to_string()
        } else {
            // the optional's struct is what the run holds, so it is declared too
            g.cty(t.ty)?;
            g.cty(ty)?.c
        };
        let mut params = vec![(run_ptr.as_str(), "run")];
        if optional {
            params.push(("bool", "has"));
        }
        params.push((c.as_str(), "value"));
        let name = g.global(&format!("adjust_{}", t.control))?;
        let doc = adjust_doc(ck, t, lang.step.is_some(), clock, optional);
        adjusts.push(g.fixed("wb_status", &name, &params, doc)?);
    }
    // the top-level params: one adjust each, named for the `to:` Control that targets it when there is one
    let mut param_adjusts: Vec<Proto> = Vec::new();
    for pa in &targets.params {
        let name = pa.control.clone().unwrap_or_else(|| pa.name.clone());
        let c = if pa.int { "int32_t" } else { "double" };
        let params = vec![(run_ptr.as_str(), "run"), (c, "value")];
        let fname = g.global(&format!("adjust_{name}"))?;
        let doc = param_adjust_doc(pa);
        param_adjusts.push(g.fixed("wb_status", &fname, &params, doc)?);
    }

    let reads = targets
        .live
        .iter()
        .map(|t| match &builder {
            Some(b) => target_read(g, lang.info.root, &b.c, &t.address),
            None => Ok(None),
        })
        .collect::<Res<Vec<_>>>()?;

    // ---- the text ----
    let mut fixed: Vec<Proto> = vec![open];
    fixed.extend(step);
    fixed.extend(text);
    fixed.push(state_proto);
    fixed.extend(builder_proto);
    fixed.push(trap);
    fixed.push(close);
    let mut ports = inputs;
    ports.extend(outputs);
    let readers = g.readers.clone();

    let mut t = String::new();
    t.push_str(&banner(g, program, lang, &requests, has_step, has_text, wall.is_some()));
    t.push_str(&format!("#ifndef {guard}\n#define {guard}\n\n#include \"wb.h\"\n\n"));
    t.push_str(&comment(
        "",
        &memory_doc(
            &fixed_names["open"],
            &mem_macro,
            &memory,
            requests.iter().any(|r| r == "Decode" || r == "Encode"),
            !kept_names.is_empty(),
        ),
    ));
    let memory_min = memory.min();
    t.push_str(&format!("#define {mem_macro} {memory_min}u\n\n"));
    if let Some(name) = &adjust_macro {
        t.push_str(&comment(
            "",
            &adjust_memory_doc(&fixed_names["open"], &mem_macro, set_by.as_deref()),
        ));
        t.push_str(&format!("#define {name} {}u\n\n", memory.adjust));
    }
    t.push_str(&comment(
        "",
        "A run of the Program. Lives inside the buffer given to open.",
    ));
    t.push_str(&format!("typedef struct {run_c} {run_c};\n\n"));
    if !g.handles.is_empty() {
        t.push_str(&comment(
            "",
            "Handles: values that stay inside the run. Read them with the functions at the end, never by their member.",
        ));
        for h in &g.handles {
            t.push_str(h);
        }
        t.push('\n');
    }
    for d in &g.defs {
        t.push_str(d);
        t.push('\n');
    }
    let section = |t: &mut String, head: Option<&str>, list: &[Proto]| {
        if list.is_empty() {
            return;
        }
        if let Some(h) = head {
            t.push_str(&comment("", h));
            if list[0].doc.is_some() {
                t.push('\n');
            }
        }
        for pr in list {
            if let Some(d) = &pr.doc {
                t.push_str(&comment("", d));
            }
            t.push_str(&render(pr));
            if pr.doc.is_some() {
                t.push('\n');
            }
        }
    };
    section(&mut t, None, &fixed);
    section(
        &mut t,
        Some(
            "Inputs and outputs, one set per port. A give or set answers WB_REFUSED for a value outside its port's type, and WB_OK once the value is queued.",
        ),
        &ports,
    );
    let all_adjusts: Vec<Proto> = adjusts.iter().chain(param_adjusts.iter()).cloned().collect();
    section(
        &mut t,
        Some(&format!(
            "Adjusting the Program while it runs. An adjust writes the builder at once ({p}_builder reads it back) and reaches the state at the next instant, where the record logs it once, at the value in force then. A value outside the place's type answers WB_REFUSED and changes nothing; WB_TRAPPED is the run's memory filling."
        )),
        &all_adjusts,
    );
    if !targets.omitted.is_empty() {
        let lines: String = targets
            .omitted
            .iter()
            .map(|(control, why)| format!("\n`{control}`: {why}."))
            .collect();
        t.push_str(&comment(
            "",
            &format!("Not adjustable: these names have no function.{lines}"),
        ));
    }
    section(
        &mut t,
        Some(
            "Reading values. An _at, _key or _value past the end answers a zero value; a map's _get answers whether the key is in it and sets *value when it is.",
        ),
        &readers,
    );
    t.push_str("\n#endif\n");
    let mut protos = fixed;
    protos.extend(ports);
    let adjust_names = adjusts.iter().map(|a| a.name.clone()).collect();
    let param_adjust_names = param_adjusts.iter().map(|a| a.name.clone()).collect();
    protos.extend(adjusts);
    protos.extend(param_adjusts);
    protos.extend(readers);
    Ok(Header {
        prefix: p,
        text: t,
        footprint: memory.footprint,
        memory_min,
        memory,
        protos,
        touches: g.touches.clone(),
        macros: std::iter::once(mem_macro).chain(adjust_macro).collect(),
        run_ty: run_c,
        targets,
        adjusts: adjust_names,
        param_adjusts: param_adjust_names,
        reads,
    })
}

/// The C that reads the place `address` of the builder `root` (the Program's, of C type `builder`), walked as the
/// header's own types hold it: a member of a struct, a list's item by `_at`.
fn target_read(g: &mut Gen<'_>, root: DeclRef, builder: &str, address: &str) -> Res<Option<TargetRead>> {
    let ck = g.ck;
    let mut record = Some(root);
    let mut ty = None;
    let mut read = TargetRead {
        builder: builder.to_string(),
        lines: Vec::new(),
        expr: "b".to_string(),
    };
    for seg in adjust::segments(address) {
        match seg {
            Seg::Field(name) => {
                let Some(d) = record else { return Ok(None) };
                let fields = g.fields_of(d);
                let Some(i) = fields.iter().position(|(n, _)| n == name) else {
                    return Ok(None);
                };
                let Some(member) = g.members.get(&(d, i)).cloned() else {
                    return Ok(None);
                };
                if g.is_boxed(fields[i].1) {
                    return Ok(None);
                }
                read.expr = format!("{}.{member}", read.expr);
                ty = Some(fields[i].1);
            }
            Seg::Key(key) => {
                let Some(held) = ty.map(|t| strip(ck, t)) else {
                    return Ok(None);
                };
                let local = format!("e{}", read.lines.len());
                let handle = g.cty(held)?.c;
                match ck.types.kind(held).clone() {
                    TyKind::List { elem, .. } => {
                        let item = g.cty(elem)?.c;
                        read.lines
                            .push(format!("{item} {local} = {handle}_at(run, {}, {key}u);", read.expr));
                        ty = Some(elem);
                    }
                    _ => return Ok(None),
                }
                read.expr = local;
            }
        }
        record = ty.and_then(|t| match ck.types.kind(strip(ck, t)) {
            TyKind::Record(d) => Some(*d),
            _ => None,
        });
    }
    Ok(Some(read))
}

fn strip(ck: &Checked, mut ty: bench_check::TyId) -> bench_check::TyId {
    while let TyKind::Range { base, .. } = ck.types.kind(ty) {
        ty = *base;
    }
    ty
}

/// The comment on `<P>_MEMORY_ADJUST`.
fn adjust_memory_doc(open: &str, min: &str, set_by: Option<&str>) -> String {
    let mut s = format!(
        "What adjusting can need past {min}: give {open} {min} plus this and any one place may take any value of its type. It is what init builds at that value, and the old state held while init runs again. {min} alone runs the Program as exported; an adjust that needs more than the buffer has traps WB_TRAP_MEMORY, in the adjust or in the step that takes it, and the run is over."
    );
    if let Some(by) = set_by {
        s.push_str(&format!(" The largest measured was {by}."));
    }
    s
}

/// The comment on one `<p>_adjust_<control>`.
fn adjust_doc(ck: &Checked, t: &Target, steps: bool, clock: &ClockNote, optional: bool) -> String {
    let mut ty = t.ty;
    if let TyKind::Optional(inner) = ck.types.kind(ty) {
        ty = *inner;
    }
    let mut s = format!("{}: sets `{}`", t.control, t.address);
    if let TyKind::Range { lo, hi, .. } = ck.types.kind(ty) {
        s.push_str(&format!(", from {} to {}", f64::from_bits(*lo), f64::from_bits(*hi)));
    }
    if let Some(u) = &t.unit {
        s.push_str(&format!(" ({u})"));
    }
    s.push('.');
    if optional {
        s.push_str(" has = false is auto (none), and value is then not read.");
    }
    s.push_str(if steps && !matches!(clock, ClockNote::Demand) {
        " The next step reads it; the state stands."
    } else {
        " This Program runs on demand, so `init` runs again at the next instant (keep and persist fields are carried)."
    });
    s
}

/// The comment on one `<p>_adjust_<param>`: what the param is, its range and unit, and that the next
/// step reads it. A param is adjustable only on a Program with a `step`, and the adjust never re-runs
/// `init`: it wakes the step, which reads the new value (leaf wyPlxM's ruling).
fn param_adjust_doc(pa: &adjust::ParamAdjust) -> String {
    let head = pa.control.as_deref().unwrap_or(&pa.name);
    let mut s = format!("{head}: sets the param `{}`", pa.name);
    if let Some((lo, hi)) = pa.range {
        s.push_str(&format!(
            ", from {} to {}",
            wb_base::canonical(&wb_base::Value::Number(lo)),
            wb_base::canonical(&wb_base::Value::Number(hi))
        ));
    }
    if let Some(u) = &pa.unit {
        s.push_str(&format!(" ({u})"));
    }
    s.push('.');
    s.push_str(" The next step reads it; the state stands.");
    s
}

fn adjusted_step_doc(clock: &ClockNote) -> &'static str {
    if matches!(clock, ClockNote::Demand) {
        " An adjust makes an instant due too: init runs again on the new builder, and the step runs only if something else was waiting."
    } else {
        " The step also sees what was adjusted since the last one."
    }
}

fn init_only_step_doc(kept: bool) -> String {
    let mut s = "Runs the next instant, if something was adjusted since the last: init runs again on the new builder. The Program has no step, so nothing else makes an instant. Answers WB_OK, WB_IDLE (nothing was adjusted)".to_string();
    if kept {
        s.push_str(", WB_NOT_KEPT (the store refused the kept values)");
    }
    s.push_str(" or WB_TRAPPED (a trap in that init; the run is then discarded).");
    s
}
