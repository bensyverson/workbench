//! The Debugger pane's model and its patches: stepping a traced call with Prev, Next, the slider, the arrow keys and a
//! click, the step table and the line groups, and the mark of the current step (UTF-16 units, the text's hash).

use bench_check::SourceProvider;
use wb_abi::schema::event;
use wb_abi::{Patch, Request};
use wb_core::debugger::{Call, Debugger, FileText, Reaction};
use wb_core::nodes::Nodes;

struct NoFiles;
impl SourceProvider for NoFiles {
    fn file(&self, _: &str) -> Option<String> {
        None
    }
    fn package(&self, _: &str) -> Option<String> {
        None
    }
}

/// A comment with a character past the BMP and an accent before the code, so byte and UTF-16 offsets differ.
const SRC: &str = "bench 1\n// a ray \u{1F4A1} caf\u{e9}\n\
fn bend(a: f64) -> f64 {\n    let s = a * 2.0\n    return s + 1.0\n}\n\
fn ray() -> f64 {\n    let y = bend(0.5)\n    return y\n}\n";

fn files() -> Vec<FileText> {
    vec![FileText {
        index: 0,
        path: "lens.bench".into(),
        text: SRC.into(),
    }]
}

fn traced() -> Debugger {
    let c = bench_check::check("lens.bench", SRC, &NoFiles);
    assert!(c.ok());
    let mut d = Debugger::new();
    d.set_calls(vec![Call::Function("ray".into())]);
    d.trace_function(&c, "ray", files());
    assert!(d.failure().is_none(), "{:?}", d.failure());
    d
}

fn draw(d: &mut Debugger) -> Vec<Patch> {
    let mut n = Nodes::new(100);
    d.render(&mut n, 50);
    n.take()
}

fn node_with(patches: &[Patch], class: &str) -> Option<u32> {
    patches.iter().find_map(|p| match p {
        Patch::Attr { id, name, value } if name == "class" && value.split(' ').any(|c| c == class) => Some(*id),
        _ => None,
    })
}

#[test]
fn next_and_prev_walk_the_steps_and_stop_at_the_ends() {
    let mut d = traced();
    let n = d.trace().expect("trace").steps.len();
    assert!(n > 5);
    assert_eq!(d.position(), 0);
    assert_eq!(d.back(), Reaction::None, "no step before the first");
    assert_eq!(d.forward(), Reaction::Moved);
    assert_eq!(d.position(), 1);
    assert_eq!(d.go(n + 40), Reaction::Moved);
    assert_eq!(d.position(), n - 1, "clamped to the last");
    assert_eq!(d.forward(), Reaction::None);
    assert_eq!(d.back(), Reaction::Moved);
}

#[test]
fn the_arrow_keys_step_and_home_and_end_go_to_the_ends() {
    let mut d = traced();
    assert_eq!(d.key("ArrowRight"), Reaction::Moved);
    assert_eq!(d.key("ArrowDown"), Reaction::Moved);
    assert_eq!(d.position(), 2);
    assert_eq!(d.key("ArrowLeft"), Reaction::Moved);
    assert_eq!(d.position(), 1);
    assert_eq!(d.key("End"), Reaction::Moved);
    assert_eq!(d.position(), d.trace().expect("trace").steps.len() - 1);
    assert_eq!(d.key("Home"), Reaction::Moved);
    assert_eq!(d.position(), 0);
    assert_eq!(d.key("KeyQ"), Reaction::None);
}

#[test]
fn the_controls_in_the_patches_move_the_step() {
    let mut d = traced();
    let p = draw(&mut d);
    let next = node_with(&p, "debugger-next").expect("a Next button");
    let prev = node_with(&p, "debugger-prev").expect("a Prev button");
    let slider = node_with(&p, "debugger-slider").expect("a slider");
    let max = d.trace().expect("trace").steps.len() - 1;
    assert!(
        p.iter()
            .any(|x| matches!(x, Patch::Attr { id, name, value } if *id == slider && name == "max" && *value == max.to_string())),
        "the slider spans the steps"
    );
    assert!(p.contains(&Patch::Listen {
        id: slider,
        event: event::INPUT
    }));
    assert_eq!(d.event(next, event::CLICK, ""), Reaction::Moved);
    assert_eq!(d.position(), 1);
    assert_eq!(d.event(slider, event::INPUT, "4"), Reaction::Moved);
    assert_eq!(d.position(), 4);
    assert_eq!(d.event(prev, event::CLICK, ""), Reaction::Moved);
    assert_eq!(d.position(), 3);
    assert_eq!(d.event(slider, event::INPUT, "nope"), Reaction::None);
    assert_eq!(d.event(9999, event::CLICK, ""), Reaction::None);
}

