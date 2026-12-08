//! The workbench page's `.controls` pane as one designed form (leaf hXVyss): the params and the parts' Controls are rows of
//! one grid (label, control, value), every number shows its value in an editable field, a param is titled by its `///`
//! doc, a choice past three members is a menu, and a button carries its full name. Over Lens Bench, whose Controls cover
//! the kinds, and the camera (a workbench whose params have no docs).

use super::lens_bench_fixture::{WORKBENCH, run_files};
use std::collections::BTreeMap;
use wb_abi::schema::event;
use wb_abi::{Event, Patch};
use wb_core::live_bench::LiveBench;
use wb_core::sources::sources_of;

const CAMERA: &str = include_str!("../../../../examples/workbench-page/camera/camera.bench");
const CAM_LENS: &str = include_str!("../../../../examples/workbench-page/camera/packages/lensbench/lensbench.bench");
const CAM_SCENE: &str = include_str!("../../../../examples/workbench-page/camera/packages/scene/scene.bench");

/// The pane's DOM as the patches build it.
#[derive(Default)]
struct Dom {
    tag: BTreeMap<u32, String>,
    parent: BTreeMap<u32, u32>,
    kids: BTreeMap<u32, Vec<u32>>,
    attrs: BTreeMap<(u32, String), String>,
    text: BTreeMap<u32, String>,
}

impl Dom {
    fn of(patches: &[Patch]) -> Dom {
        let mut d = Dom::default();
        for p in patches {
            match p {
                Patch::Create { id, parent, tag, .. } | Patch::CreateBefore { id, parent, tag, .. } => {
                    d.tag.insert(*id, tag.clone());
                    d.parent.insert(*id, *parent);
                    d.kids.entry(*parent).or_default().push(*id);
                }
                Patch::Attr { id, name, value } | Patch::Prop { id, name, value } => {
                    d.attrs.insert((*id, name.clone()), value.clone());
                }
                Patch::Text { id, text } => {
                    d.text.insert(*id, text.clone());
                }
                Patch::TextNode { parent, text, .. } => {
                    d.text.entry(*parent).or_default().push_str(text);
                }
                _ => {}
            }
        }
        d
    }

    fn attr(&self, id: u32, name: &str) -> Option<&str> {
        self.attrs.get(&(id, name.to_owned())).map(String::as_str)
    }

    fn has_class(&self, id: u32, class: &str) -> bool {
        self.attr(id, "class").is_some_and(|c| c.split(' ').any(|w| w == class))
    }

    fn with_class(&self, class: &str) -> Vec<u32> {
        self.tag.keys().copied().filter(|i| self.has_class(*i, class)).collect()
    }

    fn inputs(&self, under: u32, ty: &str) -> Vec<u32> {
        let mut out = Vec::new();
        self.walk(under, &mut |i| {
            if self.tag.get(&i).map(String::as_str) == Some("input") && self.attr(i, "type") == Some(ty) {
                out.push(i);
            }
        });
        out
    }

    fn walk(&self, at: u32, f: &mut dyn FnMut(u32)) {
        f(at);
        for k in self.kids.get(&at).into_iter().flatten() {
            self.walk(*k, f);
        }
    }

    /// The nearest ancestor with `class`.
    fn up(&self, mut at: u32, class: &str) -> Option<u32> {
        while let Some(p) = self.parent.get(&at) {
            if self.has_class(*p, class) {
                return Some(*p);
            }
            at = *p;
        }
        None
    }

    /// The row labeled `label`.
    fn row(&self, label: &str) -> u32 {
        let l = self
            .with_class("wb-label")
            .into_iter()
            .find(|i| self.text.get(i).map(String::as_str) == Some(label))
            .unwrap_or_else(|| panic!("no row labeled `{label}`: {:?}", self.labels()));
        self.parent[&l]
    }

    fn labels(&self) -> Vec<String> {
        self.with_class("wb-label")
            .iter()
            .map(|i| self.text.get(i).cloned().unwrap_or_default())
            .collect()
    }
}

