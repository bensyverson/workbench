//! A part's panel plays into that part's run on the workbench page (leaf TzgWv5, `[gesture.send]`, `[gesture.play]`,
//! `[panel.sends]`): a click on a box with `send(<input>, <record>)` and a slider or field with `play(<input>, <value>)`
//! go to the part's Control as the generated form's do. Over Lens Bench (its Focus panel holds the offset's slider) and
//! over the camera workbench with a panel written in the test (a slider and a button on the scene's `look` Control).
//! What a Control shows after a run set its value (`[control.record]` is silent): the form's Control the last value
//! played, the panel what the run holds.

use super::lens_bench_fixture::{WORKBENCH, run_files};
use wb_abi::schema::event;
use wb_abi::{Event, MeasureAnswer, MeasureJob, Patch, Request, RunFile};
use wb_core::live_bench::LiveBench;

fn ev(kind: u32, node: u32, value: &str) -> Event {
    Event {
        node,
        target: node,
        kind,
        mods: 0,
        pointer: 1,
        x: 5.0,
        y: 5.0,
        box_w: 0.0,
        box_h: 0.0,
        value: value.into(),
        under: vec![],
    }
}

fn answer_of(request: &Request) -> Vec<u8> {
    let Request::Measure { bytes, .. } = request else {
        panic!("not a measure request");
    };
    let job = MeasureJob::decode(bytes).expect("a job");
    MeasureAnswer {
        job: job.job,
        widths: job.asks.iter().map(|a| a.text.chars().count() as f32 * 5.5).collect(),
    }
    .encode()
}

/// Answers every measure ask until none is left; what drew.
fn drain(b: &mut LiveBench) -> Vec<Patch> {
    let mut drawn = Vec::new();
    for _ in 0..40 {
        let Some(request) = b.take_request() else { break };
        drawn.extend(b.measured(&answer_of(&request)).expect("a readable answer"));
    }
    drawn
}

/// The workbench opened and shown: the patches of the page, then those the panels drew once each had a box.
fn open_page(name: &str, text: &str, files: &[RunFile]) -> (LiveBench, Vec<Patch>, Vec<Patch>) {
    let mut b = LiveBench::open(name, text, files)
        .expect("composes")
        .expect("holds a workbench");
    let shown = b.show();
    let hosts: Vec<u32> = shown
        .iter()
        .filter_map(|p| match p {
            Patch::Attr { id, name, value } if name == "class" && value.split(' ').any(|c| c == "wb-panel") => {
                Some(*id)
            }
            _ => None,
        })
        .collect();
    assert!(!hosts.is_empty(), "the page has a panel");
    let mut panels = Vec::new();
    for host in hosts {
        let sized = Event {
            box_w: 400.0,
            box_h: 300.0,
            ..ev(event::RESIZE, host, "")
        };
        panels.extend(b.event(&sized));
        panels.extend(drain(&mut b));
    }
    (b, shown, panels)
}

