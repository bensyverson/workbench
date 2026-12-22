//! Target profiles: what one target runs, and the one check that holds code to it.
//!
//! Requirements are inferred from the code (`needs.rs`, summed through every call); a target is
//! declared as data, written once by the kit. A [`Profile`] says which needs the target *supplies*
//! (nothing to say), which it *emulates* (it runs them, slowly: a warning, `R010`) and, for any
//! other, a tip for the refusal. A package cannot define a profile; it may promise one in its
//! manifest (`targets`), and `wb check` holds it to it.
//!
//! The refusal codes are profile-neutral (the retired JS lir module's, where the meaning carries
//! over): `R001` an `f64`, `R002` a value or statement with no form (text, a map, a list with no
//! `max`, a recursive type, a `while`, failure, a small or wide integer, a float at all), `R004`
//! recursion, `R006` a float `%`, `R007` an operation that can trap, `R009` a function value the
//! check cannot follow to its definition (the `gpu` slot check's), `R010` a need the target emulates,
//! `R011` a run that needs more memory than the target has.
//!
//! A profile also holds *limits*: quantities a run must fit (its linear memory, in one block) or that
//! are only reported (the stack its calls take). A hard limit refuses past it ([`check_memory`]); a
//! report is printed beside the check and never refuses.

use crate::esp32::ESP32_C3;
use crate::gpu::GPU;
use crate::ir::{FuncId, Program};
use crate::needs::{Need, NeedAt, needs_with_all_traps, shader_needs};
use crate::span::SrcSpan;
use bench_check::Checked;
pub use wb_base::Severity;

/// An `f64` the target lacks.
pub const R_F64: &str = "R001";
/// A float `%`.
pub const R_FLOAT_REM: &str = "R006";
/// A value or statement with no form on the target.
pub const R_NO_FORM: &str = "R002";
/// Recursion.
pub const R_RECURSION: &str = "R004";
/// An operation that can trap, with nothing proving it cannot.
pub const R_TRAP: &str = "R007";
/// A function value the check cannot follow to its definition (a local, a call's result, a generic
/// function), or one that did not lower.
pub const R_UNCHECKABLE: &str = "R009";
/// A need the target runs slowly (emulated): a warning.
pub const R_EMULATED: &str = "R010";
/// A run that needs more linear memory than the target's hard limit.
pub const R_MEMORY: &str = "R011";

/// One target: what it supplies, what it emulates, how to say why it lacks the rest, and the
/// quantities it holds a run to.
#[derive(Clone, Copy)]
pub struct Profile {
    /// The name a `--target` and a manifest's `targets` give.
    pub name: &'static str,
    /// How a finding opens when the check is of a Program on this target ("A Program on the `gpu` target").
    pub subject: &'static str,
    /// The needs the target runs natively.
    pub supplies: &'static [Need],
    /// The needs it runs in software: slow, not refused; each with what it costs there.
    pub emulates: &'static [Emulated],
    /// The way out of a lacked need, given the source text of its cause (a conversion's way out
    /// differs from a plain trap's); `None` for the generic tip.
    pub tip: fn(Need, &str) -> Option<&'static str>,
    /// The quantities a run must fit or that are reported.
    pub limits: Limits,
}

/// A need a target runs in software, and what that costs: the words its R010 warning quotes
/// ("about 100 to 904 instructions an operation"), empty when nothing was measured.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Emulated {
    pub need: Need,
    pub cost: &'static str,
}

/// Whether a limit refuses a run past it or is only reported.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LimitKind {
    /// Past it the run cannot happen on the target: the check refuses.
    Hard,
    /// Printed beside the check; never refuses.
    Report,
}

/// A quantity in bytes and how it is held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limit {
    pub bytes: u32,
    pub kind: LimitKind,
}

/// What a run's calls take of the target's stack: `base` bytes, then `per_frame` for each call deep,
/// against `limit`. The frame size is the target compiler's, measured for small functions, so the
/// figure is an estimate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stack {
    pub base: u32,
    pub per_frame: u32,
    pub limit: Limit,
}

impl Stack {
    /// The stack a run takes `depth` calls deep, by this model.
    pub fn bytes_at(&self, depth: u32) -> u32 {
        self.base.saturating_add(self.per_frame.saturating_mul(depth))
    }
}

/// A target's quantities: `None` where it states none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// The linear memory a run may have, in one block: the run block, the constants image, the
    /// state and every chunk the run takes.
    pub memory: Option<Limit>,
    pub stack: Option<Stack>,
}