fn lens_bench() -> LiveBench {
    LiveBench::open("lens-bench.bench", WORKBENCH, sources_of(&run_files()))
        .expect("composes")
        .expect("holds a workbench")
}

fn camera() -> LiveBench {
    let files = vec![
        wb_abi::RunFile {
            pkg: 0,
            path: "lensbench/lensbench.bench".into(),
            text: CAM_LENS.into(),
        },
        wb_abi::RunFile {
            pkg: 1,
            path: "scene/scene.bench".into(),
            text: CAM_SCENE.into(),
        },
    ];
    LiveBench::open("camera.bench", CAMERA, sources_of(&files))
        .expect("composes")
        .expect("holds a workbench")
}

fn change(node: u32, value: &str) -> Event {
    Event {
        node,
        target: node,
        kind: event::CHANGE_VALUE,
        mods: 0,
        pointer: 0,
        x: 0.0,
        y: 0.0,
        box_w: 0.0,
        box_h: 0.0,
        value: value.into(),
        under: vec![],
    }
}

/// The patches of the pane that shows the form (the first pane showing a slider).
fn pane(lb: &mut LiveBench) -> Vec<Patch> {
    lb.show()
}

#[test]
fn the_params_and_the_controls_are_rows_of_one_grid() {
    let mut lb = lens_bench();
    let d = Dom::of(&pane(&mut lb));
    // the Controls' own `wb-form` sits in `wb-part-controls`, which the stylesheet makes `display: contents`
    let grids: Vec<u32> = d
        .with_class("wb-form")
        .into_iter()
        .filter(|g| d.up(*g, "wb-part-controls").is_none() && !d.has_class(d.parent[g], "wb-part-controls"))
        .collect();
    assert_eq!(grids.len(), 1, "one grid: {grids:?}");
    // a param's slider and a Control's slider sit under the same grid
    for label in ["Sensor diagonal", "Image plane", "MTF range"] {
        let row = d.row(label);
        assert!(d.has_class(row, "wb-row"), "{label}");
        let ranges = d.inputs(row, "range");
        assert_eq!(ranges.len(), 1, "{label}");
        let mut at = row;
        let mut under_grid = false;
        while let Some(p) = d.parent.get(&at) {
            under_grid |= *p == grids[0];
            at = *p;
        }
        assert!(under_grid, "`{label}` is under the grid");
    }
}

#[test]
fn every_slider_has_its_value_in_an_editable_field_with_its_range() {
    let mut lb = lens_bench();
    let d = Dom::of(&pane(&mut lb));
    let rows = d.with_class("wb-row");
    let mut seen = 0;
    for row in rows {
        for range in d.inputs(row, "range") {
            let fields = d.inputs(row, "number");
            assert_eq!(fields.len(), 1, "one field for the slider of {:?}", d.text.get(&row));
            let f = fields[0];
            assert!(d.up(f, "wb-val").is_some(), "the field is in the value column");
            // a log slider's travel is not the range (`[param.curve]`: its own test), so only the field's range is held
            let log =
                d.text.values().any(|t| t == "Object distance") && d.up(f, "wb-row") == Some(d.row("Object distance"));
            for a in ["min", "max"] {
                if !log {
                    assert_eq!(d.attr(range, a), d.attr(f, a), "{a}");
                }
                assert!(d.attr(f, a).is_some());
            }
            if !log {
                assert_eq!(d.attr(range, "value"), d.attr(f, "value"), "both show the value");
            }
            seen += 1;
        }
    }
    // sensor, fnumber, objdist; Image plane, MTF range, Look
    assert_eq!(seen, 6);
}

#[test]
fn a_params_title_is_the_first_line_of_its_doc_and_the_rest_is_its_tooltip() {
    let mut lb = lens_bench();
    let d = Dom::of(&pane(&mut lb));
    let row = d.row("Sensor diagonal");
    let label = d.kids[&row][0];
    assert!(
        d.attr(label, "title").is_some_and(|t| t.contains("custom format")),
        "{:?}",
        d.attr(label, "title")
    );
    let d = Dom::of(&camera().show());
    // a param with no doc is its name, readable
    let labels = d.labels();
    assert!(
        labels.iter().any(|l| l == "Objdist") && labels.iter().all(|l| l != "objdist"),
        "{labels:?}"
    );
}

