//! A workbench open evaluates each part's `init` once (leaf `Mo5FK9`): composing Lens Bench evaluates
//! `init` for the parts whose frames declare an extent, and the run started on the same text takes
//! those first states (`WorkbenchRun::start_source_from`) instead of evaluating `init` again, with the
//! same init hashes and the same record as a run that evaluates its own, on every engine.

use bench_check::MemorySources;
use bench_eval::Budget;
use wb_run::{EngineKind, FirstStates, RunOptions, Seconds, Source, WorkbenchRun, init_evaluations};
use wb_workbench::Composition;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/lens-bench/");
const ENTRY: &str = "lens-bench.bench";

fn sources() -> &'static MemorySources {
    let mut m = MemorySources::new();
    for pkg in ["lensbench", "scene"] {
        let mut files: Vec<(String, String)> = std::fs::read_dir(format!("{ROOT}packages/{pkg}"))
            .expect("the package")
            .map(|e| e.expect("an entry").path())
            .filter(|p| p.extension().is_some_and(|x| x == "bench"))
            .map(|p| {
                let text = std::fs::read_to_string(&p).expect("a file");
                (p.file_name().expect("a name").to_string_lossy().into_owned(), text)
            })
            .collect();
        files.sort();
        let refs: Vec<(&str, &str)> = files.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
        m = m.with_package_files(pkg, &refs);
    }
    Box::leak(Box::new(m))
}

fn text() -> &'static str {
    Box::leak(
        std::fs::read_to_string(format!("{ROOT}{ENTRY}"))
            .expect("the workbench")
            .into_boxed_str(),
    )
}

fn compose(m: &MemorySources, text: &str) -> Composition {
    let ck = bench_check::check(ENTRY, text, m);
    assert!(ck.ok(), "{:?}", ck.diagnostics.first());
    let mut built = bench_eval::Program::build(&ck, Budget::default()).expect("builds");
    wb_workbench::compose(&ck, &mut built.program, "lensBench")
}

fn options(engine: EngineKind) -> RunOptions<'static> {
    RunOptions {
        engine,
        c: Some(crate::common::c_backend()),
        ..RunOptions::default()
    }
}

/// The run of `text` from `first`, and how many times starting it evaluated `init`.
fn start(
    m: &'static MemorySources,
    text: &'static str,
    c: &Composition,
    first: &FirstStates,
    options: RunOptions<'static>,
) -> (WorkbenchRun<'static>, u64) {
    let composed = c.record.as_ref().expect("composes");
    let before = init_evaluations();
    let run = WorkbenchRun::start_source_from(&Source::new(m, ENTRY, text), composed, first, options)
        .unwrap_or_else(|e| panic!("{e:?}"));
    (run, init_evaluations() - before)
}

/// The engine each part's build runs on, and why.
fn engine_uses(run: &WorkbenchRun) -> Vec<wb_run::EngineUse> {
    run.part_names()
        .iter()
        .map(|n| run.part(n).expect("a part").engine().clone())
        .collect()
}

#[test]
fn composing_and_starting_lens_bench_evaluates_each_init_once() {
    let (m, text) = (sources(), text());
    let before = init_evaluations();
    let c = compose(m, text);
    let (run, _) = start(m, text, &c, &c.first, RunOptions::default());
    let parts = run.part_names().len() as u64;
    assert_eq!(parts, 2, "Lens Bench has the design and the stage");
    assert_eq!(init_evaluations() - before, parts);
}

#[test]
fn a_run_on_the_composition_s_first_states_makes_the_same_record_on_every_engine() {
    let (m, text) = (sources(), text());
    let c = compose(m, text);
    assert!(
        !c.first.is_empty(),
        "Lens Bench's frames declare extents, so composing evaluates `init`"
    );
    for engine in [EngineKind::Tree, EngineKind::Ir, EngineKind::Lir, EngineKind::C] {
        let (mut own, _) = start(m, text, &c, &FirstStates::default(), options(engine));
        let (mut taken, evaluated) = start(m, text, &c, &c.first, options(engine));
        assert_eq!(
            evaluated,
            own.part_names().len() as u64 - c.first.len() as u64,
            "{engine:?}: a part composing gave a first state evaluates no `init`"
        );
        assert_eq!(engine_uses(&own), engine_uses(&taken), "{engine:?}");
        assert!(
            engine_uses(&taken).iter().all(|u| u.used == engine),
            "{engine:?}: each part runs on the engine asked for, not a fallback"
        );
        assert_eq!(own.init_hashes(), taken.init_hashes(), "{engine:?}");
        let until = Seconds::new(1, 2).expect("half a second");
        own.run_until(until);
        taken.run_until(until);
        assert!(!own.hashes().is_empty(), "{engine:?}: the run stepped");
        assert_eq!(own.record(), taken.record(), "{engine:?}");
    }
}

