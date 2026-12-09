//! Review probes for the texts commit (98c77be9): what must never happen across several files
//! under one history. Each test is a probe a reviewer wrote against the code, not the code's own API alone.

use wb_core::texts::{Doc, Open, PackageDoc, Refused, Texts};

const HASH: &str = "sha256-poCJyz7xME01rnlyZDYSje9b9xJ/drhcWTvv/tr8Y8g=";

fn doc(path: &str, bytes: &[u8]) -> Doc {
    Doc {
        path: path.into(),
        bytes: bytes.to_vec(),
    }
}

fn package(files: &[(&str, &[u8])]) -> PackageDoc {
    let hashes = files
        .iter()
        .map(|(p, _)| format!("\"{p}\": \"{HASH}\""))
        .collect::<Vec<_>>()
        .join(", ");
    let m = format!(
        "{{\"name\": \"grammar\", \"version\": \"0.1.0\", \"modules\": [\"lang.bench\"], \"files\": {{{hashes}}}}}"
    );
    let mut docs = vec![doc("wb-package.json", m.as_bytes())];
    docs.extend(files.iter().map(|(p, b)| doc(p, b)));
    PackageDoc {
        label: "grammar".into(),
        files: docs,
    }
}

fn open_with(files: &[(&str, &[u8])]) -> Texts {
    Texts::open(Open {
        book: Vec::new(),
        program: Some(("main.bench".into(), "bench 1\nfn two() -> int { return 2 }\n".into())),
        packages: vec![crate::honest::honest(package(files))],
    })
}

fn index(t: &Texts, path: &str) -> usize {
    (0..t.len()).find(|&i| t.get(i).unwrap().path == path).unwrap()
}

fn snapshot(t: &Texts) -> Vec<Vec<u8>> {
    (0..t.len()).map(|i| t.bytes(i)).collect()
}

struct Rng(u64);

impl Rng {
    fn next(&mut self, n: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 33) as usize) % n.max(1)
    }
}

/// An id names the text of every file: walking edits, switches, drafts, Grip-style edits, undo and
/// redo at random, whenever an id is in force the files hold what they held the first time it was.
#[test]
fn the_files_always_hold_what_the_step_in_force_names() {
    for seed in 0..300u64 {
        let mut rng = Rng(seed + 1);
        let mut t = open_with(&[("lang.bench", b"bench 1\nlet a = 1\n"), ("ex.bench", b"bench 1\n")]);
        let mut seen: std::collections::HashMap<u32, Vec<Vec<u8>>> = std::collections::HashMap::new();
        seen.insert(0, snapshot(&t));
        let mut now = 0.0;
        let mut log = Vec::new();
        for _ in 0..80 {
            now += [5.0, 50.0, 2000.0][rng.next(3)];
            let op = rng.next(9);
            log.push(op);
            let i = t.shown();
            let text = t.model().text.clone();
            let chars: Vec<char> = text.chars().collect();
            let at = rng.next(chars.len() + 1);
            let at16: usize = chars[..at].iter().map(|c| c.len_utf16()).sum();
            let ins = ["a", "\n", "\u{e9}", "\u{1f600}", "xy z"][rng.next(5)];
            match op {
                0 | 1 => {
                    let _ = t.edit(at16, at16, ins, now);
                }
                2 => {
                    if at < chars.len() {
                        let e16 = at16 + chars[at].len_utf16();
                        let _ = t.edit(at16, e16, "", now);
                    }
                }
                3 => {
                    t.show(rng.next(t.len()));
                }
                4 => {
                    let mut new = text.clone();
                    let b = text.char_indices().nth(at).map_or(text.len(), |(b, _)| b);
                    new.insert_str(b, ins);
                    let _ = t.replace_text(new, at16 + ins.encode_utf16().count(), now);
                }
                5 => {
                    let a = rng.next(t.len());
                    let b = rng.next(t.len());
                    let len16 = |t: &Texts, i: usize| t.get(i).unwrap().model.text.encode_utf16().count();
                    let mut edits = vec![(a, 0, len16(&t, a), format!("q{}", t.get(a).unwrap().model.text))];
                    if b != a {
                        edits.push((b, 0, len16(&t, b), format!("w{}", t.get(b).unwrap().model.text)));
                    }
                    let _ = t.edit_files_alone(&edits, now);
                }
                6 => {
                    let k = rng.next(t.len());
                    let _ = t.edit_files_alone(&[(k, 0, 0, "g".into())], now);
                }
                _ => {
                    if rng.next(2) == 0 {
                        t.undo(now);
                    } else {
                        t.redo(now);
                    }
                }
            }
            let _ = i;
            let cur = t.step_id();
            let snap = snapshot(&t);
            match seen.get(&cur) {
                Some(s) => assert_eq!(
                    s, &snap,
                    "seed {seed}: id {cur} names two different sets of texts; ops {log:?}"
                ),
                None => {
                    seen.insert(cur, snap);
                }
            }
        }
    }
}

