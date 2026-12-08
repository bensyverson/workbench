//! `--input` is retired from `wb bench play` and `wb play`: a row typed on a command line tests nothing a person does,
//! and `wb run` presses the view's own elements. The flag is a usage error that says so.

use super::play::{all, code, err, playground, wb};
use super::workbench::camera;

const ROW: &str = r#"{"T": "1/1", "kind": "event", "name": "pick", "value": {"language": "json", "example": 99}}"#;

#[test]
fn bench_play_input_is_a_usage_error_naming_wb_run() {
    let o = wb(&["bench", "play", &playground(), "--program", "lisp", "--input", ROW]);
    assert_eq!(code(&o), 2, "{}", all(&o));
    assert!(err(&o).contains("--input") && err(&o).contains("wb run"), "{}", err(&o));
    // without a value too: the retirement is said, not a missing-value complaint
    let o = wb(&["bench", "play", &playground(), "--program", "lisp", "--input"]);
    assert_eq!(code(&o), 2, "{}", all(&o));
    assert!(err(&o).contains("wb run"), "{}", err(&o));
    // the rest of the command still plays
    let o = wb(&["bench", "play", &playground(), "--program", "lisp", "--last"]);
    assert_eq!(code(&o), 0, "{}", all(&o));
}

#[test]
fn wb_play_input_is_a_usage_error_naming_wb_run() {
    let (_dir, file) = camera("play-input-retired");
    let o = wb(&["play", &file, "--input", ROW]);
    assert_eq!(code(&o), 2, "{}", all(&o));
    assert!(err(&o).contains("--input") && err(&o).contains("wb run"), "{}", err(&o));
    let o = wb(&["play", &file, "--last"]);
    assert_eq!(code(&o), 0, "{}", all(&o));
}
