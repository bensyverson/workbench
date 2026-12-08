//! `--input <row>` on `wb bench play` and `wb play`: a row of the run log's own `inputs` array
//! (`wb-run`'s `Input`), given on the command line instead of in a log file. The Program is a demand
//! clock one (the language playground) and the workbench the camera, whose inputs are addressed
//! `<part>.<input>`.

use super::play::{PICK_JSON, all, code, dir, err, hashes, log, out, playground, put, wb};
use super::workbench::{CAMERA_LOG, camera, put as put_in};

const PICK: &str = r#"{"T": "1/1", "kind": "event", "name": "pick", "value": {"language": "json", "example": 99}}"#;
const SELECT: &str = r#"{"T": "3/2", "kind": "event", "name": "select", "value": {"node": 3}}"#;

#[test]
fn program_input_rows_play_the_same_run_as_the_log_that_holds_them() {
    let d = dir("input-flag");
    let l = put(&d.join("log.json"), &log("lisp", 0, PICK_JSON));
    let by_log = wb(&["bench", "play", &playground(), &l]);
    let by_flag = wb(&[
        "bench",
        "play",
        &playground(),
        "--program",
        "lisp",
        "--input",
        PICK,
        "--input",
        SELECT,
    ]);
    assert_eq!(code(&by_flag), 0, "{}", all(&by_flag));
    assert_eq!(hashes(&out(&by_flag)), hashes(&out(&by_log)));
    assert!(out(&by_flag).contains("ran to 3/2: 2 steps"), "{}", out(&by_flag));
    // Without a row a demand clock prints init only; with --last the last step shows.
    let none = wb(&["bench", "play", &playground(), "--program", "lisp", "--last"]);
    assert_eq!(hashes(&out(&none)).len(), 1, "{}", out(&none));
    let last = wb(&[
        "bench",
        "play",
        &playground(),
        "--program",
        "lisp",
        "--last",
        "--input",
        PICK,
        "--input",
        SELECT,
    ]);
    let s = out(&last);
    assert!(s.contains("@ 3/2") && !s.contains("@ 1/1"), "{s}");
}

#[test]
fn a_bad_input_row_is_a_usage_error_naming_the_flag() {
    let bad = [
        "not json",
        r#"{"T": "1", "kind": "event"}"#,
        r#"{"T": "1", "kind": "poke", "name": "pick", "value": null}"#,
    ];
    for row in bad {
        let o = wb(&["bench", "play", &playground(), "--program", "lisp", "--input", row]);
        assert_eq!(code(&o), 2, "{row}: {}", all(&o));
        assert!(err(&o).contains("--input"), "{row}: {}", err(&o));
    }
    let d = dir("input-replay");
    let rec = put(&d.join("rec.json"), "{}");
    let o = wb(&["bench", "play", &playground(), "--replay", &rec, "--input", PICK]);
    assert_eq!(code(&o), 2, "{}", all(&o));
    // A row the Program refuses is still the log's refusal: exit 1.
    let o = wb(&[
        "bench",
        "play",
        &playground(),
        "--program",
        "lisp",
        "--input",
        r#"{"T": "1", "kind": "event", "name": "nope", "value": null}"#,
    ]);
    assert_eq!(code(&o), 1, "{}", all(&o));
}

#[test]
fn workbench_input_rows_are_the_logs_inputs_addressed_by_part() {
    let (dir, file) = camera("play-input-flag");
    let l = put_in(&dir, "log.json", CAMERA_LOG);
    let by_log = wb(&["play", &file, &l]);
    assert_eq!(code(&by_log), 0, "{}", all(&by_log));
    let by_flag = wb(&[
        "play",
        &file,
        "--seed",
        "7",
        "--input",
        r#"{"T": "0", "kind": "param", "name": "objdist", "value": 2000}"#,
        "--input",
        r#"{"T": "1", "kind": "event", "name": "stage.tap", "value": {"x": 0.2}}"#,
        "--input",
        r#"{"T": "2", "kind": "event", "name": "stage.tap", "value": {"x": 0.9}}"#,
    ]);
    assert_eq!(code(&by_flag), 0, "{}", all(&by_flag));
    assert_eq!(out(&by_flag), out(&by_log));
    // A row after a log's own inputs is added to them.
    let more = wb(&[
        "play",
        &file,
        &l,
        "--input",
        r#"{"T": "3", "kind": "event", "name": "stage.tap", "value": {"x": 0.5}}"#,
    ]);
    assert_eq!(code(&more), 0, "{}", all(&more));
    assert!(out(&more).contains("@ 3/1"), "{}", out(&more));
    // A row for a part the workbench lacks is refused, with how an input is addressed.
    let o = wb(&[
        "play",
        &file,
        "--input",
        r#"{"T": "1", "kind": "event", "name": "nowhere.tap", "value": {}}"#,
    ]);
    assert_eq!(code(&o), 1, "{}", all(&o));
    assert!(err(&o).contains("<part>.<input>"), "{}", err(&o));
}
