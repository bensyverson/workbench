//! The live views of a settled file (leaf p8UBsO), over the Lens Bench file the page plays
//! (`examples/lens-bench-live/lens.bench`): what it offers, what a view draws, and a Grip's drag
//! through the events the page forwards: previews through the run, one text edit at the release.

use wb_abi::schema::{event, mods};
use wb_abi::{Event, Patch};
use wb_core::live::{Commit, Live};

const LENS: &str = include_str!("../../../../examples/lens-bench-live/lens.bench");
const DEMO: &str = include_str!("../fixtures/demo.bench");

fn open() -> Live {
    Live::open("lens.bench", LENS).expect("opens").expect("has views")
}

/// The ids of the handles a view made: the nodes that listen for a press, in creation order.
fn handles(patches: &[Patch]) -> Vec<u32> {
    patches
        .iter()
        .filter_map(|p| match p {
            Patch::Listen { id, event: e } if *e == event::POINTER_DOWN => Some(*id),
            _ => None,
        })
        .collect()
}

fn pointer(kind: u32, node: u32, at: [f32; 2]) -> Event {
    Event {
        node,
        target: node,
        kind,
        mods: 0,
        pointer: 1,
        x: at[0],
        y: at[1],
        box_w: 1000.0,
        box_h: 1000.0,
        value: String::new(),
        under: vec![],
    }
}

/// `text` with the commit applied, as the editor core applies it.
fn apply(text: &str, c: &Commit) -> String {
    let units: Vec<u16> = text.encode_utf16().collect();
    let mut out = units[..c.start as usize].to_vec();
    out.extend_from_slice(&c.text);
    out.extend_from_slice(&units[(c.start + c.del) as usize..]);
    String::from_utf16(&out).expect("text")
}

fn changed_lines(a: &str, b: &str) -> Vec<(usize, String)> {
    a.lines()
        .zip(b.lines())
        .enumerate()
        .filter(|(_, (x, y))| x != y)
        .map(|(i, (_, y))| (i, y.to_string()))
        .collect()
}

#[test]
fn a_file_whose_language_declares_views_offers_each_view_and_its_panel() {
    let live = open();
    let names: Vec<&str> = live.views().iter().map(|v| v.name.as_str()).collect();
    assert_eq!(names, ["crossSection", "spots", "prescription", "chartImage"]);
    assert_eq!(live.views()[0].label, "Cross-section");
}

#[test]
fn a_file_with_no_views_or_no_program_opens_nothing() {
    assert!(Live::open("demo.bench", DEMO).expect("opens").is_none());
    assert!(
        Live::open("a.bench", "bench 1\nfn n() -> int { return 1 }\n")
            .expect("opens")
            .is_none()
    );
}

#[test]
fn the_pages_own_codes_register_in_the_base_registry() {
    let mut registry = wb_base::Registry::new();
    registry.add_all(wb_core::live::CODES).expect("well formed and unique");
    assert!(registry.get(wb_core::live::OPEN_FAILED).is_some());
    // the session's codes share the page's WB letter: one registry, so a number given twice is refused
    registry
        .add_all(wb_core::session_run::CODES)
        .expect("the session's codes are unique among the page's");
    assert!(registry.get(wb_core::session_run::RESTARTED).is_some());
}

#[test]
fn a_file_that_does_not_check_is_refused_with_the_reason() {
    assert!(Live::open("a.bench", "bench 1\nfn n( {").is_err());
}

#[test]
fn the_chosen_view_is_drawn_with_a_handle_for_each_surface_and_gap() {
    let mut live = open();
    let patches = of_view(&live.show(0), 0);
    // three surfaces: a radius and a clear aperture each, and the two gaps between them
    assert_eq!(handles(&patches).len(), 3 + 3 + 2);
    let drawn = |tag: &str| {
        patches
            .iter()
            .filter(|p| matches!(p, Patch::Create { tag: t, .. } if t == tag))
            .count()
    };
    assert!(drawn("polyline") >= 3 + 9, "three surfaces and the traced rays");
    assert!(
        !patches
            .iter()
            .any(|p| matches!(p, Patch::Create { tag, .. } if tag == "select")),
        "no chooser: every view has a pane of its own"
    );
}

