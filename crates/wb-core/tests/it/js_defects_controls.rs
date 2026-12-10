//! The JS page's open Controls and view defects (leaf gO9SUj, part 1) probed against the Rust page core: a
//! `to:` Control's shown value at load (`5ThcpK`; Ben's ruling of 2026-11-29: a Control starts at its
//! target's value in force), a stacked upper view and the pointer (`TarsN5` item 1; pass-through is the
//! default), and a stepless Grip's written number (`TarsN5` item 3; `[grip.clamp]` rounds to the 15
//! significant digits a double holds, never the raw double).

use wb_abi::{Patch, RunFile};
use wb_core::headless::{Page, batch_text};
use wb_core::live_bench::LiveBench;
use wb_core::texts;

// ---- 5ThcpK: a Control's shown value at load is its target's value in force ----

/// One package, two parts, each entry setting its own `gain`: the run reads the param (each part plays at
/// its own), and the Controls form shows the same value in force — not the declaration's default 1.0.
const SYNTHS: &str = r#"bench 1
use view { Node, View, el, text }

record State { out last: int }
export builder Synth { gain: f64 in 0...9 = 1.0 }
pub language Synth {
  fn init(p: Synth) -> State { return State(last: 0) }
  fn step(st: inout State, p: Synth) {}
  fn text(st: State, p: Synth) -> String { return "{p.name} gain {p.gain}" }
}

pub ui Synth {
  /// Gain
  control gain = .number(to: (p) => p.gain)
  /// Face
  /// The gain as a readout.
  fn face(st: State, p: Synth, v: View) -> Node {
    return el(.div, .(), [text("gain {p.gain}")])
  }
}
"#;