#[test]
fn a_choice_past_three_members_is_a_menu_unless_its_author_chose_a_look_and_a_button_has_its_full_name() {
    let mut lb = lens_bench();
    let d = Dom::of(&pane(&mut lb));
    // `Priorities` is written `.menu`; the formats, wavelengths and field points are written `.tabs`
    let row = d.row("Priorities");
    assert!(
        d.tag
            .iter()
            .any(|(i, t)| t == "select" && d.up(*i, "wb-row") == Some(row))
    );
    let row = d.row("Wavelengths");
    assert_eq!(d.inputs(row, "radio").len(), 2);
    // the button is the Control's title
    let row = d.row("Best focus");
    let button = d
        .tag
        .iter()
        .find(|(i, t)| *t == "button" && d.up(**i, "wb-row") == Some(row))
        .map(|(i, _)| *i)
        .expect("a button");
    assert_eq!(d.text.get(&button).map(String::as_str), Some("Best focus"));
}

#[test]
fn typing_a_value_in_a_params_field_commits_it_like_the_sliders_release() {
    let mut lb = lens_bench();
    let shown = pane(&mut lb);
    let d = Dom::of(&shown);
    let row = d.row("F-number");
    let field = d.inputs(row, "number")[0];
    let range = d.inputs(row, "range")[0];
    let patches = lb.event(&change(field, "5.6"));
    assert!(!patches.is_empty(), "the run answers");
    let after = Dom::of(&patches);
    assert_eq!(
        after.attr(range, "value"),
        Some("5.6"),
        "the slider follows the field: {patches:?}"
    );
    // a value past the range is held to it, as the slider's own is
    let patches = lb.event(&change(field, "99"));
    let after = Dom::of(&patches);
    assert_eq!(after.attr(range, "value"), Some("22"));
    assert_eq!(after.attr(field, "value"), Some("22"));
}

#[test]
fn a_long_number_shows_sensibly() {
    let mut lb = lens_bench();
    let d = Dom::of(&pane(&mut lb));
    let row = d.row("Object distance");
    let field = d.inputs(row, "number")[0];
    assert_eq!(d.attr(field, "value"), Some("1000000"));
}

/// The text of the unit beside the value field of the row labeled `label`.
fn unit_of(d: &Dom, label: &str) -> String {
    let row = d.row(label);
    let unit = d
        .with_class("wb-unit")
        .into_iter()
        .find(|u| d.up(*u, "wb-row") == Some(row))
        .unwrap_or_else(|| panic!("no unit slot in `{label}`"));
    d.text.get(&unit).cloned().unwrap_or_default()
}

#[test]
fn a_unit_a_param_or_a_number_control_declares_follows_its_value_field() {
    let mut lb = lens_bench();
    let d = Dom::of(&pane(&mut lb));
    assert_eq!(unit_of(&d, "Sensor diagonal"), "mm");
    assert_eq!(unit_of(&d, "Object distance"), "mm");
    assert_eq!(unit_of(&d, "Image plane"), "mm");
    assert_eq!(unit_of(&d, "MTF range"), "lp/mm");
    // a row with no unit keeps the slot, so every value column is as wide
    assert_eq!(unit_of(&d, "F-number"), "");
    // the unit sits in the value column, after the field
    let row = d.row("Sensor diagonal");
    let unit = d
        .with_class("wb-unit")
        .into_iter()
        .find(|u| d.up(*u, "wb-row") == Some(row))
        .unwrap();
    assert!(d.up(unit, "wb-val").is_some());
}

#[test]
fn a_sensor_format_is_a_menu() {
    let mut lb = lens_bench();
    let d = Dom::of(&pane(&mut lb));
    let row = d.row("Sensor format");
    assert!(
        d.tag
            .iter()
            .any(|(i, t)| t == "select" && d.up(*i, "wb-row") == Some(row))
    );
}

