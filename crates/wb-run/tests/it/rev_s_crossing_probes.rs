//! Review probes (leaf FFx2k5, s-rev) over a rebuilt part's crossing: a clocked producer that is built again.

use crate::composed::*;
use bench_check::MemorySources;
use wb_run::{RecordVersion, RunOptions, Source, Taken, WorkbenchRecord, WorkbenchRun, replay_workbench_source};

const TICKER: &str = r#"bench 1

export record Num { x: int }

export builder Ticker { k: int = 1 }

record Ticked {
  out v: Num,
  n: int = 0,
  EXTRA
}

pub language Ticker {
  fn clock(p: Ticker) -> Clock {
    return .tick(seconds: 0.25)
  }

  fn init(p: Ticker) -> Ticked {
    return Ticked(v: Num(x: p.k * 100))
  }

  fn step(st: inout Ticked, p: Ticker) {
    st.n += 1
    st.v = Num(x: p.k * 100 + st.n)
  }

  fn text(st: Ticked, p: Ticker) -> String {
    return "tick {st.v.x}"
  }
}
"#;

const TWICE: &str = r#"bench 1

export record Num { x: int }

export builder Twice {}

record Doubled {
  out v: Num,
  seen: int = 0,
}

pub language Twice {
  fn clock(p: Twice) -> Clock {
    return .demand
  }

  fn init(p: Twice) -> Doubled {
    return Doubled(v: Num(x: 0))
  }

  fn step(st: inout Doubled, p: Twice, got: Num = Num(x: 0)) {
    st.seen = got.x
    st.v = Num(x: got.x * 2)
  }

  fn text(st: Doubled, p: Twice) -> String {
    return "read {st.seen}"
  }
}
"#;

fn ticker(extra: &str) -> String {
    TICKER.replace("EXTRA", extra)
}

fn sources(extra: &str) -> MemorySources {
    MemorySources::new()
        .with_package("ticker", &ticker(extra))
        .with_package("twice", TWICE)
}

fn chain(k: i64) -> String {
    format!(
        "bench 1\nuse workbench {{ Workbench }}\nuse ticker {{ Ticker }}\nuse twice {{ Twice }}\n\
         let a = Ticker().k({k})\nlet b = Twice()\n\
         pub let w = Workbench()\n  .part(a)\n  .part(b)\n  .wire(from: a.out.v, to: b.in.got)\n  .show(a)\n"
    )
}

fn start(text: &str, extra: &str) -> WorkbenchRun<'static> {
    let m: &'static MemorySources = Box::leak(Box::new(sources(extra)));
    let text: &'static str = Box::leak(text.to_string().into_boxed_str());
    let f = fixture(m, text, "w");
    WorkbenchRun::start_source(&Source::new(m, "main.bench", text), &f.composed, RunOptions::default())
        .unwrap_or_else(|e| panic!("{e:?}"))
}

/// Replays `record`; `v2_extra` is the state field the package version `v2` adds (the host's files for it).
fn replay(text: &str, v2_extra: &str, record: &WorkbenchRecord) -> Option<wb_run::RunError> {
    let m: &'static MemorySources = Box::leak(Box::new(sources("")));
    let v2: &'static MemorySources = Box::leak(Box::new(sources(v2_extra)));
    let text: &'static str = Box::leak(text.to_string().into_boxed_str());
    let f = fixture(m, text, "w");
    let v2_extra = v2_extra.to_string();
    replay_workbench_source(
        &Source::new(m, "main.bench", text).with_version("v2", v2),
        &f.composed,
        record,
        RunOptions::default(),
        &move |version: &str, text: &str| {
            let extra = if version == "v2" { v2_extra.as_str() } else { "" };
            Ok(fixture(&sources(extra), text, "w").composed)
        },
    )
    .unwrap_or_else(|e| panic!("{e:?}"))
    .diverged
}

/// A clocked producer edited between two of its ticks: the readers read what the edit made, and the record, with
/// its `rebuildCrossing`, replays with no divergence.
#[test]
fn an_edit_of_a_clocked_producer_between_ticks_replays() {
    let mut run = start(&chain(1), "");
    run.run_until(s(6, 10));
    let text = chain(2);
    let composed = fixture(&sources(""), &text, "w").composed;
    assert_eq!(run.rebuild_now(&text, &composed).expect("takes it"), Taken::InPlace);
    run.run_until(s(2, 1));
    let record = run.record();
    assert_eq!(replay(&chain(1), "", &record), None, "{:?}", record.to_json());
}

/// The same, where a package edit adds a field to the producer's state: the state type changed, so the edit builds
/// the producer anew (n = 0, v = 200 at the edit), and the 6 ticks from 3/4 to 2 s count from there (n = 6, v = 206).
/// An earlier version of this probe expected n = 3 at 2 s; that forgot the ticks after the edit.
#[test]
fn an_edit_that_re_inits_a_clocked_producer_replays() {
    let mut run = start(&chain(1), "");
    run.run_until(s(6, 10));
    assert_eq!(n_of(&run), 3.0, "ticks run before the edit: 0, 1/4, 1/2");
    let text = chain(2);
    let m: &'static MemorySources = Box::leak(Box::new(sources("extra: int = 0,")));
    let composed = fixture(m, &text, "w").composed;
    run.add_version("v2", m);
    assert_eq!(
        run.rebuild_now_in("v2", &text, &composed).expect("takes it"),
        Taken::InPlace
    );
    assert_eq!(n_of(&run), 0.0, "the new state type is built anew at the edit");
    run.run_until(s(2, 1));
    assert_eq!(n_of(&run), 6.0, "ticks 3/4, 1, 5/4, 3/2, 7/4, 2");
    // the host that made the version fills the record's versions with the package files it rebuilt on
    let mut record = run.record();
    record.versions = vec![RecordVersion {
        version: "v2".to_string(),
        files: vec![("ticker".to_string(), ticker("extra: int = 0,"))],
    }];
    assert_eq!(
        replay(&chain(1), "extra: int = 0,", &record),
        None,
        "{:?}",
        record.to_json()
    );
}

fn n_of(run: &WorkbenchRun<'_>) -> f64 {
    run.state_json("a")
        .expect("a state")
        .get("n")
        .and_then(wb_base::Value::as_f64)
        .expect("n")
}