fn words(patches: &[Patch]) -> String {
    patches
        .iter()
        .filter_map(|p| match p {
            Patch::Text { text, .. } | Patch::TextNode { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// The nodes made with `type` set to `range`.
fn ranges(patches: &[Patch]) -> Vec<u32> {
    patches
        .iter()
        .filter_map(|p| match p {
            Patch::Attr { id, name, value } if name == "type" && value == "range" => Some(*id),
            _ => None,
        })
        .collect()
}

/// Lens Bench's `focus` slider in the Controls form: the first range after the three params' sliders.
fn form_focus(shown: &[Patch]) -> u32 {
    *ranges(shown).get(3).expect("the form's focus slider")
}

/// The last `value` set on `node`, as a property or an attribute.
fn value_of(patches: &[Patch], node: u32) -> Option<f64> {
    patches.iter().rev().find_map(|p| match p {
        Patch::Prop { id, name, value } | Patch::Attr { id, name, value } if *id == node && name == "value" => {
            value.parse().ok()
        }
        _ => None,
    })
}

/// The nodes that hear a click.
fn clickable(patches: &[Patch]) -> Vec<u32> {
    patches
        .iter()
        .filter_map(|p| match p {
            Patch::Listen { id, event: e } if *e == event::ACTIVATE => Some(*id),
            _ => None,
        })
        .collect()
}

/// A slider moved to `to` and let go: what the page drew.
fn slide(b: &mut LiveBench, node: u32, to: &str) -> Vec<Patch> {
    let mut out = b.event(&ev(event::INPUT, node, to));
    out.extend(b.event(&ev(event::CHANGE_VALUE, node, to)));
    out.extend(b.frame(0.016));
    out.extend(drain(b));
    out
}

// ---- Lens Bench -----------------------------------------------------------------------------------------------------

fn lens_page() -> (LiveBench, Vec<Patch>, Vec<Patch>) {
    open_page("lens-bench.bench", WORKBENCH, &run_files())
}

#[test]
fn the_focus_panels_slider_plays_the_focus_control_and_the_panel_follows_it() {
    let (mut b, _, panels) = lens_page();
    let base = b.in_force().to_owned();
    let slider = *ranges(&panels).first().expect("the Focus panel draws a slider");
    assert!(words(&panels).contains("image plane 0.000 mm"), "{}", words(&panels));
    let after = slide(&mut b, slider, "0.3");
    assert!(
        words(&after).contains("0.300 mm"),
        "the panel reads the new offset: {}",
        words(&after)
    );
    assert!(b.take_commits().pop().is_none(), "the focus is no literal of the text");
    assert_eq!(b.in_force(), base);
}

#[test]
fn the_form_shows_the_last_value_played_whoever_played_it() {
    let (mut b, shown, panels) = lens_page();
    let form = form_focus(&shown);
    let slider = *ranges(&panels).first().expect("the panel's slider");
    assert_ne!(form, slider);
    let after = slide(&mut b, slider, "0.3");
    let at = value_of(&after, form).expect("the form's slider is drawn on the value the panel played");
    assert!((at - 0.3).abs() < 1e-9, "{at}");
}

#[test]
fn the_panels_slider_shows_the_runs_value_after_the_best_focus_button_set_it() {
    let (mut b, shown, panels) = lens_page();
    let form = form_focus(&shown);
    let slider = *ranges(&panels).first().expect("the panel's slider");
    // the button of the Controls form
    let best = shown
        .iter()
        .filter_map(|p| match p {
            Patch::TextNode { id, text, .. } if text == "Best focus" => Some(*id),
            _ => None,
        })
        // the row's label has the same words; the button follows it
        .next_back()
        .expect("the button's label");
    let mut at = best;
    let listens = |id: u32| {
        shown
            .iter()
            .any(|p| matches!(p, Patch::Listen { id: i, event: e } if *i == id && *e == event::POINTER_DOWN))
    };
    while !listens(at) {
        at = shown
            .iter()
            .find_map(|p| match p {
                Patch::Create { id, parent, .. }
                | Patch::CreateBefore { id, parent, .. }
                | Patch::TextNode { id, parent, .. }
                    if *id == at =>
                {
                    Some(*parent)
                }
                _ => None,
            })
            .expect("a button above the label");
    }
    let mut after = b.event(&ev(event::POINTER_DOWN, at, ""));
    after.extend(b.event(&ev(event::POINTER_UP, at, "")));
    after.extend(b.frame(0.016));
    after.extend(drain(&mut b));
    let panel_at = value_of(&after, slider).expect("the panel's slider is drawn on the run's offset");
    assert!((panel_at - 0.22).abs() < 1e-3, "{panel_at}");
    // `shows:` (leaf Mgvthk): the Controls form's Image plane box follows the state as the panel's slider does
    let form_at = value_of(&after, form).expect("the form's box is drawn on the run's offset");
    assert!((form_at - 0.22).abs() < 1e-3, "{form_at}");
}

// ---- another workbench: the camera ---------------------------------------------------------------------------------

const CAMERA: &str = include_str!("../../../../crates/fixtures/workbench-page/camera/camera.bench");
const LENSBENCH: &str =
    include_str!("../../../../crates/fixtures/workbench-page/camera/packages/lensbench/lensbench.bench");
const SCENE: &str = include_str!("../../../../crates/fixtures/workbench-page/camera/packages/scene/scene.bench");

/// The scene's package with a panel on its `look` Control: a slider and a button that sends a record.
const LOOK_PANEL: &str = r#"  /// Look panel
  /// The look as a slider and a button.
  fn lookPanel(st: State, p: Scene, v: View) -> Box {
    return col(.(gap: 4.0, pad: 8.0), [
      label("look {st.look:.2}", .()),
      slider(.(on: play(look, st.look))),
      button("hard left", .(on: send(look, Look(value: -1.0)))),
    ])
  }

  /// Look
"#;

fn camera_page() -> (LiveBench, Vec<Patch>, Vec<Patch>) {
    camera_with("(1, stage.view.lookPanel),\n    (1, .controls),")
}

/// The camera workbench whose right column ends with `column`, with the scene's `lookPanel` written in its package.
fn camera_with(column: &str) -> (LiveBench, Vec<Patch>, Vec<Patch>) {
    let scene = SCENE
        .replace(
            "use view { Node, View, Extent, el, text }",
            "use view { Node, Box, View, Extent, el, text, col, label, slider, button, play, send }",
        )
        .replace("  /// Look\n", LOOK_PANEL);
    let text = CAMERA.replace("(1, .controls),", column);
    let files = [
        RunFile {
            pkg: 0,
            path: "lensbench/lensbench.bench".into(),
            bytes: LENSBENCH.into(),
        },
        RunFile {
            pkg: 1,
            path: "scene/scene.bench".into(),
            bytes: scene.into(),
        },
    ];
    open_page("camera.bench", &text, &files)
}

#[test]
fn a_click_on_a_panels_send_box_plays_the_record_into_the_parts_run() {
    let (mut b, _, panels) = camera_page();
    assert!(words(&panels).contains("look 0.00"), "{}", words(&panels));
    let button = *clickable(&panels).first().expect("the button hears a click");
    let base = b.in_force().to_owned();
    b.event(&ev(event::POINTER_DOWN, button, ""));
    let mut after = b.event(&ev(event::ACTIVATE, button, ""));
    after.extend(b.frame(0.016));
    after.extend(drain(&mut b));
    assert!(words(&after).contains("look -1.00"), "{}", words(&after));
    assert!(b.take_commits().pop().is_none(), "a record played writes no text");
    assert_eq!(b.in_force(), base);
}

#[test]
fn a_click_that_began_elsewhere_plays_nothing_on_the_workbench_page() {
    let (mut b, _, panels) = camera_page();
    let button = *clickable(&panels).first().expect("the button");
    let elsewhere = *ranges(&panels).first().expect("the slider");
    b.event(&ev(event::POINTER_DOWN, elsewhere, ""));
    let mut after = b.event(&ev(event::ACTIVATE, button, ""));
    after.extend(b.frame(0.016));
    after.extend(drain(&mut b));
    assert!(!words(&after).contains("look -1.00"), "{}", words(&after));
    // a press and a click on the button itself still play
    b.event(&ev(event::POINTER_DOWN, button, ""));
    let mut after = b.event(&ev(event::ACTIVATE, button, ""));
    after.extend(b.frame(0.016));
    after.extend(drain(&mut b));
    assert!(words(&after).contains("look -1.00"), "{}", words(&after));
}

#[test]
fn a_panels_slider_plays_the_scene_and_the_panel_and_the_form_follow() {
    let (mut b, shown, panels) = camera_page();
    let form = *ranges(&shown).last().expect("the form's slider");
    let slider = *ranges(&panels).first().expect("the panel's slider");
    assert_ne!(form, slider);
    let after = slide(&mut b, slider, "0.5");
    assert!(words(&after).contains("look 0.50"), "{}", words(&after));
    assert_eq!(value_of(&after, form), Some(0.5), "the form shows the value played");
}

#[test]
fn a_panel_plays_where_the_page_draws_no_controls_form() {
    let (mut b, shown, panels) = camera_with("(1, stage.view.lookPanel),");
    assert!(ranges(&shown).len() <= 3, "no Controls form: {:?}", ranges(&shown));
    let slider = *ranges(&panels).first().expect("the panel's slider");
    let after = slide(&mut b, slider, "0.5");
    assert!(words(&after).contains("look 0.50"), "{}", words(&after));
    assert!(!b.locked(), "a player made for panels takes no key");
}

// ---- A drag keeps to the slider it began on (gO9SUj) ------------------------------------------------------------

/// A package whose panel plays a `to:` Control: past 5, a slider of `b` appears above `a`'s (`above`), or a second
/// slider of `a` (`twin`), so the dragged one cannot be told apart.
const KNOBS: &str = r#"bench 1
use view { Box, View, col, slider, play }

record State { n: int }
export builder Knob { a: f64 in 0...10 = 1.0, b: f64 in 0...10 = 1.0 }
pub language Knob {
  fn init(p: Knob) -> State { return State(n: 0) }
  fn step(st: inout State, p: Knob) {}
}

pub ui Knob {
  /// A
  control ac = .number(to: (p) => p.a)
  /// B
  control bc = .number(to: (p) => p.b)
  /// Above
  /// Past 5 a slider of b appears above a's.
  fn above(st: State, p: Knob, v: View) -> Box {
    if p.a > 5.0 {
      return col(.(pad: 8.0), [slider(.(on: play(bc, p.b))), slider(.(on: play(ac, p.a)))])
    }
    return col(.(pad: 8.0), [slider(.(on: play(ac, p.a)))])
  }
  /// Twin
  /// Past 5 a second slider of a appears above it.
  fn twin(st: State, p: Knob, v: View) -> Box {
    if p.a > 5.0 {
      return col(.(pad: 8.0), [slider(.(on: play(ac, p.a))), slider(.(on: play(ac, p.a)))])
    }
    return col(.(pad: 8.0), [slider(.(on: play(ac, p.a)))])
  }
}
"#;

fn knob_page(view: &str) -> (LiveBench, u32) {
    let text = format!(
        "bench 1
use workbench {{ Workbench }}
use knobs {{ Knob }}
let k = Knob().a(1.0).b(1.0)
pub let w = Workbench()
  .part(k)
  .show(.row(items: [(1, k.view.{view})]))
"
    );
    let files = [RunFile {
        pkg: 0,
        path: "knobs/knobs.bench".into(),
        bytes: KNOBS.into(),
    }];
    let (b, _, panels) = open_page("w.bench", &text, &files);
    let slider = *ranges(&panels).first().expect("the panel's slider");
    (b, slider)
}

#[test]
fn a_panel_sliders_drag_goes_on_when_a_slider_appears_above_it_on_the_workbench_page() {
    let (mut b, slider) = knob_page("above");
    b.event(&ev(event::INPUT, slider, "7"));
    assert!(
        b.in_force().contains(".a(7"),
        "the preview is in force: {}",
        b.in_force()
    );
    b.event(&ev(event::CHANGE_VALUE, slider, "7"));
    assert!(b.take_commits().pop().is_some(), "the release commits");
}

#[test]
fn a_panel_sliders_drag_ends_and_its_preview_is_taken_back_when_a_twin_appears_on_the_workbench_page() {
    let (mut b, slider) = knob_page("twin");
    let before = b.in_force().to_owned();
    b.event(&ev(event::INPUT, slider, "7"));
    assert_eq!(b.in_force(), before, "the preview is taken back");
    b.event(&ev(event::INPUT, slider, "8"));
    b.event(&ev(event::CHANGE_VALUE, slider, "8"));
    assert_eq!(b.in_force(), before, "the lost drag plays nothing");
    assert!(
        b.take_commits().pop().is_none(),
        "the lost drag's release commits nothing"
    );
}