impl Limits {
    /// No quantity: the target holds a run to its budgets alone.
    pub const NONE: Limits = Limits {
        memory: None,
        stack: None,
    };

    pub fn is_none(&self) -> bool {
        *self == Limits::NONE
    }
}

fn no_tips(_: Need, _: &str) -> Option<&'static str> {
    None
}

/// The page, wasm and the C engine: every need is supplied.
pub static FULL: Profile = Profile {
    name: "full",
    subject: "A Program on the `full` target",
    supplies: &Need::ALL,
    emulates: &[],
    tip: no_tips,
    limits: Limits::NONE,
};

/// The kit's profiles, in the order a help lists them.
pub fn profiles() -> &'static [&'static Profile] {
    static ALL: [&Profile; 3] = [&FULL, &GPU, &ESP32_C3];
    &ALL
}

/// R011 when a run needing at least `bytes` of linear memory is past `profile`'s hard memory
/// limit; `None` when it fits, or the profile's limit is a report or absent. `site` is where the
/// finding is shown (the Program's language).
pub fn check_memory(profile: &Profile, bytes: u64, site: SrcSpan) -> Option<ProfileFinding> {
    let limit = profile.limits.memory?;
    if limit.kind != LimitKind::Hard || bytes <= u64::from(limit.bytes) {
        return None;
    }
    Some(ProfileFinding {
        code: R_MEMORY,
        severity: Severity::Error,
        need: None,
        span: site,
        site,
        via: Vec::new(),
        message: format!(
            "{} needs at least {bytes} bytes of linear memory, more than the {} the target has in one block.",
            profile.subject, limit.bytes
        ),
        tip: "Make the state smaller (a smaller `max` on its lists, fewer fields) or the Program's constants fewer: \
              `wb check --target` prints what the run needs (on a Program file, \
              `wb bench check <file> --target`)."
            .to_string(),
    })
}

/// The kit's profile of that name.
pub fn profile(name: &str) -> Option<&'static Profile> {
    profiles().iter().copied().find(|p| p.name == name)
}

/// One finding of a profile check: a refusal (an error), or a warning for an emulated need.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProfileFinding {
    pub code: &'static str,
    pub severity: Severity,
    /// The need behind it; `None` for [`R_UNCHECKABLE`].
    pub need: Option<Need>,
    /// The first cause of the need, in the source (the site's own span when the cause is in the
    /// core library, which has no text of the author's).
    pub span: SrcSpan,
    /// The function value in a `gpu` place, or the hook's declaration, where the check began.
    pub site: SrcSpan,
    /// The functions between the site and the cause, nearest first, by name.
    pub via: Vec<String>,
    pub message: String,
    pub tip: String,
}

/// What `profile` makes of the needs of `func`: an error per lacked need, a warning per emulated one.
/// `subject` opens each message; `site` is where the check began, shown for a cause in the core.
pub fn check_function(
    c: &Checked,
    p: &Program,
    func: FuncId,
    site: SrcSpan,
    profile: &Profile,
    subject: &str,
) -> Vec<ProfileFinding> {
    check_function_in(c, p, func, site, profile, subject, false)
}

/// [`check_function`], for a shader when `shader` (`shade.texel`'s call is a fetch, not its body).
pub(crate) fn check_function_in(
    c: &Checked,
    p: &Program,
    func: FuncId,
    site: SrcSpan,
    profile: &Profile,
    subject: &str,
    shader: bool,
) -> Vec<ProfileFinding> {
    let mut out = Vec::new();
    let needs = if shader {
        shader_needs(p, func)
    } else {
        needs_with_all_traps(p, func)
    };
    for n in &needs {
        let emulated = profile.emulates.iter().find(|e| e.need == n.need);
        if profile.supplies.contains(&n.need) {
            continue;
        }
        // An `f64` is a float too: where the `f64` is already a finding, its cause says it once.
        let as_f64 = |m: &NeedAt| m.need == Need::F64 && m.span == n.span && !profile.supplies.contains(&Need::F64);
        if n.need == Need::F32 && needs.iter().any(as_f64) {
            continue;
        }
        out.push((n, finding(c, p, n, site, profile, subject, emulated)));
    }
    if shader {
        return crate::gpu_kit::collapse(c, p, func, site, subject, out);
    }
    out.into_iter().map(|(_, f)| f).collect()
}

