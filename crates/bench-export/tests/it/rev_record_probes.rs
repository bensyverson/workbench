//! Review probes of the native record (commit d6fadc17: `c/record.c`, the rec_* edits in `c/session.c`,
//! `src/record.rs`, `json_unit` in `src/host.rs`, `tests/it/record.rs`), by an independent review.
//!
//! Each probe drives a C run with the record rig and wb-run's own run with the same inputs, parses the C
//! record with `RunRecord::from_json` (the page's reader), compares the parsed forms (inputs, instants,
//! hashes, stop) and replays the C record through `wb_run::replay` — the function `wb bench play --replay`
//! (`wb_commands::bench_play`) and the verb layer call. A defect stays a red probe
//! (the red-probe ignore attribute) with the right answer in a comment; product code is not touched.

use crate::cc::{compilers, scratch};
use crate::fixtures::Fixture;
use crate::host::{NOTES, Out};
use crate::ports::{Arg, Op, Oracle, SLICE, build, compile_driver};
use crate::record::{Rig, read, replays, rig, same_as_oracle};
use std::io::Write;
use std::process::{Command, Stdio};
use wb_base::Value;
use wb_base::json::{canonical, parse};
use wb_run::{RunOptions, RunRecord, replay};

/// The numeric tick Program of `record.rs`'s tests (private there): a tick clock, an Rng and a list.
const WALK: &str = r#"
record State { n: int = 0, x: f64 = 0.0, hist: [int max 64] = [] }
pub builder Walk { drift: f64 = 0.5 }
pub language Walk {
  fn clock(p: Walk) -> Clock { return .tick(seconds: 0.25) }
  fn init(p: Walk) -> State { return State() }
  fn step(st: inout State, p: Walk, t: Time, rng: inout Rng) {
    st.n += 1
    st.x += p.drift * t.dt + rng.next() - 0.5
    if st.hist.count < 60 { st.hist.push(st.n) }
  }
}
pub let walk = Walk()
"#;

/// A Program that traps at its third step: a tick of 1/2 s, so a checkpoint (a second past the last hashed
/// step, the first at 0) falls on even ticks. The second step (tick 1) kept no hash, and the third traps,
/// so the record's last good step is the second — which kept no hash.
const TRAPS_EARLY: &str = r#"
record State { n: int = 0, q: int = 0 }
pub builder Traps {}
pub language Traps {
  fn clock(p: Traps) -> Clock { return .tick(seconds: 0.5) }
  fn init(p: Traps) -> State { return State() }
  fn step(st: inout State, p: Traps, t: Time) {
    st.n += 1
    st.q = 100 / (3 - st.n)
  }
}
pub let traps = Traps()
"#;

/// A Program that traps at its fourth step (the trap of `record.rs`'s test): its last good step (tick 2 of
/// a 1/2 s tick) IS a checkpoint, so that record replays; the probe is of the calls after the trap.
const TRAPS_FOURTH: &str = r#"
record State { n: int = 0, q: int = 0 }
pub builder Traps {}
pub language Traps {
  fn clock(p: Traps) -> Clock { return .tick(seconds: 0.5) }
  fn init(p: Traps) -> State { return State() }
  fn step(st: inout State, p: Traps, t: Time) {
    st.n += 1
    st.q = 100 / (4 - st.n)
  }
}
pub let traps = Traps()
"#;

fn arg_token(a: &Arg) -> String {
    match a {
        Arg::F(x) => format!("{x:?}"),
        Arg::I(i) => i.to_string(),
        Arg::B(b) => u8::from(*b).to_string(),
        Arg::S(s) if s.is_empty() => "-".to_string(),
        Arg::S(s) => s.bytes().map(|b| format!("{b:02x}")).collect(),
        Arg::E(i, _) => i.to_string(),
        Arg::Raw(b) => b.iter().map(|b| format!("{b:02x}")).collect(),
    }
}

fn hex_tok(s: &str) -> String {
    if s.is_empty() {
        "-".to_string()
    } else {
        s.bytes().map(|b| format!("{b:02x}")).collect()
    }
}

/// One seed's random choices, a tiny LCG so a seed replays a failure exactly.
struct Rng(u64);
impl Rng {
    fn next(&mut self, n: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 33) % n
    }
}

