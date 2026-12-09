//! A composed replay judges each input stamped at or after a rebuild against the build in force as it
//! applies (leaf `WySBa4`): one the live run would refuse never drives the replay, and one the live run
//! took after a rebuild (a control the rebuild added, a range it widened) is never refused, at the
//! rebuild's own stamp included.

use crate::composed::*;
use bench_check::MemorySources;
use wb_run::{
    Input, InputKind, RunOptions, Seconds, Source, Taken, WorkbenchRecord, WorkbenchRun, replay_workbench_source,
};

pub(crate) fn ms(n: i64) -> Seconds {
    s(n, 1000)
}

/// A package whose Program has a union event input; `extra` adds an event input `extra`.
pub(crate) fn package(extra: bool) -> String {
    let (port, body) = match extra {
        true => ("extra: [Bump max 4], ", "for x in extra {\n      st.got += x.n\n    }"),
        false => ("", ""),
    };
    format!(
        "bench 1
export union Edit {{ add(n: int), reset }}
export record Bump {{ n: int }}
export builder U {{ gain: Param<f64> }}
record State {{ steps: int = 0, got: int = 0, level: f64 = 0.0 }}
pub language U {{
  fn clock(p: U) -> Clock {{ return .tick(seconds: 0.25) }}
  fn init(p: U) -> State {{ return State() }}
  fn step(st: inout State, p: U, edits: [Edit max 4], {port}made: inout [Bump max 4]) {{
    st.steps += 1
    for e in edits {{
      st.got += 100
    }}
    {body}
    st.level = p.gain.value
  }}

  fn text(st: State, p: U) -> String {{
    return \"{{st.got}}\"
  }}
}}
"
    )
}

/// The workbench: `a` feeds the case `add` of `b`'s union input `edits` by a wire; both read the slider `g`, whose
/// range is `0...hi`.
pub(crate) fn entry(hi: i64) -> String {
    format!(
        "bench 1
use workbench {{ Workbench }}
use u {{ U }}
let g = param(1.0, in: 0.0...{hi}.0)
let a = U().gain(g)
let b = U().gain(g)
pub let w = Workbench()
  .part(a)
  .part(b)
  .wire(from: a.out.made, to: b.in.add)
  .show(a)
"
    )
}

pub(crate) fn sources(extra: bool) -> &'static MemorySources {
    Box::leak(Box::new(MemorySources::new().with_package("u", &package(extra))))
}

pub(crate) fn composed(extra: bool, text: &str) -> wb_run::Composed {
    fixture(sources(extra), text, "w").composed
}

pub(crate) fn leak(text: String) -> &'static str {
    Box::leak(text.into_boxed_str())
}

/// A run of `entry(10)` with the version `v2` (the package with `extra`) held for a rebuild.
pub(crate) fn start() -> (WorkbenchRun<'static>, Source<'static>) {
    let text = leak(entry(10));
    let src = Source::new(sources(false), "main.bench", text).with_version("v2", sources(true));
    let mut run = WorkbenchRun::start_source(&src, &composed(false, text), RunOptions::default()).expect("starts");
    run.add_version("v2", sources(true));
    (run, src)
}

pub(crate) fn replay(
    src: &Source<'static>,
    record: &WorkbenchRecord,
) -> Result<wb_run::WorkbenchReplay<'static>, wb_run::RunError> {
    replay_workbench_source(
        src,
        &composed(false, &entry(10)),
        record,
        RunOptions::default(),
        &|version: &str, text: &str| Ok(composed(version == "v2", text)),
    )
}

pub(crate) fn got(run: &WorkbenchRun, part: &str) -> f64 {
    run.state_json(part)
        .and_then(|s| s.get("got").and_then(wb_base::Value::as_f64))
        .unwrap_or(f64::NAN)
}

/// The stamp of the record's first rebuild.
pub(crate) fn rebuild_stamp(rec: &WorkbenchRecord) -> Seconds {
    rec.inputs
        .iter()
        .find(|i| i.kind == InputKind::Rebuild)
        .map(|i| i.t)
        .expect("a rebuild")
}

