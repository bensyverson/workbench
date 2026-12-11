//! A backward seek replays in slices, as a forward seek does (leaf `kYkKWX`'s consequence): the checkpoints are thinned
//! to a byte budget, so a rewind can replay a long stretch, and no one call may hold it. The nearest checkpoint at or
//! before the target is restored, and the replay from it to the target is owed (`seeking`) and run a `seek_slice` at a
//! time; the state and the hashes it lands on are what one rewind would have landed on.

use wb_abi::Patch;
use wb_core::live::Live;
use wb_core::session_run::SessionRun;
use wb_run::Seconds;

fn at(t: f64) -> Seconds {
    Seconds::from_f64(t).expect("seconds")
}

/// The counter fixture (`headless_counter.bench`): a `.tick(seconds: 0.1)` Program that steps +1 at every instant,
/// T = 0 among them, so its state holds `n = t / 0.1 + 1` at T = t.
fn counter() -> String {
    std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/it/headless_counter.bench"))
        .expect("the counter fixture")
}

fn open() -> Live {
    Live::open("counter.bench", &counter())
        .expect("opens")
        .expect("has views")
}

/// `steps` instants of the run's own clock, each an exact step of T (a display frame's wall is capped,
/// `catch_up`, so frames only get the run near its mark).
fn steps(live: &mut Live, count: usize) {
    for _ in 0..count {
        live.step();
    }
}

fn n(live: &Live) -> i64 {
    live.state_json()
        .get("n")
        .and_then(|v| v.as_f64())
        .map(|v| v as i64)
        .expect("the state holds n")
}

/// The stamps and hashes of the run's record, without the log places (a rewind renumbers those).
fn record(live: &Live) -> Vec<(Seconds, Option<[u8; 32]>)> {
    live.hashes().iter().map(|h| (h.t, h.hash)).collect()
}

#[test]
fn a_backward_seek_is_owed_and_replays_a_slice_at_a_time() {
    let mut live = open();
    live.show(0);
    // 31 instants of the 0.1 s clock, T = 0 among them
    steps(&mut live, 31);
    assert_eq!(live.t_exact(), at(3.0));
    assert_eq!(n(&live), 31);
    let drawn = live.seek_to(at(0.75));
    assert!(
        live.seeking(),
        "the replay from the checkpoint is owed, not one call's work"
    );
    assert_eq!(live.t_shown(), at(0.75), "the target is shown from now");
    assert_eq!(live.t_exact(), at(0.0), "the run stands at the checkpoint it restored");
    assert_eq!(n(&live), 1, "the checkpoint's state is in force");
    assert!(
        drawn.is_empty(),
        "the moment is drawn once the run stands at the target"
    );
    live.seek_slice(at(0.25));
    assert_eq!(live.t_exact(), at(0.25));
    assert!(live.seeking());
    assert_eq!(n(&live), 3);
    live.seek_slice(at(0.25));
    assert_eq!(live.t_exact(), at(0.5));
    assert!(live.seeking());
    let out = live.seek_slice(at(0.25));
    assert!(!live.seeking(), "the last slice lands on the target");
    assert_eq!(live.t_exact(), at(0.75));
    assert_eq!(n(&live), 8);
    assert!(
        out.iter()
            .any(|p| matches!(p, Patch::Text { .. } | Patch::TextNode { .. })),
        "the moment is drawn when the run stands there: {out:?}"
    );
}

#[test]
fn a_rewind_and_a_replay_back_land_on_what_a_run_that_never_moved_had() {
    let mut a = open();
    let mut b = open();
    steps(&mut a, 31);
    steps(&mut b, 31);
    let before = record(&b);
    let state = b.state_json();
    assert!(!before.is_empty(), "the record holds the run's hashes");
    // a rewinds in slices and replays forward again; both land on what b, which never moved, holds
    a.seek(at(0.75));
    assert!(!a.seeking());
    assert_eq!(n(&a), 8);
    a.seek(at(3.0));
    assert!(!a.seeking());
    assert_eq!(a.state_json(), state, "the state a sliced rewind and replay lands on");
    assert_eq!(record(&a), before, "so does the record");
}

