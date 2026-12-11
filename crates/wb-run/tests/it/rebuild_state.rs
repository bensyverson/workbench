//! What an edit taken in place does with the Program's state (leaf TLXWIk, Ben's ruling, option B of
//! the delivery decisions of 2026-12-07): the state record's type hash unchanged keeps the state and
//! the new build steps it from there; a type that changed runs `init` at the stamp. The choice is
//! the rebuild's mark in the record, so a replay that decides otherwise diverges. Also leaf zkfuhr: a
//! re-initialized Program still reads the value inputs it held.

use crate::common::{json, s};
use bench_check::MemorySources;
use wb_run::{Composed, Input, Run, RunOptions, Source, Taken, WorkbenchRun, replay_source};

/// An FM-shaped synth: a phase that wraps, the peak it reached, and a step count. `ratio` is what an
/// edit moves; `extra` is a state field when it is not empty.
fn synth(ratio: f64, extra: &str) -> String {
    format!(
        r#"bench 1
pub builder Synth {{ ratio: f64 = 1.0 }}
record State {{ phase: f64 = 0.0, peak: f64 = 0.0, steps: int = 0, {extra} }}
pub language Synth {{
  fn clock(p: Synth) -> Clock {{ return .tick(seconds: 0.25) }}
  fn init(p: Synth) -> State {{ return State() }}
  fn step(st: inout State, p: Synth) {{
    st.steps += 1
    st.phase += p.ratio * 0.3
    if st.phase > 1.0 {{
      st.phase -= 1.0
    }}
    st.peak = max(st.peak, st.phase)
  }}
}}
pub let s = Synth().ratio({ratio})
"#
    )
}

fn source(entry: &str) -> Source<'static> {
    let provider = Box::leak(Box::new(MemorySources::new()));
    Source::new(provider, "main.bench", Box::leak(entry.to_string().into_boxed_str()))
}

fn field(run: &Run, name: &str) -> f64 {
    run.state_json()
        .get(name)
        .and_then(wb_base::Value::as_f64)
        .unwrap_or_else(|| panic!("no {name} in {}", wb_base::canonical(&run.state_json())))
}

/// The synth played to 3/4 s (steps at 0, 1/4, 1/2 and 3/4).
fn playing() -> Run<'static> {
    let mut run = Run::start_source(&source(&synth(2.0, "")), "s", RunOptions::default()).expect("starts");
    run.run_until(s(3, 4)).expect("runs");
    assert_eq!(field(&run, "steps"), 4.0);
    assert!(field(&run, "peak") > field(&run, "phase"), "the peak is not the phase");
    run
}

fn replays(run: &Run, entry: &str, what: &str) {
    let r = replay_source(&source(entry), &run.record(), RunOptions::default()).expect(what);
    assert!(r.diverged.is_none(), "{what}: {:?}", r.diverged);
}

#[test]
fn a_ratio_edit_keeps_the_phase_and_the_peak_and_steps_from_there() {
    let mut run = playing();
    let (phase, peak) = (field(&run, "phase"), field(&run, "peak"));
    let last = run.hashes().last().expect("a step").hash.expect("hashed");
    run.rebuild_now(&synth(3.0, "")).expect("takes it");
    assert_eq!(run.revision(), 2);
    assert_eq!((field(&run, "phase"), field(&run, "peak")), (phase, peak));
    assert_eq!(field(&run, "steps"), 4.0, "init did not run again");
    // The mark in the record is the state the rebuild left in force: the one it kept.
    assert_eq!(run.rebuild_inits(), &[last]);
    // The new build steps the kept state: one more step, by the new ratio.
    run.run_until(s(1, 1)).expect("runs");
    assert_eq!(field(&run, "steps"), 5.0);
    let moved = (phase + 3.0 * 0.3) % 1.0;
    assert!(
        (field(&run, "phase") - moved).abs() < 1e-9,
        "{} vs {moved}",
        field(&run, "phase")
    );
    assert!(field(&run, "peak") >= peak);
    replays(&run, &synth(2.0, ""), "a kept state");
}

#[test]
fn a_new_state_field_runs_init_at_the_stamp() {
    let mut run = playing();
    let last = run.hashes().last().expect("a step").hash.expect("hashed");
    run.rebuild_now(&synth(2.0, "spare: int = 7")).expect("takes it");
    assert_eq!(field(&run, "steps"), 0.0, "init ran again");
    assert_eq!(field(&run, "phase"), 0.0);
    assert_eq!(field(&run, "spare"), 7.0);
    assert_ne!(run.rebuild_inits(), &[last]);
    run.run_until(s(1, 1)).expect("runs");
    assert_eq!(field(&run, "steps"), 1.0);
    replays(&run, &synth(2.0, ""), "a re-initialized state");
}

