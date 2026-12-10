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
//! check cannot follow to its definition (the `gpu` slot check's), `R010` a need the target emulates.

use crate::gpu::GPU;
use crate::ir::{FuncId, Program};
use crate::needs::{Need, NeedAt, needs_with_all_traps};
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

/// One target: what it supplies, what it emulates and how to say why it lacks the rest.
#[derive(Clone, Copy)]
pub struct Profile {
    /// The name a `--target` and a manifest's `targets` give.
    pub name: &'static str,
    /// How a finding opens when the check is of a Program on this target ("A Program on the `gpu` target").
    pub subject: &'static str,
    /// The needs the target runs natively.
    pub supplies: &'static [Need],
    /// The needs it runs in software: slow, not refused.
    pub emulates: &'static [Need],
    /// The way out of a lacked need, given the source text of its cause (a conversion's way out
    /// differs from a plain trap's); `None` for the generic tip.
    pub tip: fn(Need, &str) -> Option<&'static str>,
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
};

/// The kit's profiles, in the order a help lists them.
pub fn profiles() -> &'static [&'static Profile] {
    static ALL: [&Profile; 2] = [&FULL, &GPU];
    &ALL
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
    /// The function value in a `gpu` place, or the hook's file, where the check began.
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
    let mut out = Vec::new();
    let needs = needs_with_all_traps(p, func);
    for n in &needs {
        let emulated = profile.emulates.contains(&n.need);
        if profile.supplies.contains(&n.need) {
            continue;
        }
        // An `f64` is a float too: where the `f64` is already a finding, its cause says it once.
        let as_f64 = |m: &NeedAt| m.need == Need::F64 && m.span == n.span && !profile.supplies.contains(&Need::F64);
        if n.need == Need::F32 && needs.iter().any(as_f64) {
            continue;
        }
        out.push(finding(c, p, n, site, profile, subject, emulated));
    }
    out
}

/// The same check over every entry of a lowered Program (its hooks: `lower_program`), each cause once.
pub fn check_hooks(c: &Checked, p: &Program, profile: &Profile) -> Vec<ProfileFinding> {
    let mut out: Vec<ProfileFinding> = Vec::new();
    for (i, (_, func)) in p.entries.iter().enumerate() {
        let file = p.entry_files.get(i).copied().unwrap_or(0);
        let site = SrcSpan::new(file, 0, 0);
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
    emulated: bool,
) -> ProfileFinding {
    let core = n.span.file == c.core_file || (n.span.range.start == 0 && n.span.range.end == 0);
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
    if emulated {
        return ProfileFinding {
            code: R_EMULATED,
            severity: Severity::Warning,
            need: Some(n.need),
            span,
            site,
            via,
            message: format!(
                "{subject} uses {what}{shown}{through}, which the `{}` target emulates in software, so it runs slowly.",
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
fn describe(n: Need) -> (&'static str, &'static str) {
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