#[test]
fn the_other_view_is_the_spot_diagram_with_no_handles() {
    let mut live = open();
    let patches = of_view(&live.show(1), 1);
    assert!(handles(&patches).is_empty());
    let dots = patches
        .iter()
        .filter(|p| matches!(p, Patch::Create { tag, .. } if tag == "circle"))
        .count();
    assert!(dots >= 24, "a spot for each traced ray: {dots}");
}

#[test]
fn each_field_points_spot_is_drawn_large_enough_to_see_its_shape() {
    // A spot is microns across while the field points land millimeters apart: drawn on one
    // shared millimeter scale, each field's rays collapse onto one dot.
    let mut live = open();
    let patches = of_view(&live.show(1), 1);
    // A dot is drawn at its point (`at:`) in a layer placed by percent of the view: layer > g > circle.
    let attr = |id: u32, name: &str| {
        patches.iter().find_map(|p| match p {
            Patch::Attr { id: i, name: n, value } if *i == id && n == name => Some(value.clone()),
            _ => None,
        })
    };
    let parent = |id: u32| {
        patches.iter().find_map(|p| match p {
            Patch::Create { id: i, parent, .. } if *i == id => Some(*parent),
            _ => None,
        })
    };
    let pct = |id: u32, name: &str| attr(id, name)?.strip_suffix('%')?.parse::<f64>().ok();
    let mut fields: std::collections::BTreeMap<String, Vec<(f64, f64)>> = Default::default();
    for p in &patches {
        let Patch::Create { id, tag, .. } = p else { continue };
        if tag != "circle" {
            continue;
        }
        let layer = parent(parent(*id).expect("held")).expect("placed");
        let at = (pct(layer, "x").expect("x%"), pct(layer, "y").expect("y%"));
        fields.entry(attr(*id, "fill").expect("filled")).or_default().push(at);
    }
    assert_eq!(fields.len(), 3, "one color per field point: {:?}", fields.keys());
    for (fill, dots) in &fields {
        let span = |f: fn(&(f64, f64)) -> f64| {
            let v: Vec<f64> = dots.iter().map(f).collect();
            v.iter().cloned().fold(f64::MIN, f64::max) - v.iter().cloned().fold(f64::MAX, f64::min)
        };
        let widest = span(|d| d.0).max(span(|d| d.1));
        assert!(widest >= 5.0, "field {fill}'s spot spans {widest:.2}% of the view");
    }
}

/// The chooser's id: the one node the section listens for a change on.
/// The patches of view `i`: the ones that make or change a node in its id range (every view is drawn at once).
pub fn of_view(patches: &[Patch], i: usize) -> Vec<Patch> {
    let lo =
        wb_abi::schema::VIEW_NODE_BASE + (wb_core::live::FIRST_VIEW_SLOT + i as u32) * wb_abi::schema::VIEW_NODE_SPAN;
    let mine = |id: u32| (lo..lo + wb_abi::schema::VIEW_NODE_SPAN).contains(&id);
    patches
        .iter()
        .filter(|p| match p {
            Patch::Create { id, .. }
            | Patch::Attr { id, .. }
            | Patch::Text { id, .. }
            | Patch::Listen { id, .. }
            | Patch::CreateBefore { id, .. }
            | Patch::TextNode { id, .. }
            | Patch::Prop { id, .. } => mine(*id),
            _ => false,
        })
        .cloned()
        .collect()
}

#[test]
fn every_view_is_drawn_at_once_each_in_the_pane_host_of_its_own_and_an_id_range_of_its_own() {
    let mut live = open();
    let shown = live.show(0);
    let n = live.views().len();
    assert_eq!(n, 4);
    for i in 0..n {
        let host = wb_core::page::view_host(i);
        assert!(
            shown.contains(&Patch::Clear { id: host }),
            "view {i}'s host is cleared first"
        );
        // a panel draws once the page has told it its size
        if live.views()[i].kind != bench_check::UiEntryKind::Panel {
            assert!(!of_view(&shown, i).is_empty(), "view {i} drew");
        }
        // its box is made in its host, and everything else of it hangs from that box
        let boxes = shown
            .iter()
            .filter(|p| matches!(p, Patch::Create { parent, .. } if *parent == host))
            .count();
        assert_eq!(boxes, 1, "one box in host {host}");
    }
}

