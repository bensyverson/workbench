//! A Program's first state: `init(p)` evaluated once on a build and kept, so that a run starting on
//! the same build puts it in force instead of evaluating `init` again. A workbench open composes
//! the file (a part's frames measure their extents on its first state) and then starts the run on
//! the same text: the run takes the state the composition made (leaf `Mo5FK9`).
//!
//! `init(p)` reads only `p`, which the build makes: no seed, `Time`, port or param input reaches it,
//! so one build under one budget gives one first state. The state crosses from the composition's
//! check to the run's through its canonical binary form, as a rebuild's kept state does.

use bench_check::{Checked, DeclRef, TyId};
use bench_eval::{Budget, Outcome, Program};
use bench_rt::Val;
use std::cell::Cell;
use std::hash::{DefaultHasher, Hash, Hasher};

thread_local! {
    static EVALUATIONS: Cell<u64> = const { Cell::new(0) };
}

/// How many times this thread has evaluated a Program's `init` through wb-run (a run's build, a
/// composition's first state), on any engine: what a test reads to hold an open to one per part.
pub fn init_evaluations() -> u64 {
    EVALUATIONS.with(Cell::get)
}

/// Counts one evaluation of `init`.
pub(crate) fn counted() {
    EVALUATIONS.with(|c| c.set(c.get() + 1));
}

/// The state `init` gave on one build, in its canonical binary form, with what names the build.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FirstState {
    /// The checked files the build is of (`build_of`).
    build: u64,
    budget: Budget,
    bytes: Vec<u8>,
}

/// The first states a composition made, by part.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FirstStates(Vec<(String, FirstState)>);

impl FirstStates {
    /// Keeps `state` as the part `part`'s, in place of any it had.
    pub fn insert(&mut self, part: &str, state: FirstState) {
        self.0.retain(|(p, _)| p != part);
        self.0.push((part.to_string(), state));
    }

    /// The part `part`'s first state, when one was kept.
    pub fn get(&self, part: &str) -> Option<&FirstState> {
        self.0.iter().find(|(p, _)| p == part).map(|(_, s)| s)
    }

    /// How many parts have one.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// The files `ck` checked, by path, package and text: two checks with the same are of one build.
fn build_of(ck: &Checked) -> u64 {
    let mut h = DefaultHasher::new();
    for f in &ck.files {
        (&f.path, &f.pkg, &f.text).hash(&mut h);
    }
    h.finish()
}

impl FirstState {
    /// Evaluates `init(value)` of the language block `language` on `program` (built from `ck`), whose
    /// state has the type `state_ty`. The state, and the state kept for a run of the same build
    /// (`None` when it has no binary form); `None` when `init` fails or traps, which the run then
    /// meets and reports itself.
    pub fn evaluate(
        ck: &Checked,
        program: &mut Program,
        language: DeclRef,
        state_ty: TyId,
        value: Val,
    ) -> Option<(Val, Option<FirstState>)> {
        counted();
        let Outcome::Value(state) = program.hook_of(language, "init", vec![value]).ok()?.outcome else {
            return None;
        };
        let kept = bench_rt::binary::encode(ck, state_ty, &state)
            .ok()
            .map(|bytes| FirstState {
                build: build_of(ck),
                budget: program.budget(),
                bytes,
            });
        Some((state, kept))
    }

    /// The state read on `ck`, for a run that builds it under `budget` with no param overrides, and
    /// its hash: `None` unless `ck` checked the files this state's build did, under the same budget.
    pub(crate) fn state_for(&self, ck: &Checked, budget: Budget, state_ty: TyId) -> Option<(Val, [u8; 32])> {
        if self.budget != budget || self.build != build_of(ck) {
            return None;
        }
        let state = bench_rt::binary::decode_within(ck, state_ty, &self.bytes, budget.cells).ok()?;
        Some((state, wb_base::sha256(&self.bytes)))
    }
}