/// The value shown on the `n`th range input of the patches, as written.
fn shown_values(patches: &[Patch]) -> Vec<String> {
    let ranges: Vec<u32> = patches
        .iter()
        .filter_map(|p| match p {
            Patch::Attr { id, name, value } if name == "type" && value == "range" => Some(*id),
            _ => None,
        })
        .collect();
    ranges
        .iter()
        .map(|id| {
            patches
                .iter()
                .rev()
                .find_map(|p| match p {
                    Patch::Prop { id: i, name, value } | Patch::Attr { id: i, name, value }
                        if i == id && name == "value" =>
                    {
                        Some(value.clone())
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("range {id} shows no value"))
        })
        .collect()
}

/// Ben's ruling of 2026-11-29 (issue 5ThcpK): a Control bound with `to:` starts at its target's value in
/// force. The declaration's starting value is not a thing here (`[control.record]`: a Control's first value
/// is its target's), and the page reads the target's literal from the text in force at load
/// (`set_part_targets`): each part's Control shows what its own part's Program holds.
#[test]
fn a_to_control_shows_its_part_programs_value_in_force_not_the_declared_default() {
    let workbench = "bench 1
use workbench { Workbench }
use synths { Synth }
let low = Synth().gain(2.0)
let high = Synth().gain(7.5)
pub let w = Workbench()
  .part(low)
  .part(high)
  .show(.row(items: [(3, low.view.face), (2, .controls)]))
";
    let files = [RunFile {
        pkg: 0,
        path: "synths/synths.bench".into(),
        bytes: SYNTHS.into(),
    }];
    let mut b = LiveBench::open("w.bench", workbench, &files)
        .expect("composes")
        .expect("holds a workbench");
    let shown = b.show();
    let values = shown_values(&shown);
    assert_eq!(
        values,
        vec!["2".to_string(), "7.5".to_string()],
        "each part's Control shows its part's value in force, not the default 1.0: {shown:?}"
    );
}

// ---- TarsN5 item 1: a full-size upper layer of a stack and the pointer ----

/// The drum pad fixture of `headless_hit_layers`, over again: a wall drawn full-size over the room takes no
/// gesture. Here the stack's upper layer is written plainly (`.stack(items: [a.view.face, b.view.shade])`):
/// the plain `Layer`'s hits are the default, marked, so the room's press goes through the wall to the room.
#[test]
fn a_full_size_upper_view_with_the_default_hits_lets_the_pointer_through() {
    let text = "bench 1
use workbench { Workbench }
use pad { Pad }
let a = Pad()
let b = Pad()
pub let w = Workbench()
  .part(a)
  .part(b)
  .edge(from: a.frame.Plane, to: b.frame.Plane, scale: [1.0], offset: [0.0, 0.0])
  .show(.stack(items: [a.view.face, b.view.shade]))
";
    let mut page = Page::open(texts::Open {
        program: Some(("w.bench".into(), text.to_owned())),
        packages: vec![texts::PackageDoc {
            label: "pad".into(),
            files: vec![texts::Doc {
                path: "pad.bench".into(),
                bytes: super::headless_hit_layers::PAD.as_bytes().to_vec(),
            }],
        }],
        book: Vec::new(),
    });
    let b = page.run_script("hold view=\"a.face + b.shade\" at=5,5 for=0.2\nexpect out=a.last value=36\n");
    assert!(!b.failed(), "{}", batch_text(&b));
}

// ---- TarsN5 item 3: a stepless Grip's written number ----

/// A pad whose one handle drags with no `step:`. The JS complaint (issue TarsN5 item 3): the drag's raw
/// double lands in the text. What the kit ruled instead (2026-11-27 host-page handoff; `[grip.clamp]`):
/// the release rounds to the move's step, else only float noise goes (within a few ulps of the 15-digit
/// form), and a number is written in its shortest text — a real digit a drag gave is kept, not truncated
/// to a default precision. This pins the end to end: what the text takes is the drag's value in its
/// shortest round-trip form, and the run reads it back.
#[test]
fn a_stepless_grip_writes_the_drag_s_value_in_its_shortest_form() {
    let package = r#"bench 1
use view { Node, View, Extent, el, grip }

frame Plane: 2

record State { out last: int }
export builder Pad {
  x: f64 in -1000...1000,
  y: f64 in -1000...1000,
}
pub language Pad {
  fn init(p: Pad) -> State { return State(last: 0) }
  fn step(st: inout State, p: Pad) {}
  fn text(st: State, p: Pad) -> String { return "x {p.x}" }
}

pub ui Pad {
  frame Plane(st: State, p: Pad) -> Extent { return Extent(min: vec2(0.0, 0.0), max: vec2(100.0, 100.0)) }
  /// Face
  /// The handle, with no step: a plain drag.
  fn face(st: State, p: Pad, w: View) -> Node @ Plane {
    return el(.svg, .(), [el(.circle, .(at: vec2(p.x, p.y), r: 3.0, fill: .ink(of: .good), on: grip(.translate(x: p.x, y: p.y))), [])])
  }
}
"#;
    let workbench = "bench 1
use workbench { Workbench }
use pad { Pad }
let a = Pad().x(83.6).y(10.0)
pub let w = Workbench()
  .part(a)
  .show(a.view.face)
";
    let mut page = Page::open(texts::Open {
        program: Some(("w.bench".into(), workbench.to_owned())),
        packages: vec![texts::PackageDoc {
            label: "pad".into(),
            files: vec![texts::Doc {
                path: "pad.bench".into(),
                bytes: package.as_bytes().to_vec(),
            }],
        }],
        book: Vec::new(),
    });
    let b = page.run_script("drag grip=a.x by=0.1,0.2\n");
    assert!(!b.failed(), "{}", batch_text(&b));
    let edits: Vec<String> = b
        .blocks
        .iter()
        .flat_map(|bl| bl.rows.iter())
        .filter_map(|r| match r {
            wb_core::headless::Row::Edit { new, .. } => Some(new.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(edits.len(), 1, "{}", batch_text(&b));
    let line = edits[0].clone();
    let x = grab(&line, "x").expect("an x");
    let y = grab(&line, "y").expect("a y");
    // each is the shortest round-trip text of the double it holds: no digit past it, no exponent
    for text in [&x, &y] {
        let v: f64 = text.parse().expect("a number");
        assert_eq!(format!("{v}").as_str(), text, "not the shortest form: {text}");
        assert!(!text.contains(['e', 'E']), "an exponent: {text}");
    }
    // and the run reads the text back
    let after = page.run_script(&format!("expect text=a has=\"x {x}\"\n"));
    assert!(!after.failed(), "{}", batch_text(&after));
}

/// The number written after `<name>(` in a written line.
fn grab(line: &str, name: &str) -> Option<String> {
    let rest = line.split_once(&format!("{name}("))?.1;
    let end = rest.find(')')?;
    Some(rest[..end].to_owned())
}
