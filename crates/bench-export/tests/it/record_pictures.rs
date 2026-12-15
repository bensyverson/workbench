//! The native record of a Program that decodes and encodes pictures (`c/record.c`): every `Decode`'s and
//! `Encode`'s outcome is a logged input, stamped as `wb-run` stamps it, with the decoded pixels and the encoded
//! file held once by hash in `blobs`, so the record replays with no host and no codec. The driver is
//! `picwire.rs`'s (the platform's real codecs, or a mock slot), with `REC <path>` to give `open` a sink.
//!
//! The oracle is `wb-run`'s own run of the same inputs. The C run's PNG encoder writes other bytes of the same
//! picture than `wb-cli`'s, so the oracle answers each `Encode` with the file the C run made (`Oracle::files`);
//! everything else, the pixels of every decode included, is the codecs' own and equal in both.

use crate::cc::scratch;
use crate::host::hex_arg;
use crate::pictures::{busy, opaque, png};
use crate::picwire::{
    Answer, Held, Lcg, Oracle, PHOTO_GIVES, PicRig, Played, photo, photo_step, png_files, probe, rig, thumbnail,
};
use crate::record::{cli_replay, read, replays, same_as_oracle, wb_bin};
use std::path::PathBuf;
use wb_base::Value;
use wb_base::json::{canonical, parse};
use wb_run::{Refusal, RunRecord};

/// The one `blobs` object of a record's text.
fn blobs(text: &str) -> Value {
    parse(text).expect("json").get("blobs").expect("blobs").clone()
}

/// A recorded run's files: the record the C run wrote and the oracle's record of the same inputs.
struct Recorded {
    played: Played,
    path: PathBuf,
    text: String,
    got: RunRecord,
    want: RunRecord,
}

/// Plays `script` (which names no record) recorded to a file of its own, and the oracle through `steps`, each a
/// step's inputs; the oracle answers the encodes with the files the C run made. `answers` are what the oracle's
/// slots say where the C run's were mocked.
fn record(
    rig: &PicRig,
    modes: &str,
    script: &str,
    steps: Vec<Vec<(String, String)>>,
    answers: (Answer, Answer),
    encodes: usize,
) -> Recorded {
    let path = scratch("picrec").join("run.json");
    let played = rig.play(&format!("REC {}\n{modes}{script}CLOSE\n", path.display()));
    assert!(played.out.statuses("step").iter().all(|s| *s == 0), "{}", played.out.0);
    assert!(played.out.statuses("give").iter().all(|s| *s == 0), "{}", played.out.0);
    assert_eq!(played.out.statuses("open"), [0], "open answers: {}", played.out.0);
    assert!(played.out.notes().is_empty(), "no note: {:?}", played.out.notes());
    let mut oracle = Oracle::open(&rig.fix);
    (oracle.decode, oracle.encode) = answers;
    let saves = played.out.saves().len();
    assert_eq!(
        saves, encodes,
        "each encode of these Programs is saved: {}",
        played.out.0
    );
    *oracle.files.borrow_mut() = (0..saves).map(|n| played.saved(n)).collect();
    for inputs in &steps {
        oracle.step(inputs);
    }
    let want = oracle.run.record();
    let (text, got) = read(&path);
    Recorded {
        played,
        path,
        text,
        got,
        want,
    }
}

/// The file as the log has it: a `Blob`'s 64-bit size is digits in a string, as the kit's JSON writes one (the
/// page's own file pick writes a number, which reads the same: `record.rs` holds that).
fn file_json(f: &Held) -> String {
    format!(
        r#"{{"name":"{}","media":"{}","blob":{{"size":"{}","hash":"{}"}}}}"#,
        f.name, f.media, f.size, f.hash
    )
}

fn input(name: &str, json: &str) -> (String, String) {
    (name.to_string(), json.to_string())
}

