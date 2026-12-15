//! A review probe of 3f18e0ab (the record logs Save outcomes): the same inputs run through the C export and
//! through wb-run, printing EVERY disagreement of the two records rather than stopping at the first.
//! The scenarios are the ones record_saves.rs does not reach: two saves a step on a tick under a
//! millisecond, a trap with outcomes still waiting, a clock of exactly a millisecond, an empty file, and a
//! host reason no JSON writer would enjoy.

use crate::fixtures::Fixture;
use crate::host::{E0, Headless};
use crate::record::{read, replays, rig, same_as_oracle};
use wb_base::Value;
use wb_base::json::{canonical, parse};
use wb_run::{Outcome, Run, RunOptions, RunRecord};

/// Every disagreement of two records, as words: the head, each step, each input and the blobs.
fn diff(got: &RunRecord, want: &RunRecord, got_text: &str, want_text: &str) -> Vec<String> {
    let mut d = Vec::new();
    if got.init != want.init {
        d.push(format!("init: {:?} vs {:?}", got.init, want.init));
    }
    if got.t != want.t {
        d.push(format!("T: {} vs {}", got.t.text(), want.t.text()));
    }
    if got.stopped != want.stopped {
        d.push(format!(
            "stopped: {:?} vs {:?}",
            got.stopped.map(|s| s.text()),
            want.stopped.map(|s| s.text())
        ));
    }
    // the oracle's record hashes every step; the C record hashes at checkpoints, so a hash is compared
    // only where the C record kept one (same_as_oracle checks the checkpoint property itself).
    if got.hashes.len() != want.hashes.len() {
        d.push(format!("steps: {} vs {}", got.hashes.len(), want.hashes.len()));
    }
    for (k, (g, w)) in got.hashes.iter().zip(&want.hashes).enumerate() {
        if g.t != w.t {
            d.push(format!("step {k}: T {} vs {}", g.t.text(), w.t.text()));
        }
        if g.hash.is_some() && g.hash != w.hash {
            d.push(format!("step {k} ({}): hash differs", g.t.text()));
        }
        if g.inputs != w.inputs {
            d.push(format!("step {k}: inputs {:?} vs {:?}", g.inputs, w.inputs));
        }
    }
    if got.log.program != want.log.program {
        d.push(format!("program: {} vs {}", got.log.program, want.log.program));
    }
    if got.log.seed != want.log.seed {
        d.push(format!("seed: {} vs {}", got.log.seed, want.log.seed));
    }
    if got.log.inputs.len() != want.log.inputs.len() {
        d.push(format!("inputs: {} vs {}", got.log.inputs.len(), want.log.inputs.len()));
    }
    for (k, (g, w)) in got.log.inputs.iter().zip(&want.log.inputs).enumerate() {
        if g != w {
            d.push(format!(
                "input {k}:\n    got  T {} {:?} {:?}\n    want T {} {:?} {:?}",
                g.t.text(),
                g.kind,
                canonical(&g.json_value()),
                w.t.text(),
                w.kind,
                canonical(&w.json_value())
            ));
        }
    }
    let (gb, wb) = (blobs(got_text), blobs(want_text));
    if canonical(&gb) != canonical(&wb) {
        d.push(format!(
            "blobs:\n    got  {}\n    want {}",
            canonical(&gb),
            canonical(&wb)
        ));
    }
    d
}

/// The record's blobs object, or an empty one when it has none.
fn blobs(text: &str) -> Value {
    match parse(text) {
        Ok(v) => v.get("blobs").cloned().unwrap_or_else(|| Value::object::<&str>([])),
        Err(e) => Value::string(format!("(the record is not JSON: {e:?})")),
    }
}

/// Holds one record to the oracle's, printing every disagreement and replaying it either way.
fn hold(label: &str, fix: &Fixture, path: &std::path::Path, want: &RunRecord) {
    let (text, got) = read(path);
    let d = diff(&got, want, &text, &want.to_text());
    if !d.is_empty() {
        panic!("{label}: {} disagreement(s):\n{}", d.len(), d.join("\n"));
    }
    same_as_oracle(&got, want);
    replays(fix, &got);
}

/// Two saves a step on a tick under a millisecond: both wait, both are stamped a millisecond after their
/// request, and the third save is the first one's bytes again, so the record keeps the file once.
const TWO: &str = r#"
use host { Save, Saved }
record State { n: int = 0, done: int = 0 }
pub builder Two {}
pub language Two {
  fn clock(p: Two) -> Clock { return .tick(seconds: 0.0003) }
  fn init(p: Two) -> State { return State() }
  fn step(st: inout State, p: Two, saves: inout [Save max 3], outcomes: [Saved max 4]) {
    st.n += 1
    if st.n <= 2 {
      saves.push(Save(name: "a.txt", media: "text/plain", bytes: Bytes([65])))
      saves.push(Save(name: "b.txt", media: "text/plain", bytes: Bytes([66])))
      saves.push(Save(name: "a-again.txt", media: "text/plain", bytes: Bytes([65])))
    }
    for o in outcomes { st.done += 1 }
  }
}
pub let two = Two()
"#;