#[test]
fn the_type_decides_each_time_a_state_can_be_kept_then_lost_then_kept() {
    let mut run = playing();
    run.rebuild_now(&synth(3.0, "")).expect("kept");
    run.run_until(s(1, 1)).expect("runs");
    let steps = field(&run, "steps");
    run.rebuild_now(&synth(3.0, "spare: int = 0")).expect("lost");
    assert_eq!(field(&run, "steps"), 0.0);
    run.run_until(s(3, 2)).expect("runs");
    assert!(steps > 4.0 && field(&run, "steps") >= 1.0);
    // The same type again: kept, with what the last build made.
    let before = field(&run, "steps");
    run.rebuild_now(&synth(1.5, "spare: int = 0")).expect("kept again");
    assert_eq!(field(&run, "steps"), before);
    run.run_until(s(2, 1)).expect("runs");
    replays(&run, &synth(2.0, ""), "kept, lost, kept");
}

#[test]
fn a_rewind_across_the_rebuild_and_forward_again_makes_the_same_choice() {
    let mut run = playing();
    run.rebuild_now(&synth(3.0, "")).expect("kept");
    run.run_until(s(2, 1)).expect("runs");
    let (steps, phase, hashes) = (field(&run, "steps"), field(&run, "phase"), run.hashes().to_vec());
    run.rewind(s(1, 2), wb_run::Later::Keep).expect("rewinds");
    assert_eq!(run.revision(), 1);
    run.run_until(s(2, 1)).expect("runs");
    assert_eq!((field(&run, "steps"), field(&run, "phase")), (steps, phase));
    assert_eq!(run.hashes(), hashes.as_slice());
}

/// A held value input reaches the state of a Program that was re-initialized (leaf zkfuhr): a demand
/// Program steps again when its state is new and a value it holds was never read by it.
#[test]
fn a_reinitialized_demand_program_reads_the_value_it_holds() {
    let text = |extra: &str| {
        format!(
            r#"bench 1
pub builder V {{ x: int = 0 }}
record State {{ seen: f64 = 0.0, {extra} }}
pub language V {{
  fn clock(p: V) -> Clock {{ return .demand }}
  fn init(p: V) -> State {{ return State() }}
  fn step(st: inout State, p: V, lens: f64 = 1.5) {{
    st.seen = lens
  }}
}}
pub let v = V()
"#
        )
    };
    let mut run = Run::start_source(&source(&text("")), "v", RunOptions::default()).expect("starts");
    run.input(Input::value(s(1, 10), "lens", json("2.0"))).expect("logged");
    run.run_until(s(1, 1)).expect("runs");
    assert_eq!(field(&run, "seen"), 2.0);
    run.rebuild_now(&text("spare: int = 7")).expect("takes it");
    assert_eq!(field(&run, "spare"), 7.0, "init ran again");
    assert_eq!(field(&run, "seen"), 2.0, "and the held value reached the new state");
    replays(&run, &text(""), "a held value");
}

/// A package of one part: a tick Program that counts its steps by `by` and reads a lens value.
fn counter(by: i64) -> String {
    format!(
        r#"bench 1
export builder Ta {{ x: int = 0 }}
record SA {{ n: int = 0 }}
pub language Ta {{
  fn clock(p: Ta) -> Clock {{ return .tick(seconds: 0.25) }}
  fn init(p: Ta) -> SA {{ return SA() }}
  fn step(st: inout SA, p: Ta, lens: f64 = 1.5) {{ st.n += {by} }}
  fn text(st: SA, p: Ta) -> String {{ return "a" }}
}}
"#
    )
}

/// A package of one part that keeps the lens value it reads, with `extra` state fields.
fn keeper(extra: &str) -> String {
    format!(
        r#"bench 1
export builder Tb {{ x: int = 0 }}
record SB {{ seen: f64 = 0.0, {extra} }}
pub language Tb {{
  fn clock(p: Tb) -> Clock {{ return .tick(seconds: 0.25) }}
  fn init(p: Tb) -> SB {{ return SB() }}
  fn step(st: inout SB, p: Tb, lens: f64 = 1.5) {{ st.seen = lens }}
  fn text(st: SB, p: Tb) -> String {{ return "b" }}
}}
"#
    )
}

fn pair_sources(by: i64, extra: &str) -> MemorySources {
    MemorySources::new()
        .with_package("ta", &counter(by))
        .with_package("tb", &keeper(extra))
}

const PAIR: &str = "bench 1
use workbench { Workbench }
use ta { Ta }
use tb { Tb }
let a = Ta()
let b = Tb()
pub let w = Workbench()
  .part(a)
  .part(b)
  .show(a)
";

/// The pair's text with a marker that makes it another build, and its composed record.
fn pair_edit(marker: i64) -> (String, Composed) {
    let text = format!("{PAIR}// edit {marker}\n");
    let composed = crate::composed::fixture(&pair_sources(1, ""), &text, "w").composed;
    (text, composed)
}

