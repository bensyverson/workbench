//! An epoch: one build of the Program the run plays, with what is read off it once (its language,
//! its clock). A rebuild that changes the build starts a new epoch; a rewind before it brings the
//! older one back (the run keeps the others parked until no checkpoint stands in them).

use super::{Clock, Pacing, RunError, clock_of, fault_error, hash_error, refuse};
use crate::build_event::StateFate;
use crate::build_key::Build;
use crate::codes::*;
use crate::engine::{EngineKind, EngineUse, Hooks, hooks_for};
use crate::ports::{Language, language_of};
use bench_check::{Checked, DeclInfo, DeclRef, TyId};
use bench_eval::{Budget, BuildError, CheckedRef, HeldProgram, Program};
use bench_rt::{Rec, Val};
use std::rc::Rc;

pub(super) struct Epoch<'a> {
    pub id: usize,
    /// The checked text the build is of: borrowed from a run's host, or shared by this epoch's
    /// program, its hooks and any holder of the same text (the run's host's cache, a candidate), and
    /// freed with the last of them.
    pub ck: CheckedRef<'a>,
    /// bench-eval's program: the build-time engine (constants, defaults, params, JSON), and the
    /// tree engine's hooks.
    pub program: HeldProgram<'a>,
    /// The hooks, on the engine in use; it holds the state.
    pub engine: Box<dyn Hooks<'a> + 'a>,
    /// The engine asked for and the one in use.
    pub engine_use: EngineUse,
    pub lang: Language,
    pub clock: Clock,
    pub state_ty: TyId,
    /// How many times the build changed, from 1.
    pub revision: u32,
    /// The build key's inputs, for a run that rebuilds from text.
    pub build: Option<Build>,
    /// The entry text a rebuild input put in force; none before any.
    pub text: Option<String>,
    /// The params as the build of the same checked text with no param values given reads them (names, kinds,
    /// ranges): what a later build of this text with values reads them from (`Given::params`).
    pub base_params: Vec<crate::ports::ParamInfo>,
    /// The Program's value as the build made it.
    pub base: Val,
    /// The value the engine calls the hooks with: `base` with the targets `applied` in it.
    pub builder: Val,
    pub applied: super::target::Targets,
}

impl Epoch<'_> {
    /// bench-eval's `json_to_val` on this build.
    pub fn json_to_val(&self, program: &str, ty: TyId, j: &wb_base::Value) -> Result<Val, String> {
        self.program.with(|p| p.json_to_val(program, ty, j))
    }

    /// Each top-level param's number in this build, by name.
    pub fn param_numbers(&self) -> crate::log::Params {
        self.lang
            .params
            .iter()
            .filter_map(|p| {
                let v = self.constant_value(p.decl)?;
                let x = match &v {
                    Val::Record(r) | Val::Param(_, r) => r.fields.first()?.as_f64(),
                    v => v.as_f64(),
                };
                Some((p.name.clone(), x))
            })
            .collect()
    }

    /// The value of the constant `d` in this build.
    pub fn constant_value(&self, d: DeclRef) -> Option<Val> {
        self.program.with(|p| p.constant_value(d).cloned())
    }
}

/// A build with its `init` run: the epoch (its engine holds the state `init` gave), the state's
/// hash, and the params whose value did not fit the new build (name and why), which it was built
/// without.
pub(super) struct Fresh<'a> {
    pub epoch: Epoch<'a>,
    pub hash: [u8; 32],
    pub misfit: Vec<(String, String)>,
    /// The targets this build does not take (address, code, message): it was built without them.
    pub lost: Vec<(String, &'static str, String)>,
}

/// The hash of a state record's type: sha256 of its schema, the version-independent description the
/// binary form carries (names, field order and types, nested records, ranges and list bounds; not
/// field defaults, hooks or the text of the build). `None` for a type with no binary encoding.
fn state_type_hash(ck: &Checked, ty: TyId) -> Option<[u8; 32]> {
    bench_rt::binary::schema(ck, ty).ok().map(|s| wb_base::sha256(&s))
}

