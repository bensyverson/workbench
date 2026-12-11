//! The composed run (`WorkbenchRun`, leaf `8PaaPx`): a workbench's parts on one time, the instant at 0
//! (`[wb.instant-zero]`), wire order (`[wb.order]`), what crosses a wire (renames, sets, frame
//! conversions, `[wb.name-on-arrival]`), `delay`, overflow, param wires (`[wb.param-wire]`), the log
//! (`[wb.log]`), a hash per part per instant, and replay. Over the designed camera, the survey and the
//! `relay` test package (`tests/composed/mod.rs`).

use crate::composed;
use composed::*;
use wb_base::Value;
use wb_run::{EngineKind, Input, Later, Run, RunOptions, WorkbenchRecord, WorkbenchRun, replay_workbench};

fn start<'a>(f: &'a Fixture) -> WorkbenchRun<'a> {
    WorkbenchRun::start(&f.ck, &f.composed, RunOptions::default()).unwrap_or_else(|e| panic!("{e:?}"))
}

fn num(v: &Value, path: &[&str]) -> f64 {
    let mut at = v;
    for k in path {
        at = at
            .get(k)
            .unwrap_or_else(|| panic!("no `{k}` in {}", wb_base::canonical(v)));
    }
    at.as_f64()
        .unwrap_or_else(|| panic!("not a number at {path:?}: {}", wb_base::canonical(v)))
}

fn parts_at(run: &WorkbenchRun, t: wb_run::Seconds) -> Vec<String> {
    run.hashes()
        .iter()
        .find(|h| h.t == t)
        .map(|h| h.parts.iter().map(|(p, _)| p.clone()).collect())
        .unwrap_or_default()
}

// ---- [wb.instant-zero] and [wb.order] ----

#[test]
fn the_instant_at_zero_steps_every_part_once_in_wire_order() {
    let f = camera();
    let mut run = start(&f);
    run.run_until(s(1, 2));
    assert_eq!(
        run.hashes().len(),
        1,
        "a `.none` workbench has only the instant at 0 before any input"
    );
    assert_eq!(run.hashes()[0].t, s(0, 1));
    assert_eq!(parts_at(&run, s(0, 1)), ["design", "stage"]);
    assert_eq!(run.next_instant(), None);
}

#[test]
fn one_program_run_alone_keeps_no_instant_at_zero() {
    let f = camera();
    let mut run = Run::start(&f.ck, "stage", RunOptions::default()).expect("starts");
    assert_eq!(run.next_instant(), None);
    run.run_until(s(1, 1)).expect("runs");
    assert!(run.hashes().is_empty());
}

#[test]
fn the_scene_reads_the_lens_camera_at_zero_converted_mm_to_m() {
    // Criterion y8e. The lens is focused at its object distance, 1500 mm ahead; the scene's lens
    // input is meters deep, so it reads 1.5 (x0.001 along the edge). Its focal length is the lens's
    // own (120 mm from the surfaces), not the scene's default (70): the value crossed the wire at 0.
    let f = camera();
    let mut run = start(&f);
    run.run_until(s(0, 1));
    assert_eq!(parts_at(&run, s(0, 1)), ["design", "stage"]);
    let stage = run.state_json("stage").expect("a state");
    assert_eq!(num(&stage, &["lens", "focus"]), 1.5);
    assert!(
        (num(&stage, &["lens", "focal"]) - 120.0).abs() < 1e-9,
        "{}",
        wb_base::canonical(&stage)
    );
    // A slider moved at 0 is in force at the instant at 0.
    let mut run = start(&f);
    run.input(Input::param(s(0, 1), "objdist", json("2000")))
        .expect("logged");
    run.run_until(s(0, 1));
    let stage = run.state_json("stage").expect("a state");
    assert_eq!(num(&stage, &["lens", "focus"]), 2.0);
}

// ---- delay, renames and conversions back ----