#[test]
fn a_drag_in_one_view_redraws_the_others_that_show_what_it_changed() {
    let mut live = open();
    let shown = live.show(0);
    let handle = handles(&of_view(&shown, 0))[0];
    live.event(&pointer(event::POINTER_DOWN, handle, [400.0, 500.0]));
    live.event(&pointer(event::POINTER_MOVE, handle, [500.0, 500.0]));
    let tick = live.tick();
    // the spot diagram, drawn in its own pane, follows the surface being dragged in the cross-section's
    assert!(!of_view(&tick.patches, 0).is_empty(), "the dragged view redraws");
    assert!(!of_view(&tick.patches, 1).is_empty(), "the spots change with it");
}

#[test]
fn a_drag_previews_through_the_run_and_commits_one_literal() {
    let mut live = open();
    let handle = handles(&live.show(0))[0];
    let base = live.in_force();
    assert_eq!(
        live.event(&pointer(event::POINTER_DOWN, handle, [400.0, 500.0]))
            .patches
            .len(),
        0
    );
    let moved = live.event(&pointer(event::POINTER_MOVE, handle, [500.0, 500.0]));
    assert!(moved.wake, "a drag in flight asks for a frame");
    assert_eq!(live.in_force(), base, "nothing is in force before the frame");
    let tick = live.tick();
    assert!(!tick.patches.is_empty(), "the preview redraws the view");
    assert_ne!(live.in_force(), base, "the preview is in force");
    let up = live.event(&pointer(event::POINTER_UP, handle, [500.0, 500.0]));
    let commit = up.commit.expect("a release commits");
    let after = apply(&base, &commit);
    let lines = changed_lines(&base, &after);
    assert_eq!(lines.len(), 1, "one literal on one line: {lines:?}");
    assert!(lines[0].1.contains(".surface(radius:"), "{lines:?}");
    assert!(!lines[0].1.contains("61.5"), "{lines:?}");
    assert_eq!(
        after,
        live.in_force(),
        "what the editor will hold is what the run holds"
    );
    assert_eq!(commit.base_hash, wb_abi::text_hash(base.encode_utf16()));
    assert!(!up.wake);
}

#[test]
fn a_release_in_place_commits_nothing_and_a_cancel_puts_the_text_back() {
    let mut live = open();
    let handle = handles(&live.show(0))[0];
    let base = live.in_force();
    live.event(&pointer(event::POINTER_DOWN, handle, [400.0, 500.0]));
    assert!(
        live.event(&pointer(event::POINTER_UP, handle, [400.0, 500.0]))
            .commit
            .is_none()
    );
    live.event(&pointer(event::POINTER_DOWN, handle, [400.0, 500.0]));
    live.event(&pointer(event::POINTER_MOVE, handle, [600.0, 500.0]));
    live.tick();
    assert_ne!(live.in_force(), base);
    let c = live.event(&pointer(event::POINTER_CANCEL, handle, [600.0, 500.0]));
    assert!(c.commit.is_none());
    assert_eq!(live.in_force(), base, "the text it began on is back");
}

#[test]
fn a_cancel_of_a_node_the_view_no_longer_knows_still_cancels_by_its_pointer() {
    let mut live = open();
    let handle = handles(&live.show(0))[0];
    let base = live.in_force();
    live.event(&pointer(event::POINTER_DOWN, handle, [400.0, 500.0]));
    live.event(&pointer(event::POINTER_MOVE, handle, [600.0, 500.0]));
    live.tick();
    // the handle was removed under the pointer: the page's cancel names it, with no point
    let gone = Event {
        box_w: 0.0,
        box_h: 0.0,
        ..pointer(event::POINTER_CANCEL, 987_654_321, [0.0, 0.0])
    };
    let c = live.event(&gone);
    assert!(c.commit.is_none());
    assert_eq!(live.in_force(), base);
    assert!(!c.wake);
}

