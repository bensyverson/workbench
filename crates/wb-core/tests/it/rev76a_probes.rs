//! Review rev76a probes of the headless hit test (commits 0a020154, 108ef5b0). Each test states what a person's pointer in the
//! page does; `red_probe_*` is still ignored: point76's.

use super::headless_page::program;
use wb_core::headless::{Page, batch_text};

const FIXTURE: &str = include_str!("headless_hit_order.bench");

fn board(body: &str) -> Page {
    Page::open(program(&FIXTURE.replace("{{BODY}}", body)))
}

fn run(page: &mut Page, script: &str) -> (bool, String) {
    let b = page.run_script(script);
    (b.failed(), batch_text(&b))
}

fn handle(x: u32, y: u32, w: u32, h: u32, note: u32) -> String {
    format!("el(.rect, .(x: {x}.0, y: {y}.0, width: {w}.0, height: {h}.0, on: hold(notes, {note})), [])")
}

#[test]
fn a_plain_shape_over_a_handle_covers_it() {
    // in the page a plain rect drawn later takes the pointer (default pointer-events); the handle below hears nothing
    let plain = "el(.rect, .(x: 0.0, y: 0.0, width: 100.0, height: 100.0), [])";
    let mut page = board(&format!("{}, {plain}", handle(0, 0, 10, 10, 36)));
    let (_, text) = run(&mut page, "hold view=board at=5,5 for=0.2\n");
    let (failed, held) = run(&mut page, "expect out=last value=0\n");
    assert!(
        !failed,
        "the handle heard a press the plain rect over it takes: {held} ({text})"
    );
}

#[test]
fn a_turned_plain_shape_over_a_handle_covers_it() {
    // a 45-degree turned square over the handle's corner: the page's pointer finds the square, headless the handle
    let turned = "el(.g, .(transform: [.rotate(degrees: 45.0)]), [el(.rect, .(x: -50.0, y: -50.0, width: 100.0, height: 100.0), [])])";
    let mut page = board(&format!("{}, {turned}", handle(0, 0, 10, 10, 36)));
    let (_, text) = run(&mut page, "hold view=board at=1,1 for=0.2\n");
    let (failed, held) = run(&mut page, "expect out=last value=0\n");
    assert!(!failed, "the turned square is over (1,1) in the page: {held} ({text})");
}

// ---- layers whose frames run y in different directions

pub(super) const PAD_Y: &str = r#"bench 1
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
  frame Plane(st: State, p: Pad) -> Extent { return Extent(min: vec2(0.0, 0.0), max: vec2(20.0, 20.0), y: {{Y}}) }
  /// Closet
  fn half(st: State, p: Pad, w: View) -> Node @ Plane {
    return el(.svg, .(), [el(.rect, .(x: 0.0, y: 0.0, width: 20.0, height: 10.0, on: hold(notes, 37)), [])])
  }
  /// Outline
  fn outline(st: State, p: Pad, w: View) -> Node @ Plane {
    return el(.svg, .(), [el(.rect, .(x: 0.0, y: 0.0, width: 20.0, height: 20.0, fill: .noPaint), [])])
  }
  /// Floor
  fn face(st: State, p: Pad, w: View) -> Node @ Plane {
    return el(.svg, .(), [el(.rect, .(x: 0.0, y: 0.0, width: 20.0, height: 20.0, on: hold(notes, 36)), [])])
  }
}
"#;

fn mixed(bottom_y: &str, top_y: &str, top: &str, hits: &str) -> Page {
    mixed_of(PAD_Y, bottom_y, top_y, top, hits)
}