#[test]
fn a_backward_seek_then_a_further_one_keeps_the_later_history_to_the_old_top() {
    let mut live = open();
    steps(&mut live, 31);
    live.seek(at(1.5));
    assert!(!live.seeking());
    let top = live.timeline().expect("a timeline").top;
    assert_eq!(top, 3.0, "the later history lasts to where the run was");
    live.seek(at(0.5));
    assert!(!live.seeking());
    assert_eq!(n(&live), 6);
    let tl = live.timeline().expect("a timeline");
    assert_eq!(tl.top, 3.0, "the further rewind keeps the later history to the old top");
    assert_eq!(tl.t, 0.5);
}

#[test]
fn a_backward_seek_to_the_start_lands_on_the_start() {
    let mut live = open();
    steps(&mut live, 31);
    live.seek(at(0.0));
    assert!(!live.seeking());
    assert_eq!(live.t_exact(), at(0.0));
    assert_eq!(n(&live), 1, "the checkpoint after T = 0's instant is in force");
}

/// The counter played through display frames and slices to about two seconds of its 0.1 s clock.
fn played() -> SessionRun {
    use wb_abi::RunJob;

    let mut s = SessionRun::new();
    let job = RunJob {
        job: 1,
        name: "counter.bench".into(),
        text: counter(),
        step: 1,
        base_step: 0,
        ..RunJob::default()
    };
    let answer = s.take(&job, None);
    assert!(answer.report.diags.is_empty(), "{:?}", answer.report.diags);
    for ms in (0..=2000).step_by(100) {
        s.display_frame(f64::from(ms));
        while s.has_more() {
            s.continue_frame();
        }
    }
    let played = n(s.live().expect("a run"));
    assert!(played >= 10, "the run played for over a second: {played}");
    s
}

#[test]
fn a_session_run_asks_for_more_while_a_backward_seek_replays() {
    let mut s = played();

    s.seek(0.75);
    assert!(
        s.has_more(),
        "the owed replay is work the More carries, as a forward seek's is"
    );
    let mut slices = 0;
    let mut logs = Vec::new();
    while s.has_more() {
        for r in s.continue_frame().requests {
            if let wb_abi::Request::Log { bytes } = r {
                logs.push(bytes.len());
            }
        }
        slices += 1;
        assert!(slices < 1000, "the drain ends");
    }
    assert!(slices >= 3, "0.75 s replays in more than one slice: {slices}");
    let live = s.live().expect("a run");
    assert_eq!(n(live), 8, "the run stands at the target");
    assert_eq!(live.t_exact(), at(0.75));
    assert!(
        !logs.is_empty(),
        "the log the seek cut is sent again, as the floor says"
    );
}

/// A call that only takes requests or books the page's numbers must not finish a seek: finishing replays the whole
/// rest in that one call, the long call the slices avoid. Every call of the page's that could break the promise is
/// driven here; `effects_frame` (a `pub(super)` method) has its own test beside it in `session_run/effects.rs`.
#[test]
fn request_calls_do_not_finish_an_owed_seek() {
    let mut s = played();
    s.seek(0.75);
    assert!(s.has_more(), "the replay is owed before the calls below");
    let owed = |s: &SessionRun| {
        let live = s.live().expect("a run");
        assert!(
            live.seeking(),
            "the seek is still owed: no request call replays the rest in one call"
        );
        assert!(live.t_exact() < at(0.75), "the run has not jumped to the target");
    };
    owed(&s);

    // a display frame spends one slice, and no more
    s.display_frame(3000.0);
    owed(&s);
    assert_eq!(s.live().unwrap().t_exact(), at(0.25), "one slice of the 0.75 s replay");

    // an audio pull makes nothing while the seek is owed
    assert!(s.pull_audio(4).is_empty(), "a pull gives nothing while a seek is owed");
    owed(&s);

    // the page's underrun count is booked, not replayed
    s.set_audio_underruns(7);
    owed(&s);

    // showing the views takes their requests, it does not replay
    s.show_frame(0);
    owed(&s);

    // the page's answer to a GPU request is handed to the views, it does not replay
    s.gpu_answered_frame(&wb_abi::GpuAnswer {
        tag: 0,
        outcome: wb_abi::GpuOutcome::ReadFailed("no surface".into()),
    });
    owed(&s);

    // and the promise holds without starving the drain: the slices still land on the target
    while s.has_more() {
        s.continue_frame();
    }
    let live = s.live().unwrap();
    assert!(!live.seeking());
    assert_eq!(live.t_exact(), at(0.75));
    assert_eq!(n(live), 8);
}
