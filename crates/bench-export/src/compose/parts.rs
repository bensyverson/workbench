//! Each part as a Program of its own: its session (the per-Program C), its side of the schedule appended to
//! the unit, and the slots its sliders live in.

use super::{ComposeError, Ctx, PART_C, PartCtx, fail};
use crate::session::session;
use bench_c::Budgets;
use bench_check::Checked;
use bench_eval::{Budget, Program as EvalProgram};
use bench_lir::lir::Mem;
use bench_rt::{ParamId, Val};
use std::fmt::Write;
use wb_run::composed::Composed;
use wb_run::{Language, PortKind};

/// The hooks a Program lowers with (`session`'s own list).
fn hooks_of(lang: &Language) -> Vec<&'static str> {
    ["clock", "init", "step", "text"]
        .into_iter()
        .filter(|h| lang.info.hooks.iter().any(|x| x.name == *h))
        .collect()
}

/// A slider's slot in a part's memory: the address, and 0 for an f64, 1 for an i32, 2 when the lowered
/// Program has no slot for it (it reads nothing of it, but a move still wakes the part).
fn slots_of(
    ck: &Checked,
    eval: &EvalProgram<'_>,
    part: &str,
    lang: &Language,
    sliders: &[String],
) -> Result<Vec<(u32, u32)>, ComposeError> {
    if sliders.is_empty() {
        return Ok(Vec::new());
    }
    let hooks = hooks_of(lang);
    let ir = bench_ir::lower_program_with(ck, part, &hooks, eval)
        .map_err(|e| ComposeError(format!("part `{part}` does not lower: {}", e.message)))?;
    let lir = bench_lir::lower::lower(&ir, &hooks)
        .map_err(|e| ComposeError(format!("part `{part}` does not lower to memory form: {e}")))?;
    sliders
        .iter()
        .map(|name| {
            let info = lang.params.iter().find(|p| p.name == *name).ok_or_else(|| {
                ComposeError(format!(
                    "part `{part}` reads the slider `{name}`, which it has no param for"
                ))
            })?;
            let id = ck
                .const_order
                .iter()
                .position(|d| *d == info.decl)
                .map(|i| ParamId(i as u32));
            Ok(match id.and_then(|id| lir.params.iter().find(|s| s.id == id)) {
                Some(s) => (s.at, if s.mem == Mem::F64 { 0 } else { 1 }),
                None => (0, 2),
            })
        })
        .collect()
}

/// The part's side of the schedule, to append to its unit.
fn ops(prefix: &str, slots: &[(u32, u32)]) -> String {
    let mut s = String::new();
    s.push_str("\n/* ---- the composition's side of this part (src/compose.rs) ---- */\n");
    s.push_str("typedef struct bs_pslot { u32 at; u32 kind; } bs_pslot;\n");
    let _ = writeln!(s, "#define BS_{prefix}_NPSLOTS {}u", slots.len());
    let rows: Vec<String> = slots.iter().map(|(a, k)| format!("{{ {a}u, {k}u }}")).collect();
    let _ = writeln!(
        s,
        "static const bs_pslot bs_{prefix}_pslots[] = {{ {} }};\n",
        if rows.is_empty() {
            "{ 0u, 2u }".to_string()
        } else {
            rows.join(", ")
        }
    );
    s.push_str(&PART_C.replace("@P@", prefix));
    s
}

/// Whether the slider's value is read by a constant the build computes: a move would build its part again
/// (wb-run's `param_tried`), which no C run can follow.
fn rebuilds(ck: &Checked, eval: &EvalProgram<'_>, lang: &Language, name: &str) -> Option<String> {
    let info = lang.params.iter().find(|p| p.name == name)?;
    let at = |x: f64| (info.decl, if info.int { Val::Int(x as i64) } else { Val::F64(x) });
    let (lo, hi) = info.range.unwrap_or((0.0, 1.0));
    for x in [lo, hi] {
        let Ok(trial) = EvalProgram::new_with_params(ck, Budget::default(), &[at(x)]) else {
            return Some(format!("the constants do not build with `{name}` at {x}"));
        };
        let differs = ck.const_order.iter().any(|d| {
            !lang.params.iter().any(|p| p.decl == *d)
                && eval.constant_value(*d).map(Val::show_ids) != trial.constant_value(*d).map(Val::show_ids)
        });
        if differs {
            return Some(format!(
                "a constant the build computes reads the slider `{name}`, so moving it builds a part again, which a C run cannot"
            ));
        }
    }
    None
}

pub(super) fn build(
    ck: &Checked,
    eval: &mut EvalProgram<'_>,
    composed: &Composed,
    budgets: Budgets,
) -> Result<Ctx, ComposeError> {
    let mut parts = Vec::new();
    for part in &composed.parts {
        let name = &part.name;
        let mut s =
            session(ck, eval, name, budgets).map_err(|e| ComposeError(format!("part `{name}` has no C run: {e}")))?;
        let lang = wb_run::language_of(ck, eval, name)
            .ok_or_else(|| ComposeError(format!("part `{name}` is no Program of this source")))?;
        if lang.ports.iter().any(|p| matches!(p.kind, PortKind::Wall { .. })) {
            return fail(format!(
                "part `{name}` takes a `WallTime`, which a composition's step does not give"
            ));
        }
        let sliders: Vec<String> = composed
            .params
            .iter()
            .filter(|p| p.read_by.iter().any(|r| r == name))
            .map(|p| p.name.clone())
            .collect();
        for slider in &sliders {
            if let Some(why) = rebuilds(ck, eval, &lang, slider) {
                return fail(format!("part `{name}`: {why}"));
            }
        }
        let slots = slots_of(ck, eval, name, &lang, &sliders)?;
        s.c.push_str(&ops(name, &slots));
        parts.push(PartCtx {
            name: name.clone(),
            session: s,
            lang,
            sliders,
        });
    }
    Ok(Ctx { parts })
}
