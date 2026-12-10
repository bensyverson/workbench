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

/// The files `ck` checked, by path, package, text and the data the host served (`init` can read the
/// `file` declarations' values): two checks with the same are of one build.
fn build_of(ck: &Checked) -> u64 {
    let mut h = DefaultHasher::new();
    for f in &ck.files {
        (&f.path, &f.pkg, &f.text).hash(&mut h);
    }
    // The data files' values, in canonical JSON text (sorted keys, canonical numbers), so the key
    // does not depend on the order entries were inserted in.
    for v in ck.data_files.values() {
        wb_base::canonical(v).hash(&mut h);
    }
    for b in ck.data_bytes.values() {
        b.hash(&mut h);
    }
    for names in ck.data_globs.values() {
        names.hash(&mut h);
    }
    for files in ck.data_glob_files.values() {
        for (name, v) in files.iter() {
            name.hash(&mut h);
            wb_base::canonical(v).hash(&mut h);
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A program of one language whose `init` reads a constant a data file holds.
    const SRC: &str = "record St { total: int }
file mult: int = \"mult.json\"
pub builder D { }
pub language D {
  fn init(p: D) -> St { return St(total: mult * 2) }
}
pub let d = D()
";

    /// `SRC` checked with the host holding `mult.json` at `mult`.
    fn check_with(mult: &str) -> Checked {
        let m = bench_check::MemorySources::new().with_data_file("mult.json", mult.as_bytes());
        let ck = bench_check::check("main.bench", &format!("bench 1\n{SRC}\n"), &m);
        assert!(ck.ok(), "refused: {:?}", ck.diagnostics);
        ck
    }

    /// A build of `SRC` over the data `mult`, the state `init` gave it, and the state's type.
    fn state_on(mult: &str) -> (Checked, FirstState, TyId) {
        let ck = check_with(mult);
        let mut program = bench_eval::Program::build(&ck, Budget::default())
            .expect("builds")
            .program;
        let lang = crate::language_of(&ck, &program, "d").expect("the language");
        let (state_ty, value) = (
            lang.state_ty.expect("init"),
            program.program_value("d").unwrap().clone(),
        );
        let (_, first) =
            FirstState::evaluate(&ck, &mut program, lang.info.decl, state_ty, value).expect("init gives a state");
        let first = first.expect("kept");
        drop(program);
        (ck, first, state_ty)
    }

    /// The build a first state names covers the data files `init` reads: two checks of the same text
    /// that differ only in a data file's value are different builds, so the state is not taken on the
    /// other one and is on the same one (leaf `Hh095I`).
    #[test]
    fn a_data_file_the_init_reads_is_part_of_the_build() {
        let (ck2, first, state_ty) = state_on("2");
        let ck3 = check_with("3");
        assert_ne!(build_of(&ck2), build_of(&ck3), "the same text over different data");
        assert!(
            first.state_for(&ck3, Budget::default(), state_ty).is_none(),
            "a first state of another data file is not taken"
        );
        assert!(
            first.state_for(&ck2, Budget::default(), state_ty).is_some(),
            "a first state of the same build is taken"
        );
    }

    /// A `Bytes` file constant is part of the build too: two checks that differ only in its bytes are
    /// different builds.
    #[test]
    fn a_bytes_file_is_part_of_the_build() {
        let src = "bench 1\nfile raw: Bytes = \"raw.bin\"\npub fn first() -> int { return raw.count }\n";
        let on = |bytes: &[u8]| {
            let m = bench_check::MemorySources::new().with_data_file("raw.bin", bytes);
            let ck = bench_check::check("main.bench", src, &m);
            assert!(ck.ok(), "refused: {:?}", ck.diagnostics);
            ck
        };
        assert_ne!(
            build_of(&on(&[1, 2, 3])),
            build_of(&on(&[1, 2, 4])),
            "the same text over different bytes"
        );
        assert_eq!(
            build_of(&on(&[1, 2, 3])),
            build_of(&on(&[1, 2, 3])),
            "the same text over the same bytes"
        );
    }
}
