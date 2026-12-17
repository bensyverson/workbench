//! Lens Bench in Bench, in the page (leaf dzJcwU): `examples/lens-bench/`, a workbench file over the `lensbench` package (and the
//! scene). Each test names the items of `examples/gallery/lens-bench/COMPLETE.md` it holds. Readouts are compared with
//! the JS reference's optics (`examples/gallery/lens-bench/lensbench/optics/*.js`, by the formulas of its
//! `lensbench.runtime.js`), whose values were printed by node and are pasted here; the tolerance is 1e-6 (mm, degrees,
//! f-numbers and fractions alike): the first-order numbers are the same arithmetic, and the trace's sines and roots are
//! Bench's own, which agree with JavaScript's to the last few bits.

use super::lens_bench_fixture::{WORKBENCH, case, run_files};
use wb_abi::schema::event;
use wb_abi::{Event, Patch};
use wb_core::live::Commit;
use wb_core::live_bench::LiveBench;

// ---- the workbench plays ------------------------------------------------------------------------------------------

fn open_workbench(text: &str) -> LiveBench {
    LiveBench::open("lens-bench.bench", text, &run_files())
        .expect("composes")
        .expect("holds a workbench")
}

fn attr_values<'p>(patches: &'p [Patch], name: &str) -> Vec<&'p str> {
    patches
        .iter()
        .filter_map(|p| match p {
            Patch::Attr { name: n, value, .. } if n == name => Some(value.as_str()),
            _ => None,
        })
        .collect()
}