impl Fresh<'_> {
    /// Puts the state of `old`, the build in force, into this build when the two state records have
    /// the same type hash and the Program is clocked (a tick or frame Program's state is what it
    /// accumulated; a demand Program's is what `init` and its inputs made of the build, which an
    /// edit must show): the new build then steps it. Otherwise (or when the state cannot cross)
    /// `init`'s state stays. Moves the state through its binary form, which each engine reads and
    /// writes alike, and checks that the hash survived.
    ///
    /// A field holding a name `program` no longer declares reads nothing, and a read by a name never
    /// fails (`[name.read]`), so it takes the value `init` gives and the rest keep the old state's; the
    /// fields that took `init`'s value come back as notes (N027 for the caller). A list or a map that
    /// only lost entries keeps the rest, and says so ([`carried`](super::kept::carried) notes it).
    pub(super) fn keep_state_of(&mut self, old: &Epoch<'_>, program: &str) -> (StateFate, Vec<String>) {
        if old.clock == Clock::Demand || self.epoch.clock == Clock::Demand {
            return (StateFate::Init, Vec::new());
        }
        let mut notes = Vec::new();
        let mut wrote = false;
        let kept = (|| {
            let state = old.engine.state()?;
            let same = state_type_hash(&old.ck, old.state_ty)? == state_type_hash(&self.epoch.ck, self.epoch.state_ty)?;
            if !same {
                return None;
            }
            let was = old.engine.hash().ok()?;
            let bytes = bench_rt::binary::encode(&old.ck, old.state_ty, &state).ok()?;
            // no limit: these bytes are a live state's, which the limit against forged lengths would drop
            let carried =
                bench_rt::binary::decode_within(&self.epoch.ck, self.epoch.state_ty, &bytes, u64::MAX).ok()?;
            let stale = super::kept::stale_fields(&self.epoch, &carried, program)?;
            wrote = true;
            if stale.is_empty() {
                return (self.epoch.engine.set_state(carried) && self.epoch.engine.hash().ok()? == was).then_some(was);
            }
            // The state is mixed: `init`'s state — what this engine holds now — on the fields that no
            // longer read, the old state's on the rest.
            let Val::Record(init) = &self.epoch.engine.state()? else {
                return None;
            };
            let Val::Record(old_rec) = &carried else {
                return None;
            };
            let mut mixed = Rec {
                decl: init.decl,
                index: init.index,
                fields: init.fields.clone(),
            };
            for (i, v) in old_rec.fields.iter().enumerate() {
                let Some(slot) = mixed.fields.get_mut(i) else { continue };
                match stale.iter().find(|(j, _)| *j == i) {
                    // A list or a map that only lost entries keeps the rest, in order.
                    Some((_, super::kept::FieldFate::Trimmed(kept))) => *slot = kept.clone(),
                    // The value as a whole no longer reads: it takes what `init` gave.
                    Some((_, super::kept::FieldFate::Reset)) => {}
                    None => *slot = v.clone(),
                }
            }
            mixed.refresh(&self.epoch.ck);
            if !self.epoch.engine.set_state(Val::Record(Rc::new(mixed))) {
                return None;
            }
            // Every field that took `init`'s value or lost entries says so, one note each (N027 for the caller).
            if let Some(DeclInfo::Record { fields }) = self.epoch.ck.decl(init.decl) {
                for (i, fate) in &stale {
                    if let Some(f) = fields.get(*i) {
                        notes.push(match fate {
                            super::kept::FieldFate::Reset => {
                                format!("`{}` is not kept: its value no longer reads", f.name)
                            }
                            super::kept::FieldFate::Trimmed(_) => {
                                format!("`{}` loses the entries that hold a name no longer declared", f.name)
                            }
                        });
                    }
                }
            }
            self.epoch.engine.hash().ok()
        })();
        if let Some(hash) = kept {
            self.hash = hash;
            return (StateFate::Kept, notes);
        }
        // A write that did not take leaves the engine with another state, or none: `init` makes one.
        if wrote {
            let ep = &mut self.epoch;
            crate::first::counted();
            let _ = ep.program.with(|p| ep.engine.init(p));
            self.hash = ep.engine.hash().unwrap_or(self.hash);
        }
        (StateFate::Init, notes)
    }
}

