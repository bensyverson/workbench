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
    assert_eq!(
        selected(&p),
        2,
        "with no call chosen each picker's placeholder is its selection"
    );
    assert!(
        !p.iter()
            .any(|x| matches!(x, Patch::Attr { name, value, .. } if name == "selected" && value != "true")),
        "the page selects an option by the attribute being there, so an option that is not chosen has none"
    );
    d.set_calls(vec![Call::Function("ray".into())]);
    d.pick(0);
    d.trace_function(&bench_check::check("lens.bench", SRC, &NoFiles), "ray", files());
    let p = d.draw(5_000, 50);
    assert_eq!(
        selected(&p),
        2,
        "one option of each picker is selected: the chosen call, and the jump's placeholder"
    );
    assert!(p.iter().any(|x| matches!(x, Patch::Text { text, .. } if text == "ray")));
}

/// The texts of the nodes of `class`, in the order the patches set them.
fn texts_of(p: &[Patch], class: &str) -> Vec<String> {
    let ids: Vec<u32> = p
        .iter()
        .filter_map(|x| match x {
            Patch::Attr { id, name, value } if name == "class" && value.split(' ').any(|c| c == class) => Some(*id),
            _ => None,
        })
        .collect();
    p.iter()
        .filter_map(|x| match x {
            Patch::Text { id, text } if ids.contains(id) => Some(text.clone()),
            _ => None,
        })
        .collect()
}

fn traced_src(src: &str, func: &str) -> Debugger {
    let c = bench_check::check("t.bench", src, &NoFiles);
    assert!(c.ok(), "{:?}", c.codes());
    let mut d = Debugger::new();
    d.set_calls(vec![Call::Function(func.into())]);
    d.pick(0);
    d.trace_function(
        &c,
        func,
        vec![FileText {
            index: 0,
            path: "t.bench".into(),
            text: src.into(),
        }],
    );
    assert!(d.failure().is_none(), "{:?}", d.failure());
    d
}

#[test]
fn the_result_line_shows_a_record_with_its_field_names_cut_with_an_ellipsis() {
    let src = "bench 1\nrecord Lens { focal: f64, back: f64, note: String }\n\
fn mk() -> Lens {\n    return Lens(focal: 116.5, back: 113.25, note: \"a prescription note that runs on and on and on and on and on and on and on and on and on and on and on and on and on and on and on and on and on and on and on and on\")\n}\n";
    let mut d = traced_src(src, "mk");
    d.go(usize::MAX);
    let p = d.draw(5_000, 50);
    let result = p
        .iter()
        .find_map(|x| match x {
            Patch::Text { text, .. } if text.starts_with("result ") => Some(text.clone()),
            _ => None,
        })
        .expect("a result line");
    assert!(
        result.starts_with("result {focal: 116.5, back: 113.25, note: \"a prescription"),
        "{result}"
    );
    assert!(result.ends_with("..."), "{result}");
}

const LOOP: &str =
    "bench 1\nfn big() -> int {\n    var t = 0\n    for i in 0..<400 {\n        t += i\n    }\n    return t\n}\n";

#[test]
fn the_by_line_table_lists_only_the_lines_of_the_steps_shown_in_line_order() {
    let mut d = traced_src(LOOP, "big");
    d.go(500);
    let p = d.draw(5_000, 50);
    let lines = texts_of(&p, "debugger-lineno");
    assert!(!lines.is_empty());
    assert!(
        lines.iter().all(|l| l == "line 4" || l == "line 5"),
        "the loop is all that is in the table around step 501, not `var t` (line 3) or `return t` (line 7): {lines:?}"
    );
    assert_eq!(lines, {
        let mut s = lines.clone();
        s.sort();
        s
    });
    let counts: u32 = texts_of(&p, "debugger-count")
        .iter()
        .filter_map(|t| t.strip_suffix(" steps").and_then(|n| n.parse::<u32>().ok()))
        .sum();
    assert_eq!(counts, 100, "the counts are of the 100 rows drawn");
}

