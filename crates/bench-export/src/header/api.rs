//! The functions of a Program's header: `open`, `step`, `text`, `state`, `builder`, `trap`, `close`,
//! and one set per port (design decisions 2 to 6), with the comments the Program itself supports.

use super::ctypes::{CTy, Gen, Param, Proto, Res, comment};
use super::ports::{port_label, record_doc, union_cases};
use super::text::{banner, open_doc, render, state_doc, step_doc};
use super::{Header, HeaderError, RUN_OBJECT_ESTIMATE};
use bench_check::{Checked, DeclInfo, TyKind};
use bench_eval::{Outcome, Program as EvalProgram};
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
        match (&p.kind, p.effect) {
            (PortKind::Audio { .. }, _) => {
                return Err(HeaderError::new(
                    format!("the audio output `{}`", p.name),
                    "has no C form yet: an audio port is written block by block into the host's device, which the C export has no host slot for",
                ));
            }
            (_, Some(PortEffect::Request(e) | PortEffect::Outcome(e)))
                if e.request == "Decode" || e.request == "Encode" =>
            {
                return Err(HeaderError::new(
                    format!("`{}` (port `{}`)", e.request, p.name),
                    "is refused by name: the C export has no image codec, so a Program that decodes or encodes pictures is not an export target (decided 2026-12-12; see the design's open question 1)",
                ));
            }
            _ => {}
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

/// bench-lir's footprint of the Program's hooks, in bytes.
pub fn footprint(ck: &Checked, eval: &mut EvalProgram<'_>, program: &str, lang: &Language) -> Res<u64> {
    let hooks = hooks_of(lang);
    let ir = bench_ir::lower_program_with(ck, program, &hooks, eval).map_err(|e| {
        HeaderError::new(
            format!("`{program}`"),
            format!("does not lower, so its memory cannot be read: {}", e.message),
        )
    })?;
    let lir = bench_lir::lower::lower(&ir, &hooks).map_err(|e| {
        HeaderError::new(
            format!("`{program}`"),
            format!("does not lower to memory form, so its memory cannot be read: {e}"),
        )
    })?;
    bench_lir::footprint::footprint(&ir, &lir, &hooks)
        .map(|f| f.total())
        .map_err(|e| HeaderError::new(format!("`{program}`"), format!("has no footprint: {e}")))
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
    _eval: &mut EvalProgram<'_>,
    program: &str,
    lang: &Language,
    footprint: u64,
    clock: &ClockNote,
) -> Res<Header> {
    let ck = g.ck;
    let p = g.prefix.clone();
    let up = p.to_uppercase();
    // the names the header fixes are claimed first, so a Bench name that spells one moves, not they
    let guard = g.globals.claim(&format!("{up}_H"));
    let mem_macro = g.globals.claim(&format!("{up}_MEMORY_MIN"));
    let run_c = g.global("run")?;
    let run_ptr = format!("{run_c} *");
    let run_const = format!("const {run_c} *");

    // the fixed functions' names, before any type can take one
    let mut fixed_names = std::collections::HashMap::new();
    for n in ["open", "step", "text", "state", "builder", "trap", "close"] {
        fixed_names.insert(n, g.global(n)?);
    }
    let has_step = lang.step.is_some();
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
            step_doc(clock, wall, !kept_names.is_empty()),
        )?)
    } else {
        None
    };
    let text = if has_text {
        Some(g.fixed(
            "wb_status",
            &fixed_names["text"],
            &[(run_ptr.as_str(), "run"), ("wb_text *", "text")],
            "Runs the Program's text and sets *text to it (not ending in a NUL; see wb.h for how long it stays valid). Answers WB_OK or WB_TRAPPED.".to_string(),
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
        state_doc(has_step),
    )?;
    let builder_proto = match &builder {
        Some(b) => Some(
            g.fixed(
                &b.c,
                &fixed_names["builder"],
                &[(run_const.as_str(), "run")],
                "The builder values the Program was exported with (the Program's `let`; they cannot change in a run)."
                    .into(),
            )?,
        ),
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
        let item_doc = record_doc(ck, port.item);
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
        &format!(
            "The least buffer {p}_open takes, in bytes: the Program's memory once opened ({footprint}, from bench-lir's footprint) plus {RUN_OBJECT_ESTIMATE} for the run itself (an estimate the export's core replaces with a measure). What the Program builds afterward needs more: a run that fills its buffer traps WB_TRAP_MEMORY."
        ),
    ));
    let memory_min = footprint + RUN_OBJECT_ESTIMATE;
    t.push_str(&format!("#define {mem_macro} {memory_min}u\n\n"));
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
    protos.extend(readers);
    Ok(Header {
        prefix: p,
        text: t,
        footprint,
        memory_min,
        protos,
        touches: g.touches.clone(),
        macros: vec![mem_macro],
        run_ty: run_c,
    })
}
