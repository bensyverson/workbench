//! `target` entries: a value for one place of the builder the hooks are called with, which a host with no text to
//! edit logs where the page rebuilds (VIEWS.md `[control.to]`). Its meaning is the page's edit of that one literal:
//! a clocked Program keeps its state, a demand Program runs `init` again, carrying `keep` and `persist` fields.
//!
//! A target is live when it changes nothing in a build but the builder. It is not when the clock reads it, or when a
//! constant other than the Program's own `let` needs that `let`.

use super::epoch::Epoch;
use super::kept;
use super::{Clock, Run, RunError, clock_of, fault_error, refuse};
use crate::codes::*;
use crate::log::Input;
use crate::seconds::Seconds;
use bench_check::{Checked, DeclRef};
use bench_eval::TargetError;
use bench_rt::Val;
use wb_base::{Value, canonical};

/// The targets in force: each address and its value as logged, oldest set first.
pub(super) type Targets = Vec<(String, Value)>;

/// Why a target cannot be adjusted in a run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotLive {
    /// The clock the Program gives moves with it.
    Clock,
    /// A constant the build computes, named here, needs the Program's `let`.
    Constant(String),
    /// The place is a `Param`: a `param` entry sets it.
    Param,
    /// The address names no place of the builder.
    NoPlace,
}

impl NotLive {
    /// The reason as a sentence ends it.
    pub fn why(&self) -> String {
        match self {
            NotLive::Clock => "the clock reads it".to_string(),
            NotLive::Constant(c) => format!("the constant `{c}` reads the Program's `let`"),
            NotLive::Param => "it is a param: a `param` entry sets it".to_string(),
            NotLive::NoPlace => "it names no place of the builder".to_string(),
        }
    }
}

/// Whether a target can be adjusted while the Program runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Liveness {
    Live,
    NotLive(NotLive),
}

/// A constant of `ck`, other than the Program `name`'s own `let`, that needs that `let`, directly or through others.
///
/// A workbench is no reader: it names its parts, and each part's run plays on its own builder.
fn constant_reader(ck: &Checked, build: &bench_eval::Program<'_>, name: &str) -> Option<String> {
    let own = bench_eval::find_programs(ck)
        .into_iter()
        .find(|(n, _)| n == name)
        .map(|(_, d)| d)?;
    // `const_order` puts a constant after what it needs, so one pass carries the need along
    let mut needing: Vec<DeclRef> = vec![own];
    let mut first = None;
    let workbench: Vec<String> = (build.programs().into_iter())
        .filter(|n| {
            matches!(build.program_value(n), Some(Val::Record(r)) if ck.file(r.decl.file).package && ck.file(r.decl.file).path == "workbench")
        })
        .collect();
    let declared = |d: &DeclRef| ck.file(d.file).parsed.file.decls[d.index as usize].head().name.clone();
    for d in &ck.const_order {
        if *d != own
            && !workbench.contains(&declared(d))
            && ck
                .const_needs
                .get(d)
                .is_some_and(|ns| ns.iter().any(|n| needing.contains(n)))
        {
            needing.push(*d);
            first.get_or_insert(*d);
        }
    }
    first.map(|d| declared(&d))
}

/// The clock `p` gives on `build`: a trap here discards no run state. `None` when `p` gives no clock.
fn clock_with(
    ck: &Checked,
    build: &mut bench_eval::Program<'_>,
    name: &str,
    has_clock: bool,
    p: &Val,
) -> Option<Clock> {
    if !has_clock {
        return Some(Clock::Demand);
    }
    let language = crate::ports::language_decl(ck, build, name)?;
    let value = match build.hook_of(language, "clock", vec![p.clone()]).ok()?.outcome {
        bench_eval::Outcome::Value(v) => v,
        bench_eval::Outcome::Failed(_) => return None,
    };
    clock_of(ck, &value).ok()
}

/// Whether a host can adjust the place at `address` of the builder `p` of the Program `name` while it runs.
/// The clock is read with the place at the extremes of its type, so a clock that reads it only between them is
/// found when the entry applies. What a run and the C export both decide by.
pub fn target_liveness(
    ck: &Checked,
    build: &mut bench_eval::Program<'_>,
    name: &str,
    has_clock: bool,
    p: &Val,
    address: &str,
) -> Liveness {
    let extremes = match build.target_extremes(p, address) {
        Ok(x) => x,
        Err(TargetError::Param) => return Liveness::NotLive(NotLive::Param),
        Err(_) => return Liveness::NotLive(NotLive::NoPlace),
    };
    if let Some(c) = constant_reader(ck, build, name) {
        return Liveness::NotLive(NotLive::Constant(c));
    }
    let now = clock_with(ck, build, name, has_clock, p);
    for v in extremes {
        // a sample the place does not take says nothing
        if let Ok(next) = build.with_target(name, p, address, &v)
            && clock_with(ck, build, name, has_clock, &next) != now
        {
            return Liveness::NotLive(NotLive::Clock);
        }
    }
    Liveness::Live
}

/// What refuses a target, as the run notes it.
pub(super) enum Refused {
    NotLive(NotLive),
    Value(String),
}

impl Refused {
    /// The code and message for the target `name`.
    pub(super) fn said(&self, name: &str, value: &Value) -> (&'static str, String) {
        match self {
            Refused::Value(why) => (
                N008,
                format!("the target `{name}` cannot take {}: {why}", canonical(value)),
            ),
            Refused::NotLive(n @ (NotLive::NoPlace | NotLive::Param)) => (N011, format!("`{name}`: {}", n.why())),
            Refused::NotLive(n) => (N029, format!("the target `{name}` is not applied: {}", n.why())),
        }
    }
}