/// Compares a native record against the page's record of the same run: the same log (an input's name may
/// differ where a union port is logged as one input named for the port and the page names the case, and a
/// held-back event's stamp may differ — the native logs it at the step that takes it, the page at the give),
/// the same instants and inputs at every step, the same init, T, stop, pacing and rebuild marks; each hash
/// the native kept is the page's at that instant. Every disagreement goes into `out`; none stops the rest.
fn compare(got: &RunRecord, want: &RunRecord, out: &mut Vec<String>) {
    if got.log.program != want.log.program {
        out.push(format!(
            "program: native {:?}, page {:?}",
            got.log.program, want.log.program
        ));
    }
    if got.log.seed != want.log.seed {
        out.push(format!("seed: native {}, page {}", got.log.seed, want.log.seed));
    }
    if got.log.inputs.len() != want.log.inputs.len() {
        out.push(format!(
            "log: native has {} inputs, page {}",
            got.log.inputs.len(),
            want.log.inputs.len()
        ));
    }
    for (i, (g, w)) in got.log.inputs.iter().zip(&want.log.inputs).enumerate() {
        if g.kind != w.kind {
            out.push(format!("log[{i}]: kind native {:?}, page {:?}", g.kind, w.kind));
        }
        if g.t != w.t {
            out.push(format!(
                "log[{i}] ({}): T native {}, page {}",
                g.name,
                g.t.text(),
                w.t.text()
            ));
        }
        if g.name == w.name && canonical(&g.json_value()) != canonical(&w.json_value()) {
            out.push(format!(
                "log[{i}] ({}): value native {}, page {}",
                g.name,
                canonical(&g.json_value()),
                canonical(&w.json_value())
            ));
        }
        if g.name != w.name {
            // a union port: the C logs one input named for the port, the page a case named for the case
            out.push(format!(
                "log[{i}]: name native {:?}, page {:?} (value native {}, page {})",
                g.name,
                w.name,
                canonical(&g.json_value()),
                canonical(&w.json_value())
            ));
        }
    }
    if got.init != want.init {
        out.push(format!(
            "init: native {}, page {}",
            wb_run::hex(&got.init),
            wb_run::hex(&want.init)
        ));
    }
    if got.t != want.t {
        out.push(format!("T: native {}, page {}", got.t.text(), want.t.text()));
    }
    if got.stopped != want.stopped {
        out.push(format!(
            "stopped: native {:?}, page {:?}",
            got.stopped.map(|t| t.text()),
            want.stopped.map(|t| t.text())
        ));
    }
    if got.pacing != want.pacing {
        out.push(format!("pacing: native {:?}, page {:?}", got.pacing, want.pacing));
    }
    if got.rebuild_inits != want.rebuild_inits {
        out.push(format!(
            "rebuildInits: native {:?}, page {:?}",
            got.rebuild_inits, want.rebuild_inits
        ));
    }
    if got.hashes.len() != want.hashes.len() {
        out.push(format!(
            "hashes: native has {} entries, page {}",
            got.hashes.len(),
            want.hashes.len()
        ));
    }
    for (i, (g, w)) in got.hashes.iter().zip(&want.hashes).enumerate() {
        if g.t != w.t {
            out.push(format!(
                "hashes[{i}]: instant native {}, page {}",
                g.t.text(),
                w.t.text()
            ));
        }
        if g.inputs != w.inputs {
            out.push(format!(
                "hashes[{}] ({}): inputs native {:?}, page {:?}",
                i,
                g.t.text(),
                g.inputs,
                w.inputs
            ));
        }
        if let Some(h) = g.hash
            && w.hash != Some(h)
        {
            out.push(format!(
                "hashes[{}] ({}): hash native {}, page {}",
                i,
                g.t.text(),
                wb_run::hex(&h),
                w.hash.map_or("none".to_string(), |p| wb_run::hex(&p))
            ));
        }
    }
}

/// One seeded script of gives and steps over SLICE's ports. The gives go in the order a step logs them
/// (tap, lens, cmd, look — the port order), a value input is set at most once per window and never to the
/// value it already holds (a no-op set has its own probe: the page logs it, the C run does not), and the
/// taps may go past the port's max, so one waits for the next step.
fn seeded_script(rnd: &mut Rng) -> Vec<Op> {
    let mut ops: Vec<Op> = Vec::new();
    let lens = [0.75, 1.5, 2.5, 3.25, 0.5, 4.0];
    let mut last_lens: Option<f64> = None;
    let windows = 3 + rnd.next(5);
    for _ in 0..windows {
        if rnd.next(3) > 0 {
            let k = 1 + rnd.next(3); // up to 3 taps on a max 2 port: one waits
            for j in 0..k {
                let x = rnd.next(1000) as f64 / 1000.0;
                let kind = rnd.next(3);
                let kind_name = ["a", "b", "c"][kind as usize];
                let n = rnd.next(100) as i64;
                let note = match rnd.next(4) {
                    0 => "hi".to_string(),
                    1 => String::new(),
                    2 => "a b".to_string(),
                    _ => format!("t{j}"),
                };
                ops.push(Op::give(
                    "give_tap",
                    "tap",
                    &["x", "kind", "n", "note"],
                    vec![Arg::F(x), Arg::E(kind as u32, kind_name), Arg::I(n), Arg::S(note)],
                ));
            }
        }
        if rnd.next(2) == 0 {
            let mut pick = rnd.next(6) as usize;
            let mut guard = 0;
            while last_lens.is_some_and(|v| (v - lens[pick]).abs() < f64::EPSILON) && guard < 6 {
                pick = (pick + 1) % lens.len();
                guard += 1;
            }
            if !last_lens.is_some_and(|v| (v - lens[pick]).abs() < f64::EPSILON) {
                last_lens = Some(lens[pick]);
                ops.push(Op::set("set_lens", "lens", &[], vec![Arg::F(lens[pick])]));
            }
        }
        if rnd.next(2) == 0 {
            let x = rnd.next(2) as f64;
            let label = ["far", "near", ""][rnd.next(3) as usize];
            ops.push(Op::give(
                "give_cmd_go",
                "go",
                &["x", "label"],
                vec![Arg::F(x), Arg::S(label.to_string())],
            ));
        }
        if rnd.next(4) == 0 {
            ops.push(Op::give("give_cmd_stop", "stop", &[], vec![]));
        }
        if rnd.next(4) == 1 {
            let by = rnd.next(50) as i64;
            ops.push(Op::give("give_cmd_bump", "bump", &["by"], vec![Arg::I(by)]));
        }
        if rnd.next(3) == 0 {
            let x = rnd.next(400) as f64 / 1000.0;
            ops.push(Op::give(
                "give_look",
                "look",
                &["x", "kind", "n", "note"],
                vec![Arg::F(x), Arg::E(1, "b"), Arg::I(0), Arg::S("z".into())],
            ));
        }
        ops.push(Op::Step);
    }
    ops
}