/// A param's value does not fit it: its `in:` range, or a whole number for `Param<int>`.
pub(super) fn misfit(param: &crate::ports::ParamInfo, x: f64) -> Option<String> {
    if !x.is_finite() || (param.int && x.fract() != 0.0) {
        return Some(format!("{x}: it takes a whole number"));
    }
    // A `Param<int>` holds an `i64`: without readable bounds, a number past it would saturate.
    if param.int && !(-9223372036854775808.0..9223372036854775808.0).contains(&x) {
        return Some(format!("{x}: it is outside the range of an i64"));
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

/// What a build may take instead of making it again, each only when it was made on the same checked text
/// under the same budget.
#[derive(Clone, Copy, Default)]
pub(super) struct Given<'g> {
    /// The state `init` gave (`FirstState`), taken when no param value is given.
    pub first: Option<&'g crate::FirstState>,
    /// The params as a build with no param values read them (an epoch's `base_params`): a build with values
    /// then makes no build without them to read the params' names and ranges.
    pub params: Option<&'g [crate::ports::ParamInfo]>,
    /// The targets in force, which go into the builder before `init`.
    pub targets: &'g [(String, wb_base::Value)],
}

/// Builds the checked program with the params in `set` (name and value) taking the values given, finds
/// the Program `name` (a workbench part's `let` included), reads its clock and runs `init`, or starts on
/// `given.first` when it was made on this build (`FirstState`). Refused:
/// N009 (no such Program), N022 (it does not build or has no `init`), N006 (a clock that is not
/// one), N015 (a trap in `clock` or `init`).
pub(super) fn build_epoch<'a>(
    ck: CheckedRef<'a>,
    name: &str,
    budget: Budget,
    pacing: Pacing,
    (engine, compiler, c): (
        EngineKind,
        Option<crate::run::CompilerRef<'a>>,
        Option<&'a dyn bench_lir::session::Backend>,
    ),
    set: &[(String, f64)],
    given: Given<'_>,
) -> Result<Fresh<'a>, RunError> {
    // The build without values reads the params; one made before on this text has (a build is a function of the
    // checked text and the budget), so with values given it is not made again.
    let (mut built, base_params) = match given.params.filter(|_| !set.is_empty()) {
        Some(params) => (None, params.to_vec()),
        None => {
            let (program, lang) = stage(&ck, name, budget, &[])?;
            let params = lang.params.clone();
            (Some((program, lang)), params)
        }
    };
    let mut misfits = Vec::new();
    let mut overrides = Vec::new();
    for (n, x) in set {
        let Some(param) = base_params.iter().find(|p| p.name == *n) else {
            misfits.push((n.clone(), "the Program has no such param".to_string()));
            continue;
        };
        match misfit(param, *x) {
            Some(why) => misfits.push((n.clone(), why)),
            None => overrides.push(override_of(param, *x)),
        }
    }
    if !overrides.is_empty() {
        built = Some(stage(&ck, name, budget, &overrides)?);
    }
    let (program, lang) = match built {
        Some(b) => b,
        None => stage(&ck, name, budget, &[])?,
    };
    // no run holds an endpoint or a secret no place would call
    if let Some(why) = program.with(|p| crate::net::refused_constant(&ck, p)) {
        return Err(refuse(N022, why));
    }
    if program.with(|p| p.program_value(name).is_none()) {
        return Err(refuse(N009, format!("no Program `{name}`")));
    }
    let (Some(state_ty), true) = (lang.state_ty, lang.has_init) else {
        return Err(refuse(
            N022,
            format!("`{name}`'s language has no `init`: a Program of data, with nothing to run"),
        ));
    };
    let hooks: Vec<&str> = [
        ("clock", lang.has_clock),
        ("init", true),
        ("step", lang.step.is_some()),
        ("text", lang.has_text),
    ]
    .into_iter()
    .filter_map(|(h, has)| has.then_some(h))
    .collect();
    let kind = engine;
    let (mut engine, engine_use) =
        program.with(|p| hooks_for(kind, compiler, c, &ck, p, name, &hooks, budget, state_ty));
    let clock = if lang.has_clock {
        let v = program
            .with(|p| engine.clock(p))
            .map_err(|f| fault_error(&ck, f, None, "`clock`"))?;
        clock_of(&ck, &v)?
    } else {
        Clock::Demand
    };
    // `[audio.pair]`: an audio clock and an audio output go together.
    let has_audio_out = lang
        .ports
        .iter()
        .any(|p| matches!(p.kind, crate::ports::PortKind::Audio { .. }));
    if matches!(clock, Clock::Audio { .. }) != has_audio_out {
        return Err(refuse(
            N006,
            if has_audio_out {
                "the Program has an audio output (`Mono` or `Stereo`), but its clock is not `.audio(rate:, block:)`"
            } else {
                "the Program's clock is `.audio(rate:, block:)`, but its `step` has no audio output (`Mono` or `Stereo`)"
            },
        ));
    }
    if pacing == Pacing::None && clock != Clock::Demand {
        return Err(refuse(
            N016,
            format!("the Program's clock is {clock:?}, and a run with no clock plays only a `.demand` Program"),
        ));
    }
    // A first state made on this build (the same files, the same budget, no param overrides) is the state `init` would
    // give: it is put in force instead, when the engine takes it and hashes it as it was made.
    let base = program
        .with(|p| p.program_value(name).cloned())
        .ok_or_else(|| refuse(N009, format!("no Program `{name}`")))?;
    let mut epoch = Epoch {
        id: 0,
        ck,
        program,
        engine,
        engine_use,
        lang,
        clock,
        state_ty,
        revision: 1,
        build: None,
        text: None,
        base_params,
        builder: base.clone(),
        base,
        applied: Vec::new(),
    };
    let mut lost = Vec::new();
    for (address, value) in given.targets {
        match super::target::live(&epoch, name, epoch.clock, &epoch.builder, address, value) {
            Ok(next) => {
                epoch.builder = next;
                epoch.applied.push((address.clone(), value.clone()));
            }
            Err(r) => {
                let (code, message) = r.said(address, value);
                lost.push((address.clone(), code, message));
            }
        }
    }
    if !epoch.applied.is_empty() && !epoch.engine.set_builder(&epoch.builder) {
        return Err(refuse(N004, "the engine could not take the Program's value"));
    }
    // A first state was made on the builder as built.
    let given = given
        .first
        .filter(|_| overrides.is_empty() && epoch.applied.is_empty())
        .and_then(|f| f.state_for(&epoch.ck, budget, state_ty));
    let tried = given.is_some();
    let taken = given.and_then(|(state, hash)| {
        (epoch.engine.set_state(state) && epoch.engine.hash().ok() == Some(hash)).then_some(hash)
    });
    if tried && taken.is_none() {
        // A write that did not take may have discarded a compiled session: `init` runs on hooks made afresh.
        let ck = &epoch.ck;
        epoch.engine = epoch
            .program
            .with(|p| hooks_for(kind, compiler, c, ck, p, name, &hooks, budget, state_ty))
            .0;
    }
    let hash = match taken {
        Some(hash) => hash,
        None => {
            crate::first::counted();
            let engine = &mut epoch.engine;
            epoch
                .program
                .with(|p| engine.init(p))
                .map_err(|f| fault_error(&epoch.ck, f, None, "`init`"))?;
            epoch.engine.hash().map_err(|why| hash_error(why, None))?
        }
    };
    Ok(Fresh {
        epoch,
        hash,
        misfit: misfits,
        lost,
    })
}

