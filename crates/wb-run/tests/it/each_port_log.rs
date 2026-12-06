//! The composed run's log against wired ports (`[wb.log]`): a wire into one name of a port per
//! declared name blocks the log only for that name; a wire into one case of a union port blocks the
//! whole port (its cases share one queue). Over `relay` and `lanes`, a test package with both ports.

use crate::composed;
use bench_check::MemorySources;
use composed::*;
use wb_run::{Input, RunOptions, WorkbenchRun};

const LANES: &str = r#"bench 1

export name Lane

export record Count { n: int }
union Edit { add(n: int), clear }

export builder Lanes {
  lane: [new Lane],
}

record State {
  seen: int = 0,
}

pub language Lanes {
  fn clock(p: Lanes) -> Clock {
    return .demand
  }

  fn init(p: Lanes) -> State {
    return State()
  }

  fn step(st: inout State, p: Lanes, jobs: [Lane: [Count max 4]], cmd: [Edit max 4]) {
    for n in p.lane {
      for j in jobs[n] {
        st.seen += j.n
      }
    }
  }

  fn text(st: State, p: Lanes) -> String {
    return "lanes {st.seen}"
  }
}
"#;

fn lanes(steps: &str) -> Fixture {
    let m = MemorySources::new()
        .with_package("relay", RELAY)
        .with_package("lanes", LANES);
    let entry = format!(
        "bench 1\nuse \"workbench\" {{ Workbench }}\nuse \"relay\" {{ Relay }}\nuse \"lanes\" {{ Lanes }}\n\
         let gain = param(1.0, in: 0.0...100.0)\nlet a = Relay().gain(gain).rate(0.1).burst(1)\n\
         let l = Lanes().lane(left).lane(right)\npub let w = Workbench()\n  .part(a)\n  .part(l)\n{steps}\n  .show(a)\n"
    );
    fixture(&m, &entry, "w")
}

fn start<'a>(f: &'a Fixture) -> WorkbenchRun<'a> {
    WorkbenchRun::start(&f.ck, &f.composed, RunOptions::default()).unwrap_or_else(|e| panic!("{e:?}"))
}

fn event(name: &str) -> Input {
    Input::event(s(1, 1), name, json(r#"{"n": 1}"#))
}

#[test]
fn a_wire_into_one_name_of_an_each_port_leaves_the_other_names_to_the_log() {
    let f = lanes("  .wire(from: a.out.made, to: l.in.jobs.left)");
    let mut run = start(&f);
    run.input(event("l.jobs.right"))
        .expect("`right` is not wired: the log may feed it");
    let e = run.input(event("l.jobs.left")).expect_err("`left` is fed by the wire");
    assert_eq!(e.code, "N011");
    assert!(e.message.contains("fed by the wire"), "{}", e.message);
}

#[test]
fn a_wire_into_one_case_of_a_union_port_blocks_the_whole_port() {
    let f = lanes("  .wire(from: a.out.made, to: l.in.add)");
    let mut run = start(&f);
    let e = run.input(event("l.clear")).expect_err("the cases share one queue");
    assert_eq!(e.code, "N011");
    assert!(run.input(event("l.add")).is_err());
    // A different port is untouched.
    run.input(event("l.jobs.right")).expect("another port");
}

#[test]
fn probe_dotted_union_case_address_does_not_slip_past_a_wire() {
    let f = lanes("  .wire(from: a.out.made, to: l.in.add)");
    let mut run = start(&f);
    for name in ["l.cmd.clear", "l.cmd.add", "l.cmd"] {
        let r = run.input(event(name));
        eprintln!("{name}: {r:?}");
        assert!(r.is_err(), "{name} slipped through");
    }
}
