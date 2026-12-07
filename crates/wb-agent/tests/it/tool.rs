//! The tool's description and a result cut to what a tool result may hold.

use wb_agent::{MAX_RESULT_BYTES, TOOL_NAME, cut, tool_json};

#[test]
fn the_tool_is_one_with_a_code_input() {
    let j = tool_json();
    assert!(j.contains(&format!("\"name\":\"{TOOL_NAME}\"")), "{j}");
    assert!(j.contains("\"inputSchema\""));
    assert!(j.contains("\"required\":[\"code\"]"));
    assert!(wb_base::json::parse(&j).is_ok(), "the description is JSON");
}

#[test]
fn a_short_result_is_as_it_is() {
    assert_eq!(cut("fine"), "fine");
}

#[test]
fn a_long_result_is_cut_within_the_cap_with_advice() {
    let long = "x".repeat(MAX_RESULT_BYTES * 2);
    let c = cut(&long);
    assert!(c.len() <= MAX_RESULT_BYTES);
    assert!(c.contains("... cut:"));
    assert!(c.contains("Return less"));
}

#[test]
fn a_cut_never_ends_between_the_bytes_of_a_character() {
    let long = "é".repeat(MAX_RESULT_BYTES);
    let c = cut(&long);
    assert!(c.contains("... cut:"));
    assert!(c.len() <= MAX_RESULT_BYTES);
}
