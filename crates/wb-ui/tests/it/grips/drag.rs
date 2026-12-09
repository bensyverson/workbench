//! A drag over a fixture Program (`[grip.drag]`, `[grip.disabled]`): it previews by rebuilds at most
//! once a frame, commits one text edit, and a cancel leaves the run as it was with a replay that
//! matches; a drag whose record changed under it is dropped; a Grip with no literal is disabled.

use super::rig::{BOX, Rig, TEXT, event, px};
use wb_abi::schema::grip_mark;
use wb_run::replay_source;
use wb_ui::events::Phase::{Cancel, Down, Move, Up};
use wb_ui::grip_desk::{GripDesk, Outcome, mark_disabled, mark_grips};
use wb_ui::grip_target::{GripAxis, GripMove, read_move};
use wb_ui::grips::{Basis, Flushed, GripDrag, Released};
use wb_ui::release::Rect;

/// The page's viewport in the pointer's space: far wider than the fixture's box.
const PAGE: Rect = Rect {
    left: -100.0,
    top: -100.0,
    right: BOX[0] + 500.0,
    bottom: BOX[1] + 500.0,
};

const R0: &str = "lens.surface[0].radius";

/// Presses the handle of `address` at the frame point `at`.
fn press(rig: &mut Rig, desk: &mut GripDesk, address: &str, at: [f64; 2]) -> (u32, Outcome) {
    let (node, mv) = rig.handle(address);
    let ext = Some(rig.extent);
    let out = desk.pointer(&mut rig.host(), &event(node, Down, px(at), false), Some(&mv), ext, None);
    (node, out)
}

fn go(rig: &mut Rig, desk: &mut GripDesk, node: u32, phase: wb_ui::events::Phase, at: [f64; 2], alt: bool) -> Outcome {
    let ext = Some(rig.extent);
    desk.pointer(&mut rig.host(), &event(node, phase, px(at), alt), None, ext, None)
}

/// Replays the run's log from the text it began on: nothing diverges.
fn replays(rig: &Rig) {
    let record = rig.run.record();
    let r = replay_source(&rig.source(), &record, Default::default()).expect("replays");
    assert!(r.diverged.is_none(), "{:?}", r.diverged);
    assert_eq!(r.run.edited(), rig.run.edited());
    assert_eq!(r.run.revision(), rig.run.revision());
}

#[test]
fn previews_by_rebuilds_at_most_once_a_frame_and_commits_one_edit() {
    let mut rig = Rig::new();
    let mut desk = GripDesk::new();
    let (node, out) = press(&mut rig, &mut desk, R0, [40.0, 0.0]);
    assert_eq!(out, Outcome::Pressed);
    for x in [42.0, 44.0, 45.0] {
        assert_eq!(go(&mut rig, &mut desk, node, Move, [x, 0.0], false), Outcome::Moved);
    }
    assert_eq!(rig.rebuild_inputs(), 0, "nothing is logged before the frame");
    assert_eq!(desk.flush(&mut rig.host()), Flushed::Previewed);
    assert_eq!(rig.rebuild_inputs(), 1, "three moves, one rebuild");
    assert!(
        rig.text().contains("radius: 45.0"),
        "the literal replaced in the text in force"
    );
    assert_eq!(
        desk.flush(&mut rig.host()),
        Flushed::Nothing,
        "an idle frame rebuilds nothing"
    );
    assert_eq!(rig.rebuild_inputs(), 1);

    go(&mut rig, &mut desk, node, Move, [47.0, 0.0], false);
    let Outcome::Released(Released::Committed {
        edits,
        to: Basis { text, .. },
        values,
    }) = go(&mut rig, &mut desk, node, Up, [47.0, 0.0], false)
    else {
        panic!("a release in the view commits")
    };
    assert_eq!((edits.len(), values), (1, vec![47.0]), "one text edit");
    assert_eq!(
        text,
        TEXT.replace("radius: 40.0", "radius: 47.0"),
        "only the literal changed"
    );
    assert_eq!(text, rig.text(), "the commit is in force at once");
    assert_eq!(rig.rebuild_inputs(), 2);
    assert!(!desk.is_dragging());
    replays(&rig);
}