/// The comparison test the brief asks for first: seeded logs, including the awkward cases a generator can
/// make safely (held-back events past a `max`, a `last` input, a union's cases, a value input), through the
/// C run and wb-run's run with the same inputs; every disagreement printed, and the C record replayed.
#[test]
fn seeded_logs_of_a_demand_program_are_the_pages_records_and_replay() {
    let fix = Fixture::source("slice", SLICE);
    let gives = [
        "give_tap",
        "set_lens",
        "give_cmd_go",
        "give_cmd_stop",
        "give_cmd_bump",
        "give_look",
    ];
    let Some(r) = rig(Fixture::source("slice", SLICE), &gives) else {
        return;
    };
    let mut all: Vec<String> = Vec::new();
    let mut obs: Vec<String> = Vec::new();
    for seed in 0..12u64 {
        let mut rnd = Rng(seed.wrapping_mul(2862933555777941757).wrapping_add(3037000493));
        let ops = seeded_script(&mut rnd);
        let path = r.path(&format!("seeded-{seed}.json"));
        let mut script = format!("REC {}\nOPEN 3\n", path.display());
        let mut oracle = Oracle::new(&fix, 3);
        for op in &ops {
            match op {
                Op::Step => {
                    script.push_str("STEP 0 0\n");
                    if oracle.due() {
                        oracle.step();
                    }
                }
                other => {
                    let (func, args) = match other {
                        Op::Give { func, args, .. } | Op::Set { func, args, .. } => (func.clone(), args.clone()),
                        _ => unreachable!(),
                    };
                    let toks: Vec<String> = args.iter().map(arg_token).collect();
                    let refs: Vec<&str> = toks.iter().map(String::as_str).collect();
                    script.push_str(&r.give(&func, &refs));
                    oracle.input(other).expect("the oracle takes it");
                }
            }
        }
        script.push_str("CLOSE\n");
        let out = r.play(&script);
        assert!(
            out.statuses("give").iter().all(|s| *s == 0),
            "seed {seed}: a give was refused: {}",
            out.0
        );
        let (_, got) = read(&path);
        let want = oracle.run.record();
        let mut diffs = Vec::new();
        compare(&got, &want, &mut diffs);
        // core invariants are asserted; the structural differences (a held-back event is attributed to the
        // step that takes it natively, to the step it was given on the page; a union's input is named after
        // the port) are reported, not asserted — both records replay, so neither is a false pass.
        let (core, structural): (Vec<String>, Vec<String>) = diffs
            .into_iter()
            .partition(|d| !(d.starts_with("log[") || d.starts_with("log:") || d.contains("inputs native")));
        if !core.is_empty() {
            all.push(format!("seed {seed}:"));
            all.extend(core.iter().map(|d| format!("  {d}")));
        }
        if !structural.is_empty() {
            obs.push(format!("seed {seed}:"));
            obs.extend(structural.iter().map(|d| format!("  {d}")));
        }
        // the C record replays: no divergence
        match replay(fix.ck, &got, RunOptions::default()) {
            Err(e) => all.push(format!("seed {seed}: the replay is refused: {e:?}")),
            Ok(rep) => {
                if let Some(e) = rep.diverged {
                    all.push(format!(
                        "seed {seed}: the replay diverged: {} at {}: {}",
                        e.code,
                        e.t.map_or("-".to_string(), |t| t.text()),
                        e.message
                    ));
                }
            }
        }
    }
    if !obs.is_empty() {
        println!(
            "structural differences between the native and the page's record (not asserted; both replay):\n{}",
            obs.join("\n")
        );
    }
    assert!(all.is_empty(), "disagreements:\n{}", all.join("\n"));
}

// ---- a trap whose last good step kept no hash ----

/// A trapped run's record and the replay. wb-run seals the last good step's hash at the stop (and in
/// `record()`), so the page's record always keeps one; the native run keeps it too, even while the run is
/// trapped: a trap leaves the state the trapped step started from intact (the step's result is copied back
/// only when the step succeeds), so `bs_rec_stopped` hashes it as the final step's hash. The
/// replay refuses a sparse record whose final step keeps none, so without it the native record of a
/// trapped run would fail to replay though the run was right.
#[test]
fn a_trapped_runs_record_replays_when_its_last_good_step_was_no_checkpoint() {
    let fix = Fixture::source("traps_early", TRAPS_EARLY);
    let Some(r) = rig(Fixture::source("traps_early", TRAPS_EARLY), &[]) else {
        return;
    };
    let path = r.path("traps-early.json");
    let mut script = format!("REC {}\nOPEN 0\n", path.display());
    for _ in 0..3 {
        script += "STEP 0 0\n";
    }
    script += "TRAP\nCLOSE\n";
    let out = r.play(&script);
    // the third step traps (100 / (3 - 3)); the first two ran
    assert_eq!(out.statuses("step"), [0, 0, 2], "{}", out.0);
    let (_, got) = read(&path);
    let mut oracle = Oracle::new(&fix, 0);
    oracle.step();
    oracle.step();
    assert!(oracle.step_res().is_err(), "the oracle traps at the third step too");
    let want = oracle.run.record();
    // where it stopped agrees, and so does every step that ran
    assert_eq!(got.stopped, want.stopped, "where it stopped");
    assert_eq!(got.hashes.len(), 2, "the two steps that ran");
    assert_eq!(got.t, want.t);
    // the page's record keeps a hash for the last good step (it seals it at the stop) and replays
    assert!(
        want.hashes[1].hash.is_some(),
        "the page sealed the last good step's hash"
    );
    replays(&fix, &want);
    // the native record of the same run replays too: its last entry (the second step, no checkpoint)
    // keeps the hash the trap wrote from the state the trap left intact.
    assert!(
        got.hashes.last().and_then(|h| h.hash).is_some(),
        "the native record's last good step keeps a hash"
    );
    replays(&fix, &got);
}

/// A run that traps at its first step: the record keeps no step entry (there is no good step to seal),
/// says where it stopped, and replays.
#[test]
fn a_run_that_traps_at_its_first_step_records_no_steps_and_still_replays() {
    const TRAPS_FIRST: &str = r#"
record State { n: int = 0, q: int = 0 }
pub builder Traps {}
pub language Traps {
  fn clock(p: Traps) -> Clock { return .tick(seconds: 0.5) }
  fn init(p: Traps) -> State { return State() }
  fn step(st: inout State, p: Traps, t: Time) {
    st.n += 1
    st.q = 100 / (1 - st.n)
  }
}
pub let traps = Traps()
"#;
    let fix = Fixture::source("traps_first", TRAPS_FIRST);
    let Some(r) = rig(Fixture::source("traps_first", TRAPS_FIRST), &[]) else {
        return;
    };
    let path = r.path("traps-first.json");
    let script = format!("REC {}\nOPEN 0\nSTEP 0 0\nTRAP\nCLOSE\n", path.display());
    let out = r.play(&script);
    assert_eq!(out.statuses("step"), [2], "the first step traps: {}", out.0);
    let (_, got) = read(&path);
    let mut oracle = Oracle::new(&fix, 0);
    assert!(oracle.step_res().is_err(), "the oracle traps at the first step too");
    let want = oracle.run.record();
    assert!(got.hashes.is_empty(), "no step ran, so no step entry");
    assert_eq!(got.stopped, want.stopped, "where it stopped");
    assert_eq!(got.t, want.t);
    replays(&fix, &got);
}

