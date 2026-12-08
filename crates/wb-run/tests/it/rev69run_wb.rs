//! Probes from the review of 2aa66114: a composed record's forged inputs after a rebuild, which `log_judged` puts in the
//! log with no judgment at all (a part's own run drops what it cannot read, and a name that is no part is dropped by
//! `forward` without a trace). The record is made self-consistent by replaying it and taking the replay's own record.

use crate::composed::*;
use bench_check::MemorySources;
use wb_run::{Composed, Input, RunOptions, Seconds, Source, WorkbenchRun, replay_workbench_source};

fn ms(n: i64) -> Seconds {
    s(n, 1000)
}

fn entry(label: &str) -> String {
    format!(
        "bench 1
use \"workbench\" {{ Workbench }}
use \"relay\" {{ Relay }}
let gain = param(1.0, in: 0.0...100.0)
let a = Relay().gain(gain).rate(0.25).burst(1)
let b = Relay().gain(gain).rate(0.25).burst(0)
pub let w = Workbench()
  .part(a)
  .part(b)
  .wire(from: a.out.count, to: b.in.note)
  .rename(a.out.count.n, b.in.note.k)
  .set(b.in.note.label, \"{label}\")
  .wire(from: a.out.made, to: b.in.notes)
  .rename(a.out.made.n, b.in.notes.k)
  .set(b.in.notes.label, \"{label}\")
  .show(a)
"
    )
}

fn composed_of(m: &MemorySources, text: &str) -> Composed {
    fixture(m, text, "w").composed
}

/// Whether a replay of the twice-replayed record refuses, diverges, or is otherwise not a clean pass.
fn forged_is_caught(name: &str, value: &str) -> bool {
    let m: &'static MemorySources = Box::leak(Box::new(MemorySources::new().with_package("relay", RELAY)));
    let (from, to) = (entry("v"), entry("w"));
    let t: &'static str = Box::leak(from.clone().into_boxed_str());
    let src = Source::new(m, "main.bench", t);
    let mut run = WorkbenchRun::start_source(&src, &composed_of(m, &from), RunOptions::default()).unwrap();
    run.run_until(ms(500));
    run.rebuild_now(&to, &composed_of(m, &to)).unwrap();
    run.run_until(s(2, 1));
    let replay = |rec: &wb_run::WorkbenchRecord| {
        replay_workbench_source(
            &src,
            &composed_of(m, &from),
            rec,
            RunOptions::default(),
            &|_: &str, text: &str| Ok(composed_of(m, text)),
        )
    };
    let mut rec = run.record();
    rec.inputs.push(Input::event(ms(1000), name, json(value)));
    let Ok(once) = replay(&rec) else {
        return true;
    };
    match replay(&once.run.record()) {
        Err(_) => true,
        Ok(r) => r.diverged.is_some(),
    }
}

#[test]
#[ignore = "workbench replay accepts a forged input for no part after a rebuild"]
fn red_probe_a_forged_input_for_no_part_after_a_rebuild_is_caught() {
    assert!(forged_is_caught("zz.poke", "{\"n\":1}"));
}

#[test]
#[ignore = "workbench replay accepts a forged input a wire feeds after a rebuild"]
fn red_probe_a_forged_input_a_wire_feeds_after_a_rebuild_is_caught() {
    assert!(forged_is_caught("b.notes", "{\"k\":1,\"label\":\"x\"}"));
}
