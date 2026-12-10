//! Review revC81 probes of d2505a1e (a button's holders by source): a workbench part's button held by two pointer holders
//! that the page keeps apart (two views of the part, each layer with its own `Held`) is released only by the last of them.

use wb_abi::schema::event;
use wb_abi::{Event, Patch, RunFile};
use wb_core::live_bench::LiveBench;

const PADS: &str = r#"bench 1
use view { Node, View, Extent, el, hold }

frame Plane: 2

record Pads { x: bool }
record State { out n: int }
export builder Pad { gain: int in 1...5 = 1 }
pub language Pad {
  fn init(p: Pad) -> State { return State(n: 0) }
  fn step(st: inout State, p: Pad, pads: [Pads max 4]) {
    for r in pads {
      st.n += 1
    }
  }
  fn text(st: State, p: Pad) -> String { return "n {st.n}" }
}

pub ui Pad {
  control pads = .buttons(keys: [[.keyJ]])
  frame Plane(st: State, p: Pad) -> Extent { return Extent(min: vec2(0.0, 0.0), max: vec2(20.0, 20.0), y: .down) }
  /// Left
  fn left(st: State, p: Pad, w: View) -> Node @ Plane {
    return el(.svg, .(), [el(.rect, .(x: 0.0, y: 0.0, width: 10.0, height: 20.0, on: hold(pads, 0)), [])])
  }
  /// Right
  fn right(st: State, p: Pad, w: View) -> Node @ Plane {
    return el(.svg, .(), [el(.rect, .(x: 10.0, y: 0.0, width: 10.0, height: 20.0, on: hold(pads, 0)), [])])
  }
}
"#;

const BENCH: &str = "bench 1\nuse workbench { Workbench }\nuse pads { Pad }\nlet a = Pad()\npub let w = Workbench()\n  .part(a)\n  .show(.stack(items: [a.view.left, .over(view: a.view.right, hits: .marked)]))\n";

fn pointer(kind: u32, node: u32, pointer: u32) -> Event {
    Event {
        node,
        target: node,
        kind,
        mods: 0,
        pointer,
        x: 0.0,
        y: 0.0,
        box_w: 1000.0,
        box_h: 1000.0,
        value: String::new(),
        under: vec![],
    }
}

/// The rects that listen for a press: the two views' hold elements.
fn holds(patches: &[Patch]) -> Vec<u32> {
    let rects: Vec<u32> = patches
        .iter()
        .filter_map(|p| match p {
            Patch::Create { id, tag, .. } | Patch::CreateBefore { id, tag, .. } if tag == "rect" => Some(*id),
            _ => None,
        })
        .collect();
    patches
        .iter()
        .filter_map(|p| match p {
            Patch::Listen { id, event: e } if *e == event::POINTER_DOWN && rects.contains(id) => Some(*id),
            _ => None,
        })
        .collect()
}

/// The `x` field of every pads record the run logged, in order.
fn logged(b: &LiveBench) -> Vec<String> {
    b.record()
        .inputs
        .iter()
        .filter(|i| i.kind == wb_run::InputKind::Event && i.name.ends_with("pads"))
        .map(|i| wb_base::canonical(&i.json_value()))
        .collect()
}

fn page() -> (LiveBench, Vec<u32>) {
    let files = vec![RunFile {
        path: "pads/pads.bench".into(),
        bytes: PADS.into(),
        pkg: 0,
    }];
    let mut b = LiveBench::open("w.bench", BENCH, &files)
        .expect("composes")
        .expect("holds a workbench");
    let shown = b.show();
    let h = holds(&shown);
    (b, h)
}

#[test]
fn the_probe_page_shows_two_hold_elements_and_one_pointer_plays_a_press_and_a_release() {
    let (mut b, h) = page();
    assert_eq!(h.len(), 2, "two hold elements, one per view: {h:?}");
    b.event(&pointer(event::POINTER_DOWN, h[0], 1));
    b.frame(1.0 / 60.0);
    b.event(&pointer(event::POINTER_UP, h[0], 1));
    b.frame(1.0 / 60.0);
    assert_eq!(logged(&b), vec![r#"{"x":true}"#, r#"{"x":false}"#]);
}

#[test]
fn a_button_held_from_two_views_is_released_by_its_last_pointer() {
    let (mut b, h) = page();
    assert_eq!(h.len(), 2, "two hold elements, one per view: {h:?}");
    b.event(&pointer(event::POINTER_DOWN, h[0], 1)); // pointer 1 holds `x` in the left view
    b.frame(1.0 / 60.0);
    b.event(&pointer(event::POINTER_DOWN, h[1], 2)); // pointer 2 holds `x` in the right view too
    b.frame(1.0 / 60.0);
    b.event(&pointer(event::POINTER_UP, h[0], 1)); // pointer 1 lets go; pointer 2 still holds
    b.frame(1.0 / 60.0);
    assert_eq!(
        logged(&b),
        vec![r#"{"x":true}"#],
        "the run heard a release while pointer 2 still holds `x`"
    );
    b.event(&pointer(event::POINTER_UP, h[1], 2));
    b.frame(1.0 / 60.0);
    assert_eq!(logged(&b), vec![r#"{"x":true}"#, r#"{"x":false}"#]);
}

#[test]
fn rev82_the_second_pointer_lets_go_first_and_the_first_is_the_last() {
    let (mut b, h) = page();
    b.event(&pointer(event::POINTER_DOWN, h[0], 1));
    b.event(&pointer(event::POINTER_DOWN, h[1], 2));
    b.event(&pointer(event::POINTER_UP, h[1], 2));
    b.frame(1.0 / 60.0);
    assert_eq!(logged(&b), vec![r#"{"x":true}"#], "released while pointer 1 holds");
    b.event(&pointer(event::POINTER_UP, h[0], 1));
    b.frame(1.0 / 60.0);
    assert_eq!(logged(&b), vec![r#"{"x":true}"#, r#"{"x":false}"#]);
}

#[test]
fn rev82_a_reshow_while_held_from_two_views_releases_once_and_nothing_sticks() {
    let (mut b, h) = page();
    b.event(&pointer(event::POINTER_DOWN, h[0], 1));
    b.event(&pointer(event::POINTER_DOWN, h[1], 2));
    b.frame(1.0 / 60.0);
    let shown = b.show();
    b.frame(1.0 / 60.0);
    assert_eq!(
        logged(&b),
        vec![r#"{"x":true}"#, r#"{"x":false}"#],
        "the re-show lets go once"
    );
    let h2 = holds(&shown);
    assert_eq!(h2.len(), 2);
    // the reissued ranges press and release afresh
    b.event(&pointer(event::POINTER_DOWN, h2[0], 3));
    b.event(&pointer(event::POINTER_UP, h2[0], 3));
    b.frame(1.0 / 60.0);
    assert_eq!(logged(&b).len(), 4);
    assert_eq!(logged(&b)[3], r#"{"x":false}"#);
}

#[test]
fn rev82_a_reshow_while_held_from_one_view_releases() {
    let (mut b, h) = page();
    b.event(&pointer(event::POINTER_DOWN, h[1], 1));
    b.frame(1.0 / 60.0);
    b.show();
    b.frame(1.0 / 60.0);
    assert_eq!(logged(&b), vec![r#"{"x":true}"#, r#"{"x":false}"#]);
}