fn texts(patches: &[Patch]) -> String {
    patches
        .iter()
        .filter_map(|p| match p {
            Patch::Text { text, .. } | Patch::TextNode { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn created(patches: &[Patch], tag: &str) -> usize {
    patches
        .iter()
        .filter(|p| matches!(p, Patch::Create { tag: t, .. } | Patch::CreateBefore { tag: t, .. } if t == tag))
        .count()
}

#[test]
fn the_workbench_composes_and_shows_the_lens_views_and_the_scene() {
    let mut b = open_workbench(WORKBENCH);
    let views = b.views().to_vec();
    for v in [
        "design.view.crossSection",
        "design.view.prescription",
        "design.view.readouts",
        "design.view.catalog",
        "stage.view.picture",
        ".controls",
    ] {
        assert!(views.iter().any(|x| x == v), "{v} in {views:?}");
    }
    let shown = b.show();
    let words = texts(&shown);
    assert!(words.contains("EFL 99.91 mm"), "the section's headline: {words}");
    assert!(b.findings().is_empty(), "{:?}", b.findings());
}

#[test]
fn the_scene_shows_the_lens_focus_the_wire_delivered_at_the_instant_at_zero() {
    // [wb.instant-zero]: a composed run has an instant at 0 at which every part steps once, so the lens's camera reaches
    // the scene before anyone acts, `.clock(.none)` too (then it is the only instant until an input arrives). The lens
    // focuses at its object distance, 1000000 mm, which the scene reads as 1000 m: its own default is 1.5 m.
    let mut b = open_workbench(WORKBENCH);
    b.show();
    let stage = b.text_hook("stage").expect("the scene has a text hook");
    assert!(stage.contains("focus 1000.00 m"), "{stage}");
}

#[test]
fn each_pane_has_a_tab_title_beside_its_name() {
    let b = open_workbench(WORKBENCH);
    let titles = b.view_titles();
    let views = b.views();
    assert_eq!(titles.len(), views.len(), "one title per pane");
    let title = |name: &str| {
        let at = views
            .iter()
            .position(|v| v == name)
            .unwrap_or_else(|| panic!("{name} in {views:?}"));
        titles[at].as_str()
    };
    // the view's own `///` title
    assert_eq!(title("design.view.crossSection"), "Cross-section");
    assert_eq!(title("design.view.catalog"), "Catalog");
    assert_eq!(title("stage.view.picture"), "Picture");
    // a word of the page: its name made readable
    assert_eq!(title(".controls"), "Controls");
    // no title is a name an author would not write: no dot of the id, no part in the clear
    assert!(
        titles.iter().all(|t| !t.contains(".view.") && !t.starts_with('.')),
        "{titles:?}"
    );
}

/// COMPLETE 10: the cross-section shades each element (one polygon per glass), draws the stop at its opening with its
/// f-number, the image plane with the sensor, three field points' fans in their own colors, and a blocked ray dashed.
#[test]
fn the_cross_section_shades_elements_and_draws_the_stop_the_sensor_and_three_fans() {
    let mut b = open_workbench(WORKBENCH);
    let shown = b.show();
    // the double Gauss has six glass elements
    assert_eq!(created(&shown, "polygon"), 6, "one shaded shape per element");
    let fills = attr_values(&shown, "fill");
    let shades: Vec<&&str> = fills.iter().filter(|f| f.starts_with("rgba(")).collect();
    assert!(shades.len() >= 6, "elements shaded with an alpha by index: {fills:?}");
    let words = texts(&shown);
    assert!(words.contains("stop f/2.0"), "{words}");
    assert!(words.contains("image plane"), "{words}");
    assert!(words.contains("sensor 43.3 mm diagonal"), "{words}");
    // 3 field points by 7 rays, one wavelength, each a polyline in its field's ink (a view's inks are the light
    // theme's: accent, good and warn)
    let strokes = attr_values(&shown, "stroke");
    for ink in ["#005cc5", "#187a30", "#a86400"] {
        assert!(
            strokes.iter().filter(|s| **s == ink).count() >= 7,
            "{ink} in {strokes:?}"
        );
    }
    // the triplet loses light at the corner: a blocked ray is dashed
    let triplet = WORKBENCH.replace(
        &WORKBENCH[WORKBENCH.find("  .surface(radius: 83.6").expect("the first surface")
            ..WORKBENCH.find("\n\n// The scene").expect("the scene")],
        "  .surface(radius: 22.01, t: 3.259, semi: 9.5, glass: \"SK16\")\n  .surface(radius: -435.76, t: 6.008, semi: 9.5)\n  \
         .surface(radius: -22.213, t: 0.9742, semi: 7.0, glass: \"F2\")\n  .surface(radius: 20.292, t: 2.4, semi: 7.0)\n  \
         .surface(radius: 0, t: 2.352, semi: 6.5, stop: true)\n  .surface(radius: 79.684, t: 2.952, semi: 8.0, glass: \"SK16\")\n  \
         .surface(radius: -18.395, semi: 8.0)",
    );
    let mut b = open_workbench(&triplet);
    let shown = b.show();
    assert!(
        attr_values(&shown, "stroke-dasharray")
            .iter()
            .any(|d| d.starts_with('3')),
        "a vignetted ray is dashed"
    );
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
        value: value.to_owned(),
        under: vec![],
    }
}

/// The prescription's radius inputs, in creation order: the inputs whose `min` is the radius's, -5000.
fn radius_inputs(patches: &[Patch]) -> Vec<u32> {
    patches
        .iter()
        .filter_map(|p| match p {
            Patch::Attr { id, name, value } if name == "min" && value == "-5000" => Some(*id),
            _ => None,
        })
        .collect()
}

/// `text` with the commit applied, as the editor core applies it.
fn apply(text: &str, c: &Commit) -> String {
    let units: Vec<u16> = text.encode_utf16().collect();
    let mut out = units[..c.start as usize].to_vec();
    out.extend_from_slice(&c.text);
    out.extend_from_slice(&units[(c.start + c.del) as usize..]);
    String::from_utf16(&out).expect("text")
}

/// COMPLETE 4: a number typed into the prescription table is written into the text, as one edit, in the workbench's
/// page as in a Program's own.
#[test]
fn a_number_typed_in_the_prescription_table_is_written_into_the_workbench_text() {
    let mut b = open_workbench(WORKBENCH);
    let shown = b.show();
    let boxes = radius_inputs(&shown);
    assert_eq!(boxes.len(), 11, "a radius for each surface");
    b.event(&change(boxes[0], "90"));
    let commit = b.take_commits().pop().expect("the typed radius is one edit");
    let after = apply(WORKBENCH, &commit);
    assert!(
        after.contains(".surface(radius: 90.0, t: 10.75, semi: 44.5, glass: \"642480\")"),
        "{after}"
    );
}

/// The ids of the elements made with `tag`, in creation order.
fn made(patches: &[Patch], tag: &str) -> Vec<(u32, u32)> {
    patches
        .iter()
        .filter_map(|p| match p {
            Patch::Create { id, parent, tag: t, .. } | Patch::CreateBefore { id, parent, tag: t, .. } if t == tag => {
                Some((*id, *parent))
            }
            _ => None,
        })
        .collect()
}

/// The glass behind each surface is a dropdown (VIEWS.md `[gesture.options]`): air and every catalog glass with its nd
/// and vd, the glass in force selected; a pick writes the glass's name into the surface's `glass:` as one edit.
#[test]
fn the_glass_behind_a_surface_is_picked_from_a_dropdown_and_written_into_the_text() {
    let mut b = open_workbench(WORKBENCH);
    let shown = b.show();
    let options = made(&shown, "option");
    let options_of = |select: u32| -> Vec<u32> {
        options
            .iter()
            .filter(|(_, parent)| *parent == select)
            .map(|(id, _)| *id)
            .collect()
    };
    // the page's other selects (the Controls' menus) list fewer: a glass dropdown lists air and the catalog's 36
    let selects: Vec<u32> = made(&shown, "select")
        .into_iter()
        .map(|(id, _)| id)
        .filter(|s| options_of(*s).len() == 37)
        .collect();
    assert_eq!(selects.len(), 11, "a glass dropdown for each surface");
    assert_eq!(created(&shown, "details"), 0, "no disclosure list is left");
    let first = options_of(selects[0]);
    let words = texts(&shown);
    assert!(words.contains("air"), "{words}");
    assert!(
        words
            .lines()
            .any(|l| l.starts_with("BK7") && l.contains("nd 1.5168") && l.contains("vd 64.2")),
        "a glass shows its nd and vd: {words}"
    );
    // surface 1 names its glass by its six-digit code, and the option of that glass is the one selected
    let selected: Vec<u32> = shown
        .iter()
        .filter_map(|p| match p {
            Patch::Prop { id, name, value } if name == "selected" && value == "true" && first.contains(id) => Some(*id),
            _ => None,
        })
        .collect();
    assert_eq!(selected.len(), 1, "one glass is in force");
    assert_ne!(selected[0], first[0], "surface 1 is glass, not air");
    // the first option is air: picking it writes "air" into surface 1's `glass:`
    b.event(&change(selects[0], "0"));
    let commit = b.take_commits().pop().expect("the pick is one edit");
    let after = apply(WORKBENCH, &commit);
    assert!(
        after.contains(".surface(radius: 83.6, t: 10.75, semi: 44.5, glass: \"air\")"),
        "{after}"
    );
}

/// A surface that leaves `glass:` out (air by default) takes a pick too: the write inserts `glass: "<name>"` after its last
/// argument (`[path.literal]`), picking air again writes `glass: "air"`, and the editor's undo takes the argument out.
#[test]
fn a_glass_picked_on_a_surface_with_no_glass_inserts_the_argument_and_undo_takes_it_out() {
    let mut b = open_workbench(WORKBENCH);
    let shown = b.show();
    let options = made(&shown, "option");
    let selects: Vec<u32> = made(&shown, "select")
        .into_iter()
        .map(|(id, _)| id)
        .filter(|s| options.iter().filter(|(_, p)| p == s).count() == 37)
        .collect();
    // surface 2 is the air gap behind the first element; option 7 is BK7 (air, then the catalog by rising nd)
    b.event(&change(selects[1], "7"));
    let commit = b.take_commits().pop().expect("the pick is one edit");
    let after = apply(WORKBENCH, &commit);
    assert!(
        after.contains(".surface(radius: 321.0, t: 1.65, semi: 41.0, glass: \"BK7\")"),
        "{after}"
    );
    let mut editor = wb_core::model::Model::default();
    editor.set_text(WORKBENCH.to_owned());
    editor
        .edit(
            commit.start as usize,
            (commit.start + commit.del) as usize,
            &String::from_utf16(&commit.text).expect("text"),
            0.0,
        )
        .expect("the edit applies");
    assert_eq!(editor.text, after);
    editor.undo(1.0).expect("an undo step");
    assert_eq!(editor.text, WORKBENCH, "undo restores the text without the argument");
    // on the edited text, air picked again is written as a literal: the argument stays
    let mut b = open_workbench(&after);
    let shown = b.show();
    let options = made(&shown, "option");
    let selects: Vec<u32> = made(&shown, "select")
        .into_iter()
        .map(|(id, _)| id)
        .filter(|s| options.iter().filter(|(_, p)| p == s).count() == 37)
        .collect();
    b.event(&change(selects[1], "0"));
    let back = apply(&after, &b.take_commits().pop().expect("the pick is one edit"));
    assert!(
        back.contains(".surface(radius: 321.0, t: 1.65, semi: 41.0, glass: \"air\")"),
        "{back}"
    );
}

// ---- a design's problems reach the page ----------------------------------------------------------------------------

fn job_of(name: &str, text: &str) -> wb_abi::RunJob {
    wb_abi::RunJob {
        job: 1,
        name: name.into(),
        text: text.into(),
        step: 1,
        kind: wb_abi::schema::job_kind::TEXT,
        files: run_files(),
        ..wb_abi::RunJob::default()
    }
}

/// The run report's findings for a text: code, severity, and the text they underline.
fn reported(name: &str, text: &str) -> Vec<(String, u32, String)> {
    let mut s = wb_core::session_run::SessionRun::default();
    let a = s.take(&job_of(name, text), None);
    a.report
        .diags
        .iter()
        .map(|d| {
            (
                d.code.clone(),
                d.severity,
                text.get(d.start as usize..d.end as usize).unwrap_or("").to_owned(),
            )
        })
        .collect()
}

/// COMPLETE 22 in the page: a Program its language's `check` refuses says so in the page's findings, at the place,
/// alone and as a workbench's part; a design that builds with warnings shows them (COMPLETE 21).
#[test]
fn a_designs_check_problems_reach_the_pages_findings_at_their_place() {
    use wb_abi::schema::severity;
    let found = reported("nostop.bench", case("refusals/nostop.bench"));
    assert!(
        found.iter().any(|(c, s, _)| c == "noStop" && *s == severity::ERROR),
        "the refusal's problem: {found:?}"
    );
    let found = reported("curvedstop.bench", case("refusals/curvedstop.bench"));
    assert!(
        found
            .iter()
            .any(|(c, _, at)| c == "curvedStop" && at.contains("stop: true")),
        "at the surface: {found:?}"
    );
    let unstopped = WORKBENCH.replace(
        "  .surface(radius: 0, t: 9.45, semi: 20.5, stop: true)",
        "  .surface(radius: 0, t: 9.45, semi: 20.5)",
    );
    let found = reported("lens-bench.bench", &unstopped);
    assert!(
        found.iter().any(|(c, _, _)| c == "noStop"),
        "a workbench's part: {found:?}"
    );
    let unknown = WORKBENCH.replace("glass: \"623569\"", "glass: \"N-SK99\"");
    let found = reported("lens-bench.bench", &unknown);
    assert!(
        found
            .iter()
            .any(|(c, s, at)| c == "unknownGlass" && *s == severity::WARNING && at.contains("N-SK99")),
        "a warning, at its surface: {found:?}"
    );
}

/// A `label:` function that traps never drops its Control from the form: the options read as words, and the trap is a
/// finding of the workbench (leaf CMWhb8).
#[test]
fn a_trapping_label_function_keeps_the_control_and_is_a_finding() {
    let mut files = run_files();
    let setup = files
        .iter_mut()
        .find(|f| f.path.ends_with("setup.bench"))
        .expect("the setup module");
    let at = "pub fn formatName(f: Format) -> String {\n";
    assert!(setup.text().expect("a module").contains(at));
    setup.bytes = setup
        .text()
        .expect("a module")
        .replace(
            at,
            &format!("{at}  let xs: [int] = []\n  if xs[0] == 1 {{ return \"never\" }}\n"),
        )
        .into_bytes();
    let mut b = LiveBench::open("lens-bench.bench", WORKBENCH, &files)
        .expect("composes")
        .expect("holds a workbench");
    let shown = b.show();
    let words = texts(&shown);
    assert!(
        words.contains("Sensor format"),
        "the Control stays in the form: {words}"
    );
    assert!(words.contains("Full frame"), "its options read as words: {words}");
    let found: Vec<_> = b
        .findings()
        .iter()
        .filter(|d| d.code == wb_core::live::LABEL_TRAPPED)
        .collect();
    assert!(!found.is_empty(), "{:?}", b.findings());
    assert!(found[0].message.contains("formatName"), "{}", found[0].message);
}

/// A Grip's handle carries the axis it moves along, so the page can give it a cursor (leaf vZgdy2).
#[test]
fn the_sections_surface_handles_are_marked_with_their_axis() {
    let mut b = open_workbench(WORKBENCH);
    let shown = b.show();
    let marks = attr_values(&shown, "wb-grip");
    assert!(!marks.is_empty(), "the section has handles");
    assert!(
        marks.iter().all(|m| ["horizontal", "vertical", "free"].contains(m)),
        "{marks:?}"
    );
}
