//! Probes from the review of 9ee6c4de (a composed run's rebuilds, timeline and display frames): edits that
//! change what a wire carries, a part's clock, across rewinds, on a ticking run and a display run.

use crate::composed::*;
use bench_check::MemorySources;
use wb_run::{
    Composed, Driver, Later, Pacing, RunOptions, Seconds, Source, Taken, WorkbenchRun, replay_workbench_source,
};

fn framer() -> String {
    RELAY.replace(
        "    return .demand\n",
        "    if p.rate < 0.0 {\n      return .frame\n    }\n    return .demand\n",
    )
}

fn sources() -> MemorySources {
    MemorySources::new().with_package("relay", &framer())
}

fn entry(label: &str, b_rate: &str, b_burst: i64, extra: &str) -> String {
    format!(
        "bench 1
use \"workbench\" {{ Workbench }}
use \"relay\" {{ Relay }}
let gain = param(1.0, in: 0.0...100.0)
let a = Relay().gain(gain).rate(0.25).burst(1)
let b = Relay().gain(gain).rate({b_rate}).burst({b_burst})
pub let w = Workbench()
  .part(a)
  .part(b)
  .wire(from: a.out.count, to: b.in.note)
  .rename(a.out.count.n, b.in.note.k)
  .set(b.in.note.label, \"{label}\")
  .wire(from: a.out.made, to: b.in.notes)
  .rename(a.out.made.n, b.in.notes.k)
  .set(b.in.notes.label, \"{label}\"){extra}
  .show(a)
"
    )
}

fn composed_of(text: &str) -> Composed {
    fixture(&sources(), text, "w").composed
}

fn run_of(text: &str, options: RunOptions<'static>) -> WorkbenchRun<'static> {
    let m: &'static MemorySources = Box::leak(Box::new(sources()));
    let t: &'static str = Box::leak(text.to_string().into_boxed_str());
    WorkbenchRun::start_source(&Source::new(m, "main.bench", t), &composed_of(text), options)
        .unwrap_or_else(|e| panic!("{e:?}"))
}

fn ms(n: i64) -> Seconds {
    s(n, 1000)
}

fn states(run: &WorkbenchRun) -> Vec<String> {
    run.part_names()
        .iter()
        .map(|p| wb_base::canonical(&run.state_json(p).expect("a state")))
        .collect()
}

fn hashes(run: &WorkbenchRun) -> Vec<(Seconds, Vec<(String, String)>)> {
    run.hashes()
        .iter()
        .map(|h| (h.t, h.parts.iter().map(|(p, x)| (p.clone(), wb_run::hex(x))).collect()))
        .collect()
}

fn replays(base: &str, run: &WorkbenchRun<'static>, what: &str) {
    let m: &'static MemorySources = Box::leak(Box::new(sources()));
    let t: &'static str = Box::leak(base.to_string().into_boxed_str());
    let r = replay_workbench_source(
        &Source::new(m, "main.bench", t),
        &composed_of(base),
        &run.record(),
        RunOptions {
            pacing: run.record().pacing,
            ..Default::default()
        },
        &|_: &str, text: &str| Ok(composed_of(text)),
    )
    .unwrap_or_else(|e| panic!("{what}: {e:?}"));
    assert!(r.diverged.is_none(), "{what}: {:?}", r.diverged);
    assert_eq!(states(&r.run), states(run), "{what}: the replay's end state");
}

fn options() -> RunOptions<'static> {
    RunOptions {
        checkpoint_every: ms(250),
        seed: 5,
        ..Default::default()
    }
}

/// An edit in place of `from` into `to` at 1.1 s of a run to 3 s: rewinds over it reach the same run.
fn edit_then_rewinds(from: &str, to: &str, what: &str) {
    let mut a = run_of(from, options());
    a.run_until(ms(1100));
    let composed = composed_of(to);
    assert_eq!(a.rebuild_now(to, &composed).expect("answers"), Taken::InPlace, "{what}");
    a.run_until(s(3, 1));
    let (h, st) = (hashes(&a), states(&a));
    replays(from, &a, what);
    for (back, later) in [
        (ms(1000), Later::Keep),
        (ms(1100), Later::Keep),
        (ms(1101), Later::Keep),
        (ms(500), Later::Drop),
    ] {
        let mut b = run_of(from, options());
        b.run_until(ms(1100));
        b.rebuild_now(to, &composed).expect("answers");
        b.run_until(s(3, 1));
        b.rewind(back, later);
        if later == Later::Keep {
            b.run_until(s(3, 1));
            assert_eq!(hashes(&b), h, "{what}: keep from {}", back.text());
            assert_eq!(states(&b), st, "{what}: keep from {}", back.text());
        } else {
            // A dropping rewind then the same edit and run reaches the same end as a run that took it there.
            replays(from, &b, &format!("{what}: dropped to {}", back.text()));
        }
        replays(from, &b, &format!("{what}: after rewind to {}", back.text()));
    }
}

#[test]
fn an_edit_of_what_a_wire_sets_rewinds_and_replays() {
    edit_then_rewinds(&entry("v", "0.25", 0, ""), &entry("w", "0.25", 0, ""), "label");
}

#[test]
fn an_edit_of_a_parts_clock_rewinds_and_replays() {
    edit_then_rewinds(&entry("v", "0.25", 0, ""), &entry("v", "0.125", 0, ""), "clock");
    edit_then_rewinds(&entry("v", "0.25", 0, ""), &entry("v", "0.0", 0, ""), "to demand");
}

#[test]
fn a_changed_label_reaches_the_consumer_as_a_fresh_run_would() {
    // A wire whose constant changed: after the edit, the consumer reads the new constant at the next
    // instant the producer steps, as a fresh run of the new text would at its first.
    let (from, to) = (entry("v", "0.25", 0, ""), entry("w", "0.25", 0, ""));
    let mut a = run_of(&from, options());
    a.run_until(ms(1100));
    a.rebuild_now(&to, &composed_of(&to)).expect("answers");
    a.run_until(s(3, 1));
    let seen = wb_base::canonical(a.state_json("b").expect("a state").get("seen").expect("seen"));
    assert!(seen.contains("\"w\""), "{seen}");
}

#[test]
fn an_edit_that_changes_the_overflow_policy_or_cap_is_not_a_new_run_and_replays() {
    let from = entry("v", "0.25", 0, "");
    let to = entry("v", "0.25", 0, "").replace(
        ".wire(from: a.out.made, to: b.in.notes)",
        ".wire(from: a.out.made, to: b.in.notes, overflow: .keepLast)",
    );
    edit_then_rewinds(&from, &to, "overflow");
}

#[test]
fn a_display_run_takes_an_edit_and_rewinds_over_it() {
    let from = entry("v", "-1.0", 0, "");
    let to = entry("w", "-1.0", 1, "");
    let opts = RunOptions {
        pacing: Pacing::Display,
        ..options()
    };
    let mut a = run_of(&from, opts);
    let mut d = Driver::new();
    for k in 0..40 {
        d.frame(&mut a, 1.0 / 60.0).expect("frame");
        if k == 20 {
            let composed = composed_of(&to);
            assert_eq!(a.rebuild_now(&to, &composed).expect("answers"), Taken::InPlace);
        }
    }
    replays(&from, &a, "display with an edit");
    let (h, st) = (hashes(&a), states(&a));
    let end = a.t();
    let frames = a.log().iter().filter(|i| i.kind == wb_run::InputKind::Frame).count();
    for back in [ms(100), ms(340), ms(341), ms(342), ms(500)] {
        a.rewind(back, Later::Keep);
        replays(&from, &a, &format!("display keep rewind to {}", back.text()));
        a.run_until(end);
        assert_eq!(hashes(&a), h, "back to {}", back.text());
        assert_eq!(states(&a), st, "back to {}", back.text());
        assert_eq!(
            a.log().iter().filter(|i| i.kind == wb_run::InputKind::Frame).count(),
            frames,
            "frames are logged once, on the grid"
        );
    }
    // A dropping rewind and the driver on.
    a.rewind(ms(341), Later::Drop);
    for _ in 0..20 {
        d.frame(&mut a, 1.0 / 60.0).expect("frame");
    }
    replays(&from, &a, "display drop then driver");
}

/// A producer whose output never changes, ticking: what a wire's forgetting what it sent is for.
const HOLD: &str = r#"bench 1

export record Count { n: int }

export builder Hold {
  rate: f64 = 0.25,
}

record State {
  out count: Count,
  steps: int = 0,
}

pub language Hold {
  fn clock(p: Hold) -> Clock {
    return .tick(seconds: p.rate)
  }

  fn init(p: Hold) -> State {
    return State(count: Count(n: 7))
  }

  fn step(st: inout State, p: Hold) {
    st.steps += 1
  }

  fn text(st: State, p: Hold) -> String {
    return "{st.steps}"
  }
}
"#;

fn hold_entry(label: &str) -> String {
    format!(
        "bench 1
use \"workbench\" {{ Workbench }}
use \"relay\" {{ Relay }}
use \"hold\" {{ Hold }}
let gain = param(1.0, in: 0.0...100.0)
let a = Hold()
let b = Relay().gain(gain).rate(0.25)
pub let w = Workbench()
  .part(a)
  .part(b)
  .wire(from: a.out.count, to: b.in.note)
  .rename(a.out.count.n, b.in.note.k)
  .set(b.in.note.label, \"{label}\")
  .show(a)
"
    )
}

fn hold_sources() -> MemorySources {
    MemorySources::new()
        .with_package("relay", &framer())
        .with_package("hold", HOLD)
}

#[test]
fn a_wire_whose_constant_changed_sends_the_unchanged_value_again() {
    let (from, to) = (hold_entry("v"), hold_entry("w"));
    let compose = |t: &str| fixture(&hold_sources(), t, "w").composed;
    let m: &'static MemorySources = Box::leak(Box::new(hold_sources()));
    let first: &'static str = Box::leak(from.clone().into_boxed_str());
    let mut run = WorkbenchRun::start_source(&Source::new(m, "main.bench", first), &compose(&from), options())
        .unwrap_or_else(|e| panic!("{e:?}"));
    run.run_until(ms(1100));
    let label =
        |run: &WorkbenchRun| wb_base::canonical(run.state_json("b").expect("a state").get("seen").expect("seen"));
    assert_eq!(label(&run), r#"{"k":7,"label":"v"}"#);
    assert_eq!(run.rebuild_now(&to, &compose(&to)).expect("answers"), Taken::InPlace);
    run.run_until(s(3, 1));
    assert_eq!(
        label(&run),
        r#"{"k":7,"label":"w"}"#,
        "the producer stepped on, its output unchanged"
    );
    // And a rewind over the edit and back reaches the same.
    let end = states(&run);
    run.rewind(ms(1000), Later::Keep);
    run.run_until(s(3, 1));
    assert_eq!(states(&run), end);
}

#[test]
fn a_rebuild_stamped_before_t_but_after_the_last_instant_lands_and_replays() {
    use crate::composed_rebuild::*;
    let mut run = camera_run(RunOptions::default());
    run.input(wb_run::Input::event(ms(500), "stage.tap", json(r#"{"x": 0.2}"#)))
        .expect("logged");
    run.run_until(s(2, 1));
    let edit = camera_edit(50);
    assert_eq!(
        run.rebuild_at(s(1, 1), &edit.text, &edit.composed).expect("takes"),
        Taken::InPlace
    );
    run.run_until(s(3, 1));
    assert_eq!(run.part("design").expect("a part").revision(), 2);
    replays_camera(&run, "a rebuild before T");
    let end = states(&run);
    run.rewind(ms(700), Later::Keep);
    run.run_until(s(3, 1));
    assert_eq!(states(&run), end);
    replays_camera(&run, "after the rewind");
}

#[test]
fn a_rebuild_logged_inside_a_later_history_replays_and_plays_the_history() {
    let from = entry("v", "0.25", 0, "");
    let to = entry("w", "0.25", 0, "");
    let build = |rewind: bool| {
        let mut run = run_of(&from, options());
        run.input(wb_run::Input::event(ms(700), "a.poke", json(r#"{"n": 1}"#)))
            .expect("logged");
        run.input(wb_run::Input::event(ms(1200), "a.poke", json(r#"{"n": 2}"#)))
            .expect("logged");
        run.input(wb_run::Input::event(ms(2000), "a.poke", json(r#"{"n": 3}"#)))
            .expect("logged");
        run.run_until(s(3, 1));
        if rewind {
            run.rewind(ms(1000), Later::Keep);
            run.rebuild_at(ms(1500), &to, &composed_of(&to)).expect("takes");
            run.run_until(s(3, 1));
        }
        run
    };
    let kept = build(true);
    replays(&from, &kept, "a rebuild inside a later history");
    // The same run made straight: the rebuild logged ahead of time, nothing rewound.
    let mut straight = run_of(&from, options());
    straight
        .input(wb_run::Input::event(ms(700), "a.poke", json(r#"{"n": 1}"#)))
        .expect("logged");
    straight.rebuild_at(ms(1500), &to, &composed_of(&to)).expect("takes");
    straight
        .input(wb_run::Input::event(ms(1200), "a.poke", json(r#"{"n": 2}"#)))
        .expect("logged");
    straight
        .input(wb_run::Input::event(ms(2000), "a.poke", json(r#"{"n": 3}"#)))
        .expect("logged");
    straight.run_until(s(3, 1));
    assert_eq!(hashes(&kept), hashes(&straight));
    assert_eq!(states(&kept), states(&straight));
}

#[test]
#[ignore = "xmwtPq: replay checks an input against the first build, not the one a rebuild gave"]
fn red_probe_a_single_programs_slider_in_a_range_an_edit_widened_replays() {
    let text = |hi: i64| {
        format!(
            "bench 1
pub builder B {{ g: Param<f64> }}
record State {{ n: f64 = 0.0 }}
pub language B {{
  fn clock(p: B) -> Clock {{ return .tick(seconds: 0.25) }}
  fn init(p: B) -> State {{ return State() }}
  fn step(st: inout State, p: B) {{ st.n += p.g.value }}
}}
let g = param(1.0, in: 0.0...{hi}.0)
pub let b = B().g(g)
"
        )
    };
    let provider: &'static MemorySources = Box::leak(Box::new(MemorySources::new()));
    let first: &'static str = Box::leak(text(100).into_boxed_str());
    let src = Source::new(provider, "main.bench", first);
    let mut run = wb_run::Run::start_source(&src, "b", RunOptions::default()).expect("starts");
    run.run_until(ms(500)).expect("runs");
    run.rebuild_now(&text(200)).expect("takes it");
    let t = run.t().plus(ms(100)).expect("a stamp");
    run.input(wb_run::Input::param(t, "g", json("150.0")))
        .expect("reads under the new build");
    run.run_until(s(2, 1)).expect("runs");
    let r = wb_run::replay_source(&src, &run.record(), RunOptions::default()).expect("replays");
    assert!(r.diverged.is_none(), "{:?}", r.diverged);
}

#[test]
#[ignore = "xmwtPq: replay checks an input against the first build, not the one a rebuild gave"]
fn red_probe_a_slider_set_in_the_widened_range_an_edit_gave_replays() {
    let from = entry("v", "0.25", 0, "");
    let to = from.replace("0.0...100.0", "0.0...200.0");
    let mut run = run_of(&from, options());
    run.run_until(ms(500));
    assert_eq!(
        run.rebuild_now(&to, &composed_of(&to)).expect("answers"),
        Taken::InPlace
    );
    let t = run.t().plus(ms(100)).expect("a stamp");
    run.input(wb_run::Input::param(t, "gain", json("150.0")))
        .expect("the build in force reads it");
    run.run_until(s(2, 1));
    replays(&from, &run, "a widened slider");
    let end = states(&run);
    run.rewind(ms(300), Later::Keep);
    run.run_until(s(2, 1));
    assert_eq!(states(&run), end, "a keeping rewind over the edit");
}
