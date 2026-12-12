//! A fixed composition as C: one `<workbench>_step(run)` over the parts' own runs ([the design](
//! ../../../project/2026-12-12-c-export-design.md), decision 12 and its "Composed export" block).
//!
//! [`compose`] reads the checked composition (`wb_run::composed::Composed`, which `wb_workbench::compose`
//! plans) and writes, beside each part's own unit (`session`, the per-Program C, one per part `let` so two
//! parts of one Program do not collide), `<workbench>.h` and `<workbench>.c`: the second schedule, wb-run's
//! `WorkbenchRun` in C. What it keeps of the first: the instant at 0 (every part steps once, in wire order),
//! the order within an instant, what waits for its consumer until the consumer runs, a delayed wire and a
//! param wire delivering a millisecond later, an overflow policy seeing what one step takes, a value wire
//! sending only a change, the part's own `Rng` seeded from the run's and the part's name, and a trap
//! stopping its part and not the workbench. What it does not copy: the JSON crossing. A delivery is typed
//! C (`copy.rs`).
//!
//! Only `.none`/`.demand` compositions are served (the design's D3): a part with a `.tick` or `.frame`
//! clock, an audio output, a `WallTime` or a port per declared name is refused by its name. Time is a whole
//! number of milliseconds because nothing else can be: every instant of such a composition is the one
//! before it plus a millisecond, or 0.

mod copy;
mod emit;
mod parts;
mod sched;

use crate::session::Session;
use bench_c::Budgets;
use bench_check::Checked;
use bench_eval::Program as EvalProgram;
use std::fmt;
use wb_run::composed::Composed;

/// `c/compose_part.c`: a part's side of the schedule, appended to the part's unit.
pub const PART_C: &str = include_str!("../c/compose_part.c");

/// Why a composition has no C: what the first leaf does not serve, or what does not lower.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComposeError(pub String);

impl fmt::Display for ComposeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ComposeError {}

/// A part's files: its own header and unit (with its side of the schedule appended).
#[derive(Clone, Debug)]
pub struct PartUnit {
    /// The part's `let` name, which is its C prefix.
    pub name: String,
    /// `<name>.h`.
    pub header: String,
    /// `<name>.c`.
    pub c: String,
    pub memory_min: u64,
}

/// A composition's C: the workbench's header and unit, and each part's.
#[derive(Clone, Debug)]
pub struct Composition {
    pub prefix: String,
    /// `<prefix>.h`.
    pub header: String,
    /// `<prefix>.c`: the scheduler; compile it beside the parts' units and `bench_c::MATH_C` when `math` is
    /// not empty.
    pub c: String,
    /// The functions `<prefix>.h` declares for the inputs no wire feeds (gives, sets, sliders), in order.
    pub protos: Vec<crate::header::Proto>,
    pub parts: Vec<PartUnit>,
    /// The `bm_*` functions any part calls: link `bench_c::MATH_C` and `-lm`.
    pub math: Vec<String>,
}

pub(crate) fn fail<T>(why: impl Into<String>) -> Result<T, ComposeError> {
    Err(ComposeError(why.into()))
}

fn ident_ok(name: &str) -> bool {
    let mut cs = name.chars();
    cs.next().is_some_and(|c| c.is_ascii_alphabetic())
        && cs.all(|c| c.is_ascii_alphanumeric() || c == '_')
        && name != "wb"
}

/// The composition `composed` of the checked, built source `ck` as C. `budgets` is what each part's build
/// does with the step and cell budgets.
pub fn compose(
    ck: &Checked,
    eval: &mut EvalProgram<'_>,
    composed: &Composed,
    budgets: Budgets,
) -> Result<Composition, ComposeError> {
    let w = &composed.workbench;
    if !ident_ok(w) {
        return fail(format!(
            "the workbench `{w}` cannot be a C prefix: it must start with a letter, use letters, digits and `_`, and not be `wb`"
        ));
    }
    // refuse by the part's name what the first schedule does not serve
    for part in &composed.parts {
        if part.clock != "demand" {
            let what = match part.clock.split_once(' ') {
                Some(("tick", n)) => format!("a `.tick` clock of {n} s"),
                None if part.clock == "frame" => "a `.frame` clock (a display part)".to_string(),
                _ => format!("the clock `{}`", part.clock),
            };
            return fail(format!(
                "part `{}` has {what}: a composition is exported with `.demand` parts only, since a clocked part needs a real-time platform",
                part.name
            ));
        }
        if let Some(p) = part.ports.iter().find(|p| p.kind.ends_with("-each")) {
            return fail(format!(
                "part `{}` has the port `{}`, one input for each declared name, which the C run does not give",
                part.name, p.name
            ));
        }
        if !ident_ok(&part.name) {
            return fail(format!("part `{}` cannot be a C prefix", part.name));
        }
    }
    let ctx = parts::build(ck, eval, composed, budgets)?;
    let plan = emit::plan(ck, &ctx, composed)?;
    let (header, protos) = emit::header(composed, &ctx, &plan);
    let c = sched::unit(composed, &ctx, &plan)?;
    let math = ctx.math();
    Ok(Composition {
        prefix: w.clone(),
        header,
        c,
        protos,
        parts: ctx
            .parts
            .iter()
            .map(|p| PartUnit {
                name: p.name.clone(),
                header: p.session.header.text.clone(),
                c: p.session.c.clone(),
                memory_min: p.session.header.memory_min,
            })
            .collect(),
        math,
    })
}

/// What one part contributes, with its session.
pub(crate) struct PartCtx {
    pub name: String,
    pub session: Session,
    pub lang: wb_run::Language,
    /// The sliders the part reads, by name, each with its place in the part's table of slots.
    pub sliders: Vec<String>,
}

/// Everything the emitter reads.
pub(crate) struct Ctx {
    pub parts: Vec<PartCtx>,
}

impl Ctx {
    fn math(&self) -> Vec<String> {
        let mut m: Vec<String> = self.parts.iter().flat_map(|p| p.session.math.clone()).collect();
        m.sort();
        m.dedup();
        m
    }
}
