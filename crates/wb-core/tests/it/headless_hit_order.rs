//! What is under a point of a view follows what a person sees (leaf DqUeI7): the element drawn last wins where bounds
//! overlap, a transform moves an element's bounds, a transform the hit test cannot honor is refused, and an element
//! drawn over by another cannot be pressed (the refusal names what covers it).

use super::headless_page::program;
use wb_core::headless::{Page, batch_text};

const FIXTURE: &str = include_str!("headless_hit_order.bench");

/// A page whose `board` view draws `body` (a list of nodes) in an unframed svg, pixels from its top left.
fn board(body: &str) -> Page {
    Page::open(program(&FIXTURE.replace("{{BODY}}", body)))
}

fn rect(x: u32, y: u32, w: u32, h: u32, note: u32) -> String {
    format!("el(.rect, .(x: {x}.0, y: {y}.0, width: {w}.0, height: {h}.0, on: hold(notes, {note})), [])")
}

fn group(transform: &str, kids: &[String]) -> String {
    format!("el(.g, .(transform: [{transform}]), [{}])", kids.join(", "))
}

/// The script's output text, and whether it failed.
fn run(page: &mut Page, script: &str) -> (bool, String) {
    let b = page.run_script(script);
    (b.failed(), batch_text(&b))
}

#[test]
fn the_last_drawn_element_wins_where_bounds_overlap() {
    // a small rect under a later, larger one: a person's pointer lands on the later one
    let mut page = board(&format!("{}, {}", rect(0, 0, 10, 10, 36), rect(0, 0, 100, 100, 37)));
    let (failed, text) = run(&mut page, "hold view=board at=5,5 for=0.2\nexpect out=last value=37\n");
    assert!(!failed, "{text}");
}

#[test]
fn a_smaller_element_drawn_later_still_wins() {
    let mut page = board(&format!("{}, {}", rect(0, 0, 100, 100, 37), rect(0, 0, 10, 10, 36)));
    let (failed, text) = run(&mut page, "hold view=board at=5,5 for=0.2\nexpect out=last value=36\n");
    assert!(!failed, "{text}");
}

#[test]
fn a_fully_covered_element_is_refused_naming_the_element_on_top() {
    let mut page = board(&format!("{}, {}", rect(0, 0, 10, 10, 36), rect(0, 0, 100, 100, 37)));
    let (failed, text) = run(&mut page, "hold el=board/0 for=0.2\n");
    assert!(failed, "{text}");
    assert!(text.contains("WB022"), "{text}");
    assert!(text.contains("board/1"), "the refusal names the element on top: {text}");
    // `names` offers no line that cannot run: the covered element is a comment
    let (_, names) = run(&mut page, "names\n");
    assert!(!names.contains("element hold el=board/0 "), "{names}");
    assert!(names.contains("element hold el=board/1 "), "{names}");
}

#[test]
fn a_partly_covered_element_is_pressed_where_it_shows() {
    // the later rect covers its left half; the first is still pressable on the right
    let mut page = board(&format!("{}, {}", rect(0, 0, 100, 10, 36), rect(0, 0, 50, 10, 37)));
    let (failed, text) = run(&mut page, "hold el=board/0 for=0.2\nexpect out=last value=36\n");
    assert!(!failed, "{text}");
}

#[test]
fn a_listening_group_is_hit_where_one_of_its_shapes_is_not_over_the_gap_between_them() {
    // a rect in the middle, then a group of two corner rects: the group's union holds the middle, its shapes do not
    let group = "el(.g, .(on: hold(notes, 37)), [el(.rect, .(x: 0.0, y: 0.0, width: 10.0, height: 10.0), []), el(.rect, .(x: 90.0, y: 90.0, width: 10.0, height: 10.0), [])])";
    let mut page = board(&format!("{}, {group}", rect(45, 45, 10, 10, 36)));
    let (failed, text) = run(&mut page, "hold el=board/0 for=0.2\nexpect out=last value=36\n");
    assert!(!failed, "the middle rect shows in the group's gap: {text}");
    let (failed, text) = run(
        &mut page,
        "hold view=board at=50,50 for=0.2\nexpect out=last value=36\n",
    );
    assert!(!failed, "{text}");
    let (failed, text) = run(
        &mut page,
        "hold view=board at=95,95 for=0.2\nexpect out=last value=37\n",
    );
    assert!(!failed, "the group is hit on its own shape: {text}");
}

