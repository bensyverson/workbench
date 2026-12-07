//! The agent on a file that is one Program and no workbench (Ben's request on the lens file, "make this 75mm"): its verbs
//! answer with that file's meaning, the snippet calls the file's own functions with Bench values, and the Ask view shows the
//! reply's markdown as elements.

use wb_abi::{Frame, Patch, Request};
use wb_agent::Done;
use wb_core::Session;

const LENS: &str = include_str!("../../../../examples/lens-bench-live/lens.bench");

fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn opened(name: &str, text: &str) -> Session {
    let mut s = Session::new();
    s.init();
    s.load(name, &units(text), 0.0);
    s.agent_enable(true, 0.0);
    s
}

fn sample_of(f: &Frame) -> (u32, String) {
    f.requests
        .iter()
        .find_map(|r| match r {
            Request::Sample { id, prompt, .. } => Some((*id, prompt.clone())),
            _ => None,
        })
        .expect("a sample request")
}

#[test]
fn the_prompt_says_the_lens_file_is_a_single_program_file() {
    let mut s = opened("lens.bench", LENS);
    let (_, prompt) = sample_of(&s.agent_ask("make this 75mm", 1.0));
    assert!(prompt.contains("single-Program file"), "the kind of file is said");
    assert!(prompt.contains("`lens`"), "and its Program");
}

#[test]
fn check_play_and_show_answer_on_a_single_program_file() {
    let mut s = opened("lens.bench", LENS);
    let (id, _) = sample_of(&s.agent_ask("make this 75mm", 1.0));
    let (_, checked) = s.agent_tool(id, "return check()", 2.0);
    assert!(!checked.contains("no workbench"), "{checked}");
    assert!(
        checked.contains("ok lens.bench") || checked.contains("built lens.bench"),
        "{checked}"
    );
    let (_, played) = s.agent_tool(id, "return play(\"1\")", 2.0);
    assert!(!played.contains("no workbench"), "{played}");
    assert!(
        played.contains("focal 92.8 mm"),
        "the program's own text at its last instant: {played}"
    );
    let (_, shown) = s.agent_tool(id, "return show()", 2.0);
    assert!(
        shown.contains("single-Program") && shown.contains("crossSection"),
        "{shown}"
    );
    let (_, report) = s.agent_tool(id, "return report()", 2.0);
    assert!(report.contains("status builds"), "{report}");
}

#[test]
fn the_focal_length_is_computed_by_a_direct_call_with_bench_values() {
    let mut s = opened("lens.bench", LENS);
    let (id, _) = sample_of(&s.agent_ask("make this 75mm", 1.0));
    let code = "let sys = buildSystem(lens)\nlet fo = firstOrder(sys)\nreturn \"efl {fo.efl:.1}\"";
    let (_, r) = s.agent_tool(id, code, 2.0);
    assert_eq!(r, "efl 92.8");
    let (_, braces) = s.agent_tool(id, "return \"\\{\" + \"x\" + \"\\}\"", 2.0);
    assert_eq!(braces, "{x}");
}

#[test]
fn a_snippet_changes_the_document_only_through_the_write_verbs() {
    let mut s = opened("lens.bench", LENS);
    let before = String::from_utf16(&s.text_units()).unwrap();
    let (id, _) = sample_of(&s.agent_ask("make this 75mm", 1.0));
    s.agent_tool(id, "let fo = firstOrder(buildSystem(lens))\nreturn \"{fo.efl}\"", 2.0);
    assert_eq!(String::from_utf16(&s.text_units()).unwrap(), before);
    let (_, r) = s.agent_tool(id, "return edit(\"radius: 61.5\", \"radius: 52.0\")", 3.0);
    assert!(r.contains("applied"), "{r}");
    let (_, played) = s.agent_tool(id, "return play()", 4.0);
    assert!(!played.contains("focal 92.8"), "the edit is in the next read: {played}");
}

