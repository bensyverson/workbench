//! `run(lines)`: the lines of a `wb run` script, handed to the world's headless page as they are; `play` takes no inputs.

use super::snippet::Fake;
use wb_agent::{VERBS, host_decls, run_input};

#[test]
fn run_hands_its_lines_to_the_world_and_answers_what_it_printed() {
    let mut w = Fake::new("x");
    let r = run_input(
        "return run([\"press el=<element>\", \"expect text=<part> has=\\\"<words>\\\"\"])",
        &mut w,
    );
    assert!(!r.error, "{}", r.result);
    assert_eq!(
        w.runs,
        vec![vec![
            "press el=<element>".to_owned(),
            "expect text=<part> has=\"<words>\"".to_owned()
        ]]
    );
    assert!(r.result.contains("ran 2 lines"), "{}", r.result);
    assert!(w.clis.is_empty(), "no command line ran: {:?}", w.clis);
}

#[test]
fn play_takes_only_how_long_and_no_input_rows() {
    let (_, params) = VERBS.iter().find(|(n, _)| *n == "play").expect("play");
    assert!(!params.contains("inputs"), "{params}");
    let (_, params) = VERBS.iter().find(|(n, _)| *n == "run").expect("run");
    assert!(params.contains("lines"), "{params}");
    assert!(host_decls().contains("fn run(lines: [String]) -> String"));
    // a second argument to play is a finding now
    let mut w = Fake::new("x");
    let r = run_input("return play(\"2\", [\"row\"])", &mut w);
    assert!(r.error, "{}", r.result);
    assert!(w.clis.is_empty());
}

#[test]
fn the_prompt_teaches_run_and_no_input_rows() {
    let prompt = wb_agent::build_prompt(&wb_agent::PromptInput {
        guide: "G",
        packages: &[],
        text: "t",
        diagnostics: &[],
        request: "go",
        kind: &wb_agent::FileKind::Workbench,
    })
    .unwrap();
    for needle in ["run(lines)", "press", "expect", "names", "ok", "cascaded"] {
        assert!(prompt.contains(needle), "{needle} in the run entry");
    }
    assert!(
        !prompt.contains("play(until, inputs)") && !prompt.contains("\"T\""),
        "no input rows"
    );
    let tool = wb_agent::tool_json().to_string();
    assert!(tool.contains("run(lines)") && !tool.contains("inputs"), "{tool}");
}