#[test]
fn the_table_marks_the_current_row_and_a_click_on_a_row_or_a_line_group_jumps() {
    let mut d = traced();
    d.go(3);
    let p = draw(&mut d);
    let current = node_with(&p, "current").expect("a current row");
    let rows = p
        .iter()
        .filter(
            |x| matches!(x, Patch::Attr { name, value, .. } if name == "class" && value.starts_with("debugger-row")),
        )
        .count();
    assert_eq!(rows, d.trace().expect("trace").steps.len().min(100));
    // the row for step 4 has its number in the first cell's text
    assert!(p.iter().any(|x| matches!(x, Patch::Text { text, .. } if text == "4")));
    assert_eq!(d.event(current, event::CLICK, ""), Reaction::None, "already there");
    // by line: `return y` (line 9) is one group; the group's click jumps to its first step
    let line = p
        .iter()
        .position(|x| matches!(x, Patch::Text { text, .. } if text == "line 9"))
        .expect("a group for line 9");
    let group = match &p[line] {
        Patch::Text { id, .. } => *id,
        _ => unreachable!(),
    };
    let parent = p
        .iter()
        .find_map(|x| match x {
            Patch::Create { id, parent, .. } if *id == group => Some(*parent),
            _ => None,
        })
        .expect("its parent");
    assert_eq!(d.event(parent, event::CLICK, ""), Reaction::Moved);
    assert_eq!(d.current().expect("step").line, 9);
}

#[test]
fn the_picker_asks_for_a_trace_of_the_chosen_call_and_keeps_its_choice() {
    let mut d = traced();
    d.set_calls(vec![Call::Function("other".into()), Call::Function("ray".into())]);
    assert_eq!(d.chosen(), None, "a call that moved is not guessed at");
    let p = draw(&mut d);
    let picker = p
        .iter()
        .find_map(|x| match x {
            Patch::Create { id, tag, .. } if tag == "select" => Some(*id),
            _ => None,
        })
        .expect("a picker");
    assert_eq!(
        d.event(picker, event::CHANGE, "1"),
        Reaction::Trace(Call::Function("ray".into()))
    );
    assert_eq!(d.chosen(), Some(&Call::Function("ray".into())));
    d.set_calls(vec![Call::Hook("step".into()), Call::Function("ray".into())]);
    assert_eq!(d.chosen(), Some(&Call::Function("ray".into())));
    assert_eq!(d.event(picker, event::CHANGE, "9"), Reaction::None);
}

#[test]
fn the_mark_is_the_current_steps_span_in_utf16_units_with_the_texts_hash() {
    let mut d = traced();
    let ret = d
        .trace()
        .expect("trace")
        .steps
        .iter()
        .position(|s| s.text == "return y")
        .expect("the return ran");
    d.go(ret);
    let units: Vec<u16> = SRC.encode_utf16().collect();
    let Some(Request::Mark { file, start, end, hash }) = d.mark() else {
        panic!("no mark");
    };
    assert_eq!(file, "lens.bench");
    assert_eq!(
        String::from_utf16(&units[start as usize..end as usize]).expect("utf16"),
        "return y"
    );
    assert_ne!(
        start as usize,
        SRC.find("return y").expect("byte offset"),
        "bytes and units differ after the emoji"
    );
    assert_eq!(hash, wb_abi::text_hash(units.iter().copied()));
    // an edited text hashes differently, which is what the editor core ignores the mark by
    let edited: Vec<u16> = format!("{SRC} ").encode_utf16().collect();
    assert_ne!(hash, wb_abi::text_hash(edited.iter().copied()));
}

#[test]
fn a_call_that_cannot_be_traced_says_so_and_has_no_mark() {
    let c = bench_check::check("lens.bench", SRC, &NoFiles);
    let mut d = Debugger::new();
    d.trace_function(&c, "missing", files());
    assert!(d.failure().is_some());
    assert!(d.mark().is_none());
    assert!(d.current().is_none());
    assert_eq!(d.forward(), Reaction::None);
    let p = draw(&mut d);
    assert!(
        p.iter()
            .any(|x| matches!(x, Patch::Text { text, .. } if text.contains("missing") || text.contains("function")))
    );
}