#[test]
fn a_cancel_puts_the_text_back_through_the_log_and_the_replay_matches() {
    for how in ["a release off the page", "a lost pointer"] {
        let mut rig = Rig::new();
        let key = rig.run.build_key().cloned();
        let mut desk = GripDesk::new();
        let (node, _) = press(&mut rig, &mut desk, R0, [40.0, 0.0]);
        go(&mut rig, &mut desk, node, Move, [55.0, 0.0], false);
        assert_eq!(desk.flush(&mut rig.host()), Flushed::Previewed);
        assert_ne!(rig.text(), TEXT);
        let out = if how == "a lost pointer" {
            go(&mut rig, &mut desk, node, Cancel, [55.0, 0.0], false)
        } else {
            // up in the pixels past the page's right edge
            let ev = event(node, Up, [PAGE.right + 40.0, 200.0], false);
            let ext = Some(rig.extent);
            desk.pointer(&mut rig.host(), &ev, None, ext, Some(&PAGE))
        };
        assert_eq!(out, Outcome::Cancelled, "{how}");
        assert_eq!(rig.text(), TEXT, "{how}: the text the drag began on is in force");
        assert_eq!(
            rig.run.build_key().cloned(),
            key,
            "{how}: the run is on the build it was on"
        );
        assert_eq!(
            rig.rebuild_inputs(),
            2,
            "{how}: the preview and the way back are both in the log"
        );
        replays(&rig);
    }
}

#[test]
fn a_release_outside_the_view_but_inside_the_page_commits() {
    let mut rig = Rig::new();
    let mut desk = GripDesk::new();
    let (node, _) = press(&mut rig, &mut desk, R0, [40.0, 0.0]);
    go(&mut rig, &mut desk, node, Move, [55.0, 0.0], false);
    // up in the pixels past the box's right edge, still inside the page
    let ev = event(node, Up, [BOX[0] + 40.0, 200.0], false);
    let ext = Some(rig.extent);
    let out = desk.pointer(&mut rig.host(), &ev, None, ext, Some(&PAGE));
    assert!(matches!(out, Outcome::Released(Released::Committed { .. })), "{out:?}");
    assert!(!desk.is_dragging());
    replays(&rig);
}

#[test]
fn a_release_the_page_gave_no_viewport_for_commits_wherever_it_is() {
    let mut rig = Rig::new();
    let mut desk = GripDesk::new();
    let (node, _) = press(&mut rig, &mut desk, R0, [40.0, 0.0]);
    go(&mut rig, &mut desk, node, Move, [55.0, 0.0], false);
    let ev = event(node, Up, [BOX[0] + 4000.0, 200.0], false);
    let ext = Some(rig.extent);
    let out = desk.pointer(&mut rig.host(), &ev, None, ext, None);
    assert!(matches!(out, Outcome::Released(Released::Committed { .. })), "{out:?}");
}

#[test]
fn a_cancel_before_any_preview_logs_nothing() {
    let mut rig = Rig::new();
    let mut desk = GripDesk::new();
    let (node, _) = press(&mut rig, &mut desk, R0, [40.0, 0.0]);
    go(&mut rig, &mut desk, node, Move, [41.0, 0.0], false);
    assert_eq!(
        go(&mut rig, &mut desk, node, Cancel, [41.0, 0.0], false),
        Outcome::Cancelled
    );
    assert_eq!(rig.rebuild_inputs(), 0);
    assert_eq!(rig.text(), TEXT);
}

#[test]
fn a_press_and_release_in_place_commits_and_logs_nothing() {
    let mut rig = Rig::new();
    let mut desk = GripDesk::new();
    let (node, _) = press(&mut rig, &mut desk, R0, [40.0, 0.0]);
    assert_eq!(desk.flush(&mut rig.host()), Flushed::Nothing);
    assert_eq!(
        go(&mut rig, &mut desk, node, Up, [40.0, 0.0], false),
        Outcome::Released(Released::Nothing)
    );
    assert_eq!(rig.rebuild_inputs(), 0);
}