#[test]
fn a_tap_sends_a_delayed_renamed_converted_request_back_a_millisecond_later() {
    // A tap at x 0.2 picks the shape at x -0.3, 0.95 m deep. The request crosses the delayed wire
    // renamed (`distance` to `to`) and converted (meters deep to mm ahead, x1000); the lens steps a
    // millisecond after the tap, and its new camera reaches the scene in the same instant.
    let f = camera();
    let mut run = start(&f);
    run.input(Input::event(s(1, 1), "stage.tap", json(r#"{"x": 0.2}"#)))
        .expect("logged");
    run.run_until(s(2, 1));
    assert_eq!(parts_at(&run, s(1, 1)), ["stage"], "the tap steps the scene alone");
    assert_eq!(parts_at(&run, s(1001, 1000)), ["design", "stage"]);
    let design = run.state_json("design").expect("a state");
    assert!((num(&design, &["camera", "focus"]) - 950.0).abs() < 1e-9);
    assert_eq!(design.get("requested"), Some(&Value::Bool(true)));
    let stage = run.state_json("stage").expect("a state");
    assert!((num(&stage, &["lens", "focus"]) - 0.95).abs() < 1e-12);
}

// ---- [wb.log] ----

#[test]
fn the_log_addresses_part_inputs_and_sliders() {
    let f = camera();
    let mut run = start(&f);
    let refused = |run: &mut WorkbenchRun, i: Input| run.input(i).expect_err("refused").code;
    assert_eq!(
        refused(&mut run, Input::event(s(1, 1), "nosuch.tap", json("{}"))),
        "N009"
    );
    assert_eq!(refused(&mut run, Input::event(s(1, 1), "tap", json("{}"))), "N009");
    // A wired input takes its wire's records only.
    assert_eq!(
        refused(&mut run, Input::event(s(1, 1), "design.focusAt", json(r#"{"to": 3}"#))),
        "N011"
    );
    assert_eq!(
        refused(&mut run, Input::value(s(1, 1), "stage.lens", json("{}"))),
        "N011"
    );
    assert_eq!(refused(&mut run, Input::param(s(1, 1), "nosuch", json("1"))), "N011");
    // The part's own checks: no such input, a value that does not read, a param out of range.
    assert_eq!(
        refused(&mut run, Input::event(s(1, 1), "stage.nosuch", json("{}"))),
        "N011"
    );
    assert_eq!(
        refused(&mut run, Input::event(s(1, 1), "stage.tap", json(r#"{"y": 1}"#))),
        "N012"
    );
    assert_eq!(refused(&mut run, Input::param(s(1, 1), "objdist", json("5"))), "N008");
    run.run_until(s(1, 1));
    assert_eq!(
        refused(&mut run, Input::event(s(0, 1), "stage.tap", json(r#"{"x": 1}"#))),
        "N021"
    );
    assert!(run.log().is_empty(), "nothing refused is logged");
}

// ---- the survey: a port per declared name, Event wires, a rename ----

#[test]
fn the_survey_takes_a_sample_and_the_tally_counts_its_points() {
    let f = survey();
    let mut run = start(&f);
    for i in survey_inputs() {
        run.input(i).expect("logged");
    }
    run.run_until(s(2, 1));
    let log = run.state_json("log").expect("a state");
    // The sample at (30, 40), worth 5, arrives as a mark of 5 points (the rename `worth` to `points`).
    // `left` crosses a value wire, so the tally reads the site's 4 once the sample is gone.
    assert_eq!(num(&log, &["count"]), 1.0, "{}", wb_base::canonical(&log));
    assert_eq!(num(&log, &["points"]), 5.0);
    assert_eq!(num(&log, &["left"]), 4.0);
    // The site read the rover's position through its probe `scout`: the rover stands where it drove.
    let scout = run.state_json("scout").expect("a state");
    assert!((num(&scout, &["at", "x"]) - 38.0).abs() < 1e-9 && (num(&scout, &["at", "y"]) - 41.0).abs() < 1e-9);
    assert!(run.text("log").expect("text").contains("found"));
    // The rover and the site tick at 0.05 s; the tally steps when a mark or `left` arrives.
    assert_eq!(parts_at(&run, s(0, 1)), ["scout", "ground", "log"]);
    assert_eq!(parts_at(&run, s(1, 20)), ["scout", "ground"]);
}

// ---- replay (criterion zzL) ----

fn golden(name: &str, text: &str) {
    let path = format!("{}/tests/golden/{name}.txt", env!("CARGO_MANIFEST_DIR"));
    if std::env::var("WB_WRITE_GOLDEN").is_ok() {
        std::fs::write(&path, text).expect("write the golden");
    }
    let want = std::fs::read_to_string(&path).unwrap_or_else(|_| panic!("no golden at {path}"));
    assert_eq!(text, want, "the scenario `{name}` is not its golden");
}

#[test]
fn a_seeded_camera_run_replays_with_its_golden_hashes() {
    let text = camera_text();
    assert!(text.ends_with("replay: same hashes\n"), "{text}");
    golden("workbench-camera", &text);
}

#[test]
fn a_seeded_survey_run_replays_with_its_golden_hashes() {
    let text = survey_text();
    assert!(text.ends_with("replay: same hashes\n"), "{text}");
    golden("workbench-survey", &text);
}

#[test]
fn the_ir_engine_gives_the_tree_engine_hashes() {
    assert_eq!(
        scenario_text(&camera(), &camera_inputs(), s(3, 1), EngineKind::Ir),
        camera_text()
    );
    assert_eq!(
        scenario_text(&survey(), &survey_inputs(), s(2, 1), EngineKind::Ir),
        survey_text()
    );
}

/// Every part of a composed run lowers on the IR (a part's `let` is not `pub`), so the run is not
/// the tree engine under another name.
#[test]
fn each_part_runs_on_the_ir_interpreter() {
    for f in [camera(), survey()] {
        let options = RunOptions {
            engine: EngineKind::Ir,
            ..Default::default()
        };
        let run = WorkbenchRun::start(&f.ck, &f.composed, options).expect("starts");
        for p in run.part_names() {
            let used = run.part(p).expect("a part").engine();
            assert_eq!(used.used, EngineKind::Ir, "part `{p}`: {:?}", used.reason);
        }
    }
}

#[test]
fn a_run_is_the_same_however_it_is_chunked() {
    let f = survey();
    let mut whole = start(&f);
    for i in survey_inputs() {
        whole.input(i).expect("logged");
    }
    whole.run_until(s(2, 1));
    // Each input logged just before its stamp, the run moved a twentieth of a second at a time.
    let mut chunked = start(&f);
    let mut inputs = survey_inputs().into_iter().peekable();
    for k in 0..=40 {
        let t = s(k, 20);
        while inputs.peek().is_some_and(|i| i.t <= t) {
            chunked.input(inputs.next().expect("an input")).expect("logged");
        }
        chunked.run_until(t);
    }
    assert_eq!(chunked.hashes(), whole.hashes());
    assert_eq!(chunked.record(), whole.record());
}

#[test]
fn a_replay_finds_a_changed_hash_and_the_record_reads_back() {
    let f = camera();
    let mut run = start(&f);
    for i in camera_inputs() {
        run.input(i).expect("logged");
    }
    run.run_until(s(3, 1));
    let record = run.record();
    let back = WorkbenchRecord::from_json(&record.to_json()).expect("reads back");
    assert_eq!(back, record);
    let mut changed = record.clone();
    changed.instants[1].parts[0].1.as_mut().expect("hashed")[0] ^= 1;
    let r = replay_workbench(&f.ck, &f.composed, &changed, RunOptions::default()).expect("replays");
    assert_eq!(r.diverged.expect("diverged").code, "N005");
}

// ---- what crosses a wire: relay parts ----

#[test]
fn an_event_wire_renames_and_sets_each_record() {
    let f = relay(
        "let a = Relay().gain(gain).burst(2)\nlet b = Relay().gain(gain)",
        &["a", "b"],
        "  .wire(from: a.out.made, to: b.in.notes)\n  .rename(a.out.made.n, b.in.notes.k)\n  .set(b.in.notes.label, \"x\")",
    );
    let mut run = start(&f);
    run.input(Input::event(s(1, 1), "a.poke", json(r#"{"n": 1}"#)))
        .expect("logged");
    run.run_until(s(1, 1));
    let b = run.state_json("b").expect("a state");
    // a steps at 0 and at 1 (two counts each: 10, 11, then 20, 21); b takes them in the same instants.
    assert_eq!(wb_base::canonical(b.get("got").expect("got")), "[10,11,20,21]");
    assert_eq!(
        wb_base::canonical(b.get("labels").expect("labels")),
        r#"["x","x","x","x"]"#
    );
}

#[test]
fn a_value_wire_renames_and_sets_and_sends_only_a_change() {
    let f = relay(
        "let a = Relay().gain(gain)\nlet b = Relay().gain(gain)",
        &["a", "b"],
        "  .wire(from: a.out.count, to: b.in.note)\n  .rename(a.out.count.n, b.in.note.k)\n  .set(b.in.note.label, \"v\")",
    );
    let mut run = start(&f);
    run.input(Input::event(s(1, 1), "a.poke", json(r#"{"n": 1}"#)))
        .expect("logged");
    run.run_until(s(2, 1));
    let b = run.state_json("b").expect("a state");
    assert_eq!(
        wb_base::canonical(b.get("seen").expect("seen")),
        r#"{"k":2,"label":"v"}"#
    );
    // b steps when a's count changes: at 0 and at 1, never alone.
    assert_eq!(num(&b, &["steps"]), 2.0);
}

#[test]
fn a_name_the_consumer_did_not_declare_is_refused_on_arrival() {
    let f = relay(
        "let a = Relay().gain(gain).tag(left).tag(right)\nlet b = Relay().gain(gain).tag(left)",
        &["a", "b"],
        "  .wire(from: a.out.sent, to: b.in.hits)",
    );
    let mut run = start(&f);
    run.input(Input::event(s(1, 1), "a.poke", json(r#"{"n": 7}"#)))
        .expect("logged");
    run.run_until(s(1, 1));
    let b = run.state_json("b").expect("a state");
    assert_eq!(wb_base::canonical(b.get("tags").expect("tags")), r#"["left"]"#);
    let notes = run.notes();
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert_eq!(notes[0].code, "N012");
    assert!(
        notes[0].message.contains("a.out.sent -> b.in.hits"),
        "{}",
        notes[0].message
    );
    assert!(notes[0].message.contains("right"), "{}", notes[0].message);
}

fn overflow(policy: &str) -> String {
    let f = relay(
        "let a = Relay().gain(gain).rate(0.1).burst(4)\nlet b = Relay().gain(gain).rate(0.3)",
        &["a", "b"],
        &format!(
            "  .wire(from: a.out.made, to: b.in.notes, overflow: .{policy})\n  .rename(a.out.made.n, b.in.notes.k)\n  .set(b.in.notes.label, \"o\")"
        ),
    );
    let mut run = start(&f);
    run.run_until(s(6, 10));
    let b = run.state_json("b").expect("a state");
    assert_eq!(
        run.overflowed(0),
        16,
        "twelve records for a step that takes four, twice"
    );
    wb_base::canonical(b.get("got").expect("got"))
}

#[test]
fn an_overflowing_wire_keeps_the_newest_with_keep_last() {
    // b takes 10..13 at 0; a sends twelve by 0.3 (20..23, 30..33, 40..43) and twelve more by 0.6:
    // each time the newest four stay.
    assert_eq!(overflow("keepLast"), "[10,11,12,13,40,41,42,43,70,71,72,73]");
}

#[test]
fn an_overflowing_wire_keeps_the_first_with_keep_first() {
    // The first four stay and the rest are dropped, so nothing sent by 0.3 waits past it (with no
    // policy, 30..33 would come next).
    assert_eq!(overflow("keepFirst"), "[10,11,12,13,20,21,22,23,50,51,52,53]");
}

#[test]
fn a_param_wire_sets_the_slider_between_instants() {
    let f = relay(
        "let g2 = param(3.0, in: 0.0...10.0)\nlet a = Relay().gain(g2)\nlet b = Relay().gain(gain)",
        &["a", "b"],
        "  .wire(from: a.out.level, to: gain)",
    );
    let mut run = start(&f);
    run.run_until(s(1, 1));
    // a's level after its step at 0 is 1 x 3; the slider takes it a millisecond later, where b, which
    // reads it, steps again (a param change wakes a demand part).
    assert_eq!(run.param_value("b", "gain"), Some(3.0));
    assert_eq!(parts_at(&run, s(1, 1000)), ["b"]);
    let b = run.state_json("b").expect("a state");
    assert_eq!(num(&b, &["level"]), 6.0);
    // A slider a wire feeds takes no input from the log.
    assert_eq!(
        run.input(Input::param(s(2, 1), "gain", json("2")))
            .expect_err("refused")
            .code,
        "N011"
    );
}

// ---- a wire's deliveries across a rewind ----

/// The relay parts of `a_rewind_makes_a_wire_deliver_its_records_once` played from the start to 10 s
/// with a poke each second, then rewound to `to` and run on: what the record and the consumer's
/// records end as, or `""` when the rewound run ends as it must.
fn wire_rewind(lets: &str, wire: &str, to: wb_run::Seconds, later: Later) -> String {
    let f = relay(lets, &["a", "b"], wire);
    let run = |pokes: &[i64], rewind: bool| {
        let mut run = start(&f);
        for k in pokes {
            run.input(Input::event(s(*k, 1), "a.poke", json(r#"{"n": 1}"#)))
                .expect("logged");
        }
        run.run_until(s(10, 1));
        if rewind {
            run.rewind(to, later);
            run.run_until(s(10, 1));
        }
        let got = run
            .state_json("b")
            .expect("a state")
            .get("got")
            .cloned()
            .unwrap_or(Value::Null);
        (run.record(), got)
    };
    // What it must end as: a keeping rewind replays the same log, so the run ends as it did; a
    // dropping one loses the inputs stamped after `to`, so it ends as a run that never had them.
    let (want_record, want_got) = match later {
        Later::Keep => run(&(1..8).collect::<Vec<_>>(), true),
        Later::Drop => run(&(1..8).filter(|k| s(*k, 1) <= to).collect::<Vec<_>>(), false),
    };
    let (record, got) = run(&(1..8).collect::<Vec<_>>(), true);
    let mut out = Vec::new();
    if record != want_record {
        let at = want_record
            .instants
            .iter()
            .zip(record.instants.iter())
            .position(|(x, y)| x != y)
            .map_or_else(
                || format!("{} instants", want_record.instants.len()),
                |i| format!("instants[{i}] at {}", want_record.instants[i].t.text()),
            );
        out.push(format!("the record differs at {at}"));
    }
    if got != want_got {
        out.push(format!(
            "b's records ended {}, not {}",
            wb_base::canonical(&got),
            wb_base::canonical(&want_got)
        ));
    }
    out.join("; ")
}

/// A composed run rewound to any time runs on to the same record, whatever the wire's overflow
/// policy: a record handed to a consumer must not stand in its log behind the instant it was taken,
/// or the part's own rewind keeps it and the composed run delivers it a second time (leaf `rSJfiP`).
#[test]
fn a_rewind_makes_a_wire_deliver_its_records_once() {
    let ticky =
        "let a = Relay().gain(gain).rate(0.25).burst(3).tag(left)\nlet b = Relay().gain(gain).rate(0.7).tag(left)";
    let calm = "let a = Relay().gain(gain).rate(1.0).burst(1)\nlet b = Relay().gain(gain).rate(0.3)";
    let renames = ".rename(a.out.made.n, b.in.notes.k)\n  .set(b.in.notes.label, \"o\")";
    let cases = [
        (
            ticky,
            format!("  .wire(from: a.out.made, to: b.in.notes, overflow: .keepLast)\n  {renames}"),
            "keepLast",
        ),
        (
            ticky,
            format!("  .wire(from: a.out.made, to: b.in.notes, overflow: .keepFirst)\n  {renames}"),
            "keepFirst",
        ),
        (calm, format!("  .wire(from: a.out.made, to: b.in.notes)\n  {renames}"), "no policy"),
        // A value wire shows no difference: what waits is the last value, so the record arriving twice
        // reads the same. It is here as what must keep working.
        (
            "let a = Relay().gain(gain).rate(0.25)\nlet b = Relay().gain(gain).rate(0.7)",
            "  .wire(from: a.out.count, to: b.in.note)\n  .rename(a.out.count.n, b.in.note.k)\n  .set(b.in.note.label, \"v\")"
                .to_string(),
            "a value wire",
        ),
        (
            "let a = Relay().gain(gain).rate(0.25)\nlet b = Relay().gain(gain)",
            "  .wire(from: a.out.count, to: b.in.note)\n  .rename(a.out.count.n, b.in.note.k)\n  .set(b.in.note.label, \"v\")"
                .to_string(),
            "a value wire into a demand part",
        ),
    ];
    for (lets, wire, name) in cases {
        for to in [s(1, 1), s(7, 5), s(5, 2), s(14, 5), s(13, 2), s(9, 1), s(7, 1)] {
            for later in [Later::Keep, Later::Drop] {
                assert_eq!(
                    wire_rewind(lets, &wire, to, later),
                    "",
                    "the `{name}` wire, rewound to {}",
                    to.text()
                );
            }
        }
    }
}

// ---- the clock ----

#[test]
fn a_display_workbench_runs_headless_and_a_display_driven_run_starts() {
    // The survey's clock is `.display`: headless, its ticking parts step on their own grid.
    let f = survey();
    let mut run = start(&f);
    run.run_until(s(1, 10));
    assert_eq!(
        run.hashes().iter().map(|h| h.t).collect::<Vec<_>>(),
        [s(0, 1), s(1, 20), s(1, 10)]
    );
    let options = RunOptions {
        pacing: wb_run::Pacing::Display,
        ..Default::default()
    };
    // A display-driven run is built (leaf `3lr1aW`; tests/it/composed_display.rs): its ticking parts
    // keep their grid, and it takes frames.
    let mut run = WorkbenchRun::start(&f.ck, &f.composed, options).expect("starts");
    run.run_until(s(1, 10));
    assert_eq!(run.record().pacing, wb_run::Pacing::Display);
    assert_eq!(
        run.hashes().iter().map(|h| h.t).collect::<Vec<_>>().first(),
        Some(&s(0, 1))
    );
}