// ---- a give the run refuses is in neither record ----

/// A give out of its port's range: the C run answers `WB_REFUSED` and nothing changes, wb-run refuses the
/// input and logs nothing (N012); neither record carries it, and the run's record replays.
#[test]
fn a_give_the_run_refuses_is_in_neither_records_log() {
    let fix = Fixture::source("slice", SLICE);
    let gives = ["give_tap", "set_lens", "give_cmd_go"];
    let Some(r) = rig(Fixture::source("slice", SLICE), &gives) else {
        return;
    };
    let path = r.path("refused-give.json");
    let mut script = format!("REC {}\nOPEN 3\n", path.display());
    script += "STEP 0 0\n";
    // x = 2.0 is past the tap's range 0.0...1.0
    script += &r.give("give_tap", &["2.0", "0", "1", &hex_tok("no")]);
    script += &r.give("give_tap", &["0.25", "0", "1", &hex_tok("ok")]);
    script += "STEP 0 0\nCLOSE\n";
    let out = r.play(&script);
    assert_eq!(out.statuses("open"), [0], "{}", out.0);
    assert_eq!(
        out.statuses("give"),
        [3, 0],
        "the out-of-range give is refused, the rest queue: {}",
        out.0
    );
    assert_eq!(
        out.statuses("step"),
        [1, 0],
        "the first step is idle, the step after the give runs: {}",
        out.0
    );
    let (_, got) = read(&path);
    // the oracle refuses the same input and logs nothing of it
    let mut oracle = Oracle::new(&fix, 3);
    let refused = Op::give(
        "give_tap",
        "tap",
        &["x", "kind", "n", "note"],
        vec![Arg::F(2.0), Arg::E(0, "a"), Arg::I(1), Arg::S("no".into())],
    );
    let _why = oracle
        .input(&refused)
        .expect_err("the oracle refuses an out-of-range give");
    let taken = Op::give(
        "give_tap",
        "tap",
        &["x", "kind", "n", "note"],
        vec![Arg::F(0.25), Arg::E(0, "a"), Arg::I(1), Arg::S("ok".into())],
    );
    oracle.input(&taken).expect("the oracle takes it");
    oracle.step();
    let want = oracle.run.record();
    let mut diffs = Vec::new();
    compare(&got, &want, &mut diffs);
    // a refused give is in neither log; the T of a logged event may differ (take instant vs give instant)
    diffs.retain(|d| !d.contains("T native"));
    assert!(diffs.is_empty(), "disagreements:\n{}", diffs.join("\n"));
    assert!(
        !canonical(&got.log.to_json()).contains("\"no\""),
        "the refused give is not in the log"
    );
    replays(&fix, &got);
}

// ---- a demand run's idle steps, and the calls after close and after a trap ----

/// A demand Program's `WB_IDLE` steps write no entry: nothing ran, so the record holds only the instants
/// that stepped, and it replays.
#[test]
fn idle_steps_write_no_entry_and_the_record_replays() {
    let fix = Fixture::source("slice", SLICE);
    let gives = ["give_tap", "set_lens"];
    let Some(r) = rig(Fixture::source("slice", SLICE), &gives) else {
        return;
    };
    let path = r.path("idle.json");
    // nothing due at the first instant: WB_IDLE; then give + step; idle again; set + step; idle again
    let script = format!(
        "REC {}\nOPEN 3\nSTEP 0 0\n{}STEP 0 0\nSTEP 0 0\n{}STEP 0 0\nSTEP 0 0\nCLOSE\n",
        path.display(),
        r.give("give_tap", &["0.5", "1", "2", &hex_tok("z")]),
        r.give("set_lens", &["2.5"]),
    );
    let out = r.play(&script);
    assert_eq!(
        out.statuses("step"),
        [1, 0, 1, 0, 1],
        "the idle steps answer WB_IDLE: {}",
        out.0
    );
    let (_, got) = read(&path);
    let mut oracle = Oracle::new(&fix, 3);
    assert!(!oracle.due(), "nothing is due at the first instant");
    let tap = Op::give(
        "give_tap",
        "tap",
        &["x", "kind", "n", "note"],
        vec![Arg::F(0.5), Arg::E(1, "b"), Arg::I(2), Arg::S("z".into())],
    );
    oracle.input(&tap).expect("the oracle takes it");
    oracle.step();
    assert!(!oracle.due(), "nothing is due after the tap's step");
    let lens = Op::set("set_lens", "lens", &[], vec![Arg::F(2.5)]);
    oracle.input(&lens).expect("the oracle takes it");
    oracle.step();
    assert!(!oracle.due(), "nothing is due after the lens's step");
    let want = oracle.run.record();
    assert_eq!(got.hashes.len(), 2, "only the two instants that stepped");
    let mut diffs = Vec::new();
    compare(&got, &want, &mut diffs);
    diffs.retain(|d| !d.contains("T native"));
    assert!(diffs.is_empty(), "disagreements:\n{}", diffs.join("\n"));
    replays(&fix, &got);
}

/// A driver of its own for the calls after close: the rig's driver frees the buffer at close (README:
/// "the buffer is the caller's"), and this probe calls after the close, so it keeps the buffer alive — the
/// calls after close must answer WB_BAD_CALL without touching memory the caller may still hold.
const AFTER_CLOSE: &str = r#"
#include "@P@.c"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
static wb_host h;
static unsigned char *buf;
static FILE *rec;
static @P@_run *run;
static int sink(void *ctx, const char *t, size_t n) {
  (void)ctx;
  return fwrite(t, 1, n, rec) == n ? 0 : 1;
}
int main(int argc, char **argv) {
  static char line[1024];
  wb_status s;
  (void)argc;
  h.ctx = NULL;
  buf = malloc((size_t)1 << 22);
  rec = fopen(argv[1], "wb");
  wb_options o;
  memset(&o, 0, sizeof o);
  o.seed = 3;
  o.record = sink;
  s = @P@_open(buf, (size_t)1 << 22, &h, &o, &run);
  printf("open %d\n", s);
  while (fgets(line, sizeof line, stdin)) {
    if (!strcmp(line, "STEP\n")) { s = @P@_step(run); printf("step %d\n", s); }
    else if (!strcmp(line, "GIVE\n")) { s = @GIVE@; printf("give %d\n", s); }
    else if (!strcmp(line, "CLOSE\n")) { s = @P@_close(run); printf("close %d\n", s); }
  }
  if (rec) fclose(rec);
  free(buf);
  return 0;
}
"#;

