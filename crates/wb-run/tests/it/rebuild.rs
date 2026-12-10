//! Rebuilds (the retired JS run module's "Rebuilds land between instants", "Text edits on the timeline"): a rebuild
//! input carries the new entry text and is logged like any input; a rebuild that fails changes
//! nothing; a param that build-time code reads rebuilds; a rewind across a rebuild is consistent.

use crate::common;
use bench_check::MemorySources;
use common::{json, s};
use wb_run::{Input, InputKind, Later, Run, RunOptions, Seconds, Source, replay, replay_source};

/// A Program with a union event input, a param `boost` that build-time code (`base`) reads and one
/// (`gain`) only a hook reads. `mult` and `range` make the text differ.
pub(crate) fn text(clock: &str, mult: i64, range: &str) -> String {
    format!(
        r#"bench 1
union Edit {{ add(n: int), reset }}
let boost = param(10, in: {range})
let gain = param(1, in: 0...9)
let base: int = boost.value * 3
pub builder B {{ x: int = 0 }}
record State {{ total: int = 0, steps: int = 0, now: f64 = 0.0 }}
pub language B {{
  fn clock(p: B) -> Clock {{ return {clock} }}
  fn init(p: B) -> State {{ return State(total: base) }}
  fn step(st: inout State, p: B, edits: [Edit max 2], t: Time) {{
    st.steps += 1
    st.now = t.now
    st.total += gain.value
    for e in edits {{
      match e {{
        .add(n) => {{ st.total += n * {mult} }}
        .reset => {{ st.total = 0 }}
      }}
    }}
  }}
}}
pub let b = B()
"#
    )
}

pub(crate) const TICK: &str = ".tick(seconds: 0.25)";

fn t1() -> String {
    text(TICK, 1, "0...100")
}

pub(crate) fn source(entry: &str) -> Source<'static> {
    let provider = Box::leak(Box::new(MemorySources::new()));
    Source::new(provider, "main.bench", Box::leak(entry.to_string().into_boxed_str()))
}