/// The retired JS core module: a draft that equals the file but for line endings changes nothing. A file whose lines do
/// not all end in CRLF is shown as it is (CRLF included in the model), and the page's box hands back LF.
#[test]
fn a_mixed_ending_file_is_not_changed_by_an_unchanged_box() {
    let mut t = open_with(&[("lang.bench", b"bench 1\r\nlet a = 1\n")]);
    let i = index(&t, "lang.bench");
    t.show(i);
    let before = t.bytes(i);
    let same_but_lf = "bench 1\nlet a = 1\n".to_string();
    let r = t.replace_text(same_but_lf, 0, 1.0);
    assert_eq!(r, Ok(()));
    assert_eq!(t.bytes(i), before, "the bytes are untouched");
    assert_eq!(
        t.history().depths(),
        (0, 0),
        "no step for a draft equal but for line endings"
    );
}

/// The same, for a real edit at the end of the file: the CRs before it must stay.
#[test]
fn a_real_edit_of_a_mixed_ending_file_keeps_the_other_line_endings() {
    let mut t = open_with(&[("lang.bench", b"bench 1\r\nlet a = 1\n")]);
    let i = index(&t, "lang.bench");
    t.show(i);
    t.replace_text("bench 1\nlet a = 1\nx".into(), 20, 1.0).unwrap();
    assert_eq!(t.bytes(i), b"bench 1\r\nlet a = 1\nx");
}

/// bytes(i) after an edit puts back what the model holds: typing a CR in front of an LF of a CRLF file.
#[test]
fn a_cr_typed_before_an_lf_of_a_crlf_file_survives_bytes() {
    let mut t = open_with(&[("lang.bench", b"bench 1\r\nlet a = 1\r\n")]);
    let i = index(&t, "lang.bench");
    t.show(i);
    t.edit(7, 7, "\r", 1.0).unwrap();
    let bytes = t.bytes(i);
    // Reopening the bytes must give the same text the editor shows.
    let mut u = open_with(&[("lang.bench", &bytes)]);
    let j = index(&u, "lang.bench");
    u.show(j);
    assert_eq!(u.get(j).unwrap().model.text, t.get(i).unwrap().model.text);
}

/// An IME composition open in one file, then another file shown: the end of the composition goes to
/// the shown model, so the first keeps `composing` for good.
#[test]
fn a_composition_left_by_showing_another_file_does_not_stay_open() {
    let mut t = open_with(&[("lang.bench", b"bench 1\n")]);
    t.begin_composition();
    assert!(t.model().composing);
    let i = index(&t, "lang.bench");
    t.show(i);
    t.end_composition(5.0);
    t.show(0);
    assert!(
        !t.model().composing,
        "the Program's composition ended with the page's compositionend"
    );
}

#[test]
fn a_read_only_file_is_changed_by_no_path() {
    let mut t = open_with(&[("lang.bench", b"bench 1\n"), ("bin.json", &[0xff, 0xfe, 0x00])]);
    for path in ["wb-package.json", "bin.json"] {
        let i = index(&t, path);
        t.show(i);
        let before = snapshot(&t);
        assert!(t.edit(0, 0, "x", 1.0).is_err());
        assert!(matches!(t.replace_text("x".into(), 1, 1.0), Err(Refused::ReadOnly(_))));
        assert!(matches!(
            t.edit_files_alone(&[(0, 0, 0, "z".into()), (i, 0, 0, "x".into())], 1.0)
                .map_err(|e| (e.file, e.reason)),
            Err((_, Refused::Range | Refused::ReadOnly(_)))
        ));
        assert_eq!(snapshot(&t), before, "{path}");
        assert_eq!(t.history().depths(), (0, 0));
    }
}

