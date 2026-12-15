//! The native record of a Program that saves (`c/record.c`): every `Save`'s outcome is a logged input, stamped
//! as `wb-run` stamps it, with the saved bytes held once by hash in `blobs`, so the record replays with no host.
//! The driver is `record.rs`'s, with `SAVE <outcome> <why>` to fill the host's `save` slot (NULL without it).

use crate::fixtures::Fixture;
use crate::host::{E0, Headless, NOTES, Out, bulk_of, hex_arg};
use crate::record::{Rig, SAN, cli_replay, read, replays, rig, rig_with, same_as_oracle, wb_bin, written};
use wb_base::Value;
use wb_base::json::{canonical, parse};
use wb_run::{Input, Outcome, Refusal, Run, RunOptions, RunRecord, Seconds};

/// A sensor logger (not a game): a reading a step, the log so far saved as CSV every third step, with a second
/// save of a fixed header beside it. It takes one outcome a step, so the second waits.
const LOGGER: &str = r#"
use host { Save, Saved }
record State { n: int = 0, csv: [u8 max 256] = [], done: int = 0, refused: int = 0, failed: int = 0, last: String = "" }
pub builder Logger {}
pub language Logger {
  fn clock(p: Logger) -> Clock { return .tick(seconds: 0.5) }
  fn init(p: Logger) -> State { return State() }
  fn step(st: inout State, p: Logger, saves: inout [Save max 2], outcomes: [Saved max 1]) {
    st.n += 1
    st.csv.push(u8(48 + st.n % 10))
    st.csv.push(u8(10))
    if st.n % 3 == 0 {
      saves.push(Save(name: "log.csv", media: "text/csv", bytes: Bytes(st.csv)))
      saves.push(Save(name: "head.csv", media: "text/csv", bytes: Bytes([116, 10])))
    }
    for o in outcomes {
      match o {
        .done(request) => {
          st.done += 1
          st.last = request.name
        }
        .refused(request, why) => { st.refused += 1 }
        .failed(request, why) => {
          st.failed += 1
          st.last = why
        }
      }
    }
  }
}
pub let logger = Logger()
"#;

const NOTES_GIVES: [&str; 3] = ["give_note", "give_source", "give_export"];

fn step_line(k: i64, period_ms: i64) -> String {
    format!("STEP {} 0\n", E0 + k * period_ms)
}

/// The one `blobs` object of a record's text.
fn blobs(text: &str) -> Value {
    parse(text).expect("json").get("blobs").expect("blobs").clone()
}

fn assert_clean(out: &Out) {
    assert!(out.statuses("step").iter().all(|s| *s == 0), "{}", out.0);
    assert!(out.notes().is_empty(), "no note: {:?}", out.notes());
    assert!(out.statuses("live").iter().all(|n| *n == 0), "a leak: {}", out.0);
}

