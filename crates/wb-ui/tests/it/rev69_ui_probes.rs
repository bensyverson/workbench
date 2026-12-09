//! rev69-ui's probes: target bounds against the write-back for every int width, and `fit`'s tie rule.

use bench_check::check_source;
use bench_eval::{Budget, Literal, Program};
use bench_rt::Val;
use wb_ui::grip_target::target_bounds;

const SOURCE: &str = "bench 1
record Voice { tick: int }
pub builder Fm {
  a: u8 = 1, b: u16 = 1, c: i16 = 1, d: u32 = 1, e: int = 1,
  f: int in 10...20 = 15, g: int in -5...5 = 1,
  j: int in 0...1000 = 1, k: u8?,
}
pub language Fm {
  fn init(p: Fm) -> Voice { return Voice(tick: 0) }
}
pub let a = Fm().a(7).b(7).c(7).d(7).e(7).f(15).g(1).j(1)
";

#[test]
fn bounds_equal_what_the_write_back_accepts_at_every_edge() {
    let c = check_source(SOURCE);
    if !c.ok() {
        eprintln!("source diagnostics: {:?}", c.diagnostics);
    }
    assert!(c.ok(), "{:?}", c.diagnostics);
    let mut p = Program::build(&c, Budget::default()).expect("builds").program;
    let program = p.program_value("a").cloned().expect("a");
    let Val::Record(r) = &program else { panic!() };
    let text = SOURCE.to_string();
    let mut bad = Vec::new();
    for field in ["a", "b", "c", "d", "e", "f", "g", "j"] {
        let addr = format!("a.{field}");
        let b = target_bounds(&c, r.decl, &addr);
        let (lo, hi) = (b.min.unwrap(), b.max.unwrap());
        assert!(b.whole);
        for (v, want) in [(lo, true), (hi, true), (lo - 1.0, false), (hi + 1.0, false)] {
            let got = p
                .write_back(&addr, Literal::Int(v as i64), &|_| Some(text.clone()))
                .is_ok();
            if got != want {
                bad.push(format!("{addr}: {v} accepted={got} bounds=({lo},{hi})"));
            }
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

#[test]
fn optional_int_bounds() {
    let c = check_source(SOURCE);
    let p = Program::build(&c, Budget::default()).expect("builds").program;
    let program = p.program_value("a").cloned().expect("a");
    let Val::Record(r) = &program else { panic!() };
    let b = target_bounds(&c, r.decl, "a.k");
    assert_eq!((b.min, b.max, b.whole), (Some(0.0), Some(255.0), true));
}

const TIE: &str = "bench 1
use view { Node, View, el }
record Mid { value: int in -3...2 = 0 }
record St { n: int }
pub builder Synth { title: String }
pub language Synth {
  fn init(p: Synth) -> St { return St(n: 0) }
  fn step(st: inout St, p: Synth, mid: [Mid max 4]) {}
  fn text(st: St, p: Synth) -> String { return p.title }
}
pub ui Synth {
  control mid = .number(axis: 0, midi: .(cc: 7))
}
pub let a = Synth().title(\"s\")
";

/// The gamepad path of an int `.number` Control meets a tie at rest (axis 0 is the middle of -3...2, -0.5) and the
/// docs say "a tie rounds up, as everywhere else": the typed-input path gives 0, the device path -1.
#[test]
fn red_probe_a_tie_rounds_the_same_from_a_gamepad_as_from_a_typed_input() {
    use wb_ui::control_input::fit;
    use wb_ui::controls::{Control, Field};
    use wb_ui::devices::{Pad, gamepad_records};
    let c = check_source(TIE);
    assert!(c.ok(), "{:?}", c.diagnostics);
    let mut p = Program::build(&c, Budget::default()).expect("builds").program;
    let d = p.control_decl(p.ui_items()[0].root, "mid").unwrap().unwrap();
    let ctl = Control::read(&c, &d).expect("reads");
    let typed = fit(&ctl, Field::Num(-0.5));
    let pad = Pad {
        buttons: vec![],
        axes: vec![0.0],
    };
    let r = gamepad_records(&ctl, &pad, None);
    assert_eq!(r[0].get("value"), Some(&typed), "typed {typed:?}");
}

fn w007s(n: &wb_ui::node::Node) -> Vec<String> {
    use wb_ui::land::land;
    use wb_ui::lower::Options;
    use wb_ui::node::Extent;
    let e = Extent {
        min: [0.0, 0.0],
        max: [10.0, 10.0],
        y_up: false,
        fit: Default::default(),
    };
    land(n, Some(&e), &Options::default())
        .findings
        .iter()
        .filter(|f| f.code == "W007")
        .map(|f| f.message.clone())
        .collect()
}

fn at(x: f64) -> (&'static str, wb_ui::node::Value) {
    ("at", wb_ui::node::Value::Vec2([x, x]))
}

#[test]
fn w007_for_an_at_nested_two_lifts_deep_and_none_for_honored_ones() {
    use wb_ui::node::Node;
    let a = Node::el("circle", vec![at(1.0)], vec![]);
    let b = Node::el("rect", vec![at(2.0)], vec![]);
    let g = Node::el("g", vec![], vec![b.clone()]);
    let ok = Node::el("svg", vec![], vec![a.clone(), g]);
    assert!(w007s(&ok).is_empty(), "{:?}", w007s(&ok));
    let c = Node::el("circle", vec![at(3.0)], vec![]);
    let bb = Node::el("g", vec![at(2.0)], vec![c]);
    let aa = Node::el("g", vec![at(1.0)], vec![bb]);
    let deep = Node::el("svg", vec![], vec![aa]);
    assert_eq!(w007s(&deep).len(), 2, "{:?}", w007s(&deep));
    let c = Node::el("circle", vec![at(3.0)], vec![]);
    let wrap = Node::el("g", vec![], vec![c]);
    let aa = Node::el("g", vec![at(1.0)], vec![wrap]);
    let n = Node::el("svg", vec![], vec![aa]);
    assert_eq!(w007s(&n).len(), 1, "{:?}", w007s(&n));
}