/// A NUL typed over the Program is fine; the limit counts CRLF bytes; a refused edit set moves nothing.
#[test]
fn size_counts_crlf_and_a_refused_edit_set_moves_nothing() {
    let line = "x".repeat(98);
    let body: String = (0..1999).map(|_| format!("{line}\r\n")).collect(); // 1999 * 100 = 199,900
    let mut t = open_with(&[("lang.bench", body.as_bytes())]);
    let i = index(&t, "lang.bench");
    t.show(i);
    assert_eq!(t.get(i).unwrap().read_only, None);
    // 100 bytes on disk per line; one more line of 98 chars is 200,000 exactly; one more char is over.
    let model = t.get(i).unwrap().model.text.clone();
    let len16 = model.encode_utf16().count();
    let ok = format!("{model}{line}\n");
    let over = format!("{model}{line}x\n");
    let before = snapshot(&t);
    assert!(matches!(
        t.edit_files_alone(&[(0, 0, 0, "program\n".into()), (i, 0, len16, over.clone())], 1.0)
            .map_err(|e| (e.file, e.reason)),
        Err((_, Refused::TooLarge))
    ));
    assert_eq!(snapshot(&t), before);
    t.edit_files_alone(&[(i, 0, len16, ok)], 2.0).unwrap();
    assert_eq!(t.bytes(i).len(), 200_000);
}

#[test]
fn a_forged_buffer_is_refused_without_reading_past_its_end() {
    let good = Open {
        book: Vec::new(),
        program: Some(("a".into(), "b".into())),
        packages: vec![package(&[("lang.bench", b"x")])],
    }
    .encode();
    // Every cut, and every u32 field forged to the largest value, answers None or a workbench.
    for n in 0..good.len() {
        assert!(Open::decode(&good[..n]).is_none(), "cut at {n}");
    }
    for at in 0..good.len().saturating_sub(4) {
        let mut b = good.clone();
        b[at..at + 4].copy_from_slice(&u32::MAX.to_le_bytes());
        let _ = Open::decode(&b);
    }
    let mut counts = vec![1u8];
    counts.extend_from_slice(&0u32.to_le_bytes());
    counts.extend_from_slice(&0u32.to_le_bytes());
    counts.extend_from_slice(&u32::MAX.to_le_bytes());
    assert!(Open::decode(&counts).is_none());
}

/// The retired JS core module tells a change of a printed text: a fix that moves between the message and the fix is one
/// (JS prints the fix on its own line). Rust joins code, message and fix with spaces, so it is not told.
#[test]
fn entry_text_tells_a_message_that_became_a_fix() {
    use wb_base::Severity;
    use wb_core::diagnostics::{Diagnostics, Entry, Slot};
    let mut d = Diagnostics::default();
    d.notify();
    d.replace(
        Slot::Load,
        vec![Entry::new("parser", "E1", Severity::Error, "bad name", "")],
    );
    assert!(d.notify().is_some());
    d.replace(
        Slot::Load,
        vec![Entry::new("parser", "E1", Severity::Error, "bad", "name")],
    );
    assert!(d.notify().is_some(), "the printed text changed");
}

/// An edit in the middle of a mixed-ending file, and ones spanning a CRLF line end, keep every other ending.
#[test]
fn a_middle_edit_of_a_mixed_ending_file_keeps_every_other_line_ending() {
    let src: &[u8] = b"one\r\ntwo\nthree\r\nfour\n";
    let mut t = open_with(&[("lang.bench", src)]);
    let i = index(&t, "lang.bench");
    t.show(i);
    t.replace_text("one\ntwXo\nthree\nfour\n".into(), 7, 1.0).unwrap();
    assert_eq!(t.bytes(i), b"one\r\ntwXo\nthree\r\nfour\n");
    t.replace_text("one\ntwXo\nthreefour\n".into(), 14, 2.0).unwrap();
    assert_eq!(t.bytes(i), b"one\r\ntwXo\nthreefour\n");
    let len16 = t.get(i).unwrap().model.text.encode_utf16().count();
    t.edit_files_alone(&[(i, 0, len16, "onetwXo\nthreefour\n".into())], 3.0)
        .unwrap();
    assert_eq!(t.bytes(i), b"onetwXo\nthreefour\n");
    t.undo(4.0).unwrap();
    t.undo(4.0).unwrap();
    t.undo(4.0).unwrap();
    assert_eq!(t.bytes(i), src);
}

