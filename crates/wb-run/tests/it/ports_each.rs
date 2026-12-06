//! A port per declared name in a run (MODULES.md `[port.each]`, `[port.each-events]`,
//! `[port.each-required]`): the Program declares `Probe` names, and a log entry addresses one input as
//! `<port>.<name>`. bench-check's tests hold the rules' checks; this reads the ports and plays them.

use crate::common;
use common::{checked, json, s};
use wb_run::{Input, PortKind, Run, RunOptions};

const EACH: &str = r#"
name Probe
record Hit { at: int }
record S { total: f64 = 0.0, hits: int = 0, seen: [int] = [int]() }
pub builder B { probe: [new Probe] }
pub language B {
  fn init(p: B) -> S { return S() }
  fn step(st: inout S, p: B, level: [Probe: f64], hint: [Probe: f64?], hit: [Probe: [Hit max 1]]) {
    for n in p.probe {
      st.total += level[n] + (hint[n] ?? 0.0)
      for h in hit[n] {
        st.hits += 1
        st.seen.push(h.at)
      }
    }
  }
}
pub let b = B()
  .probe(a)
  .probe(b)
"#;

fn state(run: &Run) -> String {
    wb_base::canonical(&run.state_json())
}

#[test]
fn the_ports_read_one_input_per_declared_name() {
    let run = Run::start(checked(EACH), "b", RunOptions::default()).unwrap();
    let ports = run.ports();
    assert_eq!(ports.len(), 3);
    assert!(matches!(
        &ports[0].kind,
        PortKind::ValueEach { names, optional: false } if names == &["a", "b"]
    ));
    assert!(matches!(
        &ports[1].kind,
        PortKind::ValueEach { names, optional: true } if names == &["a", "b"]
    ));
    assert!(matches!(
        &ports[2].kind,
        PortKind::EventEach { names, limit: 1, last: false } if names == &["a", "b"]
    ));
}

#[test]
fn each_name_takes_its_own_value_and_its_own_events() {
    let mut run = Run::start(checked(EACH), "b", RunOptions::default()).unwrap();
    run.input(Input::value(s(1, 1), "level.a", json("1.5"))).unwrap();
    run.input(Input::value(s(1, 1), "level.b", json("2.5"))).unwrap();
    run.input(Input::event(s(1, 1), "hit.a", json(r#"{"at": 7}"#))).unwrap();
    // Two records for one name past its `max 1` wait for the next step, in order.
    run.input(Input::event(s(1, 1), "hit.a", json(r#"{"at": 8}"#))).unwrap();
    run.input(Input::event(s(1, 1), "hit.b", json(r#"{"at": 9}"#))).unwrap();
    run.run_until(s(5, 1)).unwrap();
    let st = state(&run);
    assert!(st.contains(r#""hits":3"#), "{st}");
    assert!(st.contains(r#""seen":[7,9,8]"#), "{st}");
    // Both steps read the held values (the `?` form reads `none` for a name nothing was sent to): 4 and 4.
    assert!(st.contains(r#""total":8"#), "{st}");
}

#[test]
fn an_unwired_name_of_the_plain_form_stops_the_run_naming_it() {
    let mut run = Run::start(checked(EACH), "b", RunOptions::default()).unwrap();
    run.input(Input::value(s(1, 1), "level.a", json("1.5"))).unwrap();
    run.input(Input::event(s(1, 1), "hit.a", json(r#"{"at": 7}"#))).unwrap();
    let e = run.run_until(s(2, 1)).expect_err("a value input without a value");
    assert!(e.message.contains("level.b"), "{e:?}");
}

#[test]
fn a_name_the_program_did_not_declare_is_no_input() {
    let mut run = Run::start(checked(EACH), "b", RunOptions::default()).unwrap();
    let e = run
        .input(Input::value(s(1, 1), "level.nobody", json("1.0")))
        .expect_err("no such input");
    assert!(e.message.contains("level.a"), "{e:?}");
    let e = run
        .input(Input::event(s(1, 1), "hit.nobody", json(r#"{"at": 1}"#)))
        .expect_err("no such input");
    assert!(e.message.contains("hit.a"), "{e:?}");
}

/// A rebuild carries an each port's held values and its queued events (issue txGFtI): the
/// values set before a param rebuild and the records waiting at it are read by the steps after.
#[test]
fn a_rebuild_keeps_an_each_ports_held_values_and_queued_events() {
    let src = EACH.replace(
        "pub let b = B()",
        "let boost = param(1, in: 0...9)\nlet base: int = boost.value\npub let b = B()",
    );
    let ck = checked(&src);
    for engine in [wb_run::EngineKind::Tree, wb_run::EngineKind::Ir] {
        let options = RunOptions {
            engine,
            ..RunOptions::default()
        };
        let mut run = Run::start(ck, "b", options).unwrap();
        assert_eq!(run.engine().used, engine);
        run.input(Input::value(s(1, 1), "level.a", json("1.5"))).unwrap();
        run.input(Input::value(s(1, 1), "level.b", json("2.5"))).unwrap();
        run.input(Input::value(s(1, 1), "hint.b", json("0.5"))).unwrap();
        run.input(Input::event(s(2, 1), "hit.a", json(r#"{"at": 7}"#))).unwrap();
        run.input(Input::event(s(2, 1), "hit.a", json(r#"{"at": 8}"#))).unwrap();
        run.input(Input::param(s(2, 1), "boost", json("3"))).unwrap();
        run.run_until(s(3, 1)).unwrap();
        assert_eq!(run.revision(), 2, "{engine:?}: a constant reads boost");
        let st = state(&run);
        assert!(
            st.contains(r#""hits":2"#) && st.contains(r#""seen":[7,8]"#),
            "{engine:?}: {st}"
        );
        // init made the state again at 2; the two steps after it read 4.5 each.
        assert!(st.contains(r#""total":9"#), "{engine:?}: {st}");
        assert!(run.notes().is_empty(), "{engine:?}: {:?}", run.notes());
    }
}
