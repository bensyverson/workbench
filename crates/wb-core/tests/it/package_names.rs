//! Two packages that each declare a view, a frame or a type alias of one name stay apart (`[frame.nominal]`, `[pkg.package]`):
//! a part's view, frame and aliases are its own package's, however the other package spells them. The fixture is the
//! stacked-layer fixture of session 76 before its packages were renamed apart.

use wb_core::headless::{Page, batch_text};
use wb_core::texts::{Doc, Open, PackageDoc};

/// A package: the same builder, frame, view and alias names in each, a different meaning in each.
/// `{{EXTENT}}` is the frame's extent, `{{SPOT}}` what its alias `Spot` stands for, `{{TAG}}` what the view's press sends.
const PACKAGE: &str = r#"bench 1
use view { Node, View, Extent, el, send }
use units { mm }

frame Plane: 2{{UNIT}}

type Spot = {{SPOT}}
record Click { to: Spot = {{DEFAULT}}, tag: int in 0...9 = 0{{MORE}} }
record Knob { n: int in 0...9 = 0 }
record State { out count: int, out x: f64, out y: f64, out tag: int }
export builder Pad { gain: int in 1...5 = 1 }
pub language Pad {
  fn init(p: Pad) -> State { return State(count: 0, x: -1.0, y: -1.0, tag: 0) }
  fn step(st: inout State, p: Pad, click: [Click max 8]{{KNOBIN}}) {
    for c in click {
      st.count += 1
      st.x = c.to.x
      st.y = c.to.y
      st.tag = c.tag
    }
  }
  fn text(st: State, p: Pad) -> String { return "n {st.count}" }
}

pub ui Pad {
  control click = .record
  {{KNOB}}
  frame Plane(st: State, p: Pad) -> Extent { return {{EXTENT}} }
  /// Board
  fn {{VIEW}}(st: State, p: Pad, w: View) -> Node @ Plane {
    return el(.svg, .(), [
      el(.rect, .(x: 0.0, y: 0.0, width: {{W}}.0, height: {{H}}.0, on: send(click, Click(tag: {{TAG}}))), []),
    ])
  }
}
"#;

const ENTRY: &str = "bench 1\nuse workbench { Workbench }\nuse one { Pad }\nuse two { Pad as TwoPad }\nlet a = Pad()\nlet b = TwoPad().gain(1)\npub let w = Workbench()\n  .part(a)\n  .part(b)\n  .show(.row(items: [(1.0, a.view.{{A}}), (1.0, b.view.{{B}}), (1.0, .controls)]))\n";

/// What one package differs in.
struct Own {
    extent: &'static str,
    spot: &'static str,
    default: &'static str,
    view: &'static str,
    unit: &'static str,
    more: &'static str,
    knob: Option<&'static str>,
    tag: u32,
    size: (u32, u32),
}

const ONE: Own = Own {
    extent: "Extent(min: vec2(0.0, 0.0), max: vec2(100.0, 50.0))",
    spot: "point2 @ Plane",
    default: "vec2(7.0, 7.0)",
    view: "board",
    unit: "",
    more: "",
    knob: None,
    tag: 1,
    size: (100, 50),
};

const TWO: Own = Own {
    extent: "Extent(min: vec2(0.0, 0.0), max: vec2(10.0, 10.0), y: .up)",
    spot: "vec2",
    default: "vec2(3.0, 4.0)",
    view: "board",
    unit: "",
    more: "",
    knob: None,
    tag: 2,
    size: (10, 10),
};

fn doc(label: &str, own: &Own) -> PackageDoc {
    let text = PACKAGE
        .replace("{{EXTENT}}", own.extent)
        .replace("{{SPOT}}", own.spot)
        .replace("{{DEFAULT}}", own.default)
        .replace("{{VIEW}}", own.view)
        .replace("{{UNIT}}", own.unit)
        .replace("{{MORE}}", own.more)
        .replace("{{KNOB}}", own.knob.unwrap_or("control knob = .record"))
        .replace(
            "{{KNOBIN}}",
            if own.knob.is_none() { ", knob: [Knob max 4]" } else { "" },
        )
        .replace("{{TAG}}", &own.tag.to_string())
        .replace("{{W}}", &own.size.0.to_string())
        .replace("{{H}}", &own.size.1.to_string());
    PackageDoc {
        label: label.into(),
        files: vec![Doc {
            path: format!("{label}.bench"),
            bytes: text.into_bytes(),
        }],
    }
}

fn pair(one: &Own, two: &Own) -> Page {
    let entry = ENTRY.replace("{{A}}", one.view).replace("{{B}}", two.view);
    Page::open(Open {
        program: Some(("w.bench".into(), entry)),
        packages: vec![doc("one", one), doc("two", two)],
        book: Vec::new(),
    })
}