/// The calls after `close`: a give, a step and a second close all answer `WB_BAD_CALL`, and the record is
/// untouched — the file holds the same bytes a clean close left, so no sink was called after it.
#[test]
fn the_calls_after_close_touch_nothing_and_the_record_stays_whole() {
    let mut fix = Fixture::source("slice", SLICE);
    let Some((_, exe)) = compilers().into_iter().next() else {
        eprintln!("skipping: no C compiler");
        return;
    };
    let b = build(&mut fix);
    let name = format!("{}_give_tap", b.prefix);
    let proto =
        b.s.header
            .protos
            .iter()
            .find(|x| x.name == name)
            .unwrap_or_else(|| panic!("no {name}"));
    // the same give the clean run gives, in the prototype's order: x = 0.5, kind = 1, n = 2, note = "z"
    let lits = ["0.5".to_string(), "1".to_string(), "2".to_string(), "\"z\"".to_string()];
    let mut call = format!("{name}(run");
    for (i, a) in proto.params[1..].iter().enumerate() {
        let lit = &lits[i];
        let conv = match a.ty.as_str() {
            "double" | "float" => format!("({}){lit}", a.ty),
            "const char *" => lit.clone(),
            t => format!("({t}){lit}"),
        };
        call.push_str(&format!(", {conv}"));
    }
    call.push(')');
    let main = AFTER_CLOSE.replace("@P@", &b.prefix).replace("@GIVE@", &call);
    let dir = scratch("record-after-close");
    let bin = compile_driver(&b, &main, &exe, &["-O1", "-fsanitize=address,undefined"]);
    let clean = dir.join("clean.json");
    let after = dir.join("after.json");
    // the clean run through the rig: open, an idle step, a give, a step, close
    let Some(r) = rig(Fixture::source("slice", SLICE), &["give_tap"]) else {
        return;
    };
    let clean_script = format!(
        "REC {}\nOPEN 3\nSTEP 0 0\n{}STEP 0 0\nCLOSE\n",
        clean.display(),
        r.give("give_tap", &["0.5", "1", "2", &hex_tok("z")])
    );
    let out = r.play(&clean_script);
    assert_eq!(
        out.statuses("step"),
        [1, 0],
        "the first step is idle, the step after the give runs: {}",
        out.0
    );
    // the same run through the after-close driver: the same, then the calls after the close
    let mut child = Command::new(&bin)
        .arg(after.display().to_string())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawns");
    let mut stdin = child.stdin.take().expect("stdin");
    stdin
        .write_all(b"STEP\nGIVE\nSTEP\nCLOSE\nGIVE\nSTEP\nCLOSE\n")
        .expect("writes");
    drop(stdin);
    let out = child.wait_with_output().expect("runs");
    assert!(
        out.status.success(),
        "the driver ended {:?}: {}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    let said = Out(String::from_utf8(out.stdout).expect("utf-8"));
    assert_eq!(
        said.statuses("step"),
        [1, 0, 6],
        "the step after the close is refused: {}",
        said.0
    );
    assert_eq!(
        said.statuses("give"),
        [0, 6],
        "the give after the close is refused: {}",
        said.0
    );
    assert_eq!(
        said.statuses("close"),
        [0, 6],
        "the second close is refused: {}",
        said.0
    );
    let a = std::fs::read(&clean).expect("the clean record");
    let b2 = std::fs::read(&after).expect("the after-close record");
    assert_eq!(a, b2, "the record is untouched by the calls after the close");
    let (_, got) = read(&clean);
    replays(&fix, &got);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The calls after a trap: a step answers `WB_BAD_CALL`, the trap is still readable, the record holds what
/// the close wrote (the run stopped; nothing more is applied), and it replays to the same stop.
#[test]
fn the_calls_after_a_trap_touch_nothing_and_the_record_replays() {
    let fix = Fixture::source("traps", TRAPS_FOURTH);
    let Some(r) = rig(Fixture::source("traps", TRAPS_FOURTH), &[]) else {
        return;
    };
    let path = r.path("after-trap.json");
    let mut script = format!("REC {}\nOPEN 0\n", path.display());
    for _ in 0..4 {
        script += "STEP 0 0\n";
    }
    // the two extra steps after the trap, then the trap read and the close
    script += "STEP 0 0\nSTEP 0 0\nTRAP\nCLOSE\n";
    let out = r.play(&script);
    assert_eq!(
        out.statuses("step"),
        [0, 0, 0, 2, 6, 6],
        "the fourth step traps, the ones after it are refused: {}",
        out.0
    );
    assert!(out.0.contains("trap "), "the trap is readable: {}", out.0);
    assert_eq!(out.statuses("close"), [0], "close is safe after a trap: {}", out.0);
    let (_, got) = read(&path);
    assert_eq!(
        got.stopped.map(|t| t.text()).as_deref(),
        Some("3/2"),
        "where it stopped"
    );
    assert_eq!(got.hashes.len(), 3, "the three steps that ran");
    replays(&fix, &got);
}

// ---- the record's JSON: escaping ----

/// A text input holding what JSON must escape: a quote, a backslash, control characters (0x01, 0x1f), a
/// newline, and a non-BMP character (U+1F000, four UTF-8 bytes). The record carries it as the page's JSON
/// does (the two records' inputs are the same Value once parsed) and it replays. A NUL cannot be given: a
/// C string ends at it, so the give never carries one.
#[test]
fn a_texts_awkward_characters_are_escaped_in_the_record_as_the_page_writes_them() {
    let fix = Fixture::source("slice", SLICE);
    let gives = ["give_tap", "set_lens"];
    let Some(r) = rig(Fixture::source("slice", SLICE), &gives) else {
        return;
    };
    let path = r.path("escapes.json");
    let note = "q\"b\\\\c\u{1}\u{1f}\nx\u{3}yz \u{1F000}";
    let script = format!(
        "REC {}\nOPEN 3\nSTEP 0 0\n{}STEP 0 0\nCLOSE\n",
        path.display(),
        r.give("give_tap", &["0.5", "2", "7", &hex_tok(note)]),
    );
    let out = r.play(&script);
    assert_eq!(
        out.statuses("step"),
        [1, 0],
        "the first step is idle, the step after the give runs: {}",
        out.0
    );
    let text = std::fs::read_to_string(&path).expect("the record");
    // no raw control character in the record's text (a strict reader refuses one, and it parses)
    assert!(
        !text.bytes().any(|b| b < 0x20 && b != b'\n'),
        "a raw control character is in the record"
    );
    let (_, got) = read(&path);
    // the oracle given the same Value logs the same input
    let mut oracle = Oracle::new(&fix, 3);
    let value = Value::object(vec![
        ("x", Value::Number(0.5)),
        ("kind", Value::string("c")),
        ("n", Value::Number(7.0)),
        ("note", Value::string(note)),
    ]);
    oracle
        .run
        .input(wb_run::Input::event(oracle.next(), "tap", value.clone()))
        .expect("the oracle takes it");
    oracle.step();
    let want = oracle.run.record();
    let mut diffs = Vec::new();
    compare(&got, &want, &mut diffs);
    diffs.retain(|d| !d.contains("T native"));
    assert!(diffs.is_empty(), "disagreements:\n{}", diffs.join("\n"));
    // and the note survives the round trip whole
    let logged = got
        .log
        .inputs
        .iter()
        .find(|i| i.name == "tap")
        .expect("the tap is in the log");
    let lv = logged.json_value();
    let got_note = lv.get("note").and_then(Value::as_str).expect("the note");
    assert_eq!(got_note, note, "the note reads back whole");
    replays(&fix, &got);
}

// ---- blobs: the base64 at every padding ----

/// A blob of every length around the padding cases (0, 1, 2, 3, 4 bytes) and the 3072-byte base64 chunking
/// boundary: the record carries it as the page's writer writes it (`wb_base::base64::encode`, which the
/// page's record uses), `RunRecord::from_json` accepts it (it checks the bytes against the hash), and a
/// clean run replays.
#[test]
fn a_blobs_base64_is_right_at_every_padding_and_chunk_boundary() {
    let fix = Fixture::example("csv-explorer", "program.bench");
    let Some(r) = rig(Fixture::example("csv-explorer", "program.bench"), &["give_source"]) else {
        return;
    };
    // a prefix of the real header, then stretches past the chunking's first boundary and to 128 KiB
    let header = b"id,name,qty,note\n";
    let lengths = [0usize, 1, 2, 3, 4, 3071, 3072, 3073, 128 * 1024];
    for (k, len) in lengths.iter().enumerate() {
        let bytes: Vec<u8> = if *len <= header.len() {
            header[..*len].to_vec()
        } else {
            let mut v = header.to_vec();
            while v.len() < *len {
                v.push(b'0');
            }
            v.truncate(*len);
            v
        };
        let (hash, size) = bench_rt::blob::put(bytes.clone());
        assert_eq!(size as usize, bytes.len());
        let path = r.path(&format!("blob-{k}.json"));
        let script = format!(
            "REC {}\nOPEN 0\nBLOB 1 {} {} {}\nSTEP 0 0\n{}STEP 0 0\nCLOSE\n",
            path.display(),
            bytes.len(),
            hash,
            bytes.iter().map(|b| format!("{b:02x}")).collect::<String>(),
            r.give("give_source", &[&hex_tok("rows.csv"), "-", "1"]),
        );
        let out = r.play(&script);
        assert_eq!(out.statuses("open"), [0], "blob {len}: {}", out.0);
        assert_eq!(out.statuses("give"), [0], "blob {len}: {}", out.0);
        let text = std::fs::read_to_string(&path).expect("the record");
        let value = parse(&text).unwrap_or_else(|e| panic!("blob {len}: the record is not JSON: {e:?}"));
        // from_json reads the blobs: each checked against its hash
        let got = RunRecord::from_json(&value).unwrap_or_else(|e| panic!("blob {len}: {e}"));
        let blobs = value.get("blobs").expect("the record has the blob");
        let Value::Object(fields) = blobs else {
            panic!("blobs is not an object");
        };
        assert_eq!(fields.len(), 1, "blob {len}: one blob");
        let b64 = fields
            .iter()
            .next()
            .expect("one")
            .1
            .as_str()
            .expect("base64 text")
            .to_string();
        assert_eq!(
            b64,
            wb_base::base64::encode(&bytes),
            "blob {len}: the base64 is the page's"
        );
        // the log names it
        let named = got
            .log
            .inputs
            .iter()
            .any(|i| canonical(&i.json_value()).contains(&hash));
        assert!(named, "blob {len}: the log names it");
        // a clean run replays; a trapped one is the trap probe's business
        if out.statuses("step").iter().all(|s| *s == 0) {
            replays(&fix, &got);
        }
    }
}

// ---- two sets before one step ----

/// Two sets of a value input before one step, the second overwriting the first: the native run logs only
/// the effective value (README: "A value input is logged when its value differs from what the last step
/// read"), where the page logs every set; the native record replays, and the replay reads the value the
/// run read. A documented difference, replay-safe, pinned here.
#[test]
fn two_sets_before_a_step_log_only_the_effective_value_and_replay() {
    let fix = Fixture::source("slice", SLICE);
    let gives = ["give_tap", "set_lens"];
    let Some(r) = rig(Fixture::source("slice", SLICE), &gives) else {
        return;
    };
    let path = r.path("two-sets.json");
    let script = format!(
        "REC {}\nOPEN 3\n{}{}STEP 0 0\nCLOSE\n",
        path.display(),
        r.give("set_lens", &["0.75"]),
        r.give("set_lens", &["2.5"]),
    );
    let out = r.play(&script);
    assert_eq!(out.statuses("open"), [0], "{}", out.0);
    assert_eq!(out.statuses("give"), [0, 0], "both sets are taken: {}", out.0);
    assert_eq!(
        out.statuses("step"),
        [0],
        "the set wakes the clock and the step runs: {}",
        out.0
    );
    let (_, got) = read(&path);
    let lens: Vec<_> = got.log.inputs.iter().filter(|i| i.name == "lens").collect();
    assert_eq!(
        lens.len(),
        1,
        "only the effective value is logged: {}",
        canonical(&got.log.to_json())
    );
    assert_eq!(canonical(&lens[0].json_value()), "2.5", "the value the step reads");
    // the page logs every set: both of them
    let mut oracle = Oracle::new(&fix, 3);
    oracle
        .input(&Op::set("set_lens", "lens", &[], vec![Arg::F(0.75)]))
        .expect("the oracle takes it");
    oracle
        .input(&Op::set("set_lens", "lens", &[], vec![Arg::F(2.5)]))
        .expect("the oracle takes it");
    oracle.step();
    let want = oracle.run.record();
    assert_eq!(
        want.log.inputs.iter().filter(|i| i.name == "lens").count(),
        2,
        "the page logs both sets"
    );
    replays(&fix, &got);
}

// ---- a sink that fails mid-record ----

/// A sink that fails partway through a run: the record ends at the failure (said once through `note`),
/// the run goes on and closes, and the file holds what streamed before the failure — not a whole record,
/// which no reader can take as one.
#[test]
fn a_sink_that_fails_mid_record_leaves_what_streamed_and_the_run_goes_on() {
    let Some(r) = rig(Fixture::source("walk", WALK), &[]) else {
        return;
    };
    let path = r.path("failing-sink.json");
    let script = format!(
        "REC {}\nOPEN 0\nSTEP 0 0\nSTEP 0 0\nFAIL\nSTEP 0 0\nCLOSE\n",
        path.display()
    );
    let out = r.play(&script);
    assert_eq!(out.statuses("open"), [0], "{}", out.0);
    assert_eq!(out.statuses("step"), [0, 0, 0], "the run goes on: {}", out.0);
    assert_eq!(out.statuses("close"), [0], "close is safe: {}", out.0);
    let said: Vec<_> = out.notes().into_iter().filter(|(c, _)| c == "record").collect();
    assert_eq!(said.len(), 1, "said once: {}", out.0);
    assert!(said[0].1.contains("incomplete"), "{}", out.0);
    let text = std::fs::read_to_string(&path).expect("the record file");
    assert!(!text.is_empty(), "what streamed before the failure is there");
    assert!(parse(&text).is_err(), "what streamed is not a whole record: {text}");
}

// ---- two runs recording at once, and a run dropped without close ----

/// A two-run driver: two runs of one Program open at once, each streaming to its own sink, interleaved.
const TWO: &str = r#"
#include "@P@.c"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
static wb_host h;
static unsigned char *bufs[2];
static FILE *recs[2];
static @P@_run *runs[2];
static int sink(void *ctx, const char *t, size_t n) {
  long *slot = (long *)ctx;
  return fwrite(t, 1, n, recs[*slot]) == n ? 0 : 1;
}
int main(void) {
  static char line[1024];
  h.ctx = NULL;
  while (fgets(line, sizeof line, stdin)) {
    char cmd[16], path[512];
    long slot, seed;
    if (sscanf(line, "%15s", cmd) != 1) continue;
    wb_status s = WB_BAD_CALL;
    if (!strcmp(cmd, "OPEN") && sscanf(line + strlen(cmd), "%ld %ld %511s", &slot, &seed, path) == 3) {
      bufs[slot] = malloc((size_t)1 << 22);
      recs[slot] = fopen(path, "wb");
      wb_options o;
      memset(&o, 0, sizeof o);
      o.seed = (uint32_t)seed;
      o.record = sink;
      o.record_ctx = &slot;
      s = @P@_open(bufs[slot], (size_t)1 << 22, &h, &o, &runs[slot]);
      printf("open %d\n", s);
    } else if (!strcmp(cmd, "STEP") && sscanf(line + strlen(cmd), "%ld", &slot) == 1) {
      s = @P@_step(runs[slot]);
      printf("step %d\n", s);
    } else if (!strcmp(cmd, "CLOSE") && sscanf(line + strlen(cmd), "%ld", &slot) == 1) {
      s = @P@_close(runs[slot]);
      printf("close %d\n", s);
      if (recs[slot]) { fclose(recs[slot]); recs[slot] = NULL; }
      free(bufs[slot]); bufs[slot] = NULL;
    }
  }
  return 0;
}
"#;

/// Two runs of one Program open at once, each recording to its own sink, interleaved: each record is the
/// page's record of its run (the record's state is the run's; nothing is shared).
#[test]
fn two_runs_record_into_two_sinks_at_once() {
    let mut fix = Fixture::source("walk", WALK);
    let Some((_, exe)) = compilers().into_iter().next() else {
        eprintln!("skipping: no C compiler");
        return;
    };
    let b = build(&mut fix);
    let p = b.prefix.clone();
    let main = TWO.replace("@P@", &p);
    let dir = scratch("record-two");
    let bin = compile_driver(&b, &main, &exe, &["-O1"]);
    let (p0, p1) = (dir.join("two-0.json"), dir.join("two-1.json"));
    let script = format!(
        "OPEN 0 42 {}\nOPEN 1 7 {}\nSTEP 0\nSTEP 1\nSTEP 0\nSTEP 1\nSTEP 0\nCLOSE 0\nSTEP 1\nCLOSE 1\n",
        p0.display(),
        p1.display()
    );
    let mut child = Command::new(&bin)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawns");
    let mut stdin = child.stdin.take().expect("stdin");
    stdin.write_all(script.as_bytes()).expect("writes");
    drop(stdin);
    let out = child.wait_with_output().expect("runs");
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let said = String::from_utf8(out.stdout).expect("utf-8");
    assert!(said.contains("open 0") && said.contains("close 0"), "{said}");
    assert!(!said.contains("open 5") && !said.contains("open 6"), "{said}");
    let mut o0 = Oracle::new(&fix, 42);
    let mut o1 = Oracle::new(&fix, 7);
    // run 0 steps three times (STEP 0 at lines 1, 3, 5), run 1 three times (STEP 1 at 2, 4, 7)
    for _ in 0..3 {
        o0.step();
        o1.step();
    }
    let (_, got0) = read(&p0);
    let (_, got1) = read(&p1);
    same_as_oracle(&got0, &o0.run.record());
    same_as_oracle(&got1, &o1.run.record());
    replays(&fix, &got0);
    replays(&fix, &got1);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A run dropped without `close`: the process ends, the record file holds what streamed (the opening and
/// the steps so far) and nothing more — not a whole record, which is the contract ("the record is whole
/// once `close` has returned"). No crash, and no half record that reads as a record.
#[test]
fn a_run_dropped_without_close_writes_no_whole_record() {
    let Some(r) = rig(Fixture::source("walk", WALK), &[]) else {
        return;
    };
    let path = r.path("dropped.json");
    let mut script = format!("REC {}\nOPEN 5\n", path.display());
    for _ in 0..3 {
        script += "STEP 0 0\n";
    }
    // no CLOSE: the driver ends at end of input
    let out = r.play(&script);
    assert!(out.statuses("step").iter().all(|s| *s == 0), "{}", out.0);
    let text = std::fs::read_to_string(&path).expect("the record file");
    assert!(!text.is_empty(), "the opening streamed");
    assert!(parse(&text).is_err(), "what streamed is not a whole record: {text}");
}

// ---- the memory of a recording run ----

/// `play_with`: the rig's driver with a chosen buffer size (Rig::play fixes it at 16 MiB).
fn play_with(r: &Rig, script: &str, bufsize: usize) -> Out {
    let mut child = Command::new(&r.bin)
        .arg(bufsize.to_string())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawns");
    let mut stdin = child.stdin.take().expect("stdin");
    let text = script.to_string();
    let writer = std::thread::spawn(move || {
        let _ = stdin.write_all(text.as_bytes());
    });
    let out = child.wait_with_output().expect("runs");
    let _ = writer.join();
    assert!(
        out.status.success(),
        "the driver ended {:?}: {}\n{}",
        out.status,
        String::from_utf8_lossy(&out.stderr),
        String::from_utf8_lossy(&out.stdout)
    );
    Out(String::from_utf8(out.stdout).expect("utf-8"))
}

/// A recording run's inputs wait in the run's memory until `close`, growing without bound: a buffer too
/// small for them traps `memory` (WB_TRAPPED) at the call that needed it — the run is discarded, every
/// later call answers WB_BAD_CALL, `close` is safe, and the process ends clean (under the sanitizers).
#[test]
fn a_run_too_small_for_its_record_traps_memory_and_not_worse() {
    let gives = ["give_tap", "set_lens"];
    let Some(r) = rig(Fixture::source("slice", SLICE), &gives) else {
        return;
    };
    let path = r.path("small.json");
    let mut script = format!("REC {}\n", path.display());
    script += "OPEN 0\n";
    for _ in 0..1500 {
        script += &r.give("give_tap", &["0.5", "1", "2", &hex_tok("z")]);
        script += "STEP 0 0\n";
    }
    script += "CLOSE\n";
    let out = play_with(&r, &script, 1 << 17);
    let steps = out.statuses("step");
    let open = out.statuses("open");
    assert_eq!(open, [0], "the run opens at 128 KiB: {}", out.0);
    let trap = steps
        .iter()
        .position(|s| *s == 2)
        .unwrap_or_else(|| panic!("the run never trapped after {} steps", steps.len()));
    // after the trap every step answers WB_BAD_CALL (6) or WB_TRAPPED (2), never OK
    assert!(
        steps[trap..].iter().all(|s| *s == 2 || *s == 6),
        "after the memory trap, no call succeeds: {:?}",
        &steps[trap..]
    );
    assert_eq!(out.statuses("close"), [0], "close is safe after a trap: {}", out.0);
    // what the record holds after a memory trap is the run's to lose; note whether it reads
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let reads = parse(&text).ok().and_then(|v| RunRecord::from_json(&v).ok());
    println!(
        "the memory trap came after {trap} steps; the record after it is {}",
        if reads.is_some() {
            "a whole record"
        } else {
            "not a whole record"
        }
    );
}

// ---- what a run that saves cannot be recorded ----

/// A Program that saves: `open` with a record answers `WB_BAD_CALL` and says why through `note`, and
/// nothing is written — the record file stays empty (the Decode and Encode requests go through the same
/// check: `nreqs` counts all three, `src/session/ports.rs`'s `requests`).
#[test]
fn a_program_that_saves_writes_nothing_when_a_record_is_asked_for() {
    let Some(r) = rig(
        Fixture::source("notes", NOTES),
        &["give_note", "give_source", "give_export"],
    ) else {
        return;
    };
    let path = r.path("notes-refused.json");
    let out = r.play(&format!("REC {}\nOPEN 0\n", path.display()));
    assert_eq!(out.statuses("open"), [6], "WB_BAD_CALL: {}", out.0);
    assert_eq!(out.notes().len(), 1, "{}", out.0);
    assert_eq!(out.notes()[0].0, "record");
    assert!(out.notes()[0].1.contains("saves or pictures"), "{}", out.0);
    let meta = std::fs::metadata(&path).expect("the driver opened the file");
    assert_eq!(meta.len(), 0, "nothing was written to the sink: {} bytes", meta.len());
    // with no sink, the Program opens as it always did
    let out = r.play("OPEN 0\n");
    assert_eq!(out.statuses("open"), [0], "no sink, no record, no refusal: {}", out.0);
}