#[test]
fn a_first_state_from_other_files_or_another_budget_is_not_taken() {
    let (m, a) = (sources(), text());
    let b: &'static str = Box::leak(a.replace("param(2.0,", "param(2.0789,").into_boxed_str());
    assert_ne!(a, b);
    let c = compose(m, a);
    assert!(!c.first.is_empty());
    let cb = compose(m, b);
    let (own, _) = start(m, b, &cb, &FirstStates::default(), RunOptions::default());
    let (other, evaluated) = start(m, b, &cb, &c.first, RunOptions::default());
    assert_eq!(
        evaluated,
        own.part_names().len() as u64,
        "a first state of another text is not taken"
    );
    assert_eq!(own.init_hashes(), other.init_hashes());

    let tight = RunOptions {
        budget: Budget {
            steps: Budget::default().steps - 1,
            ..Budget::default()
        },
        ..RunOptions::default()
    };
    let (own, _) = start(m, a, &c, &FirstStates::default(), tight);
    let (other, evaluated) = start(m, a, &c, &c.first, tight);
    assert_eq!(
        evaluated,
        own.part_names().len() as u64,
        "a first state made under another budget is not taken"
    );
    assert_eq!(own.init_hashes(), other.init_hashes());
}

/// A rebuild in place of a text composed anew takes the composition's first states (leaf `joJ8zm`): the parts that
/// build the text again evaluate no `init`, and the run records, hashes and logs as one whose parts evaluate their own,
/// on every engine.
#[test]
fn a_rebuild_on_the_composition_s_first_states_makes_the_same_record_on_every_engine() {
    let (m, a) = (sources(), text());
    // a param's default: every part's language reads the params, so both parts build the text again
    let b: &'static str = Box::leak(a.replace("param(2.0,", "param(2.5,").into_boxed_str());
    assert_ne!(a, b);
    let (ca, cb) = (compose(m, a), compose(m, b));
    let composed = cb.record.as_ref().expect("composes");
    assert_eq!(cb.first.len(), 2, "both parts' frames declare extents");
    for engine in [EngineKind::Tree, EngineKind::Ir, EngineKind::Lir, EngineKind::C] {
        let (mut own, _) = start(m, a, &ca, &ca.first, options(engine));
        let (mut taken, _) = start(m, a, &ca, &ca.first, options(engine));
        assert!(
            engine_uses(&taken).iter().all(|u| u.used == engine),
            "{engine:?}: each part runs on the engine asked for, not a fallback"
        );
        let before = init_evaluations();
        own.prepare_rebuild_in("", b, composed).expect("takes the edit");
        let evaluated_own = init_evaluations() - before;
        let before = init_evaluations();
        taken
            .prepare_rebuild_from("", b, composed, &cb.first)
            .expect("takes the edit");
        assert_eq!(
            init_evaluations() - before,
            0,
            "{engine:?}: each part took its first state"
        );
        assert_eq!(evaluated_own, 2, "{engine:?}: each part evaluates its own");
        // the build each tried is the one the rebuild puts in force: no `init` is evaluated again
        let before = init_evaluations();
        own.rebuild_now_in("", b, composed).expect("takes the edit");
        taken.rebuild_now_in("", b, composed).expect("takes the edit");
        assert_eq!(init_evaluations() - before, 0, "{engine:?}");
        let until = Seconds::new(1, 2).expect("half a second");
        own.run_until(until);
        taken.run_until(until);
        assert_eq!(engine_uses(&own), engine_uses(&taken), "{engine:?}");
        assert_eq!(own.record(), taken.record(), "{engine:?}");
        assert_eq!(own.log(), taken.log(), "{engine:?}");
        for p in own.part_names() {
            let (o, t) = (own.part(p).expect("a part"), taken.part(p).expect("a part"));
            assert_eq!(o.record(), t.record(), "{engine:?} {p}");
            assert_eq!(o.hashes(), t.hashes(), "{engine:?} {p}");
        }
    }
}

/// A first state made on another text is not taken by a rebuild: each part evaluates its own `init`.
#[test]
fn a_rebuild_takes_no_first_state_of_another_text() {
    let (m, a) = (sources(), text());
    // a param's default: every part's language reads the params, so both parts build the text again
    let b: &'static str = Box::leak(a.replace("param(2.0,", "param(2.5,").into_boxed_str());
    let ca = compose(m, a);
    let cb = compose(m, b);
    let (run, _) = start(m, a, &ca, &ca.first, RunOptions::default());
    let before = init_evaluations();
    run.prepare_rebuild_from("", b, cb.record.as_ref().expect("composes"), &ca.first)
        .expect("takes the edit");
    assert_eq!(init_evaluations() - before, 2);
}