pub(crate) fn start(src: &Source<'static>, every: Seconds) -> Run<'static> {
    let options = RunOptions {
        checkpoint_every: every,
        ..RunOptions::default()
    };
    Run::start_source(src, "b", options).unwrap()
}

fn add(t: Seconds, n: i64) -> Input {
    Input::event(t, "add", json(&format!(r#"{{"n": {n}}}"#)))
}

fn state(run: &Run) -> String {
    wb_base::canonical(&run.state_json())
}

fn th(run: &Run) -> Vec<(Seconds, [u8; 32])> {
    run.hashes()
        .iter()
        .map(|h| (h.t, h.hash.expect("hashed every step")))
        .collect()
}

/// An add of 2 at 1/2 and one of 3 at 3/2, run to 2, with `edit` logged first (a rebuild or none).
fn played(entry: &str, edit: Option<Input>) -> Run<'static> {
    let src = source(entry);
    let mut run = start(&src, s(1, 2));
    run.input(add(s(1, 2), 2)).unwrap();
    if let Some(e) = edit {
        run.input(e).unwrap();
    }
    run.input(add(s(3, 2), 3)).unwrap();
    run.run_until(s(2, 1)).unwrap();
    run
}

#[test]
fn a_rebuild_puts_the_new_text_in_force_between_instants() {
    let plain = played(&t1(), None);
    let edited_text = text(TICK, 10, "0...100");
    let run = played(&t1(), Some(Input::rebuild(s(1, 1), &edited_text)));
    assert_eq!(run.edited(), Some(edited_text.as_str()));
    assert_eq!(run.revision(), 2);
    assert_ne!(
        state(&run),
        state(&plain),
        "the add of 3 now counts tenfold, and init ran again"
    );
    let events = run.build_events();
    assert_eq!(events.len(), 1);
    assert!(events[0].ok && events[0].changed);
    // Before the rebuild's stamp, nothing differs.
    assert_eq!(th(&run)[..4], th(&plain)[..4]);
    // init ran again at the rebuild: the state restarted from `base` (30), then the steps went on.
    let after: Vec<_> = run.hashes().iter().filter(|h| h.t >= s(1, 1)).collect();
    assert!(!after.is_empty());
    assert_eq!(run.t(), s(2, 1));
}

#[test]
fn text_with_the_same_key_keeps_the_program_and_the_revision() {
    let plain = played(&t1(), None);
    let run = played(&t1(), Some(Input::rebuild(s(1, 1), &t1())));
    assert_eq!(run.revision(), 1);
    assert_eq!(th(&run), th(&plain), "an unchanged key leaves the run as it was");
    let events = run.build_events();
    assert_eq!(events.len(), 1);
    assert!(events[0].ok && !events[0].changed);
}

#[test]
fn a_rebuild_that_fails_changes_nothing_and_is_reported() {
    let plain = played(&t1(), None);
    let run = played(&t1(), Some(Input::rebuild(s(1, 1), "bench 1\nlet = oops")));
    assert_eq!(th(&run), th(&plain));
    assert_eq!(run.revision(), 1);
    assert_eq!(run.edited(), None);
    let events = run.build_events();
    assert_eq!(events.len(), 1);
    assert!(!events[0].ok);
    assert!(!events[0].diagnostics.is_empty());
    // A text that checks but has no init does not play either.
    let no_init = t1().replace("fn init(p: B) -> State { return State(total: base) }", "");
    let run = played(&t1(), Some(Input::rebuild(s(1, 1), &no_init)));
    assert_eq!(th(&run), th(&plain));
    assert!(!run.build_events()[0].ok);
}

#[test]
fn the_log_carries_the_text_and_a_replay_reproduces_the_rebuild() {
    let edited = text(TICK, 10, "0...100");
    let run = played(&t1(), Some(Input::rebuild(s(1, 1), &edited)));
    let record = run.record();
    let rebuild = record.log.inputs.iter().find(|i| i.kind == InputKind::Rebuild).unwrap();
    assert_eq!(rebuild.rebuild_source().as_deref(), Some(edited.as_str()));
    let again = wb_run::RunRecord::from_json(&wb_base::parse(&record.to_text()).unwrap()).unwrap();
    assert_eq!(again, record);
    let r = replay_source(&source(&t1()), &record, Default::default()).unwrap();
    assert!(r.diverged.is_none(), "{:?}", r.diverged);
    assert_eq!(r.run.revision(), 2);
    // A replay with no source to rebuild from cannot play the log.
    let ck = common::checked(t1().trim_start_matches("bench 1\n"));
    assert_eq!(
        replay(ck, &record, Default::default()).err().map(|e| e.code),
        Some("N024")
    );
}

#[test]
fn a_run_with_no_source_refuses_a_rebuild_input() {
    let ck = common::checked(t1().trim_start_matches("bench 1\n"));
    let mut run = Run::start(ck, "b", RunOptions::default()).unwrap();
    let e = run.input(Input::rebuild(s(1, 1), &t1())).unwrap_err();
    assert_eq!(e.code, "N024");
    assert!(run.log().inputs.is_empty());
}

#[test]
fn a_rewind_before_a_rebuild_undoes_it() {
    let edited = text(TICK, 10, "0...100");
    let plain = played(&t1(), None);
    let mut run = played(&t1(), Some(Input::rebuild(s(1, 1), &edited)));
    run.rewind(s(3, 4), Later::Drop).unwrap();
    assert_eq!(run.edited(), None);
    assert_eq!(run.revision(), 1);
    assert!(run.build_events().is_empty());
    assert!(run.log().inputs.iter().all(|i| i.kind != InputKind::Rebuild));
    run.input(add(s(3, 2), 3)).unwrap();
    run.run_until(s(2, 1)).unwrap();
    assert_eq!(th(&run), th(&plain), "the branch with no rebuild is the plain run");
}

#[test]
fn a_keeping_rewind_plays_the_rebuild_again() {
    let edited = text(TICK, 10, "0...100");
    let mut run = played(&t1(), Some(Input::rebuild(s(1, 1), &edited)));
    let (hashes, st) = (th(&run), state(&run));
    run.rewind(s(3, 4), Later::Keep).unwrap();
    assert_eq!((run.revision(), run.edited()), (1, None));
    run.run_until(s(2, 1)).unwrap();
    assert_eq!(th(&run), hashes);
    assert_eq!(state(&run), st);
    assert_eq!(run.revision(), 2);
    assert_eq!(run.edited(), Some(edited.as_str()));
}

#[test]
fn a_rewind_after_a_rebuild_keeps_the_program() {
    let edited = text(TICK, 10, "0...100");
    let mut run = played(&t1(), Some(Input::rebuild(s(1, 1), &edited)));
    let hashes = th(&run);
    run.rewind(s(3, 2), Later::Drop).unwrap();
    assert_eq!((run.revision(), run.edited()), (2, Some(edited.as_str())));
    run.input(add(s(3, 2).plus(Seconds::MILLI).unwrap(), 3)).unwrap();
    run.run_until(s(2, 1)).unwrap();
    assert_eq!(th(&run).len(), hashes.len());
    assert_eq!(run.revision(), 2);
}

#[test]
fn a_rebuild_now_is_all_or_none_and_takes_says_it_before() {
    let src = source(&t1());
    let mut run = start(&src, s(1, 2));
    run.run_until(s(1, 1)).unwrap();
    let bad = Input::rebuild(s(2, 1), "bench 1\nlet = oops");
    assert!(!run.takes(&bad));
    assert!(
        run.refusal(&bad).is_none(),
        "a rebuild that fails is logged, not refused"
    );
    let log_before = run.log();
    let e = run.rebuild_now("bench 1\nlet = oops").unwrap_err();
    assert_eq!(e.code, "N022");
    assert_eq!(run.log(), log_before, "the run, its log and its history are as before");
    let good = text(TICK, 7, "0...100");
    assert!(run.takes(&Input::rebuild(s(2, 1), &good)));
    run.rebuild_now(&good).unwrap();
    assert_eq!(run.revision(), 2);
    assert_eq!(run.edited(), Some(good.as_str()));
    // Stamped at once: after the instant already run at 1.
    assert!(run.log().inputs[0].t > s(1, 1));
}

#[test]
fn waiting_records_survive_a_rebuild_when_they_still_read() {
    // Three adds at 0.1 on an input that takes 2 a step: one waits when the rebuild lands at 0.3.
    let src = source(&t1());
    let mut run = start(&src, s(1, 1));
    for n in [1, 2, 4] {
        run.input(add(s(1, 10), n)).unwrap();
    }
    run.input(Input::rebuild(s(3, 10), &text(TICK, 100, "0...100")))
        .unwrap();
    run.run_until(s(1, 1)).unwrap();
    // The rebuild landed at 0.3, before the instant at 0.5 that would have taken the third: init
    // ran again (30) and the kept record then counts tenfold of ten: 30 + 4 * 100 plus the gain.
    let total = run.state_json().get("total").and_then(|v| v.as_f64()).unwrap();
    assert!(
        total >= 430.0,
        "the waiting add of 4 reached the rebuilt Program: {total}"
    );
}

#[test]
fn a_clock_the_rebuild_changes_steps_on_its_own_grid_from_the_stamp() {
    let src = source(&t1());
    let mut run = start(&src, s(1, 1));
    run.input(Input::rebuild(s(11, 10), &text(".tick(seconds: 0.5)", 1, "0...100")))
        .unwrap();
    run.run_until(s(5, 2)).unwrap();
    let ts: Vec<String> = run.hashes().iter().map(|h| h.t.text()).collect();
    // Quarter-second steps to 1, then the rebuild at 1.1 (no step there), then halves: 1.5, 2, 2.5.
    assert_eq!(ts, ["0/1", "1/4", "1/2", "3/4", "1/1", "3/2", "2/1", "5/2"]);
}

#[test]
fn a_param_build_time_code_reads_rebuilds_and_one_only_a_hook_reads_does_not() {
    let src = source(&t1());
    let mut run = start(&src, s(1, 2));
    run.input(Input::param(s(1, 2), "gain", json("5"))).unwrap();
    run.run_until(s(1, 1)).unwrap();
    assert_eq!(run.revision(), 1, "`gain` is read by a hook only: set live");
    assert!(run.build_events().is_empty());
    run.input(Input::param(s(5, 4), "boost", json("20"))).unwrap();
    run.run_until(s(3, 2)).unwrap();
    // `base` is `boost * 3`: it changed, so the Program was built again and init ran.
    assert_eq!(run.revision(), 2);
    assert_eq!(run.build_events().len(), 1);
    assert_eq!(run.param_value("boost").map(|v| v.show()).unwrap_or_default(), "{20}");
    assert_eq!(
        run.param_value("gain").map(|v| v.show()).unwrap_or_default(),
        "{5}",
        "a set param survives the rebuild"
    );
    let total = run.state_json().get("total").and_then(|v| v.as_f64()).unwrap();
    assert!(
        (60.0..=75.0).contains(&total),
        "init gave base = 60 then the gain of 5 a step: {total}"
    );
}

#[test]
fn a_param_value_the_build_refuses_is_n017_and_logs_nothing() {
    let entry = t1().replace(
        "let base: int = boost.value * 3",
        "let base: int = 100 / (boost.value - 20)",
    );
    let src = source(&entry);
    let mut run = start(&src, s(1, 2));
    let e = run.input(Input::param(s(1, 2), "boost", json("20"))).unwrap_err();
    assert_eq!(e.code, "N017");
    assert!(run.log().inputs.is_empty());
    assert_eq!(
        run.refusal(&Input::param(s(1, 2), "boost", json("20"))).map(|e| e.code),
        Some("N017")
    );
    run.input(Input::param(s(1, 2), "boost", json("30"))).unwrap();
}

#[test]
fn a_param_value_a_rebuild_makes_misfit_is_noted_and_not_applied() {
    let src = source(&t1());
    let mut run = start(&src, s(1, 2));
    run.input(Input::param(s(2, 1), "boost", json("70"))).unwrap();
    run.input(Input::rebuild(s(3, 2), &text(TICK, 1, "0...50"))).unwrap();
    run.run_until(s(5, 2)).unwrap();
    let notes = run.notes();
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert_eq!(notes[0].code, "N008");
    assert_eq!(notes[0].param.as_deref(), Some("boost"));
    assert_eq!(run.param_value("boost").map(|v| v.show()).unwrap_or_default(), "{10}");
}

#[test]
fn rebuilds_run_the_same_chunked_replayed_and_after_a_rewind() {
    let (mut landed, mut failed, mut bumped) = (0, 0, 0);
    for seed in 0..24u64 {
        let mut rng = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(1);
        let mut next = move |n: u64| {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            rng % n
        };
        let texts = [
            t1(),
            text(TICK, 10, "0...100"),
            text(".tick(seconds: 0.5)", 3, "0...100"),
            text(TICK, 1, "0...30"),
            "bench 1\nlet = oops".to_string(),
        ];
        let src = source(&texts[0]);
        let mut a = start(&src, s(1, 4));
        let mut inputs = Vec::new();
        for _ in 0..8 {
            let t = Seconds::new(next(40) as i64 + 1, 10).unwrap();
            inputs.push(match next(4) {
                0 => Input::rebuild(t, &texts[next(5) as usize]),
                1 => Input::param(t, "boost", json(&format!("{}", next(40)))),
                _ => add(t, next(5) as i64),
            });
        }
        for i in &inputs {
            a.input(i.clone()).unwrap();
        }
        a.run_until(s(5, 1)).unwrap();
        // Chunked.
        let mut b = start(&source(&texts[0]), s(1, 4));
        for i in &inputs {
            b.input(i.clone()).unwrap();
        }
        let mut t = Seconds::ZERO;
        while t < s(5, 1) {
            t = t.plus(Seconds::new(next(9) as i64 + 1, 10).unwrap()).unwrap();
            b.run_until(t.min(s(5, 1))).unwrap();
        }
        assert_eq!(th(&a), th(&b), "seed {seed}: chunked");
        assert_eq!(a.build_events().len(), b.build_events().len(), "seed {seed}");
        // Replayed.
        let r = replay_source(&source(&texts[0]), &a.record(), Default::default()).unwrap();
        assert!(r.diverged.is_none(), "seed {seed}: {:?}", r.diverged);
        // A keeping rewind to a random instant then forward reaches the same hashes.
        let back = Seconds::new(next(40) as i64, 10).unwrap();
        a.rewind(back, Later::Keep).unwrap();
        a.run_until(s(5, 1)).unwrap();
        assert_eq!(th(&a), th(&b), "seed {seed}: rewound to {} and forward", back.text());
        assert_eq!(a.revision(), b.revision(), "seed {seed}");
        assert_eq!(a.edited(), b.edited(), "seed {seed}");
        landed += a.build_events().len();
        failed += a.build_events().iter().filter(|e| !e.ok).count();
        bumped += usize::from(a.revision() > 1);
    }
    assert!(
        landed > 10 && failed > 0 && bumped > 5,
        "the seeds exercise rebuilds: {landed} {failed} {bumped}"
    );
}

/// A rebuild that changes only what `init` makes, stamped between two instants with none after it.
fn init_only_rebuild() -> (String, wb_run::RunRecord) {
    let edited = t1().replace("State(total: base)", "State(total: base + 7)");
    let src = source(&t1());
    let mut run = start(&src, s(1, 2));
    run.input(Input::rebuild(s(1, 8), &edited)).unwrap();
    run.run_until(s(1, 8)).unwrap();
    assert_eq!(run.revision(), 2);
    (edited, run.record())
}

#[test]
fn a_replay_compares_the_init_each_rebuild_made() {
    let (_, record) = init_only_rebuild();
    let marks = record.rebuild_inits.clone().expect("a new record carries its marks");
    assert_eq!(marks.len(), 1);
    assert_ne!(marks[0], record.init, "the rebuild's init made another state");
    let r = replay_source(&source(&t1()), &record, Default::default()).unwrap();
    assert!(r.diverged.is_none(), "{:?}", r.diverged);
    // The same log with a mark that differs: no step follows the rebuild, so only the mark shows it.
    let mut forged = record.clone();
    forged.rebuild_inits = Some(vec![[9; 32]]);
    let r = replay_source(&source(&t1()), &forged, Default::default()).unwrap();
    assert_eq!(r.diverged.map(|e| e.code), Some("N005"));
    // And a record with a mark too few.
    forged.rebuild_inits = Some(Vec::new());
    let r = replay_source(&source(&t1()), &forged, Default::default()).unwrap();
    assert_eq!(r.diverged.map(|e| e.code), Some("N005"));
}

#[test]
fn the_marks_round_trip_and_an_old_record_without_them_still_reads_and_replays() {
    let (_, record) = init_only_rebuild();
    let text = record.to_text();
    let again = wb_run::RunRecord::from_json(&wb_base::parse(&text).unwrap()).unwrap();
    assert_eq!(again, record);
    // A record written before the marks existed: no field, so no marks to compare.
    let start = text.find("\"rebuildInits\":[").expect("the field is written");
    let end = start + text[start..].find("],").unwrap() + 2;
    let old_text = format!("{}{}", &text[..start], &text[end..]);
    let old = wb_run::RunRecord::from_json(&wb_base::parse(&old_text).unwrap()).unwrap();
    assert_eq!(old.rebuild_inits, None);
    let r = replay_source(&source(&t1()), &old, Default::default()).unwrap();
    assert!(r.diverged.is_none(), "{:?}", r.diverged);
    // A mark that is no hash is refused.
    let bad = text.replace("\"rebuildInits\":[\"", "\"rebuildInits\":[\"zz");
    assert!(wb_run::RunRecord::from_json(&wb_base::parse(&bad).unwrap()).is_err());
}

#[test]
fn a_driven_stopped_framed_run_still_restarts_at_a_waiting_rebuild() {
    let trap = text(".frame", 1, "0...100").replace(
        "st.steps += 1",
        "st.steps += 1\n    if st.steps == 2 { let z = 1 / (st.steps - 2) }",
    );
    let fixed = text(".frame", 1, "0...100");
    let src = source(&trap);
    let options = RunOptions {
        pacing: wb_run::Pacing::Display,
        ..RunOptions::default()
    };
    let mut run = Run::start_source(&src, "b", options).unwrap();
    let mut d = wb_run::Driver::new();
    for _ in 0..4 {
        let _ = d.step(&mut run);
    }
    assert!(run.stopped().is_some());
    let at = run.t().plus(Seconds::MILLI).unwrap();
    run.input(Input::rebuild(at, &fixed)).unwrap();
    assert!(run.rebuild_waits());
    for _ in 0..3 {
        d.step(&mut run).unwrap();
    }
    assert!(run.stopped().is_none(), "the rebuild restarted the run");
    assert!(!run.rebuild_waits());
    assert!(run.hashes().iter().any(|h| h.t > at), "and it steps again");
}

#[test]
fn a_forward_run_keeps_only_the_builds_a_checkpoint_can_bring_back() {
    let src = source(&t1());
    let mut run = start(&src, s(1000, 1));
    for k in 1..=12 {
        let t = Seconds::new(k, 4).unwrap();
        run.input(Input::param(t, "boost", json(&format!("{}", 10 + k))))
            .unwrap();
        run.run_until(t).unwrap();
    }
    assert_eq!(run.revision(), 13, "every slider move rebuilt");
    assert_eq!(
        run.parked_builds(),
        1,
        "only the start's checkpoint can bring a build back"
    );
    // And a rewind to it still works.
    run.rewind(s(0, 1), Later::Drop).unwrap();
    assert_eq!(run.revision(), 1);
    assert_eq!(run.parked_builds(), 0);
}

#[test]
fn a_rewind_takes_back_the_marks_of_the_rebuilds_it_undoes() {
    let (edited, _) = init_only_rebuild();
    let src = source(&t1());
    let mut run = start(&src, s(1, 2));
    run.input(Input::rebuild(s(1, 1), &edited)).unwrap();
    run.run_until(s(2, 1)).unwrap();
    assert_eq!(run.record().rebuild_inits.map(|m| m.len()), Some(1));
    run.rewind(s(1, 2), Later::Drop).unwrap();
    assert_eq!(run.record().rebuild_inits.map(|m| m.len()), Some(0));
}