#[test]
fn a_translate_moves_the_bounds_names_prints_and_press_aims_at() {
    let body = group(".translate(x: 100.0, y: 0.0)", &[rect(0, 0, 10, 10, 36)]);
    let mut page = board(&body);
    let (_, names) = run(&mut page, "names\n");
    assert!(names.contains("# at 105,5") || names.contains("at 105,5"), "{names}");
    let (failed, text) = run(&mut page, "hold el=board/0/0 for=0.2\nexpect out=last value=36\n");
    assert!(!failed, "{text}");
    let (failed, text) = run(
        &mut page,
        "hold view=board at=105,5 for=0.2\nexpect out=last value=36\n",
    );
    assert!(!failed, "{text}");
}

#[test]
fn a_point_where_a_translated_element_was_before_the_translate_hits_nothing() {
    let body = group(".translate(x: 100.0, y: 0.0)", &[rect(0, 0, 10, 10, 36)]);
    let mut page = board(&body);
    let (failed, text) = run(&mut page, "hold view=board at=5,5 for=0.2\n");
    assert!(failed && text.contains("WB030"), "{text}");
}

#[test]
fn a_scale_and_a_nested_translate_compose() {
    // scale 2 around the origin, then the inner group's translate: rect 0..10 at x 20 lands at (20+0..20+10)*2
    let inner = group(".translate(x: 20.0, y: 0.0)", &[rect(0, 0, 10, 10, 36)]);
    let body = group(".scale(x: 2.0, y: 2.0)", &[inner]);
    let mut page = board(&body);
    let (failed, text) = run(
        &mut page,
        "hold view=board at=50,10 for=0.2\nexpect out=last value=36\n",
    );
    assert!(!failed, "{text}");
    let (failed, text) = run(&mut page, "hold view=board at=15,5 for=0.2\n");
    assert!(failed, "outside the scaled bounds: {text}");
}

#[test]
fn a_right_angle_rotate_is_honored() {
    // rotate(90) turns the rect 0..10 by 0..10 into x -10..0, y 0..10
    let body = group(".rotate(degrees: 90.0)", &[rect(0, 0, 10, 10, 36)]);
    let mut page = board(&body);
    let (failed, text) = run(&mut page, "hold view=board at=-9,1 for=0.2\nexpect out=last value=36\n");
    assert!(!failed, "{text}");
}

#[test]
fn a_transform_the_hit_test_cannot_honor_is_refused_not_hit_wrongly() {
    let body = group(".rotate(degrees: 30.0)", &[rect(0, 0, 10, 10, 36)]);
    let mut page = board(&body);
    let (failed, text) = run(&mut page, "press el=board/0/0\n");
    assert!(failed, "{text}");
    assert!(text.contains("rotate(30)"), "the refusal names the transform: {text}");
    let (_, names) = run(&mut page, "names\n");
    assert!(!names.contains("element hold el=board/0/0 "), "{names}");
    assert!(names.contains("element # hold el=board/0/0"), "{names}");
}

const PAD: &str = r#"bench 1
use view { Node, View, Extent, el, hold }

frame Plane: 2

record Notes { index: int in 0...127, on: bool, velocity: f64 in 0...1 }
record State { out last: int }
export builder Pad { gain: int in 1...5 = 1 }
pub language Pad {
  fn init(p: Pad) -> State { return State(last: 0) }
  fn step(st: inout State, p: Pad, notes: [Notes max 8]) {
    for x in notes {
      if x.on { st.last = x.index }
    }
  }
  fn text(st: State, p: Pad) -> String { return "last {st.last}" }
}

