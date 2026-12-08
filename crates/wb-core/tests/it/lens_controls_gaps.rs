//! Three gaps of Controls on the workbench page that Lens Bench hit (leaf cpyrDm): a view's bound input or `set` over a
//! String or an enum place writes the text (VIEWS.md `[gesture.bind]`, `[gesture.set]`), a text edit keeps the Controls'
//! picks, and a choice Control draws one radio group with readable labels. Each is held over Lens Bench and over the
//! designed camera (`examples/workbench-page/camera`, with a few lines added to its lens package), which is no
//! founding example; the single Program's page has its own test of the same writes.

use super::lens_bench_fixture::{WORKBENCH, run_files};
use wb_abi::schema::event;
use wb_abi::{Event, Patch, RunFile};
use wb_core::live::{Commit, Live};
use wb_core::live_bench::LiveBench;
use wb_core::sources::sources_of;

const CAMERA: &str = include_str!("../../../../examples/workbench-page/camera/camera.bench");
const LENSBENCH: &str = include_str!("../../../../examples/workbench-page/camera/packages/lensbench/lensbench.bench");
const SCENE: &str = include_str!("../../../../examples/workbench-page/camera/packages/scene/scene.bench");

fn ev(kind: u32, node: u32, value: &str) -> Event {
    Event {
        node,
        target: node,
        kind,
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

fn apply(text: &str, c: &Commit) -> String {
    let units: Vec<u16> = text.encode_utf16().collect();
    let mut out = units[..c.start as usize].to_vec();
    out.extend_from_slice(&c.text);
    out.extend_from_slice(&units[(c.start + c.del) as usize..]);
    String::from_utf16(&out).expect("text")
}

fn texts(patches: &[Patch]) -> Vec<&str> {
    patches
        .iter()
        .filter_map(|p| match p {
            Patch::Text { text, .. } | Patch::TextNode { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

/// The element a text node sits in, for the first text node that holds `word`.
fn holder_of(patches: &[Patch], word: &str) -> u32 {
    patches
        .iter()
        .find_map(|p| match p {
            Patch::TextNode { parent, text, .. } if text.contains(word) => Some(*parent),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no text holds `{word}`: {:?}", texts(patches)))
}

fn attr_of(patches: &[Patch], id: u32, name: &str) -> Option<String> {
    patches.iter().find_map(|p| match p {
        Patch::Attr { id: i, name: n, value } if *i == id && n == name => Some(value.clone()),
        _ => None,
    })
}

fn prop_of(patches: &[Patch], id: u32, name: &str) -> Option<String> {
    patches.iter().find_map(|p| match p {
        Patch::Prop { id: i, name: n, value } if *i == id && n == name => Some(value.clone()),
        _ => None,
    })
}

/// The ids of the `input`s of `kind` (`text`, `radio`, ...), in creation order.
fn inputs(patches: &[Patch], kind: &str) -> Vec<u32> {
    patches
        .iter()
        .filter_map(|p| match p {
            Patch::Create { id, tag, .. }
                if tag == "input" && attr_of(patches, *id, "type").as_deref() == Some(kind) =>
            {
                Some(*id)
            }
            _ => None,
        })
        .collect()
}

fn created(patches: &[Patch], tag: &str) -> Vec<u32> {
    patches
        .iter()
        .filter_map(|p| match p {
            Patch::Create { id, tag: t, .. } if t == tag => Some(*id),
            _ => None,
        })
        .collect()
}

// ---- the designed camera, with a text, an enum and a choice added to its lens package ------------------------------------

/// The lens package with a `coat` text and a `finish` enum on each surface, a `mode` choice, and a view that binds them.
fn lens_package() -> String {
    let mut t = LENSBENCH.to_owned();
    let mut swap = |from: &str, to: &str| {
        assert!(t.contains(from), "the lens package moved: {from}");
        t = t.replacen(from, to, 1);
    };
    swap(
        "  index: f64 = 1,\n}",
        "  index: f64 = 1,\n  coat: String = \"none\",\n  finish: Finish = .thin,\n}\n\nexport enum Finish { thin, thick }\n\n\
         export enum Mode { fast, deepFocus }\n\nexport record ModePick { value: Mode = .fast }",
    );
    swap(
        "  slide: f64 = 0.0,\n}",
        "  slide: f64 = 0.0,\n  mode: Mode = .fast,\n}",
    );
    swap(
        "slide: [Slide last 1]) {",
        "slide: [Slide last 1], mode: [ModePick last 1]) {\n    for m in mode {\n      st.mode = m.value\n    }",
    );
    swap(
        "  /// Slide\n",
        "  /// Mode\n  /// How the lens focuses.\n  control mode = .choice(look: .tabs)\n\n  /// Coating\n  /// Surface 0's coating and finish.\n  \
         fn coating(st: State, p: LensBench, v: View) -> Node {\n    let m = if st.mode == .fast { \"fast\" } else { \"deep\" }\n    \
         return el(.div, .(), [\n      el(.input, .(kind: .text, on: bind(p.surface[0].coat)), []),\n      \
         el(.select, .(on: bind(p.surface[0].finish)), []),\n      \
         el(.input, .(kind: .number, min: -5000.0, max: 5000.0, on: bind(p.surface[0].radius)), []),\n      \
         el(.div, .(on: set(p.surface[0].coat, \"mc2\")), [text(\"pick mc2\")]),\n      \
         el(.div, .(on: set(p.surface[0].finish, .thick)), [text(\"pick thick\")]),\n      \
         el(.span, .(), [text(\"mode: {m}\")]),\n    ])\n  }\n\n  /// Slide\n",
    );
    swap(
        "use \"view\" { Node, View, Extent, el, text }",
        "use \"view\" { Node, View, Extent, el, text, bind, set }",
    );
    t
}

fn camera_text() -> String {
    let t = CAMERA.replace(
        ".surface(radius: 60, t: 6, index: 1.5)",
        ".surface(radius: 60, t: 6, index: 1.5, coat: \"ar\", finish: .thin)",
    );
    assert_ne!(t, CAMERA);
    let shown = t.replace(
        "(3, stage.view.floor),",
        "(3, stage.view.floor),\n    (2, design.view.coating),",
    );
    assert_ne!(shown, t);
    shown
}

fn camera_files() -> Vec<RunFile> {
    vec![
        RunFile {
            pkg: 0,
            path: "lensbench/lensbench.bench".into(),
            text: lens_package(),
        },
        RunFile {
            pkg: 1,
            path: "scene/scene.bench".into(),
            text: SCENE.into(),
        },
    ]
}

fn camera() -> LiveBench {
    LiveBench::open("camera.bench", &camera_text(), sources_of(&camera_files()))
        .expect("composes")
        .expect("holds a workbench")
}

fn lens_bench() -> LiveBench {
    LiveBench::open("lens-bench.bench", WORKBENCH, sources_of(&run_files()))
        .expect("composes")
        .expect("holds a workbench")
}

#[test]
fn the_camera_fixture_composes_and_draws_its_bound_inputs() {
    let mut b = camera();
    assert!(b.findings().is_empty(), "{:?}", b.findings());
    let shown = b.show();
    assert_eq!(inputs(&shown, "text").len(), 1, "the coat's input");
    assert_eq!(created(&shown, "select").len(), 1, "the finish's select");
}

// ---- bind and set over a String or an enum place, on the workbench page ----------------------------------------------

#[test]
fn a_bound_text_input_shows_the_string_and_writes_what_is_typed() {
    let mut b = camera();
    let shown = b.show();
    let input = inputs(&shown, "text")[0];
    assert_eq!(
        prop_of(&shown, input, "value").as_deref(),
        Some("ar"),
        "the literal the text holds"
    );
    b.event(&ev(event::INPUT, input, "hc"));
    assert!(b.take_commit().is_none(), "typing writes nothing");
    b.event(&ev(event::CHANGE_VALUE, input, "hc"));
    let c = b.take_commit().expect("the left value is one edit");
    let after = apply(&camera_text(), &c);
    assert!(after.contains("coat: \"hc\""), "{after}");
    assert!(after.contains("finish: .thin"), "nothing else moved");
}

#[test]
fn a_bound_select_lists_the_enums_members_shows_the_one_in_force_and_writes_the_pick() {
    let mut b = camera();
    let shown = b.show();
    let select = created(&shown, "select")[0];
    assert_eq!(prop_of(&shown, select, "value"), None, "the value rides on the options");
    let options: Vec<(u32, String)> = shown
        .iter()
        .filter_map(|p| match p {
            Patch::Create { id, tag, parent, .. } if tag == "option" && *parent == select => Some(*id),
            _ => None,
        })
        .map(|id| (id, attr_of(&shown, id, "value").unwrap_or_default()))
        .collect();
    assert_eq!(
        options.iter().map(|o| o.1.as_str()).collect::<Vec<_>>(),
        ["thin", "thick"],
        "one option per member"
    );
    assert_eq!(prop_of(&shown, options[0].0, "selected").as_deref(), Some("true"));
    b.event(&ev(event::CHANGE_VALUE, select, "thick"));
    let c = b.take_commit().expect("one edit");
    let after = apply(&camera_text(), &c);
    assert!(after.contains("finish: .thick"), "{after}");
}

#[test]
fn a_click_on_set_writes_its_string_or_member_into_the_text() {
    let mut b = camera();
    let shown = b.show();
    b.event(&ev(event::ACTIVATE, holder_of(&shown, "pick mc2"), ""));
    let after = apply(&camera_text(), &b.take_commit().expect("one edit"));
    assert!(after.contains("coat: \"mc2\""), "{after}");
    let mut b = camera();
    let shown = b.show();
    b.event(&ev(event::ACTIVATE, holder_of(&shown, "pick thick"), ""));
    let after = apply(&camera_text(), &b.take_commit().expect("one edit"));
    assert!(after.contains("finish: .thick"), "{after}");
}

// ---- Lens Bench's glass list --------------------------------------------------------------------------------------------

/// COMPLETE 4: each element's glass is chosen from the catalog's dropdown, which shows name, nd and vd; the text changes.
#[test]
fn a_glass_is_picked_from_the_catalog_list_in_the_prescription_and_the_text_changes() {
    let mut b = lens_bench();
    let shown = b.show();
    // the first surface's dropdown, and its SK16 option: a pick is the select's change, naming the option by its value
    let option = holder_of(&shown, "SK16  nd 1.6204  vd 60.3");
    let select = shown
        .iter()
        .find_map(|p| match p {
            Patch::Create { id, parent, .. } if *id == option => Some(*parent),
            _ => None,
        })
        .expect("the option's select");
    let value = attr_of(&shown, option, "value").expect("an option is valued by its place");
    let patches = b.event(&ev(event::CHANGE_VALUE, select, &value));
    let c = b.take_commit().expect("the pick is one edit");
    let after = apply(WORKBENCH, &c);
    assert!(
        after.contains(".surface(radius: 83.6, t: 10.75, semi: 44.5, glass: \"SK16\")"),
        "the first element's glass: {after}"
    );
    assert_eq!(
        prop_of(&patches, option, "selected").as_deref(),
        Some("true"),
        "the dropdown shows the new glass"
    );
    assert!(b.findings().is_empty(), "{:?}", b.findings());
}

// ---- the picks of Controls survive a text edit -----------------------------------------------------------------------------

/// The radios of the Controls form, by the `name` each carries.
fn radios(shown: &[Patch]) -> Vec<(u32, Option<String>)> {
    inputs(shown, "radio")
        .into_iter()
        .map(|id| (id, attr_of(shown, id, "name")))
        .collect()
}

#[test]
fn a_typed_edit_keeps_the_choice_controls_picks_of_lens_bench() {
    let mut b = lens_bench();
    let shown = b.show();
    let rs = radios(&shown);
    assert_eq!(
        rs.len(),
        11,
        "six formats, two sets of wavelengths and three fan field points"
    );
    let apsc = rs[2].0;
    let picked = b.event(&ev(event::CHANGE_VALUE, apsc, "true"));
    let diag = |ps: &[Patch]| {
        texts(ps)
            .into_iter()
            .find(|t| t.starts_with("image plane, sensor"))
            .map(str::to_owned)
    };
    let before = diag(&picked).expect("APS-C changes the sensor's diagonal");
    assert!(!before.contains("43.3"), "{before}");
    let box_ = shown
        .iter()
        .find_map(|p| match p {
            Patch::Attr { id, name, value } if name == "min" && value == "-5000" => Some(*id),
            _ => None,
        })
        .expect("a radius input");
    let after = b.event(&ev(event::CHANGE_VALUE, box_, "90"));
    assert!(b.take_commit().is_some());
    // the run keeps APS-C: its section is not drawn again at full frame
    assert!(
        diag(&after).is_none_or(|d| d.contains(before.trim_start_matches("image plane, sensor "))),
        "the sensor went back after the edit: {:?}",
        diag(&after)
    );
    assert!(
        !texts(&after).iter().any(|t| t.contains("sensor 43.3 mm diagonal")),
        "the pick was forgotten: {:?}",
        diag(&after)
    );
}

#[test]
fn a_typed_edit_keeps_the_choice_controls_picks_of_the_camera() {
    let mut b = camera();
    let shown = b.show();
    let rs = radios(&shown);
    assert_eq!(rs.len(), 2, "the mode's two members");
    b.event(&ev(event::CHANGE_VALUE, rs[1].0, "true"));
    let number = inputs(&shown, "number");
    let after = b.event(&ev(event::CHANGE_VALUE, number[0], "55"));
    assert!(b.take_commit().is_some());
    assert!(
        !texts(&after).contains(&"mode: fast"),
        "the run went back to the first mode: {:?}",
        texts(&after)
    );
}

// ---- a choice Control: one radio group, readable labels ---------------------------------------------------------------------

#[test]
fn each_choice_control_is_one_radio_group() {
    let shown = lens_bench().show();
    let rs = radios(&shown);
    let names: Vec<&str> = rs
        .iter()
        .map(|r| r.1.as_deref().expect("every radio has a name"))
        .collect();
    assert!(
        names[..6].iter().all(|n| *n == names[0]),
        "the formats share one group: {names:?}"
    );
    assert!(
        names[6..8].iter().all(|n| *n == names[6]),
        "the wavelengths share one: {names:?}"
    );
    assert!(
        names[8..].iter().all(|n| *n == names[8]),
        "the fan field points share one: {names:?}"
    );
    assert_ne!(names[0], names[6], "two Controls, two groups");
    assert_ne!(names[6], names[8], "three Controls, three groups");
    let cam = camera().show();
    let rs = radios(&cam);
    assert_eq!(rs.len(), 2);
    assert_eq!(rs[0].1, rs[1].1);
    assert!(rs[0].1.is_some());
}

#[test]
fn a_choice_controls_labels_are_readable_forms_of_its_members() {
    let shown = lens_bench().show();
    let words = texts(&shown);
    for label in ["Custom", "Full frame", "Micro four thirds", "One inch"] {
        assert!(words.contains(&label), "`{label}` in {words:?}");
    }
    assert!(
        !words.contains(&"microFourThirds"),
        "the raw member name shows: {words:?}"
    );
    let cam = camera().show();
    assert!(texts(&cam).contains(&"Deep focus"), "{:?}", texts(&cam));
    // the value a radio plays stays the member's own name
    let rs = radios(&cam);
    assert_eq!(rs.len(), 2);
}

// ---- the single Program's page ----------------------------------------------------------------------------------------------

const SINGLE: &str = r#"bench 1
use "view" { Node, View, el, text, bind, set }

record State { n: int }
pub enum Shape { cube, ring }
pub builder Dev { title: String = "a", shape: Shape = .cube }
pub language Dev {
  fn clock(p: Dev) -> Clock { return .demand }
  fn init(p: Dev) -> State { return State(n: 0) }
  fn step(st: inout State, p: Dev) {}
}
pub let dev = Dev().title("first").shape(.cube)

pub ui Dev {
  /// Fields
  /// A text, an enum and two clicks.
  fn fields(st: State, p: Dev, v: View) -> Node {
    return el(.div, .(), [
      el(.input, .(kind: .text, on: bind(p.title)), []),
      el(.select, .(on: bind(p.shape)), []),
      el(.div, .(on: set(p.title, "second")), [text("click title")]),
      el(.div, .(on: set(p.shape, .ring)), [text("click ring")]),
    ])
  }
}
"#;

fn single() -> (Live, Vec<Patch>) {
    let mut live = Live::open("dev.bench", SINGLE).expect("opens").expect("has views");
    let at = live.views().iter().position(|v| v.name == "fields").expect("the view");
    let shown = live.show(at);
    (live, shown)
}

#[test]
fn a_single_programs_bound_text_and_enum_write_and_show() {
    let (mut live, shown) = single();
    let input = inputs(&shown, "text")[0];
    assert_eq!(prop_of(&shown, input, "value").as_deref(), Some("first"));
    let r = live.event(&ev(event::CHANGE_VALUE, input, "again"));
    let after = apply(SINGLE, &r.commit.expect("one edit"));
    assert!(after.contains(".title(\"again\")"), "{after}");
    let (mut live, shown) = single();
    let select = created(&shown, "select")[0];
    let r = live.event(&ev(event::CHANGE_VALUE, select, "ring"));
    let after = apply(SINGLE, &r.commit.expect("one edit"));
    assert!(after.contains(".shape(.ring)"), "{after}");
}

#[test]
fn a_single_programs_set_writes_a_string_and_a_member() {
    let (mut live, shown) = single();
    let r = live.event(&ev(event::ACTIVATE, holder_of(&shown, "click title"), ""));
    assert!(apply(SINGLE, &r.commit.expect("one edit")).contains(".title(\"second\")"));
    let (mut live, shown) = single();
    let r = live.event(&ev(event::ACTIVATE, holder_of(&shown, "click ring"), ""));
    assert!(apply(SINGLE, &r.commit.expect("one edit")).contains(".shape(.ring)"));
}
