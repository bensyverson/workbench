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
    assert_eq!(d.event(next, event::ACTIVATE, ""), Reaction::Moved);
    assert_eq!(d.position(), 1);
    assert_eq!(d.event(slider, event::INPUT, "4"), Reaction::Moved);
    assert_eq!(d.position(), 4);
    assert_eq!(d.event(prev, event::ACTIVATE, ""), Reaction::Moved);
    assert_eq!(d.position(), 3);
    assert_eq!(d.event(slider, event::INPUT, "nope"), Reaction::None);
    assert_eq!(d.event(9999, event::ACTIVATE, ""), Reaction::None);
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
    assert_eq!(d.event(current, event::ACTIVATE, ""), Reaction::None, "already there");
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
    assert_eq!(d.event(parent, event::ACTIVATE, ""), Reaction::Moved);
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
        d.event(picker, event::CHANGE_VALUE, "1"),
        Reaction::Trace(Call::Function("ray".into())),
        "the option's value is the call's index"
    );
    assert_eq!(d.chosen(), Some(&Call::Function("ray".into())));
    d.set_calls(vec![Call::Hook("step".into()), Call::Function("ray".into())]);
    assert_eq!(d.chosen(), Some(&Call::Function("ray".into())));
    assert_eq!(d.event(picker, event::CHANGE_VALUE, "9"), Reaction::None);
    assert_eq!(
        d.event(picker, event::CHANGE_VALUE, ""),
        Reaction::None,
        "the placeholder picks nothing"
    );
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

#[test]
fn the_pane_listens_only_for_the_kinds_the_page_sends_to_the_run_worker() {
    // web/boot.js drops a plain CLICK or CHANGE on a node the run worker made: only the encoded events reach it
    let mut d = traced();
    let p = d.draw(5_000, 50);
    let kinds: Vec<u32> = p
        .iter()
        .filter_map(|x| match x {
            Patch::Listen { event, .. } => Some(*event),
            _ => None,
        })
        .collect();
    assert!(!kinds.is_empty());
    for k in &kinds {
        assert!(
            [event::ACTIVATE, event::INPUT, event::CHANGE_VALUE].contains(k),
            "kind {k} never reaches the run worker"
        );
    }
}

#[test]
fn a_value_as_long_as_a_lens_prescription_is_clipped_in_the_result_line_and_in_a_row() {
    let src = "bench 1\nfn big() -> [int] {\n    var l: [int] = []\n    for i in 0..<400 {\n        l.push(i * 1000)\n    }\n    return l\n}\n";
    let c = bench_check::check("big.bench", src, &NoFiles);
    assert!(c.ok());
    let mut d = Debugger::new();
    d.set_calls(vec![Call::Function("big".into())]);
    d.trace_function(
        &c,
        "big",
        vec![FileText {
            index: 0,
            path: "big.bench".into(),
            text: src.into(),
        }],
    );
    let last = d.trace().expect("trace").steps.len() - 1;
    d.go(last);
    let p = d.draw(5_000, 50);
    let longest = p
        .iter()
        .filter_map(|x| match x {
            Patch::Text { text, .. } => Some(text.chars().count()),
            _ => None,
        })
        .max()
        .expect("text");
    assert!(longest <= 200, "a text of {longest} characters floods the pane");
    assert!(
        p.iter()
            .any(|x| matches!(x, Patch::Text { text, .. } if text.starts_with("result ") && text.ends_with("..."))),
        "the clipped result says it is clipped"
    );
}

#[test]
fn the_table_starts_a_few_steps_before_the_current_one_so_it_is_on_screen_in_a_short_table() {
    let src =
        "bench 1\nfn big() -> int {\n    var t = 0\n    for i in 0..<400 {\n        t += i\n    }\n    return t\n}\n";
    let c = bench_check::check("big.bench", src, &NoFiles);
    assert!(c.ok());
    let mut d = Debugger::new();
    d.set_calls(vec![Call::Function("big".into())]);
    d.trace_function(&c, "big", Vec::new());
    let n = d.trace().expect("trace").steps.len();
    assert!(n > 1_000);
    let numbers = |p: &[Patch]| -> Vec<usize> {
        // each row's first cell is its step number
        let mut rows = Vec::new();
        let mut cells = std::collections::HashSet::new();
        for x in p {
            if let Patch::Attr { id, name, value } = x
                && name == "class"
                && value == "debugger-n"
            {
                cells.insert(*id);
            }
        }
        for x in p {
            if let Patch::Text { id, text } = x
                && cells.contains(id)
            {
                rows.push(text.parse().expect("a number"));
            }
        }
        rows
    };
    d.go(500);
    let rows = numbers(&d.draw(5_000, 50));
    assert_eq!(rows.first(), Some(&498), "three steps before step 501: {rows:?}");
    assert_eq!(rows.get(3), Some(&501), "the current step is the fourth row");
    d.go(usize::MAX);
    let rows = numbers(&d.draw(5_000, 50));
    assert_eq!(rows.last(), Some(&n), "the last step is the table's last row");
    assert_eq!(
        rows.len(),
        4,
        "only what lies ahead of the current step is drawn: {rows:?}"
    );
}

