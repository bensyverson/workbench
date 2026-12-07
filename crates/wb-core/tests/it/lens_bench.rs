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
use wb_core::sources::sources_of;

// ---- the workbench plays ------------------------------------------------------------------------------------------

fn open_workbench(text: &str) -> LiveBench {
    LiveBench::open("lens-bench.bench", text, sources_of(&run_files()))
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
        "stage.view.floor",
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
    assert_eq!(title("stage.view.floor"), "Floor");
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
    assert!(words.contains("image plane, sensor 43.3 mm diagonal"), "{words}");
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
    let commit = b.take_commit().expect("the typed radius is one edit");
    let after = apply(WORKBENCH, &commit);
    assert!(
        after.contains(".surface(radius: 90.0, t: 10.75, semi: 44.5, glass: \"642480\")"),
        "{after}"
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