pub ui Pad {
  control notes = .triggers(count: 2, first: 36)
  frame Plane(st: State, p: Pad) -> Extent { return Extent(min: vec2(0.0, 0.0), max: vec2(20.0, 20.0)) }
  /// Face
  fn face(st: State, p: Pad, w: View) -> Node @ Plane {
    return el(.svg, .(), [el(.rect, .(x: 0.0, y: 0.0, width: 20.0, height: 20.0, on: hold(notes, 36)), [])])
  }
}
"#;

/// Two parts' views stacked in one pane: each has an element at the same path, and `names` prints a line for each.
fn stacked() -> Page {
    let text = "bench 1\nuse workbench { Workbench }\nuse pad { Pad }\nlet a = Pad()\nlet b = Pad()\npub let w = Workbench()\n  .part(a)\n  .part(b)\n  .edge(from: a.frame.Plane, to: b.frame.Plane, scale: [1.0], offset: [0.0, 0.0])\n  .show(.stack(items: [a.view.face, .over(view: b.view.face, hits: .all)]))\n";
    Page::open(wb_core::texts::Open {
        program: Some(("w.bench".into(), text.into())),
        packages: vec![wb_core::texts::PackageDoc {
            label: "pad".into(),
            files: vec![wb_core::texts::Doc {
                path: "pad.bench".into(),
                bytes: PAD.as_bytes().to_vec(),
            }],
        }],
        book: Vec::new(),
    })
}

#[test]
fn every_line_names_prints_for_stacked_panes_runs_as_printed() {
    let names = batch_text(&stacked().run_script("diagnostics\nnames\n"));
    let acting: Vec<&str> = names
        .lines()
        .filter_map(|l| l.trim_start().strip_prefix("element "))
        .map(|l| l.split("  #").next().unwrap_or(l))
        .filter(|l| l.starts_with("press ") || l.starts_with("hold ") || l.starts_with("drag "))
        .collect();
    assert!(
        !acting.is_empty(),
        "the stacked panes name an element that acts: {names}"
    );
    for line in acting {
        let (failed, text) = run(&mut stacked(), &format!("{line}\n"));
        assert!(!failed, "`{line}` is printed by names and does not run: {text}");
    }
}

/// The stack of `stacked()` with the upper layer's `hits` as given.
fn stack_with(hits: &str) -> Page {
    let text = format!(
        "bench 1\nuse workbench {{ Workbench }}\nuse pad {{ Pad }}\nlet a = Pad()\nlet b = Pad()\npub let w = Workbench()\n  .part(a)\n  .part(b)\n  .edge(from: a.frame.Plane, to: b.frame.Plane, scale: [1.0], offset: [0.0, 0.0])\n  .show(.stack(items: [a.view.face, .over(view: b.view.face, hits: {hits})]))\n"
    );
    Page::open(wb_core::texts::Open {
        program: Some(("w.bench".into(), text)),
        packages: vec![wb_core::texts::PackageDoc {
            label: "pad".into(),
            files: vec![wb_core::texts::Doc {
                path: "pad.bench".into(),
                bytes: PAD.as_bytes().to_vec(),
            }],
        }],
        book: Vec::new(),
    })
}

#[test]
fn a_layer_with_hits_none_is_never_hit_and_the_point_passes_to_the_layer_below() {
    // the upper layer b holds the same pressable rect; with `.none` the pointer reaches a's
    let mut page = stack_with(".none");
    let names = batch_text(&page.run_script("names\n"));
    let acting = names
        .lines()
        .filter(|l| l.contains("element hold el=\"a.face + b.face"))
        .count();
    assert_eq!(acting, 1, "only the layer that takes pointers is named: {names}");
    let (failed, text) = run(
        &mut page,
        "hold view=\"a.face + b.face\" at=10,10 for=0.2\nexpect out=a.last value=36\nexpect out=b.last value=0\n",
    );
    assert!(!failed, "{text}");
    // with `.all` the upper layer takes the same point
    let mut page = stack_with(".all");
    let (failed, text) = run(
        &mut page,
        "hold view=\"a.face + b.face\" at=10,10 for=0.2\nexpect out=b.last value=36\nexpect out=a.last value=0\n",
    );
    assert!(!failed, "{text}");
}
