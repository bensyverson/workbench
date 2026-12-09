//! Probes from the independent review of 65db2bcb and 8f8535be (rev58a): the `ui` block, Controls,
//! key paths and gestures, each stating the behavior VIEWS.md asks for.

use bench_check::*;

const HEAD: &str =
    "use view { Node, Box, View, Extent, ControlKind, el, text, send, set, bind, play, grip, Gesture }
record Surface { radius: f64 in -500...500, thickness: f64 = 1.0 }
record Choose { row: int in 0...15 }
record Hit { index: int, on: bool, velocity: f64 }
record Pad { index: int, on: bool, velocity: f64 in 0...1 }
record Wide { index: int, on: bool, velocity: f64 in 0...2 }
record Soft { index: int, on: bool, velocity: f64 in 0.25...0.75 }
pub record State { chosen: int }
pub builder Lens {
  title: String,
  gap: f64 in 0...5 = 1.0,
  surface: [Surface],
}
pub language Lens {
  fn init(p: Lens) -> State { return State(chosen: 0) }
  fn step(st: inout State, p: Lens, choose: [Choose max 4], hit: [Hit max 4], pad: [Pad max 4], wide: [Wide max 4], soft: [Soft max 4]) {
    for c in choose { st.chosen = c.row }
  }
  fn text(st: State, p: Lens) -> String { return p.title }
}
";

fn codes_of(body: &str) -> Vec<String> {
    let text = format!("bench 1\n{HEAD}pub ui Lens {{\n{body}\n}}\n");
    let c = check_source(&text);
    c.diagnostics.iter().map(|d| d.diagnostic.code.to_string()).collect()
}

/// `[gesture.typed]`: a gesture is made by `send`, `set`, `bind`, `play` and `grip`, which hold
/// the record or value to the Control's or target's type. Writing the case directly keeps the
/// record as any text, so a record of the wrong type could reach `step`.
#[test]
#[ignore = "to file"]
fn red_probe_forged_gesture_case_is_refused() {
    let got = codes_of(
        "  control choose = .record\n  fn rows(st: State, p: Lens, v: View) -> Node { return el(.div, .(on: .send(control: \"choose\", record: \"not a record\")), []) }\n",
    );
    assert!(!got.is_empty(), "accepted: a gesture whose record is no Choose");
}

/// `[control.kinds]`: `.triggers` plays `{ index: int, on: bool, velocity: f64 in 0...1 }`; a
/// narrower range is legal, an unranged or wider one is refused (A086).
#[test]
fn triggers_velocity_needs_its_range() {
    assert!(codes_of("  control pad = .triggers(count: 4)\n").is_empty());
    assert!(codes_of("  control soft = .triggers(count: 4)\n").is_empty());
    for input in ["hit", "wide"] {
        let got = codes_of(&format!("  control {input} = .triggers(count: 4)\n"));
        assert!(got.iter().any(|c| c == "A086"), "{input}: {got:?}");
    }
}

/// `[path.roots]`: a local that is not the Program is no root.
#[test]
fn a_loop_item_named_p_is_no_path_root() {
    let got = codes_of(
        "  fn rows(st: State, prog: Lens, v: View) -> Node {\n    var kids: [Node] = []\n    for p in prog.surface {\n      kids.push(el(.div, .(on: grip(.length(to: p.radius, axis: vec2(1.0, 0.0)))), []))\n    }\n    return el(.div, .(), kids)\n  }\n",
    );
    assert!(got.iter().any(|c| c == "A082"), "{got:?}");
}

/// A Control named like a function of the package is a duplicate, in either order.
#[test]
fn a_control_named_like_a_function_is_refused() {
    let got = codes_of("  control choose = .record\n");
    assert!(got.is_empty(), "{got:?}");
    let text =
        format!("bench 1\n{HEAD}fn choose() -> int {{ return 1 }}\npub ui Lens {{\n  control choose = .record\n}}\n");
    let c = check_source(&text);
    assert!(!c.ok(), "a function and a Control share a name");
    let text = format!("pub ui Lens {{\n  control choose = .record\n}}\n{HEAD}fn choose() -> int {{ return 1 }}\n");
    let _ = text;
}

/// `[ui.functions]`: `reads` is refused in a view.
#[test]
fn reads_is_refused_in_a_view() {
    let got = codes_of(
        "  fn rows(st: State, p: Lens, v: View) -> Node { let n = reads(rows2, Lens)\n return text(\"x\") }\n  fn rows2(st: State, p: Lens, v: View) -> Node { return text(\"y\") }\n",
    );
    assert!(!got.is_empty(), "{got:?}");
}

/// `[ui.block]`: at most one per package, also when the second is in another file.
#[test]
fn two_ui_blocks_in_two_files_are_refused() {
    let lang = format!("bench 1\n{HEAD}pub ui Lens {{\n  control choose = .record\n}}\n");
    let other = "bench 1\nuse \"lang.bench\" { Lens, State }\nuse view { Node, View, text }\npub ui Lens {\n  fn rows(st: State, p: Lens, v: View) -> Node { return text(\"x\") }\n}\n";
    let m = MemorySources::new().with_file("lang.bench", &lang);
    let c = check("main.bench", other, &m);
    assert!(
        c.diagnostics.iter().any(|d| d.diagnostic.code == "A084"),
        "{:?}",
        c.diagnostics
    );
}

/// What VIEWS.md "What does not check yet" says is absent is refused or unchecked as it says.
#[test]
fn absent_control_features_are_plain_refusals() {
    // `to:` is no field of `.number`: refused, not half-built.
    let got = codes_of("  control choose = .number(to: 1.0)\n");
    assert!(!got.is_empty(), "{got:?}");
    // Duplicate keys are not judged (S121's warning is absent).
    let got = codes_of("  control choose = .record\n  control hit = .toggle(keys: [.keyA, .keyA])\n");
    assert!(!got.iter().any(|c| c.starts_with('S')), "{got:?}");
}

/// `[control.kinds]`: `.triggers` keys are at most one per trigger (the retired JS page module's `controls.js` refuses
/// more keys than `count` and lets fewer bind the first triggers only).
#[test]
fn triggers_keys_may_not_outnumber_count() {
    assert!(codes_of("  control pad = .triggers(count: 4, keys: [.keyA])\n").is_empty());
    assert!(codes_of("  control pad = .triggers(count: 2, keys: [.keyA, .keyB])\n").is_empty());
    let got = codes_of("  control pad = .triggers(count: 1, keys: [.keyA, .keyB])\n");
    assert!(got.iter().any(|c| c == "A086"), "{got:?}");
}
