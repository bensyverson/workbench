//! What the page is told to place a stacked layer by (`[wb.stack]`, `[land.units]`): over a uniform bottom the core
//! marks the pane `wb-fit="uniform"` with the bottom's proportions (`wb-aspect`), and gives the layer's box as fractions
//! of the bottom's extent (`wb-fx`, `wb-fy`, `wb-fw`, `wb-fh`) for the page to place inside the fitted drawing
//! (`fitLayers`); over a stretched bottom, which fills the pane, the layer keeps the style percents of the pane it has.

use super::rev76a_probes::PAD_Y;
use wb_abi::schema::job_kind;
use wb_abi::{Patch, RunFile, RunJob};
use wb_core::session_run::SessionRun;

fn file(path: &str, text: &str) -> RunFile {
    RunFile {
        pkg: 0,
        path: path.into(),
        bytes: text.into(),
    }
}

fn pad(unit: bool) -> String {
    let mut t = PAD_Y.replace("{{Y}}", ".down");
    if unit {
        t = t
            .replace("frame Plane: 2\n", "frame Plane: 2 in mm\n")
            .replace("use view {", "use units { mm }\nuse view {");
    }
    t
}

fn up_pad(unit: bool) -> String {
    pad(unit)
        .replace("Pad", "UpPad")
        .replace("Plane", "UpPlane")
        .replace("fn face", "fn upface")
}

/// The workbench of `a` over `b`, b's frame at a quarter of a's.
fn job(unit: bool) -> RunJob {
    let text = "bench 1\nuse workbench { Workbench }\nuse down { Pad }\nuse up { UpPad }\nlet a = Pad()\nlet b = UpPad()\npub let w = Workbench()\n  .part(a)\n  .part(b)\n  .edge(from: a.frame.Plane, to: b.frame.UpPlane, scale: [4.0], offset: [-20.0, -20.0])\n  .show(.stack(items: [a.view.face, .over(view: b.view.half, hits: .marked)]))\n"
        .to_owned();
    RunJob {
        job: 1,
        name: "w.bench".into(),
        text,
        step: 1,
        kind: job_kind::TEXT,
        files: vec![file("down/down.bench", &pad(unit)), file("up/up.bench", &up_pad(unit))],
        ..RunJob::default()
    }
}

fn attrs<'a>(patches: &'a [Patch], name: &str) -> Vec<&'a str> {
    patches
        .iter()
        .filter_map(|p| match p {
            Patch::Attr { name: n, value, .. } if n == name => Some(value.as_str()),
            _ => None,
        })
        .collect()
}

fn shown(unit: bool) -> Vec<Patch> {
    let mut s = SessionRun::new();
    s.take(&job(unit), None);
    s.show(0)
}

/// The node id of the element patched to the class `cls`.
fn made_with(patches: &[Patch], cls: &str) -> Option<u32> {
    patches.iter().find_map(|p| match p {
        Patch::Attr { id, name, value } if name == "class" && value == cls => Some(*id),
        _ => None,
    })
}

fn on<'a>(patches: &'a [Patch], id: u32, name: &str) -> Option<&'a str> {
    patches.iter().find_map(|p| match p {
        Patch::Attr { id: i, name: n, value } if *i == id && n == name => Some(value.as_str()),
        _ => None,
    })
}

#[test]
fn a_partial_layer_over_a_uniform_bottom_is_placed_by_fractions_of_the_fitted_drawing() {
    let shown = shown(true);
    // the pane says the drawing's proportions: the 20 by 20 mm frame is square
    let pane = made_with(&shown, "wb-bench-pane wb-stack").expect("the stack pane");
    assert_eq!(
        on(&shown, pane, "wb-fit"),
        Some("uniform"),
        "the pane is marked: {shown:?}"
    );
    assert_eq!(
        on(&shown, pane, "wb-aspect"),
        Some("1"),
        "the pane says the aspect: {shown:?}"
    );
    // the layer's box is the fractions of the bottom's extent, for the page to place inside the fitted drawing
    assert_eq!(attrs(&shown, "wb-fx"), vec!["0.25"], "{shown:?}");
    assert_eq!(attrs(&shown, "wb-fy"), vec!["0.25"], "{shown:?}");
    assert_eq!(attrs(&shown, "wb-fw"), vec!["0.25"], "{shown:?}");
    assert_eq!(attrs(&shown, "wb-fh"), vec!["0.25"], "{shown:?}");
    // and no style of its own: the page writes the placement
    let styles = attrs(&shown, "style");
    assert!(
        !styles.iter().any(|s| s.contains("left:") && s.contains("width:")),
        "the layer carries no percents of the pane: {styles:?}"
    );
}

#[test]
fn a_partial_layer_over_a_stretched_bottom_keeps_the_panes_percents() {
    let shown = shown(false);
    assert!(
        !attrs(&shown, "wb-fit").contains(&"uniform"),
        "the pane is not marked: {shown:?}"
    );
    assert!(attrs(&shown, "wb-fx").is_empty(), "no fractions to place: {shown:?}");
    let styles = attrs(&shown, "style");
    assert!(
        styles.iter().any(|s| s.contains("left:25") && s.contains("width:25")),
        "the layer is placed by the pane's percents: {styles:?}"
    );
}
