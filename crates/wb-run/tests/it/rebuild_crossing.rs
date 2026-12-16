//! A rebuild makes each rebuilt part's outputs cross its wires as an input would (leaf `TzOSGr`): a
//! part that reads another's output follows an edit with no input to wake it. Over a meter made for
//! it (a dial, then two readers in a chain) and the designed camera.

use crate::composed::*;
use bench_check::MemorySources;
use wb_run::{Input, RunOptions, Source, Taken, WorkbenchRecord, WorkbenchRun, replay_workbench_source};

const DIAL: &str = r#"bench 1

export record Num { x: int }
export record Nudge { x: int }

export builder Dial { k: int = 1, level: Param<f64> }

record Dialed {
  out v: Num,
}

pub language Dial {
  fn clock(p: Dial) -> Clock {
    return .demand
  }

  fn init(p: Dial) -> Dialed {
    return Dialed(v: Num(x: p.k))
  }

  fn step(st: inout Dialed, p: Dial, nudge: [Nudge max 4]) {
    for n in nudge {
      st.v = Num(x: n.x)
    }
  }

  fn text(st: Dialed, p: Dial) -> String {
    return "dial {st.v.x}"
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

fn sources() -> MemorySources {
    MemorySources::new()
        .with_package("dial", DIAL)
        .with_package("twice", TWICE)
}

/// `a` (the dial) feeds `b`, which feeds `c`; `delay` delays the first wire. `lets` declares `a`.
fn chain(a: &str, delay: bool) -> String {
    let delay = if delay { ", delay: true" } else { "" };
    format!(
        "bench 1\nuse workbench {{ Workbench }}\nuse dial {{ Dial }}\nuse twice {{ Twice }}\nlet level = param(3.0, in: 0.0...9.0)\n{a}\nlet b = Twice()\nlet c = Twice()\n\
         pub let w = Workbench()\n  .part(a)\n  .part(b)\n  .part(c)\n  .wire(from: a.out.v, to: b.in.got{delay})\n\
         \x20 .wire(from: b.out.v, to: c.in.got)\n  .clock(.none)\n  .show(a)\n"
    )
}

fn literal(k: i64) -> String {
    chain(&format!("let a = Dial().level(level).k({k})"), false)
}

fn delayed(k: i64) -> String {
    chain(&format!("let a = Dial().level(level).k({k})"), true)
}

/// The dial's number is a constant computed from a slider, so a move of it builds the dial again.
fn slid() -> String {
    chain("let a = Dial().level(level).k(int(level.value))", false)
}

fn start(text: &str, options: RunOptions<'static>) -> WorkbenchRun<'static> {
    let m: &'static MemorySources = Box::leak(Box::new(sources()));
    let text: &'static str = Box::leak(text.to_string().into_boxed_str());
    let f = fixture(m, text, "w");
    WorkbenchRun::start_source(&Source::new(m, "main.bench", text), &f.composed, options)
        .unwrap_or_else(|e| panic!("{e:?}"))
}

fn edit(run: &mut WorkbenchRun<'static>, text: &str) {
    let composed = fixture(&sources(), text, "w").composed;
    assert_eq!(run.rebuild_now(text, &composed).expect("takes it"), Taken::InPlace);
}

fn states(run: &WorkbenchRun) -> Vec<String> {
    ["a", "b", "c"]
        .iter()
        .map(|p| wb_base::canonical(&run.state_json(p).expect("a state")))
        .collect()
}

/// The states a fresh open of `text` shows.
fn fresh(text: &str) -> Vec<String> {
    let mut run = start(text, RunOptions::default());
    run.run_until(s(2, 1));
    states(&run)
}

fn replay(text: &str, record: &WorkbenchRecord) -> Option<wb_run::RunError> {
    let m: &'static MemorySources = Box::leak(Box::new(sources()));
    let text: &'static str = Box::leak(text.to_string().into_boxed_str());
    let f = fixture(m, text, "w");
    replay_workbench_source(
        &Source::new(m, "main.bench", text),
        &f.composed,
        record,
        RunOptions::default(),
        &|_: &str, text: &str| Ok(fixture(&sources(), text, "w").composed),
    )
    .unwrap_or_else(|e| panic!("{e:?}"))
    .diverged
}

#[test]
fn an_edit_reaches_the_parts_downstream_with_no_input() {
    let mut run = start(&literal(3), RunOptions::default());
    run.run_until(s(1, 1));
    edit(&mut run, &literal(4));
    assert_eq!(states(&run), fresh(&literal(4)));
    assert_eq!(run.text("c").expect("a text"), "read 8");
    assert!(run.notes().is_empty(), "{:?}", run.notes());
    assert_eq!(replay(&literal(3), &run.record()), None);
}

#[test]
fn an_edit_crosses_a_delayed_wire_a_millisecond_later() {
    let mut run = start(&delayed(3), RunOptions::default());
    run.run_until(s(1, 1));
    edit(&mut run, &delayed(4));
    assert_eq!(run.next_instant(), Some(s(1001, 1000)));
    run.run_until(s(2, 1));
    assert_eq!(states(&run), fresh(&delayed(4)));
    assert_eq!(replay(&delayed(3), &run.record()), None);
}

#[test]
fn a_param_that_rebuilds_a_part_reaches_the_parts_downstream() {
    let mut run = start(&slid(), RunOptions::default());
    run.run_until(s(1, 1));
    run.input(Input::param(s(3, 2), "level", json("5"))).expect("logged");
    run.run_until(s(2, 1));
    assert_eq!(run.part("a").expect("a part").revision(), 2, "the dial was built again");
    assert_eq!(run.text("c").expect("a text"), "read 10");
    assert_eq!(replay(&slid(), &run.record()), None);
}

#[test]
fn an_edit_that_leaves_the_outputs_as_they_were_wakes_no_part() {
    let mut run = start(&literal(3), RunOptions::default());
    run.run_until(s(1, 1));
    let before = run.hashes().len();
    let text = literal(3).replace("Dial().level(level).k(3)", "Dial().level(level).k(1 + 2)");
    edit(&mut run, &text);
    assert_eq!(run.part("a").expect("a part").revision(), 2);
    assert_eq!(run.hashes().len(), before);
}

#[test]
fn a_rewind_across_an_edit_runs_it_again_the_same() {
    let mut run = start(&literal(3), RunOptions::default());
    run.run_until(s(1, 1));
    edit(&mut run, &literal(4));
    run.run_until(s(2, 1));
    let record = run.record();
    run.rewind(s(1, 2), wb_run::Later::Keep);
    assert_eq!(run.text("c").expect("a text"), "read 6");
    run.run_until(s(2, 1));
    assert_eq!(run.text("c").expect("a text"), "read 8");
    assert_eq!(run.record(), record);
}

#[test]
fn the_record_of_a_rebuilt_run_reads_back() {
    let mut run = start(&literal(3), RunOptions::default());
    run.run_until(s(1, 1));
    edit(&mut run, &literal(4));
    let record = run.record();
    let back = WorkbenchRecord::from_json(&record.to_json()).expect("reads back");
    assert_eq!(back, record);
}

/// Records written before a rebuild's outputs crossed: the readers kept their old values until the
/// next input, and a replay shows that run again.
fn old(text: &str) -> WorkbenchRecord {
    WorkbenchRecord::from_json(&json(text)).expect("reads")
}

#[test]
fn an_old_record_with_an_edit_replays_as_it_ran() {
    assert_eq!(
        replay(&literal(3), &old(include_str!("../golden/stale-text-edit.json"))),
        None
    );
}

#[test]
fn an_old_record_with_a_param_rebuild_replays_as_it_ran() {
    assert_eq!(replay(&slid(), &old(include_str!("../golden/stale-param.json"))), None);
}

#[test]
fn an_edit_of_the_camera_lens_reaches_the_scene() {
    let lens = |radius: i64| CAMERA.replace(".surface(radius: 60,", &format!(".surface(radius: {radius},"));
    let camera_sources = || {
        MemorySources::new()
            .with_package("lensbench", LENSBENCH)
            .with_package("scene", SCENE)
    };
    let open = |text: String| {
        let m: &'static MemorySources = Box::leak(Box::new(camera_sources()));
        let text: &'static str = Box::leak(text.into_boxed_str());
        let f = fixture(m, text, "camera");
        let mut run =
            WorkbenchRun::start_source(&Source::new(m, "main.bench", text), &f.composed, RunOptions::default())
                .unwrap_or_else(|e| panic!("{e:?}"));
        run.run_until(s(1, 1));
        run
    };
    let mut run = open(CAMERA.to_string());
    let text = lens(50);
    let composed = fixture(&camera_sources(), &text, "camera").composed;
    assert_eq!(run.rebuild_now(&text, &composed).expect("takes it"), Taken::InPlace);
    let mut new = open(text);
    assert_eq!(run.text("stage").expect("a text"), new.text("stage").expect("a text"));
}

/// Rebuilds `run`, opened on `sources()`, on the same workbench text against the packages `files`.
fn reload(run: &mut WorkbenchRun<'static>, text: &str, dial: String, twice: String) {
    let files: &'static MemorySources = Box::leak(Box::new(
        MemorySources::new()
            .with_package("dial", &dial)
            .with_package("twice", &twice),
    ));
    let composed = fixture(files, text, "w").composed;
    run.add_version("v2", files);
    assert_eq!(
        run.rebuild_now_in("v2", text, &composed).expect("takes it"),
        Taken::InPlace
    );
}

/// `text` with the number's field `x` renamed to `n`.
fn renamed(text: &str) -> String {
    text.replace("record Num { x: int }", "record Num { n: int }")
        .replace("Num(x:", "Num(n:")
        .replace("got.x", "got.n")
        .replace("v.x", "v.n")
}

#[test]
fn an_edit_that_changes_both_ends_of_a_wire_is_read_by_the_rebuilt_reader() {
    let mut run = start(&literal(3), RunOptions::default());
    run.run_until(s(1, 1));
    reload(&mut run, &literal(3), renamed(DIAL), renamed(TWICE));
    assert!(run.notes().is_empty(), "{:?}", run.notes());
    assert_eq!(run.text("c").expect("a text"), "read 6");
}

/// The meter's number as a length, in `unit`.
fn length(text: &str, unit: &str) -> String {
    text.replace("bench 1\n", "bench 1\nuse units { cm, mm }\n")
        .replace("record Num { x: int }", &format!("record Num {{ x: f64 @ {unit} }}"))
        .replace("k: int = 1", "k: f64 = 1.0")
        .replace("Nudge { x: int }", "Nudge { x: f64 @ UNIT }")
        .replace("UNIT", unit)
        .replace("seen: int = 0", "seen: f64 = 0.0")
        .replace("Num(x: 0)", "Num(x: 0.0)")
}

/// The reader's unit changes, so the wire converts otherwise, and the dial is not built again.
#[test]
fn a_reader_whose_unit_changes_is_sent_the_value_converted_anew() {
    let (dial, twice) = (length(DIAL, "cm"), length(TWICE, "cm"));
    let m: &'static MemorySources = Box::leak(Box::new(
        MemorySources::new()
            .with_package("dial", &dial)
            .with_package("twice", &twice),
    ));
    let text: &'static str = Box::leak(literal(3).replace(".k(3)", ".k(3.0)").into_boxed_str());
    let f = fixture(m, text, "w");
    let mut run = WorkbenchRun::start_source(&Source::new(m, "main.bench", text), &f.composed, RunOptions::default())
        .unwrap_or_else(|e| panic!("{e:?}"));
    run.run_until(s(1, 1));
    assert_eq!(run.text("b").expect("a text"), "read 3");
    reload(&mut run, text, dial, length(TWICE, "mm"));
    assert_eq!(run.part("a").expect("a part").revision(), 1, "the dial is as it was");
    assert_eq!(run.text("b").expect("a text"), "read 30");
}
