//! An independent review of the host calls in the C run (c45c6771) and the picture slots (f640fbae): the same
//! seeded inputs through the C run and the oracle (`wb-run`'s `Run`, what `wb run --store --now` plays), every
//! disagreement printed. The harness is `host.rs`'s (the driver, `rig`, `Headless`); the picture slots are
//! `picwire.rs`'s. A defect found here stays a red probe marked `#[ignore = "red probe: …"]` with the right
//! answer in a comment; no product code is changed to make a probe pass.

use crate::fixtures::Fixture;
use crate::host::{DAY1, E0, Headless, SAN, WALL, hex_arg, notes, notes_rig, rig, tick};
use crate::pictures::{busy, opaque, png};
use crate::picwire::{Held, probe_rig};
use wb_base::Value;
use wb_base::json::{canonical, parse};

// ---------------------------------------------------------------------------------------------------------------
// the clock: drift edges and zone changes, the same readings through both runs

/// `[host.date-log]`: the drift edges (±999 ms, ±1000 ms, ±1001 ms from the clock the log implies) and zone
/// changes, step by step, C against `wb-run`. The readings are built so each one lands exactly on its edge
/// from the last *logged* clock, whichever run logged it; the hashes say whether both saw the same clock.
#[test]
fn the_clock_drift_edges_and_zone_changes_agree_with_the_oracle() {
    let Some(rig) = rig(Fixture::source("wall-rev", WALL), &[], SAN) else {
        return;
    };
    // (drift from the last logged clock, zone at the reading); k=0 is the first, logged whatever it says
    let readings: [(i64, i32); 12] = [
        (0, 0),      // the first reading: logged
        (-1001, 0),  // a second back: logged
        (-1000, 0),  // exactly a second from the new clock: not drift
        (-999, 0),   // not
        (999, 0),    // not
        (1000, 0),   // exactly a second: not drift
        (1001, 0),   // logged
        (0, 60),     // a new zone at no drift: logged
        (1001, 60),  // logged
        (0, 60),     // not
        (-1000, 60), // exactly a second: not drift
        (-1001, 60), // logged
    ];
    // the epoch each reading is at: the last logged clock advanced by T plus the drift. Which readings log is
    // the rule under test, so the sequence is built the way a run holding the clock would: a logged reading
    // (the first, a zone change, a drift past a second) re-bases the clock the next one is measured from.
    let mut script = String::from("OPEN\n");
    let mut epochs = Vec::new();
    let mut origin = E0; // the clock the last logged reading implies, at T = 0
    let mut zone = i32::MIN;
    for (k, (drift, z)) in readings.iter().enumerate() {
        let ms = k as i64 * 1000;
        let epoch = origin + ms + drift;
        epochs.push(epoch);
        script += &format!("STEP {epoch} {z}\n");
        if epochs.len() == 1 || *z != zone || (epoch - (origin + ms)).abs() > 1000 {
            origin = epoch - ms;
            zone = *z;
        }
    }
    let out = rig.play(&script);
    assert!(out.statuses("step").iter().all(|s| *s == 0), "{}", out.0);

    let mut oracle = Headless::open(&rig.fix, E0, None);
    let want: Vec<String> = epochs
        .iter()
        .zip(&readings)
        .map(|(epoch, (_, zone))| oracle.step_at(*epoch, *zone, &[]))
        .collect();
    let got = out.hashes();
    let mut bad = Vec::new();
    for (i, (g, w)) in got.iter().skip(1).zip(&want).enumerate() {
        if g != w {
            bad.push(format!("step {i} (reading {:?}): C {g}, oracle {w}", readings[i]));
        }
    }
    assert!(bad.is_empty(), "the clock the steps read diverges:\n{}", bad.join("\n"));
}

// ---------------------------------------------------------------------------------------------------------------
// the store: seeded documents through both runs

/// The notes Program's kept fields are `notes` and `total`; the documents below cover a good one, each field
/// alone of the wrong shape, an unknown member, documents that are no object, and the combination the leaf's
/// brief names (two kept fields, one wrong shaped, a stale third).
const STORE_DOCS: &[&str] = &[
    "{}",
    r#"{"notes":["a","bb"],"total":5}"#,
    r#"{"notes":7}"#,
    r#"{"total":"x"}"#,
    r#"{"notes":[{"text":"x"}],"total":0}"#,
    r#"{"notes":"no","total":7,"old":3}"#,
    r#"{"notes":["a"],"total":2,"extra":9}"#,
    "[1,2]",
    "5",
];

