//! The heartbeat (leaf UMQGmf, project/2026-12-07-slow-workbench-design.md): every `BEAT_STEPS` steps the meter calls the
//! hook the host installed, so a host can tell a long healthy run from a hang without a clock in the core. The hook is
//! process-wide and other tests in this binary may tick meanwhile, so counts are lower bounds.

use bench_rt::{BEAT_STEPS, Budget, Meter, beat, set_beat};
use std::sync::atomic::{AtomicU64, Ordering};

static BEATS: AtomicU64 = AtomicU64::new(0);

thread_local! {
    static HERE: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// One hook for every test here, since the hook is process-wide: the process's beats and this thread's.
fn count() {
    BEATS.fetch_add(1, Ordering::SeqCst);
    HERE.with(|h| h.set(h.get() + 1));
}

#[test]
fn a_meter_beats_once_every_beat_steps_steps_and_a_beat_with_no_hook_does_nothing() {
    beat(); // no hook is installed yet in this test's view: nothing to call, nothing panics
    set_beat(Some(count));
    let before = BEATS.load(Ordering::SeqCst);
    let mut m = Meter::new(Budget {
        steps: 10 * BEAT_STEPS,
        ..Budget::default()
    });
    for _ in 0..3 * BEAT_STEPS {
        m.tick().expect("under the budget");
    }
    let beats = BEATS.load(Ordering::SeqCst) - before;
    assert!(beats >= 3, "three beats for three beat periods of steps, got {beats}");
    // the budget still traps as before: the beat changes no count
    assert_eq!(m.counts().steps, 3 * BEAT_STEPS);
}

/// rev67d: a run made of many calls, each under `BEAT_STEPS` steps, never beats, however long it takes: a `Meter` counts
/// its own steps from 0 (and a compiled session call counts down from its own budget). Sixty-four hook calls of
/// 40,000 heavy steps (a slice of recovery's replay; examples/slow's step is about 10 µs in WebKit) are about 25 s
/// of silence against a 10 s watchdog. A beat on the steps of the whole thread would not have this hole.
#[test]
fn red_probe_many_short_calls_beat_across_the_run() {
    set_beat(Some(count));
    HERE.with(|h| h.set(0));
    for _ in 0..64 {
        let mut m = Meter::new(Budget {
            steps: 10_000_000,
            ..Budget::default()
        });
        for _ in 0..40_000 {
            m.tick().expect("under the budget");
        }
    }
    let beats = HERE.with(std::cell::Cell::get);
    assert!(beats >= 30, "2,560,000 steps in 64 calls beat {beats} times");
}