/// photo-filter: open a PNG, move a slider, save. Its first step decodes the preview, the save decodes at full
/// size, filters, encodes and saves.
fn photo_session(rig: &PicRig, file: &Held) -> Recorded {
    let mut script = file.blob_line();
    script += "OPEN\n";
    script += &rig.give("give_source", &[&hex_arg(&file.name), "-", &file.id.to_string()]);
    script += "STEP\n";
    script += &rig.give("give_brightness", &["40"]);
    script += "STEP\nSTEP\n";
    script += &rig.give("give_save", &[]);
    for _ in 0..12 {
        script += "STEP\n";
    }
    let mut steps = vec![
        vec![input("source", &file_json(file))],
        vec![input("brightness", r#"{"value":40}"#)],
        vec![],
        vec![input("save", "{}")],
    ];
    steps.extend((0..11).map(|_| vec![]));
    record(rig, "", &script, steps, (Answer::Real, Answer::Real), 1)
}

#[test]
fn photo_filter_recorded_by_the_c_run_is_wb_runs_record_for_an_open_a_slider_and_a_save() {
    let Some(rig) = rig(photo(), PHOTO_GIVES) else {
        return;
    };
    let file = png_files().remove(1);
    let r = photo_session(&rig, &file);
    same_as_oracle(&r.got, &r.want);
    assert_eq!(
        canonical(&blobs(&r.text)),
        canonical(&blobs(&r.want.to_text())),
        "the blobs: the file given, each picture decoded, the picture encoded and the file made"
    );
    let outcomes: Vec<String> = r
        .got
        .log
        .inputs
        .iter()
        .filter(|i| i.name == "decoded" || i.name == "encoded")
        .map(|i| canonical(&i.json_value()))
        .collect();
    assert_eq!(
        outcomes.len(),
        3,
        "a preview, a full decode and an encode: {outcomes:?}"
    );
    assert!(outcomes.iter().all(|o| o.contains("\"done\"")), "{outcomes:?}");
    replays(&photo(), &r.got);
}

#[test]
fn the_thumbnail_maker_recorded_by_the_c_run_is_wb_runs_record_and_replays() {
    let Some(rig) = rig(thumbnail(), &["give_source"]) else {
        return;
    };
    let file = Held::new(1, "big.png", png(&busy(300, 200)));
    let mut script = file.blob_line();
    script += "OPEN\n";
    script += &rig.give("give_source", &[&hex_arg(&file.name), "-", "1"]);
    script += "STEP\nSTEP\nSTEP\nSTEP\nSTEP\n";
    let mut steps = vec![vec![input("source", &file_json(&file))]];
    steps.extend((0..4).map(|_| vec![]));
    let r = record(&rig, "", &script, steps, (Answer::Real, Answer::Real), 1);
    same_as_oracle(&r.got, &r.want);
    assert_eq!(
        canonical(&blobs(&r.text)),
        canonical(&blobs(&r.want.to_text())),
        "the blobs"
    );
    replays(&thumbnail(), &r.got);
}

/// One run of the probe Program with the slots `modes` names (0 the platform's, 1 NULL, 2 too large, 3 failed, 4
/// declined) and, if `bad`, an `Encode` of a picture that is not one.
fn probe_record(rig: &PicRig, dec: u32, enc: u32, answers: (Answer, Answer), bad: bool) -> Recorded {
    let file = Held::new(1, "p.png", png(&opaque(busy(40, 20))));
    let mut script = file.blob_line();
    script += "OPEN\n";
    script += &rig.give("give_source", &[&hex_arg("p.png"), "-", "1"]);
    script += "STEP\n";
    let mut steps = vec![vec![input("source", &file_json(&file))]];
    if bad {
        script += &rig.give("give_bad", &[]);
        script += "STEP\n";
        steps.push(vec![input("bad", "{}")]);
    }
    script += "STEP\nSTEP\nSTEP\n";
    steps.extend((0..3).map(|_| vec![]));
    // the probe saves nothing: the oracle needs no file from the C run
    let path = scratch("picrec").join("probe.json");
    let played = rig.play(&format!("REC {}\nMODE {dec} {enc} 1\n{script}CLOSE\n", path.display()));
    assert!(played.out.statuses("step").iter().all(|s| *s == 0), "{}", played.out.0);
    assert_eq!(played.out.statuses("open"), [0], "{}", played.out.0);
    let mut oracle = Oracle::open(&rig.fix);
    (oracle.decode, oracle.encode) = answers;
    for inputs in &steps {
        oracle.step(inputs);
    }
    let want = oracle.run.record();
    let (text, got) = read(&path);
    Recorded {
        played,
        path,
        text,
        got,
        want,
    }
}

fn outcome_words(r: &Recorded) -> Vec<String> {
    r.got
        .log
        .inputs
        .iter()
        .filter(|i| i.name == "decoded" || i.name == "encoded")
        .map(|i| canonical(&i.json_value()))
        .collect()
}

/// A refused and a failed decode replay as the same outcome, and a Program that decodes nothing recordable
/// before: the record carries the request (the blob, `fit`) and the reason, and no blob but the file given.
#[test]
fn a_refused_and_a_failed_decode_are_logged_as_wb_runs_outcomes_and_replay() {
    let Some(rig) = rig(probe(), &["give_source", "give_bad", "give_loose"]) else {
        return;
    };
    let cases: [(u32, Answer, &str); 4] = [
        (1, Answer::Refuse(Refusal::NotOffered), "notOffered"),
        (2, Answer::Refuse(Refusal::TooLarge), "tooLarge"),
        (3, Answer::Fail("mock decode failed".to_string()), "mock decode failed"),
        (4, Answer::Refuse(Refusal::Declined), "declined"),
    ];
    for (mode, answer, word) in cases {
        let r = probe_record(&rig, mode, 0, (answer, Answer::Real), false);
        same_as_oracle(&r.got, &r.want);
        assert_eq!(
            canonical(&blobs(&r.text)),
            canonical(&blobs(&r.want.to_text())),
            "decode slot mode {mode}: the blobs"
        );
        let outcomes = outcome_words(&r);
        assert_eq!(outcomes.len(), 1, "decode slot mode {mode}: {outcomes:?}");
        assert!(outcomes[0].contains(word), "{word} in {}", outcomes[0]);
        assert!(
            outcomes[0].contains("\"fit\""),
            "the request is carried: {}",
            outcomes[0]
        );
        replays(&probe(), &r.got);
    }
}

/// A refused and a failed encode, and an encode of a picture that is no picture (`.failed` before the slot is
/// asked, its `rgba` held as the request's bytes), replay as the same outcome.
#[test]
fn a_refused_and_a_failed_encode_are_logged_as_wb_runs_outcomes_and_replay() {
    let Some(rig) = rig(probe(), &["give_source", "give_bad", "give_loose"]) else {
        return;
    };
    let cases: [(u32, Answer, &str, bool); 6] = [
        (1, Answer::Refuse(Refusal::NotOffered), "notOffered", false),
        (2, Answer::Refuse(Refusal::TooLarge), "tooLarge", false),
        (
            3,
            Answer::Fail("mock encode failed".to_string()),
            "mock encode failed",
            false,
        ),
        (4, Answer::Refuse(Refusal::Declined), "declined", false),
        (4, Answer::Refuse(Refusal::Declined), "declined", true),
        (0, Answer::Real, "has 5 bytes", true),
    ];
    for (mode, answer, word, bad) in cases {
        // the platform's decode answers `.done` and the Program encodes its picture, but for the `bad` run with the
        // real encode, whose decode is mocked to a refusal: the only encode is the one that is no picture
        let (dec, dec_answer) = if mode == 0 {
            (4, Answer::Refuse(Refusal::Declined))
        } else {
            (0, Answer::Real)
        };
        let r = probe_record(&rig, dec, mode, (dec_answer, answer), bad);
        same_as_oracle(&r.got, &r.want);
        assert_eq!(
            canonical(&blobs(&r.text)),
            canonical(&blobs(&r.want.to_text())),
            "encode slot mode {mode}, bad {bad}: the blobs"
        );
        let outcomes = outcome_words(&r);
        assert!(
            outcomes.iter().any(|o| o.contains(word)),
            "encode slot mode {mode}, bad {bad}: {word} in {outcomes:?}"
        );
        replays(&probe(), &r.got);
    }
}

/// A recorded run whose Program traps `memory` for a buffer too small for the pictures still ends its record at
/// the last step that committed (the same as a recorded save).
#[test]
fn a_decode_that_does_not_fit_the_runs_memory_ends_the_record_at_the_last_committed_step() {
    let Some(rig) = rig(probe(), &["give_source", "give_bad", "give_loose"]) else {
        return;
    };
    let file = Held::new(1, "big.png", png(&opaque(busy(600, 600))));
    let path = scratch("picrec").join("small.json");
    let mut script = format!("REC {}\n", path.display());
    script += &file.blob_line();
    script += "OPEN\n";
    script += &rig.give("give_loose", &[&hex_arg("big.png"), "-", "1"]);
    script += "STEP\nSTEP\nCLOSE\n";
    // 600 x 600 x 4 = 1.4 MB of pixels in a 1 MiB buffer
    let played = rig.play_with(1 << 20, &script);
    assert_eq!(played.out.statuses("open"), [0], "{}", played.out.0);
    assert!(
        played.out.statuses("step").iter().any(|s| *s != 0),
        "the step that performs the decode runs out of memory: {}",
        played.out.0
    );
    let (_, got) = read(&path);
    replays(&probe(), &got);
}

/// The record of a photo-filter session, judged by `wb bench play --replay` on every engine.
#[test]
#[ignore = "prerelease"]
fn native_picture_records_replay_with_exit_0_under_wb_play_on_tree_wasm_and_c() {
    if wb_bin().is_none() {
        panic!("the wb binary does not build, so no record can be judged by it");
    }
    let rig = rig(photo(), PHOTO_GIVES).expect("a compiler");
    let r = photo_session(&rig, &png_files().remove(1));
    let thumb_rig = rig_for_thumbnail();
    let file = Held::new(1, "big.png", png(&busy(300, 200)));
    let mut script = file.blob_line();
    script += "OPEN\n";
    script += &thumb_rig.give("give_source", &[&hex_arg(&file.name), "-", "1"]);
    script += "STEP\nSTEP\nSTEP\nSTEP\nSTEP\n";
    let mut steps = vec![vec![input("source", &file_json(&file))]];
    steps.extend((0..4).map(|_| vec![]));
    let t = record(&thumb_rig, "", &script, steps, (Answer::Real, Answer::Real), 1);
    let thumb_file = scratch("picrec").join("thumbnail.bench");
    std::fs::write(&thumb_file, format!("bench 1\n{}\n", crate::pictures::THUMBNAIL)).expect("write");
    let photo_file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/photo-filter/photo.bench");
    for engine in ["tree", "wasm", "c"] {
        for (what, file, record) in [
            ("photo-filter", &photo_file, &r.path),
            ("the thumbnail maker", &thumb_file, &t.path),
        ] {
            let (code, said) = cli_replay(file, record, engine);
            assert_eq!(code, 0, "{what} on {engine}:\n{said}");
            assert!(said.contains("same state hashes"), "{what} on {engine}: {said}");
        }
    }
}

fn rig_for_thumbnail() -> PicRig {
    rig(thumbnail(), &["give_source"]).expect("a compiler")
}

/// A longer seeded session (opens, looks, saves) recorded and replayed.
#[test]
fn a_seeded_photo_filter_session_is_recorded_and_replays() {
    let Some(rig) = rig(photo(), PHOTO_GIVES) else {
        return;
    };
    let files = png_files();
    let mut rng = Lcg(5);
    let mut script = String::new();
    for f in &files {
        script += &f.blob_line();
    }
    script += "OPEN\n";
    let mut steps = Vec::new();
    for k in 0..80 {
        let (lines, inputs) = photo_step(&rig, &files, &mut rng, k);
        script += &lines;
        script += "STEP\n";
        // `photo_step` writes a file's size as the page's pick does; the C record writes digits in a string
        steps.push(
            inputs
                .into_iter()
                .map(|(n, j)| match j.split_once("\"size\":") {
                    Some((a, b)) => {
                        let digits = b.chars().take_while(char::is_ascii_digit).count();
                        (n, format!("{a}\"size\":\"{}\"{}", &b[..digits], &b[digits..]))
                    }
                    None => (n, j),
                })
                .collect(),
        );
    }
    let encodes = {
        // the sequence's encodes are its saves: run it once to count them
        let path = scratch("picrec").join("count.json");
        let played = rig.play(&format!("REC {}\n{script}CLOSE\n", path.display()));
        played.out.saves().len()
    };
    let r = record(&rig, "", &script, steps, (Answer::Real, Answer::Real), encodes);
    same_as_oracle(&r.got, &r.want);
    assert_eq!(
        canonical(&blobs(&r.text)),
        canonical(&blobs(&r.want.to_text())),
        "the blobs"
    );
    replays(&photo(), &r.got);
    let _ = (&r.played, &r.path);
}

/// What a recorded photo-filter session of one open and one save holds beyond the same run with no record: the
/// decoded pixels kept for the log (one copy of each picture the log names: the preview, the full-size decode, the
/// picture the save encodes) and the encoded file, each at its own size. Measured with a 1200 x 800 PNG (3,840,000
/// bytes of pixels), peak bytes of the run's buffer; `cargo test -p bench-export --test it
/// a_recorded_photo_filter_save -- --nocapture` prints them.
#[test]
fn a_recorded_photo_filter_save_holds_the_pictures_it_logs() {
    let Some(rig) = rig(photo(), PHOTO_GIVES) else {
        return;
    };
    let file = Held::new(1, "wide.png", png(&opaque(busy(1200, 800))));
    let used = |record: bool| {
        let path = scratch("picrec").join("cost.json");
        let mut script = if record {
            format!("REC {}\n", path.display())
        } else {
            String::new()
        };
        script += &file.blob_line();
        script += "OPEN\n";
        script += &rig.give("give_source", &[&hex_arg(&file.name), "-", "1"]);
        script += "STEP\nSTEP\n";
        script += &rig.give("give_brightness", &["30"]);
        script += "STEP\n";
        script += &rig.give("give_save", &[]);
        for _ in 0..8 {
            script += "STEP\n";
        }
        script += "MEM\nCLOSE\n";
        let played = rig.play_with(1 << 28, &script);
        assert!(played.out.statuses("step").iter().all(|s| *s == 0), "{}", played.out.0);
        assert_eq!(played.out.saves().len(), 1, "{}", played.out.0);
        (u64::from(played.out.statuses("mem")[0]), path)
    };
    let ((with, path), (without, _)) = (used(true), used(false));
    let held = with - without;
    let record_bytes = std::fs::metadata(&path).expect("record").len();
    println!(
        "a recorded photo-filter session (1200 x 800, one open, one save) holds {held} bytes more than the same run with no record: {with} used with a record, {without} without; the record is {record_bytes} bytes"
    );
    let pixels: u64 = 1200 * 800 * 4;
    // two full-size pictures (the decode the save reads and the filtered one it encodes) and, at their size, the
    // preview and the file: kept once each, so between two and three pictures' pixels
    assert!(held >= 2 * pixels, "the pixels are held: {held}");
    assert!(held <= 3 * pixels, "{held}");
}