/// Builds (every `let`, `check`, `describe`) and finds the Program and its language.
fn stage<'a>(
    ck: &CheckedRef<'a>,
    name: &str,
    budget: Budget,
    overrides: &[(DeclRef, Val)],
) -> Result<(HeldProgram<'a>, Language), RunError> {
    HeldProgram::hold(ck.clone(), |ck| stage_on(ck, name, budget, overrides))
}

fn stage_on<'l>(
    ck: &'l Checked,
    name: &str,
    budget: Budget,
    overrides: &[(DeclRef, Val)],
) -> Result<(Program<'l>, Language), RunError> {
    let built = Program::build_with_params(ck, budget, overrides).map_err(|e| match e {
        BuildError::Run(e) => {
            let mut r = super::eval_error(ck, e, None, "the build");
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
    let program = built.program;
    if program.program_value(name).is_none() {
        let names = program.programs().join(", ");
        return Err(refuse(
            N009,
            format!("no Program `{name}` in the checked files (they hold: {names})"),
        ));
    }
    // The files may hold several languages (a workbench's parts): the Program's is its root builder's.
    let lang = language_of(ck, &program, name)
        .ok_or_else(|| refuse(N009, format!("`{name}` is not a Program of a language")))?;
    Ok((program, lang))
}

#[cfg(test)]
mod tests {
    use super::misfit;
    use crate::ports::ParamInfo;
    use bench_check::{DeclRef, FileId};

    fn param(int: bool, range: Option<(f64, f64)>) -> ParamInfo {
        ParamInfo {
            name: "p".into(),
            decl: DeclRef {
                file: FileId(0),
                index: 0,
            },
            int,
            range,
            doc: None,
            unit: None,
            curve: Default::default(),
        }
    }

    /// A `Param<int>` whose bounds the host cannot read has no range to check, so a number
    /// beyond `i64` is refused instead of saturating through `x as i64`.
    #[test]
    fn an_int_param_with_unresolvable_bounds_refuses_a_value_beyond_i64() {
        let p = param(true, None);
        for x in [1e30, -1e30, 9.3e18, -9.3e18, 9223372036854775808.0] {
            assert!(misfit(&p, x).is_some_and(|w| w.contains("i64")), "{x}");
        }
        for x in [0.0, -9223372036854775808.0, 4e12, 9007199254740992.0] {
            assert_eq!(misfit(&p, x), None, "{x}");
        }
        // A float param takes any finite number, and a ranged int is held to its range.
        assert_eq!(misfit(&param(false, None), 1e30), None);
        assert!(misfit(&param(true, Some((0.0, 5.0))), 6.0).is_some());
    }
}