#[test]
fn each_part_of_a_workbench_decides_by_its_own_state_type() {
    // The provider an edit's packages come from: part B's package grows a state field when the
    // switch is on, so one edit moves the type of one part's state only.
    struct Switch(std::cell::Cell<bool>);
    impl bench_check::SourceProvider for Switch {
        fn file(&self, _path: &str) -> Option<String> {
            None
        }
        fn package(&self, name: &str) -> Option<String> {
            match name {
                "ta" => Some(counter(1)),
                "tb" => Some(keeper(if self.0.get() { "spare: int = 7" } else { "" })),
                _ => None,
            }
        }
    }
    let switch: &'static Switch = Box::leak(Box::new(Switch(std::cell::Cell::new(false))));
    let text: &'static str = Box::leak(PAIR.to_string().into_boxed_str());
    let (_, composed) = pair_edit(0);
    let mut run = WorkbenchRun::start_source(
        &Source::new(switch, "main.bench", text),
        &composed,
        RunOptions::default(),
    )
    .unwrap_or_else(|e| panic!("{e:?}"));
    run.input(Input::value(s(1, 10), "b.lens", json("2.0")))
        .expect("logged");
    run.run_until(s(1, 2));
    let n = |run: &WorkbenchRun, p: &str, f: &str| {
        run.state_json(p)
            .and_then(|v| v.get(f).and_then(wb_base::Value::as_f64))
    };
    assert_eq!(n(&run, "a", "n"), Some(3.0), "A stepped at 0, 1/4 and 1/2");
    assert_eq!(n(&run, "b", "seen"), Some(2.0));
    let last = |run: &WorkbenchRun, p: &str| {
        run.part(p)
            .expect("a part")
            .hashes()
            .last()
            .expect("a step")
            .hash
            .expect("hashed")
    };
    let (a_hash, b_hash) = (last(&run, "a"), last(&run, "b"));
    // B's state grows a field: A keeps what it made, B starts again.
    switch.0.set(true);
    let (edit, composed) = pair_edit(1);
    assert_eq!(run.rebuild_now(&edit, &composed).expect("takes it"), Taken::InPlace);
    assert_eq!(
        run.part("a").expect("a part").rebuild_inits(),
        &[a_hash],
        "A kept its state"
    );
    assert_ne!(run.part("b").expect("a part").rebuild_inits(), &[b_hash], "B ran init");
    assert_eq!(n(&run, "a", "n"), Some(3.0), "A's steps are still counted");
    assert_eq!(n(&run, "b", "spare"), Some(7.0), "B has the new field");
    assert_eq!(n(&run, "b", "seen"), Some(0.0), "and its state is new");
    // The next tick: A steps what it kept; B reads the value it still holds (leaf zkfuhr).
    run.run_until(s(3, 4));
    assert_eq!(n(&run, "a", "n"), Some(4.0));
    assert_eq!(n(&run, "b", "seen"), Some(2.0), "B reads the value it holds");
}

/// The designed camera's parts are demand Programs. A demand Program's state is what `init` and its
/// inputs made of the build — a picked file among them — so an edit that leaves the state type
/// unchanged keeps it, as every clock's does (the reviewer's bug: the old re-init dropped what an
/// input had made), and the edited build steps it at the edit's stamp. The choice is in the record,
/// and a replay makes it again.
#[test]
fn a_demand_workbench_keeps_its_parts_state_on_an_edit_and_replays() {
    let mut run = crate::composed_rebuild::camera_run(RunOptions::default());
    run.input(Input::event(s(1, 1), "stage.tap", json(r#"{"x": 0.2}"#)))
        .expect("logged");
    run.run_until(s(2, 1));
    let design_before = run
        .part("design")
        .expect("a part")
        .hashes()
        .last()
        .expect("a step")
        .hash
        .expect("hashed");
    let edit = crate::composed_rebuild::camera_edit(50);
    assert_eq!(
        run.rebuild_now(&edit.text, &edit.composed).expect("takes it"),
        Taken::InPlace
    );
    // The design rebuilt (the radius is its) and kept the state its inputs made: the mark is the
    // state left in force, the one before the edit.
    assert_eq!(run.part("design").expect("a part").revision(), 2);
    assert_eq!(
        run.part("design").expect("a part").rebuild_inits(),
        &[design_before],
        "the design kept its state"
    );
    // The stage reads nothing the edit changed: no build and no mark (its state may move on the
    // wire: the design's step at the stamp sent its new camera, `tests/it/part_reads.rs`).
    assert_eq!(run.part("stage").expect("a part").revision(), 1);
    assert!(run.part("stage").expect("a part").rebuild_inits().is_empty());
    crate::composed_rebuild::replays_camera(&run, "a kept demand state");
}
