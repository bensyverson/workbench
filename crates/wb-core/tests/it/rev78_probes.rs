//! rev78 probes of the logged phase's relay (commit 35b372d2): the editor core's copy of the run's log must agree with
//! the log on each entry's phase after every tail, across a late phase change, a rewind and a recovery.

use wb_abi::schema::event;
use wb_abi::schema::job_kind;
use wb_abi::{Event, LogEntry, Patch, RunJob};
use wb_core::session_run::SessionRun;

const LENS: &str = include_str!("../../../../examples/lens-bench-live/lens.bench");

fn pointer(kind: u32, node: u32, at: [f32; 2]) -> Event {
    Event {
        node,
        target: node,
        kind,
        mods: 0,
        pointer: 1,
        x: at[0],
        y: at[1],
        box_w: 1000.0,
        box_h: 1000.0,
        value: String::new(),
        under: vec![],
    }
}

fn opened() -> (SessionRun, u32) {
    let mut s = SessionRun::new();
    let job = RunJob {
        job: 1,
        name: "lens.bench".into(),
        text: LENS.into(),
        step: 1,
        kind: job_kind::TEXT,
        ..RunJob::default()
    };
    s.take(&job, None);
    let shown = s.live_mut().expect("live").show(0);
    let h = shown
        .iter()
        .find_map(|p| match p {
            Patch::Listen { id, event: e } if *e == event::POINTER_DOWN => Some(*id),
            _ => None,
        })
        .expect("a handle");
    (s, h)
}

fn tail(s: &mut SessionRun, all: &mut Vec<LogEntry>) {
    if let Some(t) = s.take_log_tail() {
        all.truncate(t.cut_to as usize);
        all.extend(t.entries);
    }
}

fn relay_phases(all: &[LogEntry]) -> Vec<bool> {
    all.iter().skip(1).map(|e| e.value.contains("preview")).collect()
}

fn record_phases(s: &SessionRun) -> Vec<bool> {
    s.live()
        .unwrap()
        .log_from(0)
        .iter()
        .map(|i| i.phase == wb_run::Phase::Preview)
        .collect()
}

/// A tail after every single event of a drag (so each entry is sent before its phase is settled) still agrees.
#[test]
fn relay_agrees_with_the_record_after_a_tail_at_every_event_of_a_drag() {
    let (mut s, h) = opened();
    let mut all = Vec::new();
    tail(&mut s, &mut all);
    for (kind, x) in [
        (event::POINTER_DOWN, 400.0),
        (event::POINTER_MOVE, 450.0),
        (event::POINTER_MOVE, 500.0),
        (event::POINTER_UP, 500.0),
    ] {
        s.live_mut().unwrap().event(&pointer(kind, h, [x, 500.0]));
        tail(&mut s, &mut all);
        assert_eq!(relay_phases(&all), record_phases(&s), "after kind {kind}");
        s.live_mut().unwrap().tick();
        tail(&mut s, &mut all);
        assert_eq!(relay_phases(&all), record_phases(&s), "after tick of kind {kind}");
    }
}

/// A rewind after a drag: the copy follows the log, phases included.
#[test]
fn relay_agrees_with_the_record_after_a_seek_back_and_forward() {
    let (mut s, h) = opened();
    let mut all = Vec::new();
    tail(&mut s, &mut all);
    for (kind, x) in [
        (event::POINTER_DOWN, 400.0),
        (event::POINTER_MOVE, 450.0),
        (event::POINTER_UP, 450.0),
    ] {
        s.live_mut().unwrap().event(&pointer(kind, h, [x, 500.0]));
        s.live_mut().unwrap().tick();
        tail(&mut s, &mut all);
    }
    if s.timeline().is_none() {
        return;
    }
    s.seek(0.0);
    tail(&mut s, &mut all);
    assert_eq!(relay_phases(&all), record_phases(&s), "after seek to 0");
    s.seek(1e9);
    tail(&mut s, &mut all);
    assert_eq!(relay_phases(&all), record_phases(&s), "after seek forward");
}

/// A recovered run (replayed from the relay) holds the same phases the original did, and its own relay agrees.
#[test]
fn a_recovered_run_keeps_each_entrys_phase() {
    let (mut s, h) = opened();
    let mut all = Vec::new();
    tail(&mut s, &mut all);
    for (kind, x) in [(event::POINTER_DOWN, 400.0), (event::POINTER_MOVE, 450.0)] {
        s.live_mut().unwrap().event(&pointer(kind, h, [x, 500.0]));
        s.live_mut().unwrap().tick();
        tail(&mut s, &mut all);
    }
    let was = record_phases(&s);
    assert!(was.iter().any(|p| *p), "a preview is logged mid-drag");
    let mut fresh = SessionRun::new();
    let j = RunJob {
        job: 9,
        name: "lens.bench".into(),
        text: LENS.into(),
        step: 1,
        kind: job_kind::RECOVER,
        log: wb_abi::LogTail {
            cut_to: 0,
            entries: all.clone(),
        },
        ..RunJob::default()
    };
    fresh.take(&j, None);
    while fresh.has_more() {
        fresh.continue_work();
    }
    assert_eq!(record_phases(&fresh), was, "the replay keeps the phases");
    let mut again = all.clone();
    tail(&mut fresh, &mut again);
    assert_eq!(relay_phases(&again), record_phases(&fresh));
}
