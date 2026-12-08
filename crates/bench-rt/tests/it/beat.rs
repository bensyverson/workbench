//! The heartbeat (leaf UMQGmf, project/2026-12-07-slow-workbench-design.md): every `BEAT_STEPS` steps the meter calls the
//! hook the host installed, so a host can tell a long healthy run from a hang without a clock in the core. The hook is
//! process-wide and other tests in this binary may tick meanwhile, so counts are lower bounds.

use bench_rt::{BEAT_STEPS, Budget, Meter, beat, set_beat};
use std::sync::atomic::{AtomicU64, Ordering};

static BEATS: AtomicU64 = AtomicU64::new(0);

fn count() {
    BEATS.fetch_add(1, Ordering::SeqCst);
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