fn refused(e: TargetError) -> Refused {
    match e {
        TargetError::NoPlace => Refused::NotLive(NotLive::NoPlace),
        TargetError::Param => Refused::NotLive(NotLive::Param),
        TargetError::Value(why) => Refused::Value(why),
    }
}

/// `p` with the target in it, when the place holds the value.
fn placed(epoch: &Epoch<'_>, name: &str, p: &Val, address: &str, value: &Value) -> Result<Val, Refused> {
    epoch
        .program
        .with(|build| build.with_target(name, p, address, value))
        .map_err(refused)
}

/// `p` with the target in it, when the target is live on `epoch`, whose clock is `clock`.
pub(super) fn live(
    epoch: &Epoch<'_>,
    name: &str,
    clock: Clock,
    p: &Val,
    address: &str,
    value: &Value,
) -> Result<Val, Refused> {
    let next = placed(epoch, name, p, address, value)?;
    if let Some(c) = epoch.program.with(|build| constant_reader(&epoch.ck, build, name)) {
        return Err(Refused::NotLive(NotLive::Constant(c)));
    }
    let now = epoch
        .program
        .with(|build| clock_with(&epoch.ck, build, name, epoch.lang.has_clock, &next));
    if now != Some(clock) {
        return Err(Refused::NotLive(NotLive::Clock));
    }
    Ok(next)
}

impl<'a> Run<'a> {
    /// The builder the hooks are called with: the build's, with the targets in force.
    pub fn builder(&self) -> Val {
        self.cur.builder.clone()
    }

    /// Whether a host can adjust the place at `address` while the run plays ([`target_liveness`]).
    pub fn target_liveness(&self, address: &str) -> Liveness {
        let epoch = &self.cur;
        epoch.program.with(|build| {
            target_liveness(
                &epoch.ck,
                build,
                &self.name,
                epoch.lang.has_clock,
                &epoch.builder,
                address,
            )
        })
    }

    /// What a target input is refused for as it is logged: its place and its value. Whether it is live is judged
    /// as it applies, so that a log that holds one plays on past it with a note.
    pub(super) fn check_target(&self, input: &Input) -> Result<(usize, Val), RunError> {
        let value = input.json_value();
        match placed(&self.cur, &self.name, &self.cur.builder, &input.name, &value) {
            Ok(_) => Ok((0, Val::Unit)),
            Err(r) => {
                let (code, message) = r.said(&input.name, &value);
                Err(refuse(code, message))
            }
        }
    }

    /// A target input at its instant: the builder takes it, or it is noted and dropped.
    pub(super) fn apply_target(&mut self, i: usize, t: Seconds, input: &Input) {
        let value = input.json_value().into_owned();
        let clock = self.cur.clock;
        match live(&self.cur, &self.name, clock, &self.cur.builder, &input.name, &value) {
            Ok(next) => {
                self.targets.retain(|(a, _)| *a != input.name);
                self.targets.push((input.name.clone(), value));
                if self.give_builder(t, next) {
                    self.retarget = true;
                }
            }
            Err(r) => {
                let (code, message) = r.said(&input.name, &value);
                self.drop_note(i, code, t, message, Some(input.name.clone()));
            }
        }
    }

    /// Puts `p`, which holds the targets in force, in the engine; a run whose engine cannot take it stops.
    fn give_builder(&mut self, t: Seconds, p: Val) -> bool {
        if !self.cur.engine.set_builder(&p) {
            self.stopped = Some(RunError {
                code: N004,
                message: "the engine could not take the Program's value".to_string(),
                t: Some(t),
                at: None,
            });
            return false;
        }
        self.cur.builder = p;
        self.cur.applied.clone_from(&self.targets);
        true
    }

    /// Makes the builder in force hold the targets in force, after a restore changed either.
    pub(super) fn sync_targets(&mut self, t: Seconds) {
        if self.cur.applied == self.targets {
            return;
        }
        let mut p = self.cur.base.clone();
        for (address, value) in &self.targets {
            // each was taken on this build when it was set, or survived the rebuild that made it
            if let Ok(next) = placed(&self.cur, &self.name, &p, address, value) {
                p = next;
            }
        }
        self.give_builder(t, p);
    }

    /// The state after the targets of the instant `t` are in: a clocked Program's stands; a demand Program's is what
    /// `init` makes on the new builder, with the `keep` and `persist` fields of the old one, and it has read none of
    /// the held values. A trap stops the run, the state as it was.
    pub(super) fn retargeted(&mut self, t: Seconds) -> Result<(), RunError> {
        if self.cur.clock != Clock::Demand {
            // the steps kept for a redo ran on the builder before
            self.rebase();
            return Ok(());
        }
        self.seal_or_stop(t)?;
        let old = self.cur.engine.state();
        if let Err(f) = self.cur.program.with(|p| self.cur.engine.init(p)) {
            let mut e = fault_error(&self.cur.ck, f, Some(t), "`init`");
            // a compiled session is discarded by a trap: the state is written back for whoever reads it
            if let Some(state) = old
                && !self.cur.engine.set_state(state)
            {
                e.message.push_str("; the state before it is lost");
            }
            self.stopped = Some(e.clone());
            return Err(e);
        }
        if let Some(Val::Record(was)) = &old {
            let lang = &self.cur.lang;
            let puts: Vec<(usize, Val)> = (lang.keep.iter().map(|f| f.index))
                .chain(lang.kept.iter().map(|f| f.index))
                .filter_map(|i| Some((i, was.fields.get(i)?.clone())))
                .collect();
            if !puts.is_empty()
                && let Err(why) = kept::put_fields(&mut self.cur, puts)
            {
                self.stopped = Some(refuse(N004, why));
            }
        }
        self.read = vec![None; self.cur.lang.ports.len()];
        self.restarts.push(t);
        self.rebase();
        Ok(())
    }
}