/// The notes Program exports once a step, and the host answers each way it can: done, declined, too large,
/// failed, a name that needs no host to fail, and not offered. The last export's outcome arrives after the last
/// step. The text it saves is the file it was given, so one blob is both.
fn notes_record(name: &str) -> Option<(Rig, std::path::PathBuf, Out, RunRecord)> {
    let fix = Fixture::source("notes", NOTES);
    let rig = rig(Fixture::source("notes", NOTES), &NOTES_GIVES)?;
    let (hash, size) = bench_rt::blob::put(b"hi".to_vec());
    let path = rig.path(name);
    let bad = "the file name \"readme\" needs an extension and no `/`, `\\` or control character";
    // (the export's name, the C host's answer, its reason, what the oracle's host answers)
    let cases: [(&str, u32, &str, Outcome); 6] = [
        ("a.txt", 0, "-", Outcome::Done),
        ("b.txt", 2, "-", Outcome::Refused(Refusal::Declined)),
        ("c.txt", 3, "-", Outcome::Refused(Refusal::TooLarge)),
        (
            "d.txt",
            4,
            "disk \"full\"",
            Outcome::Failed("disk \"full\"".to_string()),
        ),
        ("readme", 0, "-", Outcome::Failed(bad.to_string())),
        ("e.txt", 1, "-", Outcome::Refused(Refusal::NotOffered)),
    ];
    let mut script = format!("REC {}\nOPEN 0\nBLOB 1 {size} {hash} 6869\n", path.display());
    script += &step_line(0, 1000);
    script += &rig.give("give_source", &[&hex_arg("hi.txt"), "-", "1"]);
    let mut oracle = Headless::open(&fix, E0, Some(&Value::object::<&str>([])));
    oracle.step(&[]);
    let file = format!(r#"{{"name":"hi.txt","media":"text/plain","blob":{{"size":"{size}","hash":"{hash}"}}}}"#);
    for (k, (export, code, why, outcome)) in cases.iter().enumerate() {
        let why = if *why == "-" { "-".to_string() } else { hex_arg(why) };
        script += &format!("SAVE {code} {why}\n");
        script += &rig.give("give_export", &[&hex_arg(export)]);
        script += &step_line(k as i64 + 1, 1000);
        oracle.save = outcome.clone();
        let input = canonical(&Value::object([("name", Value::string(*export))]));
        if k == 0 {
            oracle.step(&[("export", &input), ("source", &file)]);
        } else {
            oracle.step(&[("export", &input)]);
        }
    }
    script += "CLOSE\n";
    let out = rig.play(&script);
    assert_clean(&out);
    let (text, got) = read(&path);
    let want = oracle.run.record();
    same_as_oracle(&got, &want);
    assert_eq!(
        canonical(&blobs(&text)),
        canonical(&blobs(&want.to_text())),
        "the blobs"
    );
    assert_eq!(
        text.matches(&format!("\"{hash}\":\"")).count(),
        1,
        "given and saved, the blob is written once: {text}"
    );
    Some((rig, path, out, got))
}

#[test]
fn a_saving_programs_record_is_wb_runs_for_every_outcome_and_replays() {
    let Some((_, path, _, got)) = notes_record("notes.json") else {
        return;
    };
    let outcomes: Vec<String> = got
        .log
        .inputs
        .iter()
        .filter(|i| i.name == "saved")
        .map(|i| canonical(&i.json_value()))
        .collect();
    assert_eq!(outcomes.len(), 6, "one outcome for each export: {outcomes:?}");
    for (outcome, has) in outcomes.iter().zip([
        "\"done\"",
        "\"declined\"",
        "\"tooLarge\"",
        "disk",
        "needs an extension",
        "\"notOffered\"",
    ]) {
        assert!(outcome.contains(has), "{has} in {outcome}");
    }
    replays(&Fixture::source("notes", NOTES), &got);
    // a changed outcome is another run
    let (text, _) = read(&path);
    let changed = text.replacen("\"why\":\"declined\"", "\"why\":\"tooLarge\"", 1);
    assert_ne!(changed, text);
    let rec = RunRecord::from_json(&parse(&changed).expect("json")).expect("reads");
    let fix = Fixture::source("notes", NOTES);
    let r = wb_run::replay(fix.ck, &rec, RunOptions::default()).expect("replays");
    assert!(r.diverged.is_some(), "a changed outcome diverges");
}

/// A host with no `save` slot answers not offered, and that is what the record holds and replays.
#[test]
fn a_host_that_does_not_save_records_the_refusal_and_replays() {
    let fix = Fixture::source("logger", LOGGER);
    let Some(rig) = rig(Fixture::source("logger", LOGGER), &[]) else {
        return;
    };
    let path = rig.path("unsaved.json");
    let mut script = format!("REC {}\nOPEN 0\n", path.display());
    let mut oracle = Headless::open(&fix, E0, None);
    oracle.save = Outcome::Refused(Refusal::NotOffered);
    for k in 0..6 {
        script += &step_line(k, 500);
        oracle.step(&[]);
    }
    script += "CLOSE\n";
    assert_clean(&rig.play(&script));
    let (_, got) = read(&path);
    same_as_oracle(&got, &oracle.run.record());
    assert!(
        got.log
            .inputs
            .iter()
            .any(|i| canonical(&i.json_value()).contains("notOffered"))
    );
    replays(&fix, &got);
}

/// The logger's saves are distinct files that grow, two to a step with one outcome taken a step: each outcome is
/// stamped a millisecond after its request, whichever step reads it, and every file is in `blobs`.
#[test]
fn a_loggers_growing_csv_and_a_waiting_outcome_are_wb_runs_record() {
    let fix = Fixture::source("logger", LOGGER);
    let Some(rig) = rig(Fixture::source("logger", LOGGER), &[]) else {
        return;
    };
    let path = rig.path("logger.json");
    let mut script = format!("REC {}\nOPEN 0\nSAVE 0 -\n", path.display());
    let mut oracle = Headless::open(&fix, E0, None);
    for k in 0..12 {
        script += &step_line(k, 500);
        oracle.step(&[]);
    }
    script += "CLOSE\n";
    assert_clean(&rig.play(&script));
    let (text, got) = read(&path);
    let want = oracle.run.record();
    same_as_oracle(&got, &want);
    assert_eq!(canonical(&blobs(&text)), canonical(&blobs(&want.to_text())));
    assert!(
        matches!(blobs(&text), Value::Object(o) if o.len() == 5),
        "four logs and one header"
    );
    replays(&fix, &got);
}

const DEMAND: &str = r#"
use host { Save, Saved }
record Go { name: String = "a.txt" }
record State { asked: int = 0, done: int = 0, refused: int = 0, last: String = "" }
pub builder Asks {}
pub language Asks {
  fn clock(p: Asks) -> Clock { return .demand }
  fn init(p: Asks) -> State { return State() }
  fn step(st: inout State, p: Asks, go: [Go max 4], saves: inout [Save max 4], outcomes: [Saved max 4]) {
    for g in go {
      st.asked += 1
      saves.push(Save(name: g.name, media: "text/plain", bytes: Bytes([65])))
    }
    for o in outcomes {
      match o {
        .done(request) => {
          st.done += 1
          st.last = request.name
        }
        .refused(request, why) => { st.refused += 1 }
        .failed(request, why) => { st.last = why }
      }
    }
  }
}
pub let asks = Asks()
"#;

/// A demand clock: the outcome's stamp is the next instant, and it wakes the run.
#[test]
fn a_demand_programs_outcomes_are_logged_at_the_instant_they_wake() {
    let fix = Fixture::source("asks", DEMAND);
    let Some(rig) = rig(Fixture::source("asks", DEMAND), &["give_go"]) else {
        return;
    };
    let path = rig.path("asks.json");
    let mut script = format!("REC {}\nOPEN 0\nSAVE 0 -\n", path.display());
    let mut oracle = Run::start(fix.ck, &fix.program, RunOptions::default()).expect("the oracle starts");
    // the names given before each step
    let steps: [&[&str]; 5] = [&["x.txt"], &[], &["y.txt", "z.txt"], &["w.txt"], &[]];
    for (k, names) in steps.iter().enumerate() {
        // a demand clock's k-th instant, a millisecond apart from 1 ms
        let t = Seconds::new(k as i64 + 1, 1000).expect("time");
        for name in *names {
            script += &rig.give("give_go", &[&hex_arg(name)]);
            let value = Value::object([("name", Value::string(*name))]);
            oracle.input(Input::event(t, "go", value)).expect("the oracle takes it");
        }
        script += "STEP 0 0\n";
        oracle.run_until(t).expect("the oracle steps");
        for asked in oracle.take_requests() {
            oracle.answer(&asked, &Outcome::Done);
        }
    }
    script += "CLOSE\n";
    assert_clean(&rig.play(&script));
    let (_, got) = read(&path);
    same_as_oracle(&got, &oracle.record());
    replays(&fix, &got);
}

const DECODES: &str = r#"
use host { File, Decode, Decoded, Save, Saved }
use view { Node, View, text }
record State { n: int = 0 }
pub builder Thumbs {}
pub language Thumbs {
  fn clock(p: Thumbs) -> Clock { return .tick(seconds: 1) }
  fn init(p: Thumbs) -> State { return State() }
  fn step(st: inout State, p: Thumbs, source: [File last 1], saves: inout [Save max 1], saved: [Saved max 1],
          decodes: inout [Decode max 1], decoded: [Decoded max 1]) {
    for f in source { decodes.push(Decode(blob: f.blob, fit: 8)) }
    for d in decoded { st.n += 1 }
    for s in saved { st.n += 1 }
  }
}
pub ui Thumbs {
  page = .pane(view: shown)
  control source = .file(accept: ["image/*"])
  fn shown(st: State, p: Thumbs, v: View) -> Node { return text("thumbs") }
}
pub let thumbs = Thumbs()
"#;

pub const ENCODES: &str = r#"
use host { Encode, Encoded, Picture }
record State { n: int = 0 }
pub builder Writes {}
pub language Writes {
  fn clock(p: Writes) -> Clock { return .tick(seconds: 1) }
  fn init(p: Writes) -> State { return State() }
  fn step(st: inout State, p: Writes, encodes: inout [Encode max 1], encoded: [Encoded max 1]) {
    if st.n == 0 { encodes.push(Encode(picture: Picture(width: 1, height: 1, rgba: Bytes(count: 4)), format: .png)) }
    st.n += 1
  }
}
pub let writes = Writes()
"#;

/// A Program that decodes or encodes opens with a sink (the record once refused it: `Decode` and `Encode` outcomes
/// were not logged; `record_pictures.rs` holds them to `wb-run`'s). With this driver's host table, which has no
/// `decode` or `encode` slot, every request is `.refused(.notOffered)`, logged as the outcome the Program read, and
/// the record replays.
#[test]
fn a_program_that_decodes_or_encodes_opens_with_a_sink_and_records_a_not_offered_outcome() {
    for (name, source, gives, port) in [
        ("thumbs", DECODES, &["give_source"][..], "decoded"),
        ("writes", ENCODES, &[][..], "encoded"),
    ] {
        let fix = Fixture::source(name, source);
        let Some(rig) = rig(Fixture::source(name, source), gives) else {
            return;
        };
        let path = rig.path(&format!("{name}.json"));
        let (hash, size) = bench_rt::blob::put(b"hi".to_vec());
        let mut script = format!("REC {}\nOPEN 0\nBLOB 1 {size} {hash} 6869\n", path.display());
        script += "STEP 0 0\n";
        if !gives.is_empty() {
            script += &rig.give("give_source", &[&hex_arg("hi.png"), "-", "1"]);
        }
        script += "STEP 0 0\nSTEP 0 0\nSTEP 0 0\nCLOSE\n";
        let out = rig.play(&script);
        assert_eq!(out.statuses("open"), [0], "{}", out.0);
        assert!(out.notes().is_empty(), "no note: {:?}", out.notes());
        let (_, got) = read(&path);
        let outcomes: Vec<String> = got
            .log
            .inputs
            .iter()
            .filter(|i| i.name == port)
            .map(|i| canonical(&i.json_value()))
            .collect();
        assert_eq!(outcomes.len(), 1, "{name}: one outcome: {outcomes:?}");
        assert!(outcomes[0].contains("\"notOffered\""), "{}", outcomes[0]);
        replays(&fix, &got);
    }
}

/// Saved bytes past what a record may carry end the record, said once; the run goes on.
#[test]
fn saves_past_the_records_blob_cap_end_the_record_and_not_the_run() {
    let mut flags = SAN.to_vec();
    flags.push("-DBS_RECORD_BLOB_CAP=10ull");
    let Some(rig) = rig_with(Fixture::source("logger", LOGGER), &[], &flags) else {
        return;
    };
    let path = rig.path("capped.json");
    let mut script = format!("REC {}\nOPEN 0\nSAVE 0 -\n", path.display());
    for k in 0..12 {
        script += &step_line(k, 500);
    }
    script += "CLOSE\n";
    let out = rig.play(&script);
    assert_eq!(out.statuses("step"), [0; 12], "the run goes on: {}", out.0);
    assert_eq!(out.statuses("close"), [0]);
    let notes = out.notes();
    assert_eq!(notes.len(), 1, "said once: {}", out.0);
    assert_eq!(notes[0].0, "record");
    assert!(notes[0].1.contains("cap"), "{}", out.0);
    let text = std::fs::read_to_string(&path).expect("the record");
    assert!(parse(&text).is_err(), "an incomplete record is not JSON: {text}");
}

/// A buffer the record fills traps `memory` while an outcome is logged: what `close` writes is still a record,
/// with whole entries and the bytes each one names.
#[test]
fn a_memory_trap_while_recording_saves_leaves_a_record_that_reads() {
    let Some(rig) = rig(bulk_of(1, 1), &[]) else {
        return;
    };
    for size in [1usize << 16, 1 << 17, 3 << 16] {
        let path = rig.path(&format!("full-{size}.json"));
        let mut script = format!("REC {}\nOPEN 0\nSAVE 0 -\n", path.display());
        for k in 0..2000 {
            script += &step_line(k, 1000);
        }
        script += "CLOSE\n";
        let out = rig.play_in(size, &script);
        assert_eq!(out.statuses("open"), [0], "{}", out.0);
        assert!(out.statuses("step").contains(&2), "the buffer filled");
        let (_, got) = read(&path);
        assert!(!got.log.inputs.is_empty(), "outcomes were logged");
    }
}

/// A tick under a millisecond: an outcome is a millisecond after its request (`[host.outcome]`), so the steps
/// in between do not read it, in C as in wb-run, and the record replays. A period that divides a millisecond
/// and one that does not; an outcome port that takes every one due and one that takes one a step.
#[test]
fn an_outcome_on_a_tick_under_a_millisecond_waits_for_its_instant() {
    for (period, port) in [("0.00025", "max 8"), ("0.0003", "max 8"), ("0.0003", "max 1")] {
        let source = format!(
            r#"
use host {{ Save, Saved }}
record State {{ n: int = 0, done: int = 0, seen: [int max 64] = [] }}
pub builder Fast {{}}
pub language Fast {{
  fn clock(p: Fast) -> Clock {{ return .tick(seconds: {period}) }}
  fn init(p: Fast) -> State {{ return State() }}
  fn step(st: inout State, p: Fast, saves: inout [Save max 1], outcomes: [Saved {port}]) {{
    st.n += 1
    if st.n <= 3 || st.n == 12 || st.n == 23 {{ saves.push(Save(name: "a.txt", media: "text/plain", bytes: Bytes([65]))) }}
    for o in outcomes {{
      st.done += 1
      st.seen.push(st.n)
    }}
  }}
}}
pub let fast = Fast()
"#
        );
        let fix = Fixture::source("fast", &source);
        let Some(rig) = rig(Fixture::source("fast", &source), &[]) else {
            return;
        };
        let path = rig.path("fast.json");
        let mut script = format!("REC {}\nOPEN 0\nSAVE 0 -\n", path.display());
        let mut oracle = Headless::open(&fix, E0, None);
        for _ in 0..24 {
            script += &step_line(0, 0);
            oracle.step(&[]);
        }
        script += "CLOSE\n";
        assert_clean(&rig.play(&script));
        let (_, got) = read(&path);
        same_as_oracle(&got, &oracle.run.record());
        replays(&fix, &got);
    }
}

/// The same for a picture request's outcome, whose run takes no record: the C run's state after every step is
/// wb-run's.
#[test]
fn a_pictures_outcome_on_a_tick_under_a_millisecond_waits_for_its_instant() {
    const FAST: &str = r#"
use host { Encode, Encoded, Picture }
record State { n: int = 0, seen: [int max 8] = [] }
pub builder Fast {}
pub language Fast {
  fn clock(p: Fast) -> Clock { return .tick(seconds: 0.0003) }
  fn init(p: Fast) -> State { return State() }
  fn step(st: inout State, p: Fast, encodes: inout [Encode max 1], encoded: [Encoded max 4]) {
    st.n += 1
    if st.n <= 2 { encodes.push(Encode(picture: Picture(width: 1, height: 1, rgba: Bytes(count: 4)), format: .png)) }
    for e in encoded { st.seen.push(st.n) }
  }
}
pub let fast = Fast()
"#;
    let Some(rig) = crate::host::rig(Fixture::source("fast", FAST), &[], crate::host::SAN) else {
        return;
    };
    let mut script = String::from("OPEN\n");
    for _ in 0..10 {
        script += "STEP 0 0\n";
    }
    script += "DUMP\nCLOSE\n";
    let out = rig.play(&script);
    assert!(out.statuses("step").iter().all(|s| *s == 0), "{}", out.0);
    let mut oracle = Headless::open(&rig.fix, E0, None);
    oracle.save = Outcome::Refused(Refusal::NotOffered);
    let want: Vec<String> = (0..10).map(|_| oracle.step(&[])).collect();
    assert_eq!(&out.hashes()[1..], &want[..]);
}

/// A `memory` trap is the buffer's, which no replay has: the record does not say the run stopped there, and
/// replays. Buffers that fill inside the second step (the record ends at the first) and ones that hold the step
/// and not what follows it, the record's copy of the saved file (the step has committed: the record has it).
#[test]
fn a_memory_trap_leaves_a_record_that_replays_up_to_the_last_step_that_committed() {
    const HEAVY: &str = r#"
use host { Save, Saved }
record State { n: int = 0 }
pub builder Heavy {}
pub language Heavy {
  fn clock(p: Heavy) -> Clock { return .tick(seconds: 1) }
  fn init(p: Heavy) -> State { return State() }
  fn step(st: inout State, p: Heavy, saves: inout [Save max 1], outcomes: [Saved max 1]) {
    st.n += 1
    if st.n == 2 { saves.push(Save(name: "f.bin", media: "text/plain", bytes: Bytes(count: 60000))) }
  }
}
pub let heavy = Heavy()
"#;
    let fix = Fixture::source("heavy", HEAVY);
    let Some(rig) = rig(Fixture::source("heavy", HEAVY), &[]) else {
        return;
    };
    let (mut committed, mut unfinished) = (0, 0);
    for size in (80_000usize..240_000).step_by(8_000) {
        let path = rig.path(&format!("heavy-{size}.json"));
        let script = format!(
            "REC {}\nOPEN 0\nSAVE 0 -\n{}{}CLOSE\n",
            path.display(),
            step_line(0, 1000),
            step_line(1, 1000)
        );
        let out = rig.play_in(size, &script);
        if out.statuses("open") != [0] || out.statuses("step") != [0, 2] {
            continue;
        }
        let (_, got) = read(&path);
        assert_eq!(got.stopped, None, "{size}: a replay has no buffer to fill");
        match got.hashes.len() {
            // the second step committed, and what followed it trapped
            2 => {
                committed += 1;
                assert_eq!(got.t.text(), "1/1", "{size}");
            }
            _ => {
                unfinished += 1;
                assert_eq!((got.hashes.len(), got.t.text().as_str()), (1, "0/1"), "{size}");
            }
        }
        replays(&fix, &got);
    }
    assert!(committed > 0, "no buffer trapped after the step");
    assert!(unfinished > 0, "no buffer trapped inside the step");
}

/// What `wb.h` says a saved file costs a recorded run: its bytes once, rounded up to a power of two as the
/// allocator does, and under 2 KiB for its entry. Forty distinct files of 3,000 bytes, against the same run
/// with no record.
#[test]
fn a_recorded_save_costs_its_bytes_once_and_its_entry() {
    const BIG: &str = r#"
use host { Save, Saved }
record State { n: int = 0, buf: [u8 max 3000] = [], done: int = 0 }
pub builder Big {}
pub language Big {
  fn clock(p: Big) -> Clock { return .tick(seconds: 1) }
  fn init(p: Big) -> State { return State() }
  fn step(st: inout State, p: Big, saves: inout [Save max 1], outcomes: [Saved max 1]) {
    while st.buf.count < 3000 { st.buf.push(u8(0)) }
    st.buf[0] = u8(st.n)
    st.n += 1
    if st.n <= 40 { saves.push(Save(name: "f.bin", media: "application/octet-stream", bytes: Bytes(st.buf))) }
    for o in outcomes { st.done += 1 }
  }
}
pub let big = Big()
"#;
    let Some(rig) = rig(Fixture::source("big", BIG), &[]) else {
        return;
    };
    let used = |record: bool| {
        let path = rig.path("big.json");
        let mut script = if record {
            format!("REC {}\nOPEN 0\nSAVE 0 -\n", path.display())
        } else {
            "OPEN 0\nSAVE 0 -\n".to_string()
        };
        for k in 0..42 {
            script += &step_line(k, 1000);
        }
        script += "MEM\nCLOSE\n";
        let out = rig.play(&script);
        assert_clean(&out);
        u64::from(out.statuses("mem")[0])
    };
    let (with, without) = (used(true), used(false));
    let each = (with - without) / 40;
    println!("a recorded save of 3000 bytes costs {each} bytes ({with} used with a record, {without} without)");
    assert!(each >= 3000, "the bytes are held: {each}");
    assert!(each <= 4096 + 2048, "{each}");
}

/// The records of a saving Program replay under `wb bench play --replay` on every engine.
#[test]
#[ignore = "prerelease"]
fn a_saving_programs_native_records_replay_with_exit_0_under_wb_play_on_tree_wasm_and_c() {
    if wb_bin().is_none() {
        panic!("the wb binary does not build, so no record can be judged by it");
    }
    let Some((notes_rig, notes, _, _)) = notes_record("notes-cli.json") else {
        return;
    };
    let rig_l = rig(Fixture::source("logger", LOGGER), &[]).expect("a compiler");
    let logger = rig_l.path("logger-cli.json");
    let mut script = format!("REC {}\nOPEN 0\nSAVE 0 -\n", logger.display());
    for k in 0..12 {
        script += &step_line(k, 500);
    }
    script += "CLOSE\n";
    rig_l.play(&script);
    let cases = [
        ("the notes' exports", written(&notes_rig, "notes.bench", NOTES), notes),
        ("the logger's csv", written(&rig_l, "logger.bench", LOGGER), logger),
    ];
    for engine in ["tree", "wasm", "c"] {
        for (what, file, record) in &cases {
            let (code, said) = cli_replay(file, record, engine);
            assert_eq!(code, 0, "{what} on {engine}:\n{said}");
            assert!(said.contains("same state hashes"), "{what} on {engine}: {said}");
        }
    }
}
