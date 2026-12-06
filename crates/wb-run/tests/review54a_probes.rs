//! rev54a's probes on 2575a12c (rebuilds, build-time params, display frames, the driver).

mod common;
use bench_check::MemorySources;
use common::s;
use wb_run::{Input, Later, Run, RunOptions, Source, Store, replay_source};

fn text(mult: i64) -> String {
    format!(
        r#"bench 1
union Edit {{ add(n: int), reset }}
let boost = param(10, in: 0...100)
let base: int = boost.value * 3
pub builder B {{ x: int = 0 }}
record State {{ total: int = 0 }}
pub language B {{
  fn clock(p: B) -> Clock {{ return .tick(seconds: 0.25) }}
  fn init(p: B) -> State {{ return State(total: base) }}
  fn step(st: inout State, p: B, edits: [Edit max 2], t: Time) {{
    for e in edits {{
      match e {{
        .add(n) => {{ st.total += n * {mult} }}
        .reset => {{ st.total = 0 }}
      }}
    }}
  }}
}}
pub let b = B()
"#
    )
}

fn source(entry: &str) -> Source<'static> {
    let store = Box::leak(Box::new(Store::new()));
    let provider = Box::leak(Box::new(MemorySources::new()));
    Source::new(
        store,
        provider,
        "main.bench",
        Box::leak(entry.to_string().into_boxed_str()),
    )
}

/// Regression: `takes` caches "same key as the build in force"; a rewind that brings an older build back does
/// not clear it, so the rebuild that follows is read as a no-op and the run keeps the old build
/// while its log says it rebuilt.
#[test]
fn a_takes_cache_does_not_survive_a_rewind() {
    let (a, b) = (text(1), text(10));
    let src = source(&a);
    let mut run = Run::start_source(&src, "b", RunOptions::default()).unwrap();
    run.input(Input::rebuild(s(1, 1), &b)).unwrap();
    run.run_until(s(2, 1)).unwrap();
    assert_eq!(run.revision(), 2);
    // The host asks whether the text it shows is takable: the same key as the build in force.
    assert!(run.takes(&Input::rebuild(s(3, 1), &b)));
    run.rewind(s(1, 2), Later::Drop).unwrap();
    assert_eq!(run.revision(), 1);
    run.rebuild_now(&b).unwrap();
    assert_eq!(run.edited(), Some(b.as_str()), "the rebuild is logged, so it must land");
    assert_eq!(run.revision(), 2);
    run.run_until(s(2, 1)).unwrap();
    let rec = run.record();
    let r = replay_source(&source(&a), &rec, Default::default()).unwrap();
    assert!(r.diverged.is_none(), "{:?}", r.diverged);
}

/// A framed run that trapped makes no instant, yet each `Driver::step` call logs another frame.
#[test]
#[ignore = "red probe for 0731Sg"]
fn red_probe_driver_step_on_a_stopped_run_logs_frames_it_never_runs() {
    let src = r#"
pub builder B { x: int = 0 }
record State { steps: int = 0 }
pub language B {
  fn clock(p: B) -> Clock { return .frame }
  fn init(p: B) -> State { return State() }
  fn step(st: inout State, p: B, t: Time) {
    st.steps += 1
    if st.steps == 2 { let z = 1 / (st.steps - 2) }
  }
}
pub let b = B()
"#;
    let options = RunOptions {
        pacing: wb_run::Pacing::Display,
        ..RunOptions::default()
    };
    let mut run = Run::start(common::checked(src), "b", options).unwrap();
    let mut d = wb_run::Driver::new();
    let mut last = Ok(None);
    for _ in 0..6 {
        last = d.step(&mut run);
    }
    assert!(run.stopped().is_some(), "{last:?}");
    let before = run.log().inputs.len();
    for _ in 0..10 {
        let _ = d.step(&mut run);
    }
    assert_eq!(run.log().inputs.len(), before, "frames logged that nothing stepped at");
}
