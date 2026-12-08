//! The agent's `run(lines)` over the real session: the lines of a `wb run` script run on a headless page of the open
//! document, so the agent presses what a person presses and reads the change in the answer.

use super::agent::camera;
use wb_abi::{Frame, Request};
use wb_core::Session;

const PADS: &str = include_str!("headless_pads.bench");

fn sample_id(f: &Frame) -> u32 {
    f.requests
        .iter()
        .find_map(|r| match r {
            Request::Sample { id, .. } => Some(*id),
            _ => None,
        })
        .expect("a sample request")
}

fn opened(text: &str) -> Session {
    let mut s = Session::new();
    s.init();
    s.load("pads.bench", &text.encode_utf16().collect::<Vec<u16>>(), 0.0);
    s.agent_enable(true, 0.0);
    s
}

#[test]
fn a_view_element_pressed_through_run_changes_what_the_part_says() {
    let mut s = opened(&PADS.replace("{{SNARE}}", "37"));
    let id = sample_id(&s.agent_ask("go", 1.0));
    // an expect that fails says what the part holds, so a look before the press reads "none"
    let code = "return run([\"expect text=drums has=\\\"voice: snare\\\"\", \"press label=Snare\", \"wait for=0.3\", \"expect text=drums has=\\\"voice: snare, held 0\\\"\"])";
    let (_, answer) = s.agent_tool(id, code, 2.0);
    assert!(answer.contains("voice: none"), "before the press: {answer}");
    assert!(
        answer.contains("3 ok, 1 failed, 0 cascaded"),
        "the press changed it: {answer}"
    );
    // a failed act cascades the rest, as `wb run` does
    let code = "return run([\"press label=Nowhere\", \"wait for=0.3\"])";
    let (_, failed) = s.agent_tool(id, code, 3.0);
    assert!(failed.contains("1 failed, 1 cascaded"), "{failed}");
}

#[test]
fn each_run_starts_fresh_and_the_persons_page_is_not_touched() {
    let mut s = opened(&PADS.replace("{{SNARE}}", "37"));
    let id = sample_id(&s.agent_ask("go", 1.0));
    let first = "return run([\"press label=Hat\", \"wait for=0.3\", \"expect text=drums has=\\\"voice: hat\\\"\"])";
    let (_, a) = s.agent_tool(id, first, 2.0);
    assert!(a.contains("3 ok"), "{a}");
    let (_, b) = s.agent_tool(id, "return run([\"expect text=drums has=\\\"voice: none\\\"\"])", 3.0);
    assert!(b.contains("1 ok"), "the earlier press is not in this copy: {b}");
}

#[test]
fn a_composed_workbench_lists_its_parts_views_by_part_and_view() {
    let mut s = camera();
    let id = sample_id(&s.agent_ask("go", 1.0));
    let (_, names) = s.agent_tool(id, "return run([\"names\"])", 2.0);
    assert!(!names.contains("exit"), "{names}");
    assert!(names.contains("ok"), "{names}");
    // a line the page does not know is a failed line that names the verbs
    let (_, bad) = s.agent_tool(id, "return run([\"nonsense\"])", 3.0);
    assert!(bad.contains("1 failed"), "{bad}");
}

#[test]
fn the_agent_run_refuses_the_verbs_that_write_files_or_ask_the_agent() {
    // the agent has no file system, and never sends `ask` to itself (`Surface::Agent`): a line that claimed "wrote x.json"
    // would tell it a file exists that nothing kept
    let mut s = opened(&PADS.replace("{{SNARE}}", "37"));
    let id = sample_id(&s.agent_ask("go", 1.0));
    for line in ["record file=x.json", "shot file=x", "ask q=hi"] {
        let code = format!("return run([\"{line}\"])");
        let (_, a) = s.agent_tool(id, &code, 2.0);
        assert!(a.contains("1 failed") && !a.contains("wrote"), "{line}: {a}");
    }
}
