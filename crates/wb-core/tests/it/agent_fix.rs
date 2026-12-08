//! The agent's `fix()` and `at()` over the real session: the safe fixes land as one undo step of the request, and `at`
//! answers from the same `wb bench at` the command line has.

use wb_abi::Request;
use wb_core::Session;

const DOC: &str = "bench 1\nfn size(xs: [int]) -> int {\n  return xs.count()\n}\n";

fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn text_of(s: &Session) -> String {
    String::from_utf16(&s.text_units()).expect("text")
}

fn asked(s: &mut Session) -> u32 {
    let f = s.agent_ask("go", 1.0);
    f.requests
        .iter()
        .find_map(|r| match r {
            Request::Sample { id, .. } => Some(*id),
            _ => None,
        })
        .expect("a sample request")
}

#[test]
fn fix_applies_the_safe_fixes_as_the_requests_one_step() {
    let mut s = Session::new();
    s.init();
    s.load("a.bench", &units(DOC), 0.0);
    s.agent_enable(true, 0.0);
    let id = asked(&mut s);
    let (f, r) = s.agent_tool(id, "return fix()", 2.0);
    assert!(r.starts_with("fixed 1 in a.bench: A018 line 3"), "{r}");
    assert!(f.edit.is_some(), "the editor applies the change");
    assert_eq!(f.undo_depth, 1);
    assert_eq!(
        text_of(&s),
        "bench 1\nfn size(xs: [int]) -> int {\n  return xs.count\n}\n"
    );
    // a second call finds nothing left
    let (_, again) = s.agent_tool(id, "return fix()", 3.0);
    assert!(again.starts_with("nothing to fix"), "{again}");
}

#[test]
fn at_answers_what_is_at_a_place_of_the_open_file() {
    let mut s = Session::new();
    s.init();
    s.load("a.bench", &units(DOC), 0.0);
    s.agent_enable(true, 0.0);
    let id = asked(&mut s);
    let (_, r) = s.agent_tool(id, "return at(\"3:13\")", 2.0);
    assert!(r.starts_with("at a.bench:3:12  member  .count"), "{r}");
    assert!(r.contains("finding A018 error"), "{r}");
    assert!(r.contains("  edit 3:18-3:20 \"\"  safe"), "{r}");
}
