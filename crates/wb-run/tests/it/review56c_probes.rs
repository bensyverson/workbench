//! Review probes (rev56c): the composed run's edges: a delivery and a log input at one stamp, an
//! overflow policy at exactly its limit, a stopped part's wires, chunking over a delayed loop.

use crate::composed;
use composed::*;
use wb_run::{Input, RunOptions, WorkbenchRun};

fn start<'a>(f: &'a Fixture) -> WorkbenchRun<'a> {
    WorkbenchRun::start(&f.ck, &f.composed, RunOptions::default()).unwrap_or_else(|e| panic!("{e:?}"))
}

fn got(run: &WorkbenchRun, part: &str) -> String {
    let b = run.state_json(part).expect("a state");
    wb_base::canonical(b.get("got").expect("got"))
}

#[test]
fn a_param_wire_delivery_and_a_log_input_at_one_stamp_both_apply() {
    let f = relay(
        "let g2 = param(3.0, in: 0.0...10.0)\nlet a = Relay().gain(g2)\nlet b = Relay().gain(gain)",
        &["a", "b"],
        "  .wire(from: a.out.level, to: gain)",
    );
    let mut run = start(&f);
    // The slider arrives at 1 ms; a poke is logged for that same stamp.
    run.input(Input::event(s(1, 1000), "b.poke", json(r#"{"n": 1}"#)))
        .expect("logged");
    run.run_until(s(1, 1));
    assert_eq!(run.param_value("b", "gain"), Some(3.0));
    let steps: Vec<_> = run.hashes().iter().map(|h| (h.t, h.parts.len())).collect();
    assert_eq!(steps, [(s(0, 1), 2), (s(1, 1000), 1)], "{steps:?}");
    assert!(run.notes().is_empty(), "{:?}", run.notes());
}

fn exact(policy: &str, every: &str, until: i64) -> (String, u64) {
    let f = relay(
        &format!("let a = Relay().gain(gain).rate(0.1).burst(1)\nlet b = Relay().gain(gain).rate({every})"),
        &["a", "b"],
        &format!(
            "  .wire(from: a.out.made, to: b.in.notes, overflow: .{policy})\n  .rename(a.out.made.n, b.in.notes.k)\n  .set(b.in.notes.label, \"o\")"
        ),
    );
    let mut run = start(&f);
    run.run_until(s(until, 10));
    (got(&run, "b"), run.overflowed(0))
}

#[test]
fn an_overflow_policy_at_exactly_its_limit_drops_nothing_and_one_past_drops_one() {
    // b takes four a step; a sends one a step: steps 1, 2, ... at 0, 0.1, ... (10, 20, ...).
    // b steps at 0 and, every 0.4 s, takes the four since; every 0.5 s, five.
    assert_eq!(exact("keepFirst", "0.4", 4), ("[10,20,30,40,50]".to_string(), 0));
    assert_eq!(exact("keepLast", "0.4", 4), ("[10,20,30,40,50]".to_string(), 0));
    assert_eq!(exact("keepFirst", "0.5", 5), ("[10,20,30,40,50]".to_string(), 1));
    assert_eq!(exact("keepLast", "0.5", 5), ("[10,30,40,50,60]".to_string(), 1));
}

#[test]
fn a_part_that_traps_stops_alone_and_a_wire_to_it_makes_no_noise() {
    // a pushes five counts onto `made` (max 4) and traps at 0; c's records go to a afterwards.
    let f = relay(
        "let a = Relay().gain(gain).burst(5).tag(left)\nlet c = Relay().gain(gain).tag(left)\nlet b = Relay().gain(gain)",
        &["a", "c", "b"],
        "  .wire(from: c.out.sent, to: a.in.hits)\n  .wire(from: c.out.count, to: b.in.note)\n  .rename(c.out.count.n, b.in.note.k)\n  .set(b.in.note.label, \"v\")",
    );
    let mut run = start(&f);
    run.input(Input::event(s(1, 1), "c.poke", json(r#"{"n": 1}"#)))
        .expect("logged");
    run.run_until(s(2, 1));
    let stopped = run.stopped();
    assert_eq!(stopped.len(), 1, "{stopped:?}");
    assert_eq!(stopped[0].0, "a");
    // b went on stepping from c's value.
    let b = run.state_json("b").expect("a state");
    assert_eq!(b.get("steps").and_then(wb_base::Value::as_f64), Some(2.0));
    // A record sent to a stopped part is dropped (the retired JS run module), not reported as a refusal of the wire.
    assert!(run.notes().is_empty(), "{:?}", run.notes());
}

#[test]
fn a_log_input_to_a_part_input_no_wire_feeds_is_taken_while_a_sibling_input_is_wired() {
    let f = relay(
        "let a = Relay().gain(gain)\nlet b = Relay().gain(gain)",
        &["a", "b"],
        "  .wire(from: a.out.sent, to: b.in.hits)",
    );
    let mut run = start(&f);
    run.input(Input::event(s(1, 1), "b.notes", json(r#"{"k": 4, "label": "x"}"#)))
        .expect("a log input to an unwired input");
    run.input(Input::event(s(2, 1), "b.hits", json(r#"{"tag": "t", "n": 1}"#)))
        .expect_err("a wired input takes the wire's records only");
}

#[test]
fn a_run_is_the_same_chunked_over_overflow_and_a_param_wire() {
    let f = relay(
        "let g2 = param(3.0, in: 0.0...10.0)\nlet a = Relay().gain(g2).rate(0.1).burst(4)\nlet b = Relay().gain(gain).rate(0.3)",
        &["a", "b"],
        "  .wire(from: a.out.made, to: b.in.notes, overflow: .keepLast)\n  .rename(a.out.made.n, b.in.notes.k)\n  .set(b.in.notes.label, \"o\")\n  .wire(from: a.out.level, to: gain)",
    );
    let mut whole = start(&f);
    whole.run_until(s(1, 1));
    let mut chunked = start(&f);
    for k in 1..=1000 {
        chunked.run_until(s(k, 1000));
    }
    assert_eq!(chunked.hashes(), whole.hashes());
    assert_eq!(chunked.record(), whole.record());
}

#[test]
fn a_loop_through_a_delayed_wire_runs_chunked_and_replays_the_same() {
    let f = relay(
        "let a = Relay().gain(gain)\nlet b = Relay().gain(gain)",
        &["a", "b"],
        "  .wire(from: a.out.count, to: b.in.note)\n  .rename(a.out.count.n, b.in.note.k)\n  .set(b.in.note.label, \"v\")\n  .wire(from: b.out.count, to: a.in.note, delay: true)\n  .rename(b.out.count.n, a.in.note.k)\n  .set(a.in.note.label, \"w\")",
    );
    let mut whole = start(&f);
    whole.run_until(s(1, 20));
    let mut chunked = start(&f);
    for k in 1..=500 {
        chunked.run_until(s(k, 10000));
    }
    assert_eq!(chunked.hashes(), whole.hashes());
    assert!(whole.hashes().len() > 10, "{}", whole.hashes().len());
    let r = wb_run::replay_workbench(&f.ck, &f.composed, &whole.record(), RunOptions::default()).expect("replays");
    assert!(r.diverged.is_none());
}
