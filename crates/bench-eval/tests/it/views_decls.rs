//! VIEWS.md "The `ui` block", built: a package's views, panels, extents and Controls as values a
//! host reads (`[ui.label]`, `[ui.view]`, `[ui.frame]`, `[control.decl]`, `[gesture.send]`,
//! `[grip.kinds]`). The checker's side is bench-check's `tests/views_decls.rs`; its
//! `tests/coverage_views.rs` reads both.

use bench_check::{Checked, UiEntryKind, check_source};
use bench_eval::{Budget, Outcome, Program, Val};

const SOURCE: &str = "bench 1
use view { Node, View, Extent, el, text, send, bind, grip, over, Over }
record Choose { row: int in 0...15 }
record Level { value: f64 in 0...1 = 0.5 }
record Held { depth: f64 in 0...1 = 0.5 }
record State { chosen: int, held: Held }
pub builder Lens { title: String, gap: f64 in 0...5 = 1.0 }
frame section: 2
pub language Lens {
  fn init(p: Lens) -> State { return State(chosen: 0, held: Held()) }
  fn step(st: inout State, p: Lens, choose: [Choose max 4], level: [Level max 4]) {
    for c in choose { st.chosen = c.row }
  }
  fn text(st: State, p: Lens) -> String { return p.title }
}
pub ui Lens {
  /// Rows
  /// One row for each entry.
  fn rows(st: State, p: Lens, v: View) -> Node {
    return el(.div, .(on: send(choose, Choose(row: st.chosen.clamped()))), [text(p.title)])
  }
  fn plain(st: State, p: Lens, v: View) -> Node @ section { return el(.svg, .(), [el(.circle, .(at: vec2(1.0, 2.0), on: grip(.length(to: p.gap, axis: vec2(1.0, 0.0)))), [])]) }
  fn helped(st: State, p: Lens, v: View) -> Node { return row(st.chosen) }
  frame section(st: State, p: Lens) -> Extent { return Extent(min: vec2(0.0, 0.0), max: vec2(4.0, 2.0)) }
  /// Which row
  control choose = .record
  control level = .number(step: 0.25, shows: (st) => st.held.depth)
  /// The gap
  control gapc = .number(to: (p) => p.gap, step: 0.5)
}
fn st() -> State { return State(chosen: 3, held: Held()) }
fn vw() -> View { return View(time: 1.5, paused: false, live: true, extent: none) }
fn mk_over(n: int) -> Over { return over(n) }
fn row(n: int) -> Node { return el(.div, .(on: send(choose, Choose(row: n.clamped()))), [text(\"row\")]) }
pub let a = Lens().title(\"hello\").gap(2.0)
pub let b = Lens().title(\"other\").gap(3.0)
";

fn checked() -> Checked {
    let c = check_source(SOURCE);
    assert!(c.ok(), "{:?}", c.diagnostics);
    c
}

fn built(c: &Checked) -> Program<'_> {
    Program::build(c, Budget::default())
        .unwrap_or_else(|e| panic!("{e:?}"))
        .program
}

fn value(p: &mut Program, name: &str) -> Val {
    match p.call(name, vec![]) {
        Ok(Outcome::Value(v)) => v,
        other => panic!("{other:?}"),
    }
}

macro_rules! ok {
    ($name:ident, $rule:literal, $body:block) => {
        #[test]
        fn $name() {
            let _rule: &str = $rule;
            $body
        }
    };
}
macro_rules! bad {
    ($name:ident, $rule:literal, $body:block) => {
        #[test]
        fn $name() {
            let _rule: &str = $rule;
            $body
        }
    };
}

fn run_view(p: &mut Program, name: &str) -> String {
    let (st, a, v) = (value(p, "st"), p.program_value("a").cloned().unwrap(), value(p, "vw"));
    match p.call_ui(p.ui_items()[0].root, UiEntryKind::View, name, vec![st, a, v]) {
        Ok(Outcome::Value(v)) => v.show(),
        other => panic!("{other:?}"),
    }
}

// ---- [ui.label] the first doc line is the label, the rest its note, the name when there is none ----
ok!(ui_label_doc_ok, "ui.label", {
    let c = checked();
    let p = built(&c);
    let items = p.ui_items();
    let rows = items.iter().find(|i| i.entry.name == "rows").unwrap();
    assert_eq!(rows.label, "Rows");
    assert_eq!(rows.note.as_deref(), Some("One row for each entry."));
    let choose = items.iter().find(|i| i.entry.name == "choose").unwrap();
    assert_eq!(choose.label, "Which row");
});
bad!(ui_label_name_when_no_doc_bad, "ui.label", {
    let c = checked();
    let p = built(&c);
    let plain = p.ui_items().into_iter().find(|i| i.entry.name == "plain").unwrap();
    assert_eq!((plain.label.as_str(), plain.note), ("plain", None));
});

// ---- [ui.view] a view is a function a host calls with the state, the Program and View ----
ok!(ui_view_runs_ok, "ui.view", {
    let c = checked();
    let mut p = built(&c);
    let shown = run_view(&mut p, "rows");
    assert!(shown.contains("hello"), "{shown}");
    let items = p.ui_items();
    let kinds: Vec<_> = items.iter().map(|i| (i.entry.name.as_str(), i.entry.kind)).collect();
    assert!(kinds.contains(&("rows", UiEntryKind::View)), "{kinds:?}");
    assert!(kinds.contains(&("section", UiEntryKind::Frame)), "{kinds:?}");
    assert!(kinds.contains(&("choose", UiEntryKind::Control)), "{kinds:?}");
});

// ---- [gesture.send] a Control is its name, and a click keeps the record it sends ----
ok!(gesture_send_keeps_control_and_record_ok, "gesture.send", {
    let c = checked();
    let mut p = built(&c);
    let shown = run_view(&mut p, "rows");
    assert!(shown.contains("\"choose\""), "{shown}");
    // The record is the value the run made (a `Choose` holding 3), not its text.
    assert!(shown.contains("{3}") && !shown.contains("\"{3}\""), "{shown}");
});

// ---- [gesture.send] outside a `call_ui` run a gesture constructor makes text, as the IR and compiled engines do ----
ok!(gesture_makes_text_outside_a_view_ok, "gesture.send", {
    let c = checked();
    let mut p = built(&c);
    let Ok(Outcome::Value(v)) = p.call("mk_over", vec![Val::Int(5)]) else {
        panic!("{:?}", p.call("mk_over", vec![Val::Int(5)]))
    };
    let Val::Record(rec) = &v else { panic!("{}", v.show()) };
    assert!(
        matches!(&rec.fields[0], Val::Str(s) if &**s == "5"),
        "the field is text outside a view: {}",
        v.show()
    );
});

// ---- [gesture.send] a helper outside the `view` package, called by a view, still hands the record raw ----
ok!(
    gesture_from_a_helper_outside_the_view_package_stays_raw_ok,
    "gesture.send",
    {
        let c = checked();
        let mut p = built(&c);
        let shown = run_view(&mut p, "helped");
        // The record is the value the run made (a `Choose` holding 3), not its text.
        assert!(shown.contains("{3}") && !shown.contains("\"{3}\""), "{shown}");
    }
);

// ---- [grip.kinds] a Grip's target is the address of its path ----
ok!(grip_target_is_an_address_ok, "grip.kinds", {
    let c = checked();
    let mut p = built(&c);
    let shown = run_view(&mut p, "plain");
    assert!(shown.contains("a.gap"), "{shown}");
});

// ---- [ui.frame] a frame entry is an extent function a host calls ----
ok!(ui_frame_extent_ok, "ui.frame", {
    let c = checked();
    let mut p = built(&c);
    let (st, a) = (value(&mut p, "st"), p.program_value("a").cloned().unwrap());
    let Ok(Outcome::Value(v)) = p.call_ui(p.ui_items()[0].root, UiEntryKind::Frame, "section", vec![st, a]) else {
        panic!()
    };
    assert!(v.show().contains("4"), "{}", v.show());
});

// ---- [control.decl] a Control's declaration: its kind's value and its record's type ----
ok!(control_decl_read_ok, "control.decl", {
    let c = checked();
    let mut p = built(&c);
    let d = p.control_decl(p.ui_items()[0].root, "level").unwrap().unwrap();
    assert!(d.kind.show().contains("0.25"), "{}", d.kind.show());
    assert_eq!(c.types.show(d.record), "Level");
    assert!(p.control_decl(p.ui_items()[0].root, "absent").unwrap().is_none());
});

// ---- [control.shows] a Control with `shows:` names the fields of the state it shows ----
ok!(control_shows_decl_ok, "control.shows", {
    let c = checked();
    let mut p = built(&c);
    let d = p.control_decl(p.ui_items()[0].root, "level").unwrap().unwrap();
    assert_eq!(d.shows, Some(vec!["held".to_owned(), "depth".to_owned()]));
    assert!(d.target.is_none(), "it plays an input");
    assert_eq!(c.types.show(d.record), "Level");
    assert_eq!(
        p.control_decl(p.ui_items()[0].root, "choose").unwrap().unwrap().shows,
        None
    );
    assert_eq!(
        p.control_decl(p.ui_items()[0].root, "gapc").unwrap().unwrap().shows,
        None
    );
});

// ---- [control.to] a Control with `to:` is evaluated to its target's address ----
ok!(control_to_decl_ok, "control.to", {
    let c = checked();
    let mut p = built(&c);
    let d = p.control_decl(p.ui_items()[0].root, "gapc").unwrap().unwrap();
    let target = d.target.expect("a Control with `to:` has its target");
    assert_eq!(target.address, "a.gap", "the first Program of the block's builder");
    assert!(
        c.types.show(target.ty).starts_with("f64"),
        "{}",
        c.types.show(target.ty)
    );
    assert!(
        d.kind.show().contains("\"a.gap\""),
        "the kind holds the address: {}",
        d.kind.show()
    );
    assert!(d.kind.show().contains("0.5"), "{}", d.kind.show());
    assert_eq!(d.item.label, "The gap");
    let plain = p.control_decl(p.ui_items()[0].root, "level").unwrap().unwrap();
    assert!(plain.target.is_none(), "a Control with an input has no target");
});
ok!(control_to_decl_for_a_program_ok, "control.to", {
    let c = checked();
    let mut p = built(&c);
    let d = p.control_decl_for("gapc", "b").unwrap().unwrap();
    assert_eq!(d.target.expect("target").address, "b.gap");
    assert!(p.control_decl_for("gapc", "nobody").unwrap().is_none());
});
ok!(control_to_record_is_value_ok, "control.to", {
    // B7gMem: a to-Control plays `Value<T>`, `T` its target's type with its range.
    let c = checked();
    let mut p = built(&c);
    let d = p.control_decl(p.ui_items()[0].root, "gapc").unwrap().unwrap();
    assert_eq!(c.types.show(d.record), "Value<f64 in 0...5>");
});

/// A non-founding workbench, an FM synth's settings: an int slider on a float parameter, a whole-number
/// target and a choice whose labels name the target's enum.
const FM: &str = "bench 1
use view { Node, View, el }
enum Wave { sine, saw }
fn waveName(w: Wave) -> String {
  if w == .sine { return \"Sine\" }
  return \"Saw\"
}
record Settings { transpose: f64 in -24...24 = 0.0, sampleRate: int in 8000...96000 = 44100, wave: Wave = .sine }
record Voice { level: f64 }
pub builder Fm { settings: Settings }
pub language Fm {
  fn init(p: Fm) -> Voice { return Voice(level: 0.0) }
  fn step(st: inout Voice, p: Fm) { st.level = p.settings.transpose }
}
pub ui Fm {
  control transpose = .number(to: (p) => p.settings.transpose, step: 1)
  control rate = .number(to: (p) => p.settings.sampleRate)
  control wave = .choice(label: waveName, to: (p) => p.settings.wave)
}
pub let patch = Fm().settings(transpose: 2.0, sampleRate: 48000, wave: .saw)
";

ok!(control_to_fm_settings_ok, "control.to", {
    let c = check_source(FM);
    assert!(c.ok(), "{:?}", c.diagnostics);
    let mut p = built(&c);
    let t = p.control_decl(p.ui_items()[0].root, "transpose").unwrap().unwrap();
    assert_eq!(t.target.expect("target").address, "patch.settings.transpose");
    let r = p.control_decl(p.ui_items()[0].root, "rate").unwrap().unwrap();
    assert_eq!(c.types.show(r.record), "Value<int in 8000...96000>");
    let w = p.control_decl(p.ui_items()[0].root, "wave").unwrap().unwrap();
    assert_eq!(w.target.expect("target").address, "patch.settings.wave");
    assert_eq!(
        w.labels,
        vec![
            ("sine".to_string(), "Sine".to_string()),
            ("saw".to_string(), "Saw".to_string())
        ]
    );
});

/// A `label:` function that traps for one member (`[gesture.options]`): the Control is still declared,
/// the other members keep their labels, the trapping one has none (the page reads it as words), and
/// the trap is reported on the declaration.
#[test]
fn a_trapping_label_function_keeps_the_control_and_reports_the_trap() {
    let src = FM.replace(
        "  if w == .sine { return \"Sine\" }\n  return \"Saw\"",
        "  if w == .sine { return \"Sine\" }\n  let xs: [int] = []\n  return \"{xs[0]}\"",
    );
    assert_ne!(src, FM);
    let c = check_source(&src);
    assert!(c.ok(), "{:?}", c.diagnostics);
    let mut p = built(&c);
    let w = p
        .control_decl(p.ui_items()[0].root, "wave")
        .unwrap()
        .expect("the Control is declared");
    assert_eq!(w.labels, vec![("sine".to_string(), "Sine".to_string())]);
    assert_eq!(w.label_traps.len(), 1, "{:?}", w.label_traps);
    assert_eq!(w.label_traps[0].member, "saw");
    assert!(
        w.label_traps[0].message.contains("index"),
        "{}",
        w.label_traps[0].message
    );
    // a label that does not trap reports nothing
    let c = check_source(FM);
    let ok = built(&c)
        .control_decl(built(&c).ui_items()[0].root, "wave")
        .unwrap()
        .unwrap();
    assert!(ok.label_traps.is_empty());
}