/// A forged input for another case of a union port a wire feeds, at the rebuild's stamp and after: no rebuild changes
/// the wire, but which port a case is of is the part's build's to say, so it is judged as it applies, dropped with
/// N011 and a note naming it.
#[test]
fn a_forged_case_of_a_wired_union_port_after_a_rebuild_is_dropped_with_n011() {
    let (mut run, src) = start();
    run.run_until(ms(500));
    assert_eq!(
        run.rebuild_now(&entry(20), &composed(false, &entry(20))),
        Ok(Taken::InPlace)
    );
    run.run_until(s(2, 1));
    let live = got(&run, "b");
    let mut rec = run.record();
    let at = rebuild_stamp(&rec);
    rec.inputs.push(Input::event(at, "b.reset", json("null")));
    rec.inputs.push(Input::event(ms(1000), "b.reset", json("null")));
    let r = replay(&src, &rec).expect("replays");
    assert_eq!(got(&r.run, "b"), live, "the forged case drove the part");
    assert!(r.diverged.is_none(), "{:?}", r.diverged);
    let dropped: Vec<Seconds> = r
        .run
        .notes()
        .iter()
        .filter(|n| n.code == "N011" && n.message.contains("b.reset") && n.message.contains("part `b`"))
        .map(|n| n.t)
        .collect();
    assert_eq!(dropped, vec![at, ms(1000)]);
    // A rewind past them notes neither again; running over them again notes each once.
    let mut run = r.run;
    for to in [ms(1200), ms(800)] {
        run.rewind(to, wb_run::Later::Keep);
        run.run_until(s(2, 1));
        let n011 = run.notes().iter().filter(|n| n.code == "N011").count();
        assert_eq!(n011, 2, "after a rewind to {}", to.text());
    }
}

/// The reverse: a live run's input for a control a package rebuild added replays clean, driving the part as it did
/// live. (A live run cannot log one at the rebuild's stamp: before the rebuild lands it judges against the old build,
/// and once it lands an instant has run there.)
#[test]
fn a_control_a_rebuild_added_replays_clean() {
    let (mut run, src) = start();
    run.run_until(ms(500));
    let text = leak(entry(10));
    assert_eq!(
        run.rebuild_now_in("v2", text, &composed(true, text)),
        Ok(Taken::InPlace)
    );
    let first = run.t().plus(Seconds::MILLI).expect("a stamp");
    run.input(Input::event(first, "b.extra", json("{\"n\":1}")))
        .expect("the live run takes a control the rebuild added");
    run.input(Input::event(ms(1000), "b.extra", json("{\"n\":2}")))
        .expect("and later");
    run.run_until(s(2, 1));
    let live = got(&run, "b");
    assert_eq!(live, 3.0);
    let r = replay(&src, &run.record()).expect("replays");
    assert!(r.diverged.is_none(), "{:?}", r.diverged);
    assert!(
        r.run.notes().is_empty(),
        "{:?}",
        r.run.notes().iter().map(|n| &n.message).collect::<Vec<_>>()
    );
    assert_eq!(got(&r.run, "b"), live);
}

/// The reverse for a slider: a value logged at the rebuild's own stamp (before the rebuild, so under the old range),
/// and values only the widened range takes after it lands, replay clean; one of those forged before the rebuild is
/// refused.
#[test]
fn a_slider_value_a_widened_range_takes_replays_and_one_before_it_is_refused() {
    let (mut run, src) = start();
    run.run_until(ms(500));
    let stamp = ms(600);
    run.input(Input::param(stamp, "g", json("5"))).expect("in both ranges");
    assert_eq!(
        run.rebuild_at(stamp, &entry(20), &composed(false, &entry(20))),
        Ok(Taken::InPlace)
    );
    run.run_until(ms(700));
    run.input(Input::param(ms(800), "g", json("15")))
        .expect("the live run takes the widened range once the rebuild lands");
    run.input(Input::param(ms(1000), "g", json("18"))).expect("and later");
    run.run_until(s(2, 1));
    let rec = run.record();
    let r = replay(&src, &rec).expect("replays");
    assert!(r.diverged.is_none(), "{:?}", r.diverged);
    assert!(
        r.run.notes().is_empty(),
        "{:?}",
        r.run.notes().iter().map(|n| &n.message).collect::<Vec<_>>()
    );
    assert_eq!(r.run.param_value("b", "g"), Some(18.0));
    let mut forged = rec.clone();
    forged.inputs.insert(0, Input::param(ms(250), "g", json("15")));
    assert!(
        replay(&src, &forged).is_err(),
        "a value the first build refuses replays"
    );
}

/// What no rebuild in place changes is refused as the replay logs it, as before a rebuild, at the rebuild's stamp and
/// after: a frame in a run not paced by the display, no such slider, no such part.
#[test]
fn a_forged_frame_slider_or_part_after_a_rebuild_is_refused() {
    let (mut run, src) = start();
    run.run_until(ms(500));
    assert_eq!(
        run.rebuild_now(&entry(20), &composed(false, &entry(20))),
        Ok(Taken::InPlace)
    );
    run.run_until(s(2, 1));
    let clean = run.record();
    assert!(replay(&src, &clean).is_ok_and(|r| r.diverged.is_none()));
    let at = rebuild_stamp(&clean);
    for t in [at, ms(1000)] {
        for (forged, code) in [
            (Input::frame(t, None), "N011"),
            (Input::param(t, "nope", json("1")), "N011"),
            (Input::event(t, "zz.poke", json("{\"n\":1}")), "N009"),
        ] {
            let mut rec = clean.clone();
            rec.inputs.push(forged);
            assert_eq!(replay(&src, &rec).err().map(|e| e.code), Some(code), "at {}", t.text());
        }
    }
}
