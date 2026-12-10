//! The core never panics on a seeded sequence of edits, settles, frames, refusals and recoveries (leaf uE2G9V, criterion
//! 99A; the plan's triage replaces the retired JS core module's "What throws after the commit point leaves one state" with this). Each seed
//! drives one session through texts that go in place, need a new run, do not build, trap in init, bring package code,
//! or hold no live Program; frames at odd wall times; pause, resume and step; pointer events on any node; and a recovery
//! from the log kept so far. A panic fails the test with the seed and step.

use std::collections::BTreeSet;
use wb_abi::schema::{event, job_kind};
use wb_abi::{Event, LogEntry, LogTail, RunFile, RunJob};
use wb_core::session_run::{SessionRun, Taken};

const SYNTH: &str = include_str!("../../../../web/test/fixtures/synth.bench");

/// A small deterministic generator (xorshift), so a failure names its seed.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

fn text(r: &mut Rng) -> String {
    match r.below(8) {
        0 => SYNTH.replace("ratio: f64 = 2.0", &format!("ratio: f64 = {}.0", r.below(9))),
        1 => SYNTH.replace("fn meter(", "fn gauge("),
        2 => SYNTH.replace("st.n += 1", "st.n += \"one\""),
        3 => SYNTH
            .replace("fn meter(", "fn dial(")
            .replace("return State() }", "let xs: [int] = []\n return State(n: xs[3]) }"),
        4 => "bench 1\nfn n() -> int { return 1 }\n".into(),
        5 => {
            // a cut at any char boundary: mostly texts that do not build
            let mut at = r.below(SYNTH.len() as u64) as usize;
            while !SYNTH.is_char_boundary(at) {
                at -= 1;
            }
            SYNTH[..at].to_owned()
        }
        6 => SYNTH.replace("0.125", "0.0"),
        _ => SYNTH.to_owned(),
    }
}

fn pointer(r: &mut Rng) -> Event {
    let kinds = [
        event::POINTER_DOWN,
        event::POINTER_MOVE,
        event::POINTER_UP,
        event::POINTER_CANCEL,
        event::RESIZE,
        event::INPUT,
        event::CHANGE_VALUE,
    ];
    let node = wb_abi::schema::VIEW_NODE_BASE + r.below(40) as u32;
    Event {
        node,
        target: node,
        kind: kinds[r.below(kinds.len() as u64) as usize],
        mods: 0,
        pointer: 1 + r.below(2) as u32,
        x: r.below(1000) as f32,
        y: r.below(1000) as f32,
        box_w: r.below(800) as f32,
        box_h: r.below(600) as f32,
        value: r.below(10).to_string(),
        under: vec![],
    }
}

/// Drives one seed; the kinds of `Taken` its jobs came to.
fn drive(seed: u64, steps: usize) -> BTreeSet<String> {
    let mut seen = BTreeSet::new();
    let mut r = Rng(seed);
    let mut s = SessionRun::new();
    let mut kept: Vec<LogEntry> = Vec::new();
    let mut wall = 0.0;
    let mut n = 0;
    for step in 0..steps {
        let what = r.below(10);
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match what {
            0 | 1 => {
                n += 1;
                let mut job = RunJob {
                    job: n,
                    name: "synth.bench".into(),
                    text: text(&mut r),
                    step: n,
                    kind: job_kind::TEXT,
                    ..RunJob::default()
                };
                if r.below(6) == 0 {
                    job.files = vec![RunFile {
                        pkg: 0,
                        path: "pkg/a.bench".into(),
                        bytes: (r.below(3).to_string()).into(),
                    }];
                }
                seen.insert(format!("{:?}", s.take(&job, None).taken));
                s.show(r.below(3) as usize);
            }
            2..=4 => {
                // frames, some going back in time or jumping far
                wall += match r.below(5) {
                    0 => -50.0,
                    1 => 5_000.0,
                    _ => 16.7,
                };
                s.frame(wall);
            }
            5 => match r.below(3) {
                0 => s.pause(),
                1 => s.resume(),
                _ => {
                    s.step_once();
                }
            },
            6 => {
                if let Some(l) = s.live_mut() {
                    l.event(&pointer(&mut r));
                }
            }
            7 => {
                // a recovery on a fresh session from the log kept so far, sometimes with an entry broken
                let mut entries = kept.clone();
                if r.below(3) == 0
                    && let Some(e) = entries.last_mut()
                {
                    e.value = "{\"T\":\"1/1\",\"edit\":{\"start\":99999,\"del\":3,\"insert\":\"x\"}}".into();
                }
                n += 1;
                let job = RunJob {
                    job: n,
                    name: "synth.bench".into(),
                    text: SYNTH.into(),
                    kind: job_kind::RECOVER,
                    log: LogTail { cut_to: 0, entries },
                    ..RunJob::default()
                };
                let mut fresh = SessionRun::new();
                seen.insert(format!("{:?}", fresh.take(&job, None).taken));
                fresh.show(0);
                let mut slices = 0;
                while fresh.has_more() && slices < 200 {
                    fresh.continue_work();
                    slices += 1;
                }
                if r.below(2) == 0 {
                    s = fresh;
                    kept.clear();
                }
            }
            _ => {
                if let Some(t) = s.take_log_tail() {
                    kept.truncate(t.cut_to as usize);
                    kept.extend(t.entries);
                }
            }
        }));
        assert!(outcome.is_ok(), "seed {seed}, step {step} (op {what}) panicked");
    }
    seen
}

#[test]
fn the_core_never_panics_on_a_seeded_sequence_of_edits_settles_frames_refusals_and_recoveries() {
    let mut seen = BTreeSet::new();
    for seed in [1, 7, 42, 2026] {
        seen.extend(drive(seed, 120));
    }
    let want: BTreeSet<String> = [
        Taken::Opened,
        Taken::InPlace,
        Taken::Restarted,
        Taken::Kept,
        Taken::Refused,
        Taken::NoRun,
        Taken::Recovered,
        Taken::Stale,
    ]
    .iter()
    .map(|t| format!("{t:?}"))
    .collect();
    assert_eq!(seen, want, "the seeds reach every way a job can go");
}
