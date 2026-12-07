//! Probes from the review of ace7bb6a (who owns a `Checked`): a rewind to a parked build, on each engine that holds a
//! `CheckedRef` in its hooks, with the text it was built from freed from everywhere else.

use bench_check::MemorySources;
use bench_eval::CheckedRef;
use std::rc::{Rc, Weak};
use wb_run::{EngineKind, Later, Run, RunOptions, Seconds, Source, replay_source};

fn text(k: i64) -> String {
    format!(
        "bench 1
pub builder B {{ x: int = 0 }}
record State {{ n: int = 0, m: int = {k} }}
pub language B {{
  fn clock(p: B) -> Clock {{ return .tick(seconds: 0.25) }}
  fn init(p: B) -> State {{ return State(n: {k}) }}
  fn step(st: inout State, p: B) {{ st.n += {k} }}
}}
pub let b = B()
"
    )
}

fn source(entry: &str) -> Source<'static> {
    let provider = Box::leak(Box::new(MemorySources::new()));
    Source::new(provider, "main.bench", Box::leak(entry.to_string().into_boxed_str()))
}

fn weak(ck: &CheckedRef) -> Weak<bench_check::Checked> {
    match ck {
        CheckedRef::Shared(rc) => Rc::downgrade(rc),
        CheckedRef::Borrowed(_) => panic!("shared"),
    }
}

fn play(engine: EngineKind) {
    let src = source(&text(1));
    let options = RunOptions {
        engine,
        checkpoint_every: Seconds::new(1, 1).unwrap(),
        ..RunOptions::default()
    };
    let mut run = Run::start_source(&src, "b", options).unwrap();
    let mut firsts = Vec::new();
    for k in 2..8 {
        run.run_until(Seconds::new(k, 1).unwrap()).unwrap();
        run.rebuild_now(&text(k)).unwrap();
        firsts.push(weak(run.checked()));
        // churn: previews between instants that no checkpoint holds
        for j in 0..5 {
            run.rebuild_now(&text(100 * k + j)).unwrap();
        }
    }
    run.run_until(Seconds::new(9, 1).unwrap()).unwrap();
    let record = run.record();
    let end = run.state_json();
    // rewind to each checkpoint in turn (keeping later), forward again: the same end state
    for cp in run.checkpoints().into_iter().flatten().collect::<Vec<_>>() {
        run.rewind(cp, Later::Keep).unwrap();
        run.run_until(Seconds::new(9, 1).unwrap()).unwrap();
        assert_eq!(run.state_json(), end, "{engine:?} rewound to {}", cp.text());
    }
    let r = replay_source(
        &src,
        &record,
        RunOptions {
            engine,
            ..RunOptions::default()
        },
    )
    .unwrap();
    assert!(r.diverged.is_none(), "{engine:?}: {:?}", r.diverged);
    assert!(firsts.iter().any(|w| w.upgrade().is_none()), "some text was freed");
}

#[test]
fn a_rewind_to_a_parked_build_is_the_same_on_every_engine() {
    for e in [EngineKind::Tree, EngineKind::Ir, EngineKind::Lir] {
        play(e);
    }
}