#[test]
fn a_drag_is_dropped_with_nothing_logged_when_the_record_in_force_changes_under_it() {
    let mut rig = Rig::new();
    let mut desk = GripDesk::new();
    let (node, _) = press(&mut rig, &mut desk, R0, [40.0, 0.0]);
    go(&mut rig, &mut desk, node, Move, [50.0, 0.0], false);
    assert_eq!(desk.flush(&mut rig.host()), Flushed::Previewed);
    // a new text lands (another edit's rebuild)
    let other = TEXT.replace("gap(1.5)", "gap(2.5)");
    rig.run.rebuild_now(&other).expect("builds");
    let logged = rig.rebuild_inputs();
    go(&mut rig, &mut desk, node, Move, [60.0, 0.0], false);
    assert_eq!(
        desk.flush(&mut rig.host()),
        Flushed::Nothing,
        "its address, range and start were the old record's"
    );
    assert!(!desk.is_dragging(), "the drag is gone");
    assert_eq!(go(&mut rig, &mut desk, node, Up, [60.0, 0.0], false), Outcome::Ignored);
    assert_eq!(rig.rebuild_inputs(), logged, "nothing was logged");
    assert_eq!(rig.text(), other, "and the new text stands");
}

#[test]
fn a_scrub_cancels_or_drops_the_drag_before_the_run_moves() {
    let mut rig = Rig::new();
    let mut desk = GripDesk::new();
    let (node, _) = press(&mut rig, &mut desk, R0, [40.0, 0.0]);
    go(&mut rig, &mut desk, node, Move, [50.0, 0.0], false);
    desk.flush(&mut rig.host());
    desk.cancel(&mut rig.host());
    assert_eq!(rig.text(), TEXT, "the preview is taken out through the log");
    assert!(!desk.is_dragging());
    let (node, _) = press(&mut rig, &mut desk, R0, [40.0, 0.0]);
    go(&mut rig, &mut desk, node, Move, [50.0, 0.0], false);
    desk.flush(&mut rig.host());
    let logged = rig.rebuild_inputs();
    desk.drop_drag();
    assert_eq!(rig.rebuild_inputs(), logged, "a drop logs nothing");
    assert!(!desk.is_dragging());
}

#[test]
fn a_target_with_no_literal_is_disabled_with_h011() {
    let mut rig = Rig::new();
    let mut desk = GripDesk::new();
    let (_, out) = press(&mut rig, &mut desk, "lens.surface[2].radius", [2.0, 0.0]);
    let Outcome::Disabled(r) = out else { panic!("{out:?}") };
    assert_eq!(r.code, "H011");
    assert!(!desk.is_dragging());
    assert_eq!(rig.rebuild_inputs(), 0);

    // the handle is drawn disabled: the page's style dims `wb-disabled`
    let mut dom = rig.view.dom().expect("shown").clone();
    let ck = rig.dom_ck;
    let mut host = rig.host();
    let found = mark_disabled(&mut dom, &mut |g| {
        GripDrag::disabled(&mut host, &read_move(ck, g).ok()?)
    });
    assert_eq!(found.len(), 1, "one handle in seven is disabled");
    assert_eq!(found[0].1.code, "H011");
    let mut marked = Vec::new();
    fn walk(n: &wb_ui::dom::DomNode, out: &mut Vec<u32>) {
        if n.attrs.contains_key("wb-disabled") {
            out.push(n.src);
        }
        n.kids.iter().for_each(|k| walk(k, out));
    }
    walk(&dom, &mut marked);
    assert_eq!(marked, vec![found[0].0]);
}

#[test]
fn y_runs_up_when_the_frame_says_so() {
    let mut rig = Rig::new();
    let mut desk = GripDesk::new();
    // the handle of `gap` has axis (0, 1): moving it up the screen 2 frame units adds 2
    let (node, _) = press(&mut rig, &mut desk, "lens.gap", [10.0, 80.0]);
    go(&mut rig, &mut desk, node, Move, [10.0, 82.0], false);
    let Outcome::Released(Released::Committed {
        to: Basis { text, .. }, ..
    }) = go(&mut rig, &mut desk, node, Up, [10.0, 82.0], false)
    else {
        panic!()
    };
    assert!(text.contains(".gap(3.5)"), "up is +y: {text}");
}