#[test]
fn two_saves_a_step_on_a_fast_tick_agree_with_the_oracle() {
    let fix = Fixture::source("two", TWO);
    let Some(rig) = rig(Fixture::source("two", TWO), &[]) else {
        return;
    };
    let path = rig.path("two.json");
    let mut script = format!("REC {}\nOPEN 0\nSAVE 0 -\n", path.display());
    let mut oracle = Headless::open(&fix, E0, None);
    for _ in 0..10 {
        script += "STEP 0 0\n";
        oracle.step(&[]);
    }
    script += "CLOSE\n";
    let out = rig.play(&script);
    assert!(out.statuses("step").iter().all(|s| *s == 0), "{}", out.0);
    assert!(out.notes().is_empty(), "{}", out.0);
    hold("two saves a step", &fix, &path, &oracle.run.record());
}

/// A clock of exactly a millisecond: the outcome is not late (its instant is the next step's), and an empty
/// file is saved and done, so the record carries one empty blob.
const MILL: &str = r#"
use host { Save, Saved }
record State { n: int = 0, done: int = 0 }
pub builder Mill {}
pub language Mill {
  fn clock(p: Mill) -> Clock { return .tick(seconds: 0.001) }
  fn init(p: Mill) -> State { return State() }
  fn step(st: inout State, p: Mill, saves: inout [Save max 1], outcomes: [Saved max 1]) {
    st.n += 1
    if st.n <= 4 { saves.push(Save(name: "m.txt", media: "text/plain", bytes: Bytes([u8(48 + st.n)]))) }
    if st.n == 5 { saves.push(Save(name: "e.txt", media: "application/octet-stream", bytes: Bytes(count: 0))) }
    for o in outcomes { st.done += 1 }
  }
}
pub let mill = Mill()
"#;

#[test]
fn a_clock_of_exactly_a_millisecond_and_an_empty_file_agree_with_the_oracle() {
    let fix = Fixture::source("mill", MILL);
    let Some(rig) = rig(Fixture::source("mill", MILL), &[]) else {
        return;
    };
    let path = rig.path("mill.json");
    let mut script = format!("REC {}\nOPEN 0\nSAVE 0 -\n", path.display());
    let mut oracle = Headless::open(&fix, E0, None);
    for _ in 0..8 {
        script += "STEP 0 0\n";
        oracle.step(&[]);
    }
    script += "CLOSE\n";
    let out = rig.play(&script);
    assert!(out.statuses("step").iter().all(|s| *s == 0), "{}", out.0);
    assert!(out.notes().is_empty(), "{}", out.0);
    hold("a millisecond clock", &fix, &path, &oracle.run.record());
}

/// Outcomes still waiting when the run traps: a save a step under a millisecond, then a trap. The record ends
/// at the last step that committed, the waiting outcomes are inputs after it, and it replays.
const TRAP_SAVE: &str = r#"
use host { Save, Saved }
record State { n: int = 0, q: int = 0, done: int = 0 }
pub builder TrapSave {}
pub language TrapSave {
  fn clock(p: TrapSave) -> Clock { return .tick(seconds: 0.0003) }
  fn init(p: TrapSave) -> State { return State() }
  fn step(st: inout State, p: TrapSave, saves: inout [Save max 1], outcomes: [Saved max 2]) {
    st.n += 1
    if st.n <= 2 { saves.push(Save(name: "a.txt", media: "text/plain", bytes: Bytes([65]))) }
    st.q = 100 / (4 - st.n)
    for o in outcomes { st.done += 1 }
  }
}
pub let trapsave = TrapSave()
"#;

#[test]
fn outcomes_waiting_when_the_run_traps_agree_with_the_oracle() {
    let fix = Fixture::source("trapsave", TRAP_SAVE);
    let Some(rig) = rig(Fixture::source("trapsave", TRAP_SAVE), &[]) else {
        return;
    };
    let path = rig.path("trapsave.json");
    let mut script = format!("REC {}\nOPEN 0\nSAVE 0 -\n", path.display());
    for _ in 0..4 {
        script += "STEP 0 0\n";
    }
    script += "TRAP\nCLOSE\n";
    let out = rig.play(&script);
    assert_eq!(out.statuses("step"), [0, 0, 0, 2], "{}", out.0);
    let mut run = Run::start(fix.ck, &fix.program, RunOptions::default()).expect("the oracle starts");
    let period = run.clock().period().expect("a tick clock");
    for k in 0..4i64 {
        let t = period.times(k).expect("time");
        if run.run_until(t).is_err() {
            break;
        }
        for asked in run.take_requests() {
            run.answer(&asked, &Outcome::Done);
        }
    }
    hold("outcomes waiting at a trap", &fix, &path, &run.record());
}