fn run(page: &mut Page, script: &str) -> (bool, String) {
    let b = page.run_script(script);
    (b.failed(), batch_text(&b))
}

#[test]
fn two_packages_with_one_view_name_each_draw_their_own() {
    let mut page = pair(&ONE, &TWO);
    let (_, text) = run(&mut page, "press view=b.board at=5,5\n");
    let (failed, got) = run(&mut page, "expect out=b.tag value=2\nexpect out=a.tag value=0\n");
    assert!(!failed, "part b pressed its own view: {got} ({text})");
    let (_, text) = run(&mut page, "press view=a.board at=25,10\n");
    let (failed, got) = run(&mut page, "expect out=a.tag value=1\nexpect out=b.tag value=2\n");
    assert!(!failed, "part a pressed its own view: {got} ({text})");
}

#[test]
fn two_packages_with_one_frame_name_each_have_their_own_extent() {
    // the views are named apart, the frame is not: each part's view is fitted to the extent its own package's frame gives
    let two = Own { view: "plate", ..TWO };
    let mut page = pair(&ONE, &two);
    let (failed, a) = run(&mut page, "print pane=a.board\n");
    assert!(!failed && a.contains("viewBox=\"0 0 100 50\""), "{a}");
    let (failed, b) = run(&mut page, "print pane=b.plate\n");
    assert!(
        !failed && b.contains("viewBox=\"0 -10 10 10\""),
        "b is fitted to its own frame's extent: {b}"
    );
}

#[test]
fn two_packages_with_one_frame_name_each_have_their_own_fit() {
    // a's `Plane` is stretched and b's is in a unit, so b's view is fitted uniformly and a's is not
    let one = ONE;
    let two = Own {
        view: "plate",
        unit: " in mm",
        ..TWO
    };
    let mut page = pair(&one, &two);
    let (_, a) = run(&mut page, "print pane=a.board\n");
    assert!(!a.contains("wb-fit"), "a's frame names no unit: {a}");
    let (_, b) = run(&mut page, "print pane=b.plate\n");
    assert!(b.contains("wb-fit=\"uniform\""), "b's frame is in a unit: {b}");
}

#[test]
fn two_packages_with_one_alias_name_read_each_the_point_only_where_it_is_one() {
    // `Spot` is `point2 @ Plane` in one package and a plain `vec2` in the other: the click's point lands only in a's
    let mut page = pair(&ONE, &TWO);
    let (_, text) = run(&mut page, "press view=b.board at=2,3\n");
    let (failed, got) = run(
        &mut page,
        "expect out=b.x value=3 within=0.01\nexpect out=b.y value=4 within=0.01\n",
    );
    assert!(
        !failed,
        "b's `Spot` is no point, so its written value stays: {got} ({text})"
    );
    let (_, text) = run(&mut page, "press view=a.board at=25,10\n");
    let (failed, got) = run(
        &mut page,
        "expect out=a.x value=25 within=0.5\nexpect out=a.y value=10 within=0.5\n",
    );
    assert!(!failed, "a's `Spot` is a point: {got} ({text})");
}

#[test]
fn the_order_of_the_packages_does_not_matter() {
    // the same two packages with the point alias second
    let mut page = pair(&TWO, &ONE);
    let (_, text) = run(&mut page, "press view=a.board at=2,3\npress view=b.board at=25,10\n");
    let (failed, got) = run(
        &mut page,
        "expect out=a.x value=3 within=0.01\nexpect out=a.y value=4 within=0.01\nexpect out=b.x value=25 within=0.5\nexpect out=b.y value=10 within=0.5\nexpect out=a.tag value=2\nexpect out=b.tag value=1\n",
    );
    assert!(!failed, "{got} ({text})");
}

#[test]
fn two_packages_with_one_control_name_each_play_their_own() {
    // `knob` is an Event record in a's package and a slider on `gain` in b's: b's is read from b's own package
    let two = Own {
        knob: Some("control knob = .number(to: (p) => p.gain, step: 1.0)"),
        ..TWO
    };
    let mut page = pair(&ONE, &two);
    let (failed, text) = run(&mut page, "control name=b.knob value=3\nwait for=1\n");
    assert!(!failed, "b's knob is b's slider: {text}");
    let written = String::from_utf8(page.session().texts().bytes(0)).unwrap_or_default();
    assert!(
        written.contains("TwoPad().gain(3)"),
        "b's slider wrote its `to:` edit: {written}"
    );
    // a's `knob` is a record, which the form has no input for
    let (failed, text) = run(&mut page, "control name=a.knob value=3\n");
    assert!(failed, "a's knob is a record: {text}");
}