#[test]
fn the_value_is_held_to_the_target_s_range_stepped_and_alt_suspends_the_step() {
    let mut rig = Rig::new();
    let mut desk = GripDesk::new();
    // past the gap's range (0...5)
    let (node, _) = press(&mut rig, &mut desk, "lens.gap", [10.0, 80.0]);
    go(&mut rig, &mut desk, node, Move, [10.0, 100.0], false);
    let Outcome::Released(Released::Committed {
        to: Basis { text, .. }, ..
    }) = go(&mut rig, &mut desk, node, Up, [10.0, 100.0], false)
    else {
        panic!()
    };
    assert!(text.contains(".gap(5.0)"), "clamped to 0...5: {text}");

    // a step of 0.5, counted from the range's minimum
    let mut rig = Rig::new();
    let (node, _) = press(&mut rig, &mut desk, "lens.surface[1].radius", [60.0, 0.0]);
    go(&mut rig, &mut desk, node, Move, [63.3, 0.0], false);
    desk.flush(&mut rig.host());
    assert!(rig.text().contains("radius: 63.5"), "stepped: {}", rig.text());
    go(&mut rig, &mut desk, node, Move, [63.3, 0.0], true);
    desk.flush(&mut rig.host());
    assert!(
        rig.text().contains("radius: 63.3"),
        "Alt suspends the step: {}",
        rig.text()
    );
    desk.cancel(&mut rig.host());
}

#[test]
fn each_kind_writes_its_literals() {
    let mut rig = Rig::new();
    let mut desk = GripDesk::new();
    // translate: two targets, written as one edit of two literals
    let (node, _) = press(&mut rig, &mut desk, "lens.px", [20.0, 30.0]);
    go(&mut rig, &mut desk, node, Move, [25.0, 34.0], false);
    let Outcome::Released(Released::Committed {
        edits,
        to: Basis { text, .. },
        values,
    }) = go(&mut rig, &mut desk, node, Up, [25.0, 34.0], false)
    else {
        panic!()
    };
    assert_eq!((edits.len(), values), (2, vec![25.0, 34.0]));
    assert!(text.contains(".px(25.0).py(34.0)"), "{text}");
    assert_eq!(
        rig.rebuild_inputs(),
        1,
        "a release of a drag with one frame is one rebuild"
    );

    let mut rig = Rig::new();
    let (node, _) = press(&mut rig, &mut desk, "lens.angle", [50.0, 50.0]);
    go(&mut rig, &mut desk, node, Move, [0.0, 50.0], false);
    let Outcome::Released(Released::Committed {
        to: Basis { text, .. }, ..
    }) = go(&mut rig, &mut desk, node, Up, [0.0, 50.0], false)
    else {
        panic!()
    };
    assert!(
        text.contains(".angle(55.0)"),
        "an eighth turn on from 10 degrees: {text}"
    );

    let mut rig = Rig::new();
    let (node, _) = press(&mut rig, &mut desk, "lens.zoom", [20.0, 20.0]);
    go(&mut rig, &mut desk, node, Move, [40.0, 40.0], false);
    let Outcome::Released(Released::Committed {
        to: Basis { text, .. }, ..
    }) = go(&mut rig, &mut desk, node, Up, [40.0, 40.0], false)
    else {
        panic!()
    };
    assert!(text.contains(".zoom(2.0)"), "twice as far from the center: {text}");
}

#[test]
fn the_view_keeps_the_extent_it_was_pressed_in_until_the_release() {
    let mut rig = Rig::new();
    let mut desk = GripDesk::new();
    let grown = Some(wb_ui::node::Extent {
        min: [0.0, -100.0],
        max: [300.0, 100.0],
        y_up: true,
        fit: Default::default(),
    });
    assert_eq!(desk.extent(grown), grown);
    let (node, _) = press(&mut rig, &mut desk, R0, [40.0, 0.0]);
    assert_eq!(desk.extent(grown), Some(rig.extent), "pressed in this one");
    // the pointer is mapped in the held extent whatever the view is now fitted to
    let ev = event(node, Move, px([50.0, 0.0]), false);
    desk.pointer(&mut rig.host(), &ev, None, grown, None);
    desk.flush(&mut rig.host());
    assert!(rig.text().contains("radius: 50.0"), "{}", rig.text());
    go(&mut rig, &mut desk, node, Up, [50.0, 0.0], false);
    assert_eq!(desk.extent(grown), grown, "fitted again at the release");
}