/// A host reason with a control character, a quote, a tab, DEL and a non-ASCII character, and a save with no
/// slot (not offered) beside it: both outcomes, their reasons and their files agree with the oracle.
const WHY: &str = r#"
use host { Save, Saved }
record State { n: int = 0, last: String = "" }
pub builder Odd {}
pub language Odd {
  fn clock(p: Odd) -> Clock { return .tick(seconds: 0.01) }
  fn init(p: Odd) -> State { return State() }
  fn step(st: inout State, p: Odd, saves: inout [Save max 2], outcomes: [Saved max 2]) {
    st.n += 1
    if st.n == 1 {
      saves.push(Save(name: "empty.bin", media: "application/octet-stream", bytes: Bytes(count: 0)))
      saves.push(Save(name: "x.bin", media: "application/octet-stream", bytes: Bytes([1, 2, 3])))
    }
    if st.n == 3 { saves.push(Save(name: "again.bin", media: "application/octet-stream", bytes: Bytes(count: 0))) }
    for o in outcomes {
      match o {
        .done(request) => { st.last = request.name }
        .refused(request, why) => { st.last = "refused" }
        .failed(request, why) => { st.last = why }
      }
    }
  }
}
pub let odd = Odd()
"#;

#[test]
fn a_hard_reason_and_an_empty_file_agree_with_the_oracle() {
    let fix = Fixture::source("odd", WHY);
    let Some(rig) = rig(Fixture::source("odd", WHY), &[]) else {
        return;
    };
    let path = rig.path("odd.json");
    // newline, quote, tab, DEL, e-acute (UTF-8 c3 a9) — built from bytes so no escape is needed here
    let why = String::from_utf8(vec![10, 34, 9, 127, 0xc3, 0xa9]).expect("utf-8");
    let why_hex: String = why.bytes().map(|b| format!("{b:02x}")).collect();
    let mut script = format!("REC {}\nOPEN 0\n", path.display());
    script += "STEP 0 0\n";
    script += &format!("SAVE 4 {why_hex}\n");
    script += "STEP 1 0\n";
    script += "STEP 2 0\n";
    script += "STEP 3 0\n";
    script += "CLOSE\n";
    let out = rig.play(&script);
    assert!(out.statuses("step").iter().all(|s| *s == 0), "{}", out.0);
    let mut oracle = Headless::open(&fix, E0, None);
    oracle.save = Outcome::Refused(wb_run::Refusal::NotOffered);
    oracle.step(&[]);
    oracle.save = Outcome::Failed(why.to_string());
    oracle.step(&[]);
    oracle.step(&[]);
    oracle.step(&[]);
    hold("a hard reason", &fix, &path, &oracle.run.record());
}

/// A memory trap is the buffer's own, which no replay has. wb-run has no buffer to fill, so the oracle above
/// cannot reach this: a save whose handling exhausts the run's memory must still leave a record that reads and
/// replays, ending at the last step that committed. This runs under the sanitizers, so a memory error or UB
/// here would abort the driver rather than fail an assertion.
const HEAVY: &str = r#"
use host { Save, Saved }
record State { n: int = 0, done: int = 0 }
pub builder Heavy2 {}
pub language Heavy2 {
  fn clock(p: Heavy2) -> Clock { return .tick(seconds: 1) }
  fn init(p: Heavy2) -> State { return State() }
  fn step(st: inout State, p: Heavy2, saves: inout [Save max 1], outcomes: [Saved max 1]) {
    st.n += 1
    if st.n == 2 { saves.push(Save(name: "f.bin", media: "application/octet-stream", bytes: Bytes(count: 60000))) }
    for o in outcomes { st.done += 1 }
  }
}
pub let heavy2 = Heavy2()
"#;

#[test]
fn a_memory_trap_while_handling_a_save_leaves_a_record_that_reads_and_replays() {
    let fix = Fixture::source("heavy2", HEAVY);
    let Some(rig) = rig(Fixture::source("heavy2", HEAVY), &[]) else {
        return;
    };
    let mut trapped = 0;
    for size in (80_000usize..240_000).step_by(8_000) {
        let path = rig.path(&format!("heavy2-{size}.json"));
        let script = format!("REC {}\nOPEN 0\nSAVE 0 -\nSTEP 0 0\nSTEP 1 0\nCLOSE\n", path.display());
        let out = rig.play_in(size, &script);
        if out.statuses("open") != [0] {
            continue;
        }
        // the save is pushed at the second step; a buffer that fills there or in what follows it traps
        if out.statuses("step") != [0, 2] {
            continue;
        }
        // read panics unless the record is JSON and reads as a RunRecord
        let (_, got) = read(&path);
        assert_eq!(got.stopped, None, "{size}: a memory trap is no stop of the run");
        replays(&fix, &got);
        trapped += 1;
    }
    assert!(trapped > 0, "no buffer trapped while a save was handled");
}