fn created_tags(p: &[Patch]) -> Vec<&str> {
    p.iter()
        .filter_map(|x| match x {
            Patch::Create { tag, .. } => Some(tag.as_str()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_move_draws_the_body_and_leaves_the_slider_and_the_picker_standing() {
    let mut d = traced();
    let whole = d.draw(5_000, 50);
    let slider = node_with(&whole, "debugger-slider").expect("a slider");
    assert!(created_tags(&whole).contains(&"input") && created_tags(&whole).contains(&"select"));
    assert_eq!(d.draw(5_000, 50), vec![], "nothing changed, nothing drawn");
    d.event(slider, event::INPUT, "3");
    let moved = d.draw(5_000, 50);
    assert!(
        !created_tags(&moved).contains(&"input") && !created_tags(&moved).contains(&"select"),
        "a person dragging the slider keeps the node: {moved:?}"
    );
    assert!(!moved.contains(&Patch::Clear { id: 50 }), "the host is not cleared");
    assert!(
        moved
            .iter()
            .any(|x| matches!(x, Patch::Attr { id, name, value } if *id == slider && name == "value" && value == "3")),
        "the slider is told where it is"
    );
    assert!(
        moved
            .iter()
            .any(|x| matches!(x, Patch::Text { text, .. } if text.starts_with("step 4 of"))),
        "the count follows"
    );
    assert!(d.owns(slider));
    // the rows of the new draw answer clicks
    let current = node_with(&moved, "current").expect("a current row");
    assert!(d.owns(current));
}

#[test]
fn prev_and_next_say_when_they_cannot_move() {
    let mut d = traced();
    let whole = d.draw(5_000, 50);
    let prev = node_with(&whole, "debugger-prev").expect("Prev");
    let next = node_with(&whole, "debugger-next").expect("Next");
    let disabled = |p: &[Patch], id: u32| {
        p.iter()
            .any(|x| matches!(x, Patch::Attr { id: i, name, .. } if *i == id && name == "disabled"))
    };
    let enabled = |p: &[Patch], id: u32| {
        p.iter()
            .any(|x| matches!(x, Patch::RemoveAttr { id: i, name } if *i == id && name == "disabled"))
    };
    assert!(
        disabled(&whole, prev) && !disabled(&whole, next),
        "at the first step Prev is off"
    );
    d.forward();
    let p = d.draw(5_000, 50);
    assert!(enabled(&p, prev), "Prev works again: {p:?}");
    d.go(usize::MAX);
    let p = d.draw(5_000, 50);
    assert!(disabled(&p, next), "at the last step Next is off");
}

#[test]
fn stepping_for_a_long_time_never_walks_out_of_the_panes_id_range() {
    let mut d = traced();
    let top = |p: &[Patch]| {
        p.iter()
            .filter_map(|x| match x {
                Patch::Create { id, .. } => Some(*id),
                _ => None,
            })
            .max()
    };
    let first = top(&d.draw(5_000, 50)).expect("nodes");
    let n = d.trace().expect("trace").steps.len();
    let mut worst = first;
    for i in 0..2_000 {
        d.go(i % n);
        d.forward();
        d.back();
        worst = worst.max(top(&d.draw(5_000, 50)).unwrap_or(0));
    }
    assert!(worst < first + 2_000, "ids grew from {first} to {worst}");
}

#[test]
fn the_pane_keeps_its_arrow_keys_and_the_chosen_call_is_the_selected_option() {
    let mut d = traced();
    let p = d.draw(5_000, 50);
    assert!(
        p.iter()
            .any(|x| matches!(x, Patch::Attr { name, value, .. } if name == "data-wb-keys" && value == "slider")),
        "the root keeps the slider keys"
    );
    let selected = |p: &[Patch]| {
        p.iter()
            .filter(|x| matches!(x, Patch::Attr { name, value, .. } if name == "selected" && value == "true"))
            .count()
    };
    assert_eq!(selected(&p), 1, "with no call chosen the placeholder is the selection");
    assert!(
        !p.iter()
            .any(|x| matches!(x, Patch::Attr { name, value, .. } if name == "selected" && value != "true")),
        "the page selects an option by the attribute being there, so an option that is not chosen has none"
    );
    d.set_calls(vec![Call::Function("ray".into())]);
    d.pick(0);
    d.trace_function(&bench_check::check("lens.bench", SRC, &NoFiles), "ray", files());
    let p = d.draw(5_000, 50);
    assert_eq!(selected(&p), 1, "one option is selected, the chosen call");
    assert!(p.iter().any(|x| matches!(x, Patch::Text { text, .. } if text == "ray")));
}