#[test]
fn an_apply_after_the_person_typed_since_the_prompt_is_refused_and_an_edit_is_not() {
    let mut s = opened("a.bench", "bench 1\nlet a: int = 1\n");
    let (id, _) = sample_of(&s.agent_ask("go", 1.0));
    let at = s.text_units().len();
    s.edit(at, at, &units("let typed: int = 7\n"), 2.0).unwrap();
    let (_, r) = s.agent_tool(id, "return apply(\"bench 1\\nlet a: int = 2\\n\")", 3.0);
    assert!(r.contains("changed nothing") && r.contains("source()"), "{r}");
    let (_, e) = s.agent_tool(id, "return edit(\"let a: int = 1\", \"let a: int = 2\")", 4.0);
    assert!(e.contains("applied"), "{e}");
    let text = String::from_utf16(&s.text_units()).unwrap();
    assert!(
        text.contains("let typed: int = 7") && text.contains("let a: int = 2"),
        "{text}"
    );
}

#[test]
fn run_is_gone_from_the_verbs() {
    let mut s = opened("lens.bench", LENS);
    let (id, _) = sample_of(&s.agent_ask("go", 1.0));
    let (_, r) = s.agent_tool(id, "return run(\"firstOrder\", \"[]\")", 2.0);
    assert!(r.contains("did not run"), "{r}");
}

/// The created elements' tags and the text a frame writes, in the order made.
fn made(f: &Frame) -> (Vec<String>, Vec<String>) {
    let mut tags = Vec::new();
    let mut text = Vec::new();
    for p in &f.patches {
        match p {
            Patch::Create { tag, .. } => tags.push(tag.clone()),
            Patch::Text { text: t, .. } | Patch::TextNode { text: t, .. } => text.push(t.clone()),
            _ => {}
        }
    }
    (tags, text)
}

#[test]
fn a_reply_with_a_table_and_a_list_shows_as_elements_in_the_transcript() {
    let mut s = opened("a.bench", "bench 1\nlet a: int = 1\n");
    let (id, _) = sample_of(&s.agent_ask("go", 1.0));
    let reply = "Done:\n\n- one\n- two\n\n| a | b |\n|---|---|\n| 1 | `2` |\n";
    let f = s.agent_done(
        id,
        Done::Answered {
            text: reply.into(),
            truncated: false,
        },
        2.0,
    );
    let (tags, text) = made(&f);
    for want in ["ul", "li", "table", "thead", "tbody", "tr", "th", "td", "code"] {
        assert!(tags.iter().any(|t| t == want), "no <{want}> in {tags:?}");
    }
    assert!(
        !text.iter().any(|t| t.contains('|')),
        "no raw pipes reach the page: {text:?}"
    );
}

#[test]
fn a_reply_with_script_text_is_inert() {
    let mut s = opened("a.bench", "bench 1\nlet a: int = 1\n");
    let (id, _) = sample_of(&s.agent_ask("go", 1.0));
    let f = s.agent_done(
        id,
        Done::Answered {
            text: "<script>alert(1)</script>\n\n- <img src=x onerror=alert(2)>".into(),
            truncated: false,
        },
        2.0,
    );
    let (tags, text) = made(&f);
    assert!(!tags.iter().any(|t| t == "script" || t == "img"), "{tags:?}");
    assert!(
        text.iter().any(|t| t.contains("<script>alert(1)</script>")),
        "shown as text: {text:?}"
    );
}

#[test]
fn a_streaming_reply_updates_in_place() {
    let mut s = opened("a.bench", "bench 1\nlet a: int = 1\n");
    let (id, _) = sample_of(&s.agent_ask("go", 1.0));
    s.agent_text(id, "- one", 2.0);
    let f = s.agent_text(id, "- one\n- two", 3.0);
    let (_, text) = made(&f);
    assert!(text.iter().any(|t| t == "two"), "{text:?}");
}