#[test]
fn by_line_names_the_file_when_the_rows_are_of_more_than_one() {
    let mut d = traced_src(LOOP, "big");
    let p = d.draw(5_000, 50);
    assert!(
        texts_of(&p, "debugger-lineno").iter().all(|l| l.starts_with("line ")),
        "one file: no file name"
    );
    // two files: a step in each, the same line number in both
    let step = |file: u32, line: usize| wb_commands::debugger::Step {
        func: "f".into(),
        file,
        start: 0,
        end: 1,
        text: "x".into(),
        line,
        column: 1,
        kind: wb_commands::debugger::StepKind::Expr,
        value: None,
        locals: Vec::new(),
        depth: 1,
    };
    let trace = wb_commands::debugger::Trace {
        steps: vec![step(1, 283), step(0, 3), step(0, 3)],
        first: 0,
        cap: 10,
        total: 3,
        funcs: Vec::new(),
        end: wb_commands::debugger::End::Value("1".into()),
        budget: bench_rt::Budget::default(),
    };
    let mut d = Debugger::new();
    d.set_trace(
        trace,
        vec![
            FileText {
                index: 0,
                path: "dir/main.bench".into(),
                text: "x".into(),
            },
            FileText {
                index: 1,
                path: "dir/lens.bench".into(),
                text: "x".into(),
            },
        ],
    );
    let lines = texts_of(&d.draw(5_000, 50), "debugger-lineno");
    assert_eq!(
        lines,
        vec!["main.bench line 3", "lens.bench line 283"],
        "by file, then line: the same line of two files is two groups"
    );
}

const BIG: &str =
    "bench 1\nfn big() -> int {\n    var t = 0\n    for i in 0..<12000 {\n        t += i\n    }\n    return t\n}\n";

fn traced_big() -> (Debugger, bench_check::Checked) {
    let d = traced_src(BIG, "big");
    (d, bench_check::check("t.bench", BIG, &NoFiles))
}

fn files_of(src: &str) -> Vec<FileText> {
    vec![FileText {
        index: 0,
        path: "t.bench".into(),
        text: src.into(),
    }]
}

#[test]
fn a_step_past_the_held_window_asks_for_a_trace_from_there_and_the_slider_spans_the_whole_run() {
    let (mut d, c) = traced_big();
    let t = d.trace().expect("trace");
    assert!(t.truncated() && t.total > t.cap, "the fixture runs past the cap");
    let total = t.total;
    let p = d.draw(5_000, 50);
    let slider = node_with(&p, "debugger-slider").expect("a slider");
    assert!(
        p.iter().any(|x| matches!(x, Patch::Attr { id, name, value } if *id == slider && name == "max" && *value == (total - 1).to_string())),
        "the slider reaches the last step that ran, not the last one held"
    );
    let want = total - 5;
    assert_eq!(
        d.go(want),
        Reaction::Window {
            call: Call::Function("big".into()),
            at: want
        }
    );
    d.trace_function_at(&c, "big", files_of(BIG), want);
    assert_eq!(d.position(), want);
    let t = d.trace().expect("trace");
    assert_eq!(t.total, total);
    assert!(t.steps.len() <= t.cap, "the memory held stays the window");
    assert!(d.current().is_some(), "the step asked for is held");
    assert!(d.mark().is_some(), "and marked in the editor");
    // a move inside the window asks for nothing, and Prev back past its start does
    assert_eq!(d.go(want - 1), Reaction::Moved);
    let first = d.trace().expect("trace").first;
    assert!(first > 0);
    d.go(first);
    assert!(matches!(d.back(), Reaction::Window { at, .. } if at == first - 1));
    assert!(
        texts_of(&d.draw(5_000, 50), "debugger-count")
            .iter()
            .any(|t| t.starts_with(&format!("step {} of {total}", first + 1)))
    );
}

#[test]
fn a_trace_from_a_step_is_drawn_as_a_body_so_a_slider_being_dragged_keeps_its_node() {
    let (mut d, c) = traced_big();
    let whole = d.draw(5_000, 50);
    let total = d.trace().expect("trace").total;
    assert!(created_tags(&whole).contains(&"input"));
    assert!(matches!(d.go(total - 1), Reaction::Window { .. }));
    d.trace_function_at(&c, "big", files_of(BIG), total - 1);
    let moved = d.draw(5_000, 50);
    assert!(
        !created_tags(&moved).contains(&"input") && !created_tags(&moved).contains(&"select"),
        "{moved:?}"
    );
    assert!(
        texts_of(&moved, "debugger-count")
            .iter()
            .any(|t| t.starts_with(&format!("step {total} of {total}")))
    );
}

const CALLS: &str = "bench 1\nfn double(x: int) -> int {\n    return x * 2\n}\n\
fn other(x: int) -> int {\n    return x + 1\n}\n\
fn many() -> int {\n    var t = 0\n    for i in 0..<5 {\n        t += double(i)\n    }\n    return t + other(1)\n}\n";

