//! An epoch: one build of the Program the run plays, with what is read off it once (its language,
//! its clock). A rebuild that changes the build starts a new epoch; a rewind before it brings the
//! older one back (the run keeps the others parked until no checkpoint stands in them).

use super::{Clock, Pacing, RunError, clock_of, hash, hook_value, refuse};
use crate::build_key::Build;
use crate::codes::*;
use crate::ports::{Language, language_of};
use bench_check::{Checked, DeclRef, TyId};
use bench_eval::{Budget, BuildError, Program};
use bench_rt::Val;

pub(super) struct Epoch<'a> {
    pub id: usize,
    pub ck: &'a Checked,
    pub program: Program<'a>,
    pub lang: Language,
    pub p: Val,
    pub clock: Clock,
    pub state_ty: TyId,
    /// How many times the build changed, from 1.
    pub revision: u32,
    /// The build key's inputs, for a run that rebuilds from text.
    pub build: Option<Build>,
    /// The entry text a rebuild input put in force; none before any.
    pub text: Option<String>,
}

/// A build with its `init` run: the epoch, the state `init` gave and its hash, and the params whose
/// value did not fit the new build (name and why), which it was built without.
pub(super) struct Fresh<'a> {
    pub epoch: Epoch<'a>,
    pub state: Val,
    pub hash: [u8; 32],
    pub misfit: Vec<(String, String)>,
}

/// A param's value does not fit it: its `in:` range, or a whole number for `Param<int>`.
pub(super) fn misfit(param: &crate::ports::ParamInfo, x: f64) -> Option<String> {
    if !x.is_finite() || (param.int && x.fract() != 0.0) {
        return Some(format!("{x}: it takes a whole number"));
    }
    match param.range {
        Some((lo, hi)) if !(lo..=hi).contains(&x) => Some(format!("{x}: its range is {lo}...{hi}")),
        _ => None,
    }
}

/// The number a param's `let` takes in a build, as bench-eval's `new_with_params` reads it.
pub(super) fn override_of(param: &crate::ports::ParamInfo, x: f64) -> (DeclRef, Val) {
    (param.decl, if param.int { Val::Int(x as i64) } else { Val::F64(x) })
}

/// Builds the checked program with the params in `set` (name and value) taking the values given, finds
/// the Program `name`, reads its clock and runs `init`. Refused: N009 (no such Program), N022 (it
/// does not build, has no `init`, or the files hold more than one language), N006 (a clock that is
/// not one), N015 (a trap in `clock` or `init`).
pub(super) fn build_epoch<'a>(
    ck: &'a Checked,
    name: &str,
    budget: Budget,
    pacing: Pacing,
    set: &[(String, f64)],
) -> Result<Fresh<'a>, RunError> {
    let (mut program, mut lang) = stage(ck, name, budget, &[])?;
    let mut misfits = Vec::new();
    let mut overrides = Vec::new();
    for (n, x) in set {
        let Some(param) = lang.params.iter().find(|p| p.name == *n) else {
            misfits.push((n.clone(), "the Program has no such param".to_string()));
            continue;
        };
        match misfit(param, *x) {
            Some(why) => misfits.push((n.clone(), why)),
            None => overrides.push(override_of(param, *x)),
        }
    }
    if !overrides.is_empty() {
        (program, lang) = stage(ck, name, budget, &overrides)?;
    }
    let Some(p) = program.program_value(name).cloned() else {
        return Err(refuse(N009, format!("no Program `{name}`")));
    };
    let (Some(state_ty), true) = (lang.state_ty, lang.has_init) else {
        return Err(refuse(
            N022,
            format!("`{name}`'s language has no `init`: a Program of data, with nothing to run"),
        ));
    };
    let clock = if lang.has_clock {
        let v = hook_value(&mut program, "clock", vec![p.clone()], None, "`clock`")?;
        clock_of(ck, &v)?
    } else {
        Clock::Demand
    };
    if pacing == Pacing::None && clock != Clock::Demand {
        return Err(refuse(
            N016,
            format!("the Program's clock is {clock:?}, and a run with no clock plays only a `.demand` Program"),
        ));
    }
    let state = hook_value(&mut program, "init", vec![p.clone()], None, "`init`")?;
    let hash = hash(ck, state_ty, &state)?;
    let epoch = Epoch {
        id: 0,
        ck,
        program,
        lang,
        p,
        clock,
        state_ty,
        revision: 1,
        build: None,
        text: None,
    };
    Ok(Fresh {
        epoch,
        state,
        hash,
        misfit: misfits,
    })
}

/// Builds (every `let`, `check`, `describe`) and finds the Program and its language.
fn stage<'a>(
    ck: &'a Checked,
    name: &str,
    budget: Budget,
    overrides: &[(DeclRef, Val)],
) -> Result<(Program<'a>, Language), RunError> {
    let built = Program::build_with_params(ck, budget, overrides).map_err(|e| match e {
        BuildError::Run(e) => {
            let mut r = super::eval_error(e, None, "the build");
            r.code = N022;
            r
        }
        BuildError::Problems(ps) => refuse(
            N022,
            format!(
                "the Program does not build: {}",
                ps.iter()
                    .map(|p| format!("{} ({})", p.message, p.code))
                    .collect::<Vec<_>>()
                    .join("; ")
            ),
        ),
    })?;
    let mut program = built.program;
    if program.program_value(name).is_none() {
        let names = program.programs().join(", ");
        return Err(refuse(
            N009,
            format!("no Program `{name}` in the checked files (they hold: {names})"),
        ));
    }
    if ck.languages.len() > 1 {
        return Err(refuse(
            N022,
            "the checked files hold more than one language; a run plays one",
        ));
    }
    let lang = language_of(ck, &mut program, name)
        .ok_or_else(|| refuse(N009, format!("`{name}` is not a Program of a language")))?;
    Ok((program, lang))
}