/// The same check over every entry of a lowered Program (its hooks: `lower_program`), each cause once.
pub fn check_hooks(c: &Checked, p: &Program, profile: &Profile) -> Vec<ProfileFinding> {
    let mut out: Vec<ProfileFinding> = Vec::new();
    for (i, (_, func)) in p.entries.iter().enumerate() {
        let file = p.entry_files.get(i).copied().unwrap_or(0);
        // The hook's declaration: where a cause with no text of the author's is shown.
        let site = p.entry_spans.get(i).copied().unwrap_or(SrcSpan::new(file, 0, 0));
        for f in check_function(c, p, *func, site, profile, profile.subject) {
            // A need keeps its first cause; each trap is its own finding.
            let held = out
                .iter()
                .any(|o| o.need == f.need && (o.span == f.span || f.need != Some(Need::Trap)));
            if !held {
                out.push(f);
            }
        }
    }
    out
}

fn finding(
    c: &Checked,
    p: &Program,
    n: &NeedAt,
    site: SrcSpan,
    profile: &Profile,
    subject: &str,
    emulated: Option<&Emulated>,
) -> ProfileFinding {
    // A core body's spans are offsets into the core's text, whatever file they are filed under.
    let in_core_body = n
        .via
        .last()
        .and_then(|f| p.funcs.get(f.index()))
        .is_some_and(|f| f.core);
    let core = in_core_body || n.span.file == c.core_file || (n.span.range.start == 0 && n.span.range.end == 0);
    let span = if core { site } else { n.span };
    let text = c
        .files
        .get(span.file.0 as usize)
        .and_then(|f| f.text.get(span.range.start..span.range.end))
        .unwrap_or("")
        .to_string();
    let via: Vec<String> = n
        .via
        .iter()
        .map(|f| p.funcs.get(f.index()).map_or_else(String::new, |f| f.name.clone()))
        .collect();
    let (code, what) = describe(n.need);
    let through = if via.is_empty() {
        String::new()
    } else {
        format!(", through `{}`", via.join("` > `"))
    };
    let shown = if text.is_empty() || text.len() > 60 {
        String::new()
    } else {
        format!(" (`{text}`)")
    };
    if let Some(e) = emulated {
        let cost = if e.cost.is_empty() {
            String::new()
        } else {
            format!(" ({})", e.cost)
        };
        return ProfileFinding {
            code: R_EMULATED,
            severity: Severity::Warning,
            need: Some(n.need),
            span,
            site,
            via,
            message: format!(
                "{subject} uses {what}{shown}{through}, which the `{}` target emulates in software{cost}, so it runs slowly.",
                profile.name
            ),
            tip: format!(
                "Keep {what} out of the code that runs often, or accept the cost: the `{}` target has no hardware for it.",
                profile.name
            ),
        };
    }
    let tip = (profile.tip)(n.need, &text).map_or_else(
        || {
            format!(
                "The `{}` target does not supply `{}`: write the code without {what}.",
                profile.name,
                n.need.name()
            )
        },
        str::to_string,
    );
    ProfileFinding {
        code,
        severity: Severity::Error,
        need: Some(n.need),
        span,
        site,
        via,
        message: format!("{subject} cannot use {what}{shown}{through}."),
        tip,
    }
}

/// A need's refusal code and what it names in a sentence.
pub(crate) fn describe(n: Need) -> (&'static str, &'static str) {
    match n {
        Need::F32 => (R_NO_FORM, "a float"),
        Need::F64 => (R_F64, "an `f64`"),
        Need::Text => (R_NO_FORM, "a `String`"),
        Need::Heap => (
            R_NO_FORM,
            "a map, a set, `Bytes`, a list with no `max` or a type that holds itself",
        ),
        Need::Loop => (R_NO_FORM, "`while` or `loop`"),
        Need::Fail => (R_NO_FORM, "failure (`fails`)"),
        Need::SmallInt => (R_NO_FORM, "a `u8`, `u16` or `i16`"),
        Need::WideInt => (R_NO_FORM, "an `i64` or `u64`"),
        Need::FloatRem => (R_FLOAT_REM, "`%` on floats"),
        Need::Saturating => (R_NO_FORM, "a saturating operation"),
        Need::Recursion => (R_RECURSION, "recursion"),
        Need::Trap => (R_TRAP, "an operation that can trap"),
    }
}