/// Probe (rev78c): an agent write that lands (folded into the top step) is an edit of the Program
/// that landed, so the Program's refused-edit row must go, as `edit_at`'s landing clears it.
#[test]
fn probe_folded_agent_write_clears_the_refused_row() {
    let mut t = open_with(&[("lang.bench", b"bench 1\n")]);
    assert!(t.edit(9999, 9999, "x", 1.0).is_err());
    assert_eq!(t.refused_edits().len(), 1);
    let cur = t.get(0).unwrap().model.text.clone();
    // a first (unfolded) write makes a top step on file 0
    let w1 = format!("{cur}// a\n");
    let step = match t.agent_write(&w1, None, 2.0).unwrap() {
        wb_core::texts::AgentWrite::Step(id, _) => id,
        other => panic!("{other:?}"),
    };
    assert_eq!(t.refused_edits().len(), 0, "an unfolded write that lands clears it");
    assert!(t.edit(9999, 9999, "x", 3.0).is_err());
    let w2 = format!("{w1}// b\n");
    t.agent_write(&w2, Some((step, &cur)), 4.0).unwrap();
    assert_eq!(t.refused_edits().len(), 0, "a folded write that lands clears it too");
}

/// Probe (rev78c): a good edit of file B leaves file A's row; B's own refusal is one row; load clears all.
#[test]
fn probe_refused_rows_are_per_file_and_cleared_by_that_files_edit_and_by_open() {
    let mut t = open_with(&[("lang.bench", b"bench 1\n")]);
    let lang = index(&t, "lang.bench");
    let man = index(&t, "wb-package.json");
    assert!(t.edit_files_alone(&[(man, 0, 0, "x".into())], 1.0).is_err());
    assert!(t.edit_files_alone(&[(man, 0, 0, "y".into())], 1.5).is_err());
    assert_eq!(t.refused_edits().len(), 1, "same file replaced, not stacked");
    assert_eq!(t.refused_edits()[0].file, man);
    t.edit_files_alone(&[(lang, 0, 0, "// ok\n".into())], 2.0).unwrap();
    assert_eq!(t.refused_edits().len(), 1, "another file's good edit leaves the row");
    assert!(
        t.edit_files_alone(&[(0, 0, 0, "// p\n".into()), (man, 0, 0, "z".into())], 3.0)
            .is_err()
    );
    assert!(
        t.refused_edits().iter().all(|r| r.file != 0),
        "the Program's good plan entry is no row"
    );
    t.edit_files_alone(&[(0, 0, 0, "// p\n".into())], 4.0).unwrap();
    assert_eq!(t.refused_edits().len(), 1);
}

/// The ruling (leaf BnMqi4): a refused-edit row stays until an edit of that file lands, and an
/// undo or redo of that file counts as an edit that lands.
#[test]
fn an_undo_or_redo_of_a_file_clears_its_refused_edit_row() {
    let mut t = open_with(&[("lang.bench", b"bench 1\n")]);
    let lang = index(&t, "lang.bench");
    t.show(lang);
    t.edit(0, 0, "// e\n", 1.0).unwrap();
    assert!(t.edit(9999, 9999, "x", 2.0).is_err());
    assert_eq!(t.refused_edits().len(), 1, "the refusal is listed");
    t.undo(3.0).unwrap();
    assert_eq!(t.refused_edits().len(), 0, "an undo of that file is an edit that lands");
    assert!(t.edit(9999, 9999, "x", 4.0).is_err());
    assert_eq!(t.refused_edits().len(), 1);
    t.redo(5.0).unwrap();
    assert_eq!(t.refused_edits().len(), 0, "a redo of that file is one too");
}