#[test]
fn the_jump_picker_lists_the_functions_entered_with_their_call_counts() {
    let mut d = traced_src(CALLS, "many");
    let p = d.draw(5_000, 50);
    let options: Vec<String> = p
        .iter()
        .filter_map(|x| match x {
            Patch::Text { text, .. } if text.ends_with(" call)") || text.ends_with(" calls)") => Some(text.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(options, vec!["many (1 call)", "double (5 calls)", "other (1 call)"]);
    assert!(node_with(&p, "debugger-jump").is_some());
}

#[test]
fn choosing_a_function_jumps_to_its_next_call_and_the_call_buttons_walk_its_calls() {
    let mut d = traced_src(CALLS, "many");
    let p = d.draw(5_000, 50);
    let jump = node_with(&p, "debugger-jump").expect("a jump picker");
    let next = node_with(&p, "debugger-next-call").expect("Next call");
    let prev = node_with(&p, "debugger-prev-call").expect("Previous call");
    let starts = d.trace().expect("trace").funcs[1].at.clone();
    assert_eq!(starts.len(), 5);
    assert_eq!(d.event(jump, event::CHANGE_VALUE, "1"), Reaction::Moved);
    assert_eq!(d.position(), starts[0], "the first call at or after the step in force");
    assert_eq!(d.current().expect("step").func, "double");
    assert_eq!(d.event(next, event::ACTIVATE, ""), Reaction::Moved);
    assert_eq!(d.position(), starts[1]);
    assert_eq!(d.event(next, event::ACTIVATE, ""), Reaction::Moved);
    assert_eq!(d.position(), starts[2]);
    assert_eq!(d.event(prev, event::ACTIVATE, ""), Reaction::Moved);
    assert_eq!(d.position(), starts[1]);
    d.go(usize::MAX);
    assert_eq!(
        d.event(next, event::ACTIVATE, ""),
        Reaction::None,
        "no call of it after the last"
    );
    assert_eq!(d.event(prev, event::ACTIVATE, ""), Reaction::Moved);
    assert_eq!(d.position(), starts[4], "the last call before the end");
    assert_eq!(d.event(jump, event::CHANGE_VALUE, "9"), Reaction::None);
    assert_eq!(d.event(jump, event::CHANGE_VALUE, ""), Reaction::None);
}

#[test]
fn a_function_with_calls_past_the_kept_call_places_says_why_its_jumps_stop_short() {
    let mut d = traced_src(CALLS, "many");
    let quiet = d.draw(5_000, 50);
    assert!(
        node_with(&quiet, "debugger-sites").is_none(),
        "every call place is kept: no note"
    );
    let mut t = d.trace().expect("trace").clone();
    t.funcs[1].at.truncate(2);
    d.set_trace(t, files_of(CALLS));
    let p = d.draw(5_000, 50);
    let said = texts_of(&p, "debugger-sites");
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0].contains("double (its first 2 of 5 calls)") && said[0].contains("100000"),
        "{}",
        said[0]
    );
}

#[test]
fn with_no_function_chosen_the_call_buttons_walk_the_calls_of_the_step_in_forces_function() {
    let mut d = traced_src(CALLS, "many");
    let p = d.draw(5_000, 50);
    let next = node_with(&p, "debugger-next-call").expect("Next call");
    let starts = d.trace().expect("trace").funcs[1].at.clone();
    d.go(starts[1] + 1);
    assert_eq!(d.current().expect("step").func, "double");
    assert_eq!(d.event(next, event::ACTIVATE, ""), Reaction::Moved);
    assert_eq!(d.position(), starts[2]);
}

#[test]
fn a_jump_to_a_call_past_the_window_asks_for_a_trace_from_it() {
    let (mut d, c) = traced_big();
    let p = d.draw(5_000, 50);
    let jump = node_with(&p, "debugger-jump").expect("a jump picker");
    let funcs = d.trace().expect("trace").funcs.clone();
    assert_eq!(funcs.len(), 1, "one function entered");
    d.go(d.trace().expect("trace").total - 1);
    d.trace_function_at(&c, "big", files_of(BIG), d.trace().expect("trace").total - 1);
    // no call of it after the end: the picker wraps to its first, which lies outside the window held
    let back = d.event(jump, event::CHANGE_VALUE, "0");
    assert_eq!(
        back,
        Reaction::Window {
            call: Call::Function("big".into()),
            at: 0
        }
    );
}
