//! `play(until, inputs)`: each input row is one log input as JSON, handed to the command line's `--input` unchanged.

use super::snippet::Fake;
use wb_agent::{FileKind, ProgramInfo, run_input};

#[test]
fn play_passes_each_input_row_as_an_input_flag_in_order() {
    let mut w = Fake::new("x");
    let r = run_input(
        "return play(\"2\", [\"\\{\\\"T\\\": \\\"1\\\"\\}\", \"row two\"])",
        &mut w,
    );
    assert!(!r.error, "{}", r.result);
    assert_eq!(
        w.clis,
        vec![vec![
            "play",
            "--until",
            "2",
            "--input",
            "{\"T\": \"1\"}",
            "--input",
            "row two",
            "--last"
        ]]
    );
    // The rows with the default time: an empty `until`.
    let mut w = Fake::new("x");
    let r = run_input("return play(\"\", [\"a\"])", &mut w);
    assert!(!r.error, "{}", r.result);
    assert_eq!(w.clis, vec![vec!["play", "--input", "a", "--last"]]);
}

#[test]
fn on_a_single_program_file_the_program_gets_the_rows() {
    let kind = FileKind::Programs(vec![ProgramInfo {
        name: "lens".into(),
        views: vec![],
    }]);
    let mut w = Fake::open("bench 1\n", kind);
    run_input("return play(\"3\", [\"row\"])", &mut w);
    assert_eq!(
        w.clis,
        vec![vec![
            "bench",
            "play",
            "--program",
            "lens",
            "--until",
            "3",
            "--input",
            "row",
            "--last"
        ]]
    );
}

#[test]
fn the_prompt_teaches_the_rows_with_placeholders_and_the_brace_escape() {
    let prompt = wb_agent::build_prompt(&wb_agent::PromptInput {
        guide: "G",
        packages: &[],
        text: "t",
        diagnostics: &[],
        request: "go",
        kind: &FileKind::Workbench,
    })
    .unwrap();
    for needle in [
        "play(until, inputs)",
        "\"T\"",
        "<input>",
        "<value>",
        "<part>.<input>",
        "demand",
    ] {
        assert!(prompt.contains(needle), "{needle} in the play entry");
    }
    let tool = wb_agent::tool_json().to_string();
    assert!(tool.contains("play(until, inputs)"), "{tool}");
}

#[test]
fn rows_given_to_a_library_are_refused_not_dropped() {
    let mut w = Fake::open(
        "bench 1\nfn f() -> int { return 1 }\n",
        FileKind::Library(vec!["f".into()]),
    );
    let r = run_input("return play(\"1\", [\"row\"])", &mut w);
    assert!(w.clis.is_empty(), "nothing ran: {:?}", w.clis);
    assert!(r.result.contains("no Program"), "{}", r.result);
}
