//! Probes from the review of the agent's language-crate half (rev65al).

use wb_abi::Request;
use wb_core::Session;

const DOC: &str = "bench 1\nlet gain: int = 1\nfn one() -> int { return gain }\n";

fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn text_of(s: &Session) -> String {
    String::from_utf16(&s.text_units()).expect("text")
}

fn request_id(f: &wb_abi::Frame) -> u32 {
    f.requests
        .iter()
        .find_map(|r| match r {
            Request::Sample { id, .. } => Some(*id),
            _ => None,
        })
        .expect("a sample request")
}

/// The person types, undoes, and the request writes again while the person's step waits in redo: the fold must not
/// leave a redo step that no longer fits the text.
#[test]
fn a_fold_drops_the_redo_steps_it_no_longer_fits() {
    let mut s = Session::new();
    s.init();
    s.load("a.bench", &units(DOC), 0.0);
    s.agent_enable(true, 0.0);
    let id = request_id(&s.agent_ask("go", 1.0));
    s.agent_tool(id, "return edit(\"gain: int = 1\", \"gain: int = 5\")", 2.0);
    // the person types at the very end, then takes it back: that step waits in redo
    let at = text_of(&s).len();
    s.edit(at, at, &units("// hi\n"), 3.0).unwrap();
    s.undo(4.0).unwrap();
    // the request writes again; it folds into its own step, which is back in force
    s.agent_tool(id, "return edit(\"gain: int = 5\", \"gain: int = 7777777\")", 5.0);
    let before = text_of(&s);
    let redone = s.redo(6.0);
    let after = text_of(&s);
    assert!(
        redone.is_none() || after == format!("{before}// hi\n"),
        "redo made {after:?} from {before:?}"
    );
}