#[test]
fn only_the_pointer_that_pressed_moves_the_drag() {
    let mut rig = Rig::new();
    let mut desk = GripDesk::new();
    let (node, _) = press(&mut rig, &mut desk, R0, [40.0, 0.0]);
    let mut other = event(node, Move, px([60.0, 0.0]), false);
    other.pointer = 2;
    let ext = Some(rig.extent);
    assert_eq!(desk.pointer(&mut rig.host(), &other, None, ext, None), Outcome::Ignored);
    assert_eq!(desk.flush(&mut rig.host()), Flushed::Nothing);
    // and a press by another pointer while one is held takes nothing
    let (_, mv) = rig.handle("lens.gap");
    let mut again = event(node, Down, px([10.0, 80.0]), false);
    again.pointer = 2;
    assert_eq!(
        desk.pointer(&mut rig.host(), &again, Some(&mv), ext, None),
        Outcome::Ignored
    );
}

/// A pointer's release can be lost (a handle removed under it takes its capture without a cancel the
/// page hears): a new press by the same pointer says the last was let go (view-hold.js), so it
/// must take hold, with the old drag taken back through the log, not be ignored for good.
#[test]
fn a_new_press_by_the_pointer_that_holds_a_drag_takes_it_over() {
    let mut rig = Rig::new();
    let mut desk = GripDesk::new();
    let (node, _) = press(&mut rig, &mut desk, R0, [40.0, 0.0]);
    go(&mut rig, &mut desk, node, Move, [70.0, 0.0], false);
    assert_eq!(desk.flush(&mut rig.host()), Flushed::Previewed);
    assert!(rig.text().contains("radius: 70.0"), "{}", rig.text());
    let (_, mv) = rig.handle("lens.gap");
    let again = event(node, Down, px([10.0, 80.0]), false);
    let ext = Some(rig.extent);
    assert_eq!(
        desk.pointer(&mut rig.host(), &again, Some(&mv), ext, None),
        Outcome::Pressed
    );
    assert!(
        !rig.text().contains("radius: 70.0"),
        "the old drag was taken back: {}",
        rig.text()
    );
    assert!(desk.is_dragging());
    // and the new drag is the one that ends
    go(&mut rig, &mut desk, node, Up, [10.0, 80.0], false);
    assert!(!desk.is_dragging());
}

/// The checker refuses an `int` place as a Grip's `Path<f64>` target (A007), so no drag reaches one
/// today; the seam still sends the Literal of the target's own type, which is shown here.
#[test]
fn an_int_place_is_whole_and_written_as_an_int() {
    use wb_ui::grips::GripHost;
    let mut rig = Rig::new();
    let mut host = rig.host();
    assert!(host.bounds(&Basis::of_text(TEXT), "lens.count").whole);
    assert!(!host.bounds(&Basis::of_text(TEXT), "lens.gap").whole);
    let e = host
        .write(&Basis::of_text(TEXT), "lens.count", 8.0, true)
        .expect("a literal");
    assert_eq!(e.edit.text, "8", "not 8.0");
    let e = host
        .write(&Basis::of_text(TEXT), "lens.gap", 2.0, false)
        .expect("a literal");
    assert_eq!(e.edit.text, "2.0");
}

#[test]
fn a_param_target_is_held_to_its_in_range() {
    // `.speed(param(2.0, in: 0...10))`: the range is the `in:` literal beside the value
    let mut rig = Rig::new();
    let mut desk = GripDesk::new();
    let (node, out) = press(&mut rig, &mut desk, "lens.speed.value", [5.0, 40.0]);
    assert_eq!(out, Outcome::Pressed);
    go(&mut rig, &mut desk, node, Move, [95.0, 40.0], false);
    assert_eq!(desk.flush(&mut rig.host()), Flushed::Previewed);
    assert!(
        rig.text().contains("param(10.0, in: 0...10)"),
        "the preview holds to 10: {}",
        rig.text()
    );
    let Outcome::Released(Released::Committed {
        to: Basis { text, .. },
        values,
        ..
    }) = go(&mut rig, &mut desk, node, Up, [95.0, 40.0], false)
    else {
        panic!()
    };
    assert_eq!(values, vec![10.0]);
    assert!(text.contains(".speed(param(10.0, in: 0...10))"), "{text}");

    let mut rig = Rig::new();
    let (node, _) = press(&mut rig, &mut desk, "lens.speed.value", [5.0, 40.0]);
    go(&mut rig, &mut desk, node, Move, [0.0, 40.0], false);
    let Outcome::Released(Released::Committed { values, .. }) = go(&mut rig, &mut desk, node, Up, [0.0, 40.0], false)
    else {
        panic!()
    };
    assert_eq!(values, vec![0.0], "and to 0 below");
}