/// `[host.persist]`, `[host.persist-read]`: every seeded document lands in the same state in C as in `wb-run`,
/// with the same N027s and the same store the next visit finds.
#[test]
fn the_seeded_store_documents_agree_with_the_oracle() {
    for doc in STORE_DOCS {
        let Some(rig) = notes_rig() else {
            return;
        };
        let mut script = format!("STORE {}\nOPEN\nSTEP {} 0\n", hex_arg(doc), tick(0));
        script += &rig.give("give_note", &[&hex_arg("x")]);
        script += &format!("STEP {} 0\nDUMP\nCLOSE\n", tick(1));
        let out = rig.play(&script);
        let what = || format!("{doc}: {}", out.0);
        assert!(out.statuses("open").iter().all(|s| *s == 0), "{}", what());
        assert!(
            out.statuses("step").iter().all(|s| *s == 0),
            "every step ran: {}",
            what()
        );

        let want_doc = parse(doc).ok();
        let mut oracle = Headless::open(&rig.fix, DAY1, want_doc.as_ref());
        let want = [oracle.step(&[]), oracle.step(&[("note", r#"{"text":"x"}"#)])];
        let got = out.hashes();
        assert_eq!(&got[1..], &want[..], "{doc}: the state after each step");

        let c_n027 = out.notes().iter().filter(|(c, _)| c == "N027").count();
        let o_n027 = oracle.notes.iter().filter(|n| n.starts_with("N027")).count();
        assert_eq!(c_n027, o_n027, "{doc}: the same fields dropped with N027");

        let c_doc = out.docs().last().cloned().flatten();
        if matches!(want_doc, Some(Value::Object(_))) {
            assert_eq!(
                c_doc.as_deref().map(|s| canonical(&parse(s).expect("json"))),
                Some(canonical(&oracle.doc)),
                "{doc}: the store the next visit finds"
            );
        } else {
            // a document that is no object: the store was never read, so it is never written over
            // ([host.persist-read]; the harness's merge does not model a store file, only the kept fields)
            assert_eq!(c_doc.as_deref(), Some(*doc), "{doc}: the store keeps what it had");
            assert_eq!(out.counts()[0].1, 0, "{doc}: nothing was written");
        }
    }
}

/// `[host.persist]` and `[host.store-places]`, the combination the leaf names: two kept fields, one of the
/// wrong shape, and a stale third. The wrong-shaped field is dropped with N027 and keeps its name out of the
/// write; the good one is restored; the stale field stays in the document until it blocks a write.
#[test]
fn two_kept_fields_one_wrong_shaped_and_a_stale_third() {
    let Some(rig) = notes_rig() else {
        return;
    };
    let doc = r#"{"notes":"no","total":7,"old":3}"#;
    let mut script = format!("STORE {}\nOPEN\nSTEP {} 0\n", hex_arg(doc), tick(0));
    script += &rig.give("give_note", &[&hex_arg("x")]);
    script += &format!("STEP {} 0\nDUMP\nCLOSE\n", tick(1));
    let out = rig.play(&script);
    assert!(out.statuses("step").iter().all(|s| *s == 0), "{}", out.0);
    let n027: Vec<_> = out.notes().into_iter().filter(|(c, _)| c == "N027").collect();
    assert_eq!(n027.len(), 1, "one field dropped: {:?}", out.notes());
    assert!(n027[0].1.contains("`notes`"), "{}", n027[0].1);
    let c_doc = out.docs().last().cloned().flatten().expect("a document");
    assert_eq!(
        canonical(&parse(&c_doc).expect("json")),
        canonical(&parse(r#"{"old":3,"notes":["x"],"total":8}"#).expect("json")),
        "the good field restored, the stale field kept, the wrong shape gone"
    );
    let mut oracle = Headless::open(&rig.fix, DAY1, Some(&parse(doc).expect("json")));
    let want = [oracle.step(&[]), oracle.step(&[("note", r#"{"text":"x"}"#)])];
    assert_eq!(&out.hashes()[1..], &want[..], "the states are wb-run's");
    assert_eq!(canonical(&oracle.doc), canonical(&parse(&c_doc).expect("json")));
}

// ---------------------------------------------------------------------------------------------------------------
// the store's size, at the read side: 1 byte, the cap, one past it

/// `[host.persist-size]` at the read side: a store of 1 byte, of exactly 65,536 and of 65,537 bytes is read
/// without a cap (the cap is on the write), restored, and not trapped; a change that would pass the cap is
/// refused and the store keeps what it had.
#[test]
fn stores_of_one_byte_and_at_and_past_the_cap_are_read_without_a_cap() {
    let big = |n: usize| format!(r#"{{"notes":["{}"],"total":1}}"#, "a".repeat(n));
    let at_cap = big(65_512); // 65,536 bytes
    assert_eq!(at_cap.len(), 65_536, "the document is at the cap");
    let over = big(65_513); // 65,537 bytes
    assert_eq!(over.len(), 65_537, "one past the cap");

    for (what, doc) in [("one byte", "5"), ("at the cap", &at_cap), ("one past", &over)] {
        let Some(rig) = notes_rig() else {
            return;
        };
        let mut script = format!("STORE {}\nOPEN\nSTEP {} 0\n", hex_arg(doc), tick(0));
        script += &rig.give("give_note", &[&hex_arg("x")]);
        script += &format!("STEP {} 0\nDUMP\nCLOSE\n", tick(1));
        let out = rig.play(&script);
        assert!(
            out.statuses("open").iter().all(|s| *s == 0),
            "{what}: open ran: {}",
            out.0
        );
        let (reads, _) = out.counts()[0];
        assert!(reads >= 1, "{what}: the store was read");

        let mut oracle = Headless::open(&rig.fix, DAY1, Some(&parse(doc).expect("json")));
        if what == "one byte" {
            // a document that is no object keeps nothing: wb-run picks no field and says nothing
            assert!(
                out.notes().iter().any(|(c, _)| c == "host.store"),
                "one byte: the person is told nothing is kept: {:?}",
                out.notes()
            );
        }
        let want = [oracle.step(&[]), oracle.step(&[("note", r#"{"text":"x"}"#)])];
        let got = out.hashes();
        assert_eq!(&got[1..], &want[..], "{what}: the states are wb-run's");

        let writes = out.counts()[0].1;
        if what == "one byte" {
            assert_eq!(writes, 0, "one byte: nothing was written");
        } else {
            // the change past the cap: the run says so and the store keeps what it had
            assert_eq!(
                out.statuses("step")[1],
                4,
                "{what}: the write past the cap is refused: {}",
                out.0
            );
            assert_eq!(
                out.docs().last().cloned().flatten().as_deref(),
                Some(doc),
                "{what}: the store keeps what it had"
            );
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------
// a store written, then read by a second run of the same process

/// `[host.persist]`: a store written by a run and read by a second open of the same host table in the same
/// process: the second run finds exactly what the first wrote, and its steps are `wb-run`'s day-2 run's.
#[test]
fn a_store_written_then_read_by_a_second_run_of_the_same_process() {
    let Some(rig) = notes_rig() else {
        return;
    };
    let mut script = String::from("OPEN\n");
    script += &format!("STEP {} 0\n", tick(0));
    script += &rig.give("give_note", &[&hex_arg("hello")]);
    script += &format!("STEP {} 0\nDUMP\nCLOSE\n", tick(1));
    script += "OPEN\n"; // the second open of the same table: it reads what the first wrote
    script += &format!("STEP {} 0\n", tick(2));
    script += &rig.give("give_note", &[&hex_arg("world")]);
    script += &format!("STEP {} 0\nDUMP\nCLOSE\n", tick(3));
    let out = rig.play(&script);
    assert!(out.statuses("step").iter().all(|s| *s == 0), "{}", out.0);
    let docs = out.docs();
    let day1 = docs[0].clone().expect("the first run's store");
    assert_eq!(
        canonical(&parse(&day1).expect("json")),
        canonical(&parse(r#"{"notes":["hello"],"total":1}"#).expect("json")),
        "what the first run wrote"
    );

    // the oracle: day 1, then day 2 reading day 1's store
    let mut oracle1 = Headless::open(&rig.fix, DAY1, Some(&Value::object::<&str>([])));
    let want1 = [oracle1.step(&[]), oracle1.step(&[("note", r#"{"text":"hello"}"#)])];
    assert_eq!(&out.hashes()[1..3], &want1[..], "day 1");
    let mut oracle2 = Headless::open(&rig.fix, DAY1, Some(&parse(&day1).expect("json")));
    let want2 = [oracle2.step(&[]), oracle2.step(&[("note", r#"{"text":"world"}"#)])];
    // reports: open1, the two steps of day 1, open2 (the restored state), the two steps of day 2
    let h = out.hashes();
    assert_eq!(h.len(), 6, "{h:?}");
    assert_eq!(&h[4..], &want2[..], "day 2");
    assert_ne!(h[3], h[0], "the second open did not start from init's state");
    let day2 = docs[1].clone().expect("the second run's store");
    assert_eq!(
        canonical(&parse(&day2).expect("json")),
        canonical(&oracle2.doc),
        "what the second run wrote"
    );
}

// ---------------------------------------------------------------------------------------------------------------
// a step that changes a kept field twice before the write

/// `[host.persist]`: a step that changes both kept fields twice (two notes given before it) changes them once
/// as far as the store is concerned: one write, holding both changes.
#[test]
fn a_step_changing_a_kept_field_twice_before_the_write_writes_once() {
    let Some(rig) = notes_rig() else {
        return;
    };
    let mut script = String::from("OPEN\n");
    script += &format!("STEP {} 0\n", tick(0));
    script += &rig.give("give_note", &[&hex_arg("x")]);
    script += &rig.give("give_note", &[&hex_arg("y")]);
    script += &format!("STEP {} 0\nDUMP\nCLOSE\n", tick(1));
    let out = rig.play(&script);
    assert!(out.statuses("step").iter().all(|s| *s == 0), "{}", out.0);
    let c_doc = out.docs().last().cloned().flatten().expect("a document");
    assert_eq!(
        canonical(&parse(&c_doc).expect("json")),
        canonical(&parse(r#"{"notes":["x","y"],"total":2}"#).expect("json")),
        "both changes in the one write"
    );
    let (reads, writes) = out.counts()[0];
    assert_eq!((reads, writes), (1, 1), "read once, written once");
    let mut oracle = Headless::open(&rig.fix, DAY1, Some(&Value::object::<&str>([])));
    let want = [
        oracle.step(&[]),
        oracle.step(&[("note", r#"{"text":"x"}"#), ("note", r#"{"text":"y"}"#)]),
    ];
    assert_eq!(&out.hashes()[1..], &want[..], "the states are wb-run's");
}

// ---------------------------------------------------------------------------------------------------------------
// the accept rule beyond the twelve cases

/// `[host.file-control]`: the accept rule's edges beyond the twelve cases the host tests hold: a media type
/// with parameters, an upper-case entry and an upper-case reported type, an empty accept list, and a list of
/// empty entries. Held to `wb-ui`'s rule (the page's and `wb run`'s).
#[test]
fn the_accept_rule_edges_agree_with_the_page() {
    let cases: [(&str, &str); 6] = [
        ("a.csv", "text/csv; charset=utf-8"),   // parameters: the exact entry does not match
        ("b.txt", "text/plain; charset=utf-8"), // parameters: a `text/*` entry does
        ("c.png", "IMAGE/PNG"),                 // an upper-case reported type
        ("d.bin", "image/webp"),                // a lower-case entry, upper-case name below
        ("E.PNG", ""),                          // upper-case name, no reported type
        ("f.tar.gz", "application/gzip"),       // a name with two dots
    ];
    let lists: [(&str, Vec<&str>, Fixture); 3] = [
        (
            "csv",
            vec![".CSV", "text/csv"],
            Fixture::example("csv-explorer", "program.bench"),
        ),
        ("notes", vec!["image/*", "Text/Plain", ".Md"], notes()),
        ("picker", vec![], picker()),
    ];
    for (label, accept, fix) in lists {
        let Some(rig) = rig(fix, &["give_source"], SAN) else {
            return;
        };
        let mut script = String::from("OPEN\nBLOB 1 10 0 0\n");
        for (name, media) in cases {
            script += &rig.give("give_source", &[&hex_arg(name), &hex_arg(media), "1"]);
        }
        let out = rig.play(&script);
        let list: Vec<String> = accept.iter().map(|a| (*a).to_string()).collect();
        let mut bad = Vec::new();
        let got = out.statuses("give");
        for (i, (name, media)) in cases.iter().enumerate() {
            let want = if wb_ui::file_accept::accepts(&list, name, &wb_ui::file_accept::media_for(name, media)) {
                0u32
            } else {
                3u32
            };
            if got.get(i) != Some(&want) {
                bad.push(format!(
                    "{name} / {media}: C {}, the page {want}",
                    got.get(i).copied().unwrap_or(9)
                ));
            }
        }
        assert!(bad.is_empty(), "{label}: the accept rule diverges:\n{}", bad.join("\n"));
    }
}

/// A Program whose `.file` Control takes no `accept` at all: any file.
const PICKER: &str = r#"
use host { File }
use view { Node, View, text }

record State { picked: int = 0, name: String = "", media: String = "" }

pub builder Picker {}

pub language Picker {
  fn clock(p: Picker) -> Clock { return .tick(seconds: 1) }
  fn init(p: Picker) -> State { return State() }
  fn step(st: inout State, p: Picker, source: [File last 1]) {
    for f in source {
      st.picked += 1
      st.name = f.name
      st.media = f.media
    }
  }
}

pub ui Picker {
  page = .pane(view: shown)
  control source = .file()
  fn shown(st: State, p: Picker, v: View) -> Node {
    return text("picked")
  }
}

pub let picker = Picker()
"#;

fn picker() -> Fixture {
    Fixture::source("picker", PICKER)
}

/// A Program whose `.file` Control's accept list holds one empty entry.
const PICKER_EMPTY: &str = r#"
use host { File }
use view { Node, View, text }

record State { picked: int = 0, name: String = "", media: String = "" }

pub builder Picker2 {}

pub language Picker2 {
  fn clock(p: Picker2) -> Clock { return .tick(seconds: 1) }
  fn init(p: Picker2) -> State { return State() }
  fn step(st: inout State, p: Picker2, source: [File last 1]) {
    for f in source {
      st.picked += 1
      st.name = f.name
      st.media = f.media
    }
  }
}

pub ui Picker2 {
  page = .pane(view: shown)
  control source = .file(accept: [""])
  fn shown(st: State, p: Picker2, v: View) -> Node {
    return text("picked")
  }
}

pub let picker2 = Picker2()
"#;

fn picker_empty() -> Fixture {
    Fixture::source("picker2", PICKER_EMPTY)
}

/// `[host.file-control]`: an accept list that holds one empty entry. The page's rule (wb-ui) takes no file
/// (the list is not empty, and an empty entry is no media type, no `<type>/*` and no extension); the C run
/// takes every file, because the list reaches it as one newline-joined string and an all-empty list joins to
/// the empty string, which means "no list". The right answer: the two agree, and a file the page refuses is
/// refused by the run too (either the join keeps the distinction, or the checker refuses an empty entry).
#[test]
#[ignore = "red probe: accept: [\"\"] takes every file in C and none in the page"]
fn an_accept_list_of_empty_entries_is_taken_by_the_page_as_it_is_by_the_run() {
    let Some(rig) = rig(picker_empty(), &["give_source"], SAN) else {
        return;
    };
    let mut script = String::from("OPEN\nBLOB 1 10 0 0\n");
    for name in ["a.csv", "b.txt", "c.png"] {
        script += &rig.give("give_source", &[&hex_arg(name), "-", "1"]);
    }
    let out = rig.play(&script);
    let list: Vec<String> = vec![String::new()];
    let want: Vec<u32> = ["a.csv", "b.txt", "c.png"]
        .iter()
        .map(|name| {
            if wb_ui::file_accept::accepts(&list, name, "") {
                0
            } else {
                3
            }
        })
        .collect();
    assert_eq!(want, vec![3, 3, 3], "the page takes no file of an all-empty list");
    assert_eq!(
        out.statuses("give"),
        want,
        "the run takes what the page takes: {:?}",
        out.statuses("give")
    );
}

// ---------------------------------------------------------------------------------------------------------------
// the picture slots under the sanitizers: answers the contract does not name

/// `[host.decode]`, the slots' answers the contract does not name, under `-fsanitize=address,undefined`: a
/// `WB_DONE` with no picture (a NULL `rgba`, a NULL file) and a status the table does not name. The run must
/// not crash, leak or double-free, and the Program must get an outcome.
#[test]
fn the_picture_slots_answers_the_contract_does_not_name_are_memory_safe() {
    let Some(rig) = probe_rig() else {
        return;
    };
    let file = Held::new(1, "p.png", png(&opaque(busy(40, 20))));
    // (the slot modes, the words the Program must end with, what the slots were asked for)
    let cases: [(u32, u32, &str, &str); 4] = [
        (5, 0, "[dec refused tooLarge]", "a WB_DONE decode with no picture"),
        (0, 5, "[enc refused tooLarge]", "a WB_DONE encode with no file"),
        (
            6,
            0,
            "[dec refused notOffered]",
            "a decode answering a status the table does not name",
        ),
        (
            0,
            6,
            "[enc refused notOffered]",
            "an encode answering a status the table does not name",
        ),
    ];
    for (dec, enc, words, what) in cases {
        let mut script = format!("MODE {dec} {enc} 1\n");
        script += &file.blob_line();
        script += "OPEN\n";
        script += &rig.give("give_source", &[&hex_arg("p.png"), "-", "1"]);
        script += "STEP\nSTEP\nSTEP\n";
        let played = rig.play(&script); // asserts the driver exited well: no sanitizer abort
        assert!(
            played.out.statuses("step").iter().all(|s| *s == 0),
            "{what}: every step ran: {}",
            played.out.0
        );
        let last = played.texts().pop().expect("a text");
        assert!(last.ends_with(words), "{what}: the Program ends with {words}: {last}");
    }
}

// ---------------------------------------------------------------------------------------------------------------
// outcomes past the outcome queue's capacity

/// `[host.outcome]`: a step that pushes more `Save`s than the outcome input's queue holds (256 slots, a `max`
/// input's capacity): the outcomes past the capacity are dropped silently in the C run, while `wb-run`'s
/// queues are unbounded, so the two runs end in different states. The right answer: every request's outcome
/// reaches the Program (the interpreter's queue is unbounded, and a give's refusal is documented but an
/// outcome's silent loss is not).
#[test]
#[ignore = "red probe: outcomes past the 256-slot queue are dropped silently, wb-run answers all 300"]
fn more_outcomes_than_the_queue_holds_reach_the_program_as_wb_run_answers_them() {
    let Some(rig) = rig(bulk(), &[], SAN) else {
        return;
    };
    let script = String::from("OPEN\nSTEP 0 0\nSTEP 1000 0\nSTEP 2000 0\nDUMP\nCLOSE\n");
    let out = rig.play(&script);
    assert!(
        out.statuses("step").iter().all(|s| *s == 0),
        "every step ran: {}",
        out.0
    );
    assert_eq!(
        out.saves().len(),
        900,
        "the host was asked for all 900 saves (300 a step)"
    );
    let mut oracle = Headless::open(&rig.fix, E0, None);
    let want = [oracle.step(&[]), oracle.step(&[]), oracle.step(&[])];
    let got = out.hashes();
    let mut bad = Vec::new();
    for (i, (g, w)) in got.iter().skip(1).zip(&want).enumerate() {
        if g != w {
            bad.push(format!("step {i}: C {g}, oracle {w}"));
        }
    }
    assert!(
        bad.is_empty(),
        "the outcomes the Program reads diverge (C drops past 256):\n{}",
        bad.join("\n")
    );
}

fn bulk() -> Fixture {
    let mut s = String::from(
        r#"
use host { Save, Saved }
record State { saved: int = 0, refused: int = 0, failed: int = 0 }
pub builder Bulk {}
pub language Bulk {
  fn clock(p: Bulk) -> Clock { return .tick(seconds: 1) }
  fn init(p: Bulk) -> State { return State() }
  fn step(st: inout State, p: Bulk, saves: inout [Save max 300], outcomes: [Saved max 300]) {
"#,
    );
    for i in 0..300 {
        s.push_str(&format!(
            "    saves.push(Save(name: \"f{i}.txt\", media: \"text/plain\", bytes: Bytes([65])))\n"
        ));
    }
    s.push_str(
        r#"    for o in outcomes {
      match o {
        .done(request) => { st.saved += 1 }
        .refused(request, why) => { st.refused += 1 }
        .failed(request, why) => { st.failed += 1 }
      }
    }
  }
}
pub let bulk = Bulk()
"#,
    );
    Fixture::source("bulk", &s)
}