#[test]
fn another_pointers_events_do_not_touch_a_drag() {
    let mut live = open();
    let handle = handles(&live.show(0))[0];
    live.event(&pointer(event::POINTER_DOWN, handle, [400.0, 500.0]));
    let other = Event {
        pointer: 2,
        ..pointer(event::POINTER_UP, handle, [900.0, 500.0])
    };
    assert!(live.event(&other).commit.is_none());
    let moved = live.event(&pointer(event::POINTER_MOVE, handle, [500.0, 500.0]));
    assert!(moved.wake, "the first pointer still holds the drag");
}

#[test]
fn alt_is_read_from_the_modifiers() {
    let mut live = open();
    let handle = handles(&live.show(0))[0];
    let base = live.in_force();
    live.event(&pointer(event::POINTER_DOWN, handle, [400.0, 500.0]));
    let fine = Event {
        mods: mods::ALT,
        ..pointer(event::POINTER_MOVE, handle, [700.0, 500.0])
    };
    live.event(&fine);
    live.tick();
    let up = Event {
        mods: mods::ALT,
        ..pointer(event::POINTER_UP, handle, [700.0, 500.0])
    };
    let rough = apply(&base, &live.event(&up).commit.expect("commits"));
    let mut other = open();
    let h2 = handles(&other.show(0))[0];
    other.event(&pointer(event::POINTER_DOWN, h2, [400.0, 500.0]));
    other.event(&pointer(event::POINTER_MOVE, h2, [700.0, 500.0]));
    other.tick();
    let full = apply(
        &base,
        &other
            .event(&pointer(event::POINTER_UP, h2, [700.0, 500.0]))
            .commit
            .expect("commits"),
    );
    assert_ne!(rough, full, "alt makes the move finer");
}

#[test]
fn the_render_check_finds_a_text_with_no_place_in_a_framed_view() {
    // no error: the lens cross-section's close surface numbers are W019, a warning (`[land.overlap]`), at the smallest pane
    let errors = |l: &Live| l.findings().iter().filter(|d| d.code != "W019").count();
    assert_eq!(errors(&open()), 0, "{:?}", open().findings());
    let bad = LENS.replace("el(.text, .(at: vec2(x0, s.semi), dy: -6.0,", "el(.text, .(dy: -6.0,");
    assert_ne!(bad, LENS);
    let live = Live::open("lens.bench", &bad).expect("opens").expect("views");
    let codes: Vec<&str> = live.findings().iter().map(|d| d.code.as_str()).collect();
    assert!(codes.contains(&"W007"), "{codes:?}");
    let f = live.findings().iter().find(|d| d.code == "W007").expect("one");
    assert!((f.start as usize) < bad.len() && f.start < f.end);
}

#[test]
fn an_edit_the_run_refuses_leaves_a_drag_in_flight_and_its_preview_alone() {
    let mut live = open();
    let handle = handles(&live.show(0))[0];
    let base = live.in_force();
    live.event(&pointer(event::POINTER_DOWN, handle, [400.0, 500.0]));
    live.event(&pointer(event::POINTER_MOVE, handle, [600.0, 500.0]));
    live.tick();
    let previewed = live.in_force();
    assert_ne!(previewed, base);
    // it checks and offers the same views, but its `init` traps, so the run's rebuild refuses it
    let trapping = previewed.replacen(
        "    return traced(p)\n",
        "    let nothing: [f64] = []\n    let boom = nothing[3]\n    return traced(p)\n",
        1,
    );
    assert_ne!(trapping, previewed);
    let why = live.retext(&trapping).expect_err("the run refuses it");
    assert!(
        why.contains("N0"),
        "the run's own refusal, not a check of the views: {why}"
    );
    assert_eq!(
        live.in_force(),
        previewed,
        "nothing moved: the preview is still in force"
    );
    assert!(live.wants_frames(), "the drag is still in flight");
    let up = live.event(&pointer(event::POINTER_UP, handle, [600.0, 500.0]));
    assert!(up.commit.is_some(), "the drag still commits at its release");
}