#[test]
fn a_param_target_has_the_run_s_range_whatever_the_text_beside_it_says() {
    use wb_ui::grips::GripHost;
    let mut rig = Rig::new();
    let mut host = rig.host();
    let b = host.bounds(&Basis::of_text(TEXT), "lens.speed.value");
    assert_eq!((b.min, b.max, b.whole), (Some(0.0), Some(10.0), false));
    // a plain field keeps the checker's type range, with none of a param's
    let b = host.bounds(&Basis::of_text(TEXT), "lens.gap");
    assert_eq!((b.min, b.max), (Some(0.0), Some(5.0)));
}

/// The `wb-grip` mark of each handle of the fixture's view, by its first target.
fn marks(rig: &Rig) -> Vec<(String, Option<String>)> {
    let mut dom = rig.view.dom().expect("shown").clone();
    let ck = rig.dom_ck;
    mark_grips(&mut dom, &mut |g| read_move(ck, g).ok());
    fn walk(n: &wb_ui::dom::DomNode, ck: &bench_check::Checked, out: &mut Vec<(String, Option<String>)>) {
        if let Some(g) = n.gestures.as_ref().and_then(|g| g.on.as_ref())
            && let Ok(m) = read_move(ck, g)
        {
            out.push((m.targets[0].clone(), n.attrs.get(grip_mark::ATTR).cloned()));
        }
        n.kids.iter().for_each(|k| walk(k, ck, out));
    }
    let mut out = Vec::new();
    walk(&dom, ck, &mut out);
    out
}

#[test]
fn each_handle_is_marked_with_the_axis_its_move_has() {
    let rig = Rig::new();
    let found = marks(&rig);
    let of = |t: &str| {
        found
            .iter()
            .find(|(a, _)| a == t)
            .unwrap_or_else(|| panic!("{t}"))
            .1
            .as_deref()
    };
    assert_eq!(of("lens.surface[0].radius"), Some(grip_mark::HORIZONTAL), "axis (1, 0)");
    assert_eq!(of("lens.gap"), Some(grip_mark::VERTICAL), "axis (0, 1)");
    assert_eq!(of("lens.px"), Some(grip_mark::FREE), "a translate moves both ways");
    assert_eq!(of("lens.angle"), Some(grip_mark::FREE));
    assert_eq!(of("lens.zoom"), Some(grip_mark::FREE));
    assert_eq!(found.len(), 8, "every handle carries a mark: {found:?}");
    assert!(found.iter().all(|(_, m)| m.is_some()));
}

#[test]
fn a_rotated_axis_is_marked_with_the_nearer_one() {
    use wb_ui::grip_math::Kind;
    let at = |axis: [f64; 2]| GripMove {
        kind: Kind::Length { axis },
        targets: vec!["a".into()],
        step: None,
    };
    assert_eq!(at([1.0, 0.0]).axis(), GripAxis::Horizontal);
    assert_eq!(at([-3.0, 1.0]).axis(), GripAxis::Horizontal);
    assert_eq!(at([1.0, 2.0]).axis(), GripAxis::Vertical);
    assert_eq!(at([0.0, -1.0]).axis(), GripAxis::Vertical);
    assert_eq!(at([1.0, 1.0]).axis(), GripAxis::Horizontal, "a tie goes to horizontal");
    assert_eq!(
        at([0.0, 0.0]).axis(),
        GripAxis::Free,
        "no direction, no cursor to promise"
    );
}