#[test]
fn a_choices_label_function_names_its_options_where_the_package_has_one() {
    let mut lb = lens_bench();
    let shown = pane(&mut lb);
    let words: Vec<&str> = shown
        .iter()
        .filter_map(|p| match p {
            Patch::TextNode { text, .. } | Patch::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    // radios (`bandsName`, `fieldName`) and a menu's options (`formatName`, `priorityName`)
    for want in [
        "d line",
        "F, d, C",
        "On axis",
        "0.7 of the field",
        "APS-C",
        "1 inch",
        "Spot, focal length, compactness",
    ] {
        assert!(words.contains(&want), "`{want}` in {words:?}");
    }
    // the value a menu plays is still the member's name
    let sel = shown
        .iter()
        .find_map(|p| match p {
            Patch::Create { id, tag, .. } if tag == "select" => Some(*id),
            _ => None,
        })
        .unwrap();
    let after = lb.event(&change(sel, "apsC"));
    assert!(!after.is_empty());
}

fn input(node: u32, value: &str) -> Event {
    Event {
        kind: event::INPUT,
        ..change(node, value)
    }
}

// `[param.curve]`: a slider whose range spans decades travels a log curve, and the value it writes reads as a number.
#[test]
fn a_log_params_slider_travels_the_curve_and_its_field_keeps_the_range() {
    let mut lb = lens_bench();
    let d = Dom::of(&pane(&mut lb));
    let row = d.row("Object distance");
    let (range, field) = (d.inputs(row, "range")[0], d.inputs(row, "number")[0]);
    // the slider's travel is 0 to 1000 along the curve; the field is in mm
    assert_eq!(d.attr(range, "min"), Some("0"));
    assert_eq!(d.attr(range, "max"), Some("1000"));
    assert_eq!(d.attr(range, "value"), Some("1000"), "infinity is the far end");
    assert_eq!(d.attr(field, "min"), Some("150"));
    assert_eq!(d.attr(field, "max"), Some("1000000"));
    // one end is the close focus; a quarter of the way is a distance of the lens's own order, not 250 000
    let after = Dom::of(&lb.event(&input(range, "0")));
    assert_eq!(after.attr(field, "value"), Some("150"));
    let after = Dom::of(&lb.event(&input(range, "250")));
    let shown = after.attr(field, "value").unwrap().to_owned();
    let v: f64 = shown.parse().unwrap();
    assert!((v - 1355.0).abs() < 1.0, "a quarter of the travel: {v}");
    // the value it settles on is a readable number: four significant digits
    let digits = shown.replace('.', "");
    assert!(digits.trim_end_matches('0').len() <= 4, "{shown}");
    let after = Dom::of(&lb.event(&change(range, "1000")));
    assert_eq!(after.attr(field, "value"), Some("1000000"));
    // a typed distance moves the slider along the curve
    let after = Dom::of(&lb.event(&change(field, "500")));
    assert_eq!(after.attr(field, "value"), Some("500"));
    let t: f64 = after.attr(range, "value").unwrap().parse().unwrap();
    assert!(
        (t - 1000.0 * (500.0f64 / 150.0).ln() / (1e6f64 / 150.0).ln()).abs() < 1.0,
        "{t}"
    );
}

#[test]
fn a_linear_params_slider_does_not_snap_a_value_to_a_grid_from_its_minimum() {
    let mut lb = lens_bench();
    let d = Dom::of(&pane(&mut lb));
    let row = d.row("Sensor diagonal");
    let (range, field) = (d.inputs(row, "range")[0], d.inputs(row, "number")[0]);
    assert_eq!(d.attr(range, "step"), Some("any"));
    assert_eq!(d.attr(range, "value"), Some("43.27"));
    // a drag lands on a float with noise; what it writes is a number of five digits of the range
    let after = Dom::of(&lb.event(&change(range, "59.97312345")));
    assert_eq!(after.attr(field, "value"), Some("59.97"));
    let after = Dom::of(&lb.event(&change(range, "43.27")));
    assert_eq!(after.attr(field, "value"), Some("43.27"));
}