/// The workbench of `a` (the `down` package, `bottom_y`) with `b` (the `up` package, `top_y`) stacked over it.
pub(super) fn mixed_of(pad: &str, bottom_y: &str, top_y: &str, top: &str, hits: &str) -> Page {
    let text = format!(
        "bench 1\nuse workbench {{ Workbench }}\nuse down {{ Pad }}\nuse up {{ UpPad }}\nlet a = Pad()\nlet b = UpPad()\npub let w = Workbench()\n  .part(a)\n  .part(b)\n  .edge(from: a.frame.Plane, to: b.frame.UpPlane, scale: [1.0], offset: [0.0, 0.0])\n  .show(.stack(items: [a.view.face, .over(view: b.view.{top}, hits: {hits})]))\n"
    );
    // a workbench finds a view by its name in any part, so the two packages share no view, frame or builder name
    let doc = |label: &str, y: &str| {
        let mut text = pad.replace("{{Y}}", y);
        text = if label == "up" {
            text.replace("Pad", "UpPad")
                .replace("Plane", "UpPlane")
                .replace("fn face", "fn upface")
        } else {
            text.replace("fn half", "fn lowhalf")
                .replace("fn outline", "fn lowoutline")
                .replace("fn under", "fn lowunder")
        };
        wb_core::texts::PackageDoc {
            label: label.into(),
            files: vec![wb_core::texts::Doc {
                path: format!("{label}.bench"),
                bytes: text.into_bytes(),
            }],
        }
    };
    Page::open(wb_core::texts::Open {
        program: Some(("w.bench".into(), text)),
        packages: vec![doc("down", bottom_y), doc("up", top_y)],
        book: Vec::new(),
    })
}

#[test]
fn a_stacked_layer_honors_its_own_y_direction() {
    // the closet is the BOTTOM half of the y-up layer's box in the page (y 0..10 of 0..20, y up), so a pixel near the
    // top of the pane (bottom-frame y = 5, y down) is NOT on it; headless converts numbers only and finds it
    let mut page = mixed(".down", ".up", "half", ".marked");
    let (_, text) = run(&mut page, "hold view=\"a.face + b.half\" at=10,5 for=0.2\n");
    let (failed, held) = run(&mut page, "expect out=b.last value=0\n");
    assert!(
        !failed,
        "the closet is drawn in the bottom half in the page: {held} ({text})"
    );
}

#[test]
fn an_all_layer_takes_the_empty_part_of_its_box_and_covers_what_is_below_it() {
    // the floor is wholly under the wall layer's box, so `names` offers only the wall layer's own closet
    let mut page = mixed(".down", ".down", "half", ".all");
    let (_, names) = run(&mut page, "names\n");
    let offered = names.lines().filter(|l| l.contains("element hold el=")).count();
    assert_eq!(offered, 1, "{names}");
    // `.wb-hits-all` is on the layer's own full-size box (web/host.css, live_bench.rs): beside the wall, the page's pointer
    // still lands on that layer, so the floor below hears nothing (the workbench package: "all, every hit in its box")
    let mut page = mixed(".down", ".down", "half", ".all");
    let (_, text) = run(&mut page, "hold view=\"a.face + b.half\" at=10,15 for=0.2\n");
    let (failed, held) = run(&mut page, "expect out=a.last value=0\n");
    assert!(
        !failed,
        "the floor heard a press the .all layer's box takes: {held} ({text})"
    );
}

#[test]
fn click_send_keeps_a_vec2_that_is_no_point() {
    // a `vec2` that is a direction, not `point2 @ <F>`: the checker erases the frame, so the kit fills it with the click
    let fixture = include_str!("headless_click_point.bench")
        .replace("to: point2 @ Plot = vec2(7.0, 7.0)", "to: vec2 = vec2(7.0, 7.0)")
        .replace("Sample(tag: 3)", "Sample(to: vec2(3.0, 4.0), tag: 3)")
        .replace(
            "{{EXTENT}}",
            "return Extent(min: vec2(0.0, 0.0), max: vec2(100.0, 50.0))",
        )
        .replace("export builder", "pub builder");
    let mut page = Page::open(program(&fixture));
    let (failed, text) = run(
        &mut page,
        "press view=plot at=25,10\nexpect out=x value=3 within=0.5\nexpect out=y value=4 within=0.5\n",
    );
    assert!(!failed, "the written direction was replaced by the click point: {text}");
}
