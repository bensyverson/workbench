//! The retired JS view module's drag.js's rules as the typed design keeps them (`[drag.record]`, `[drag.over]`,
//! `[drag.point]`, `[drag.skip]`): the record a drag makes, the targets that fit, the thing dragged
//! skipped and not what is around it, the point, and what a drag needs. Cases that were about reading
//! attribute text (`wb-drag="move" wb-value=...`) are the checker's now and are not here.

use super::fixture::{FRAME, all, checked, checked_from, shown, spec_of, with_over, with_text};
use bench_check::Checked;
use wb_ui::controls::Field;
use wb_ui::drag::{DragPhase, OverValue, framed_point, overs_for, target_under};
use wb_ui::node::Extent;

fn json(r: &wb_ui::controls::Record) -> String {
    r.json()
}

/// The over value the `n`th element with one holds, in a shown view.
fn over_at(c: &Checked, view: &wb_ui::view::View, text: &str) -> OverValue {
    let id = with_text(view, text);
    let g = view.node(id).unwrap().gestures.as_ref().unwrap();
    OverValue::read(c, g.over.as_ref().unwrap()).expect("an over")
}

#[test]
fn a_label_of_the_dragged_thing_is_skipped_with_it_though_the_frame_rule_lifts_it_out() {
    let c = checked();
    let view = shown(&c, "labels", Some(&FRAME));
    let (_, one) = spec_of(&c, &view, 0);
    let (_, two) = spec_of(&c, &view, 1);
    let todo = over_at(&c, &view, "one");
    let doing = over_at(&c, &view, "two");
    assert_eq!(
        overs_for(&c, &view, &one),
        vec![doing.clone()],
        "card 1's label is no target of card 1's drag"
    );
    assert_eq!(overs_for(&c, &view, &two), vec![todo]);
    assert_eq!(doing.field, Field::Member("doing".into()));
}

#[test]
fn the_record_is_the_literal_the_target_in_its_slot_the_point_and_the_phase() {
    let c = checked();
    let cards = shown(&c, "cards", None);
    let (_, card) = spec_of(&c, &cards, 0);
    let doing = OverValue::read(
        &c,
        cards
            .node(with_text(&cards, "doing"))
            .unwrap()
            .gestures
            .as_ref()
            .unwrap()
            .over
            .as_ref()
            .unwrap(),
    )
    .unwrap();
    assert_eq!(
        json(&card.record(Some(&doing), None, DragPhase::Preview)),
        r#"{"card":1,"column":"doing","stage":"preview"}"#,
        "fields in the type's order, the slot filled where the literal left none"
    );
    assert_eq!(
        json(&card.record(None, None, DragPhase::Cancel)),
        r#"{"card":1,"stage":"cancel"}"#,
        "no target: the slot stays none"
    );
    let roll = shown(&c, "roll", Some(&FRAME));
    let (_, slide) = spec_of(&c, &roll, 1);
    assert_eq!(
        json(&slide.record(None, Some([60.0, 20.0]), DragPhase::Commit)),
        r#"{"note":7,"to":[60,20],"phase":"commit"}"#
    );
    let (_, stamp) = spec_of(&c, &roll, 0);
    assert_eq!(
        json(&stamp.record(None, Some([1.0, 2.0]), DragPhase::Commit)),
        r#"{"note":9,"to":[1,2]}"#,
        "no phase field: no phase in the record"
    );
}

#[test]
fn a_point_is_where_the_pointer_is_or_the_start_moved_as_far_as_it_traveled_held_in_the_frame() {
    let extent = Extent {
        min: [0.0, 0.0],
        max: [100.0, 50.0],
        y_up: false,
        fit: Default::default(),
    };
    assert_eq!(framed_point(None, [10.0, 10.0], [30.0, 20.0], &extent), [30.0, 20.0]);
    assert_eq!(
        framed_point(Some([40.0, 25.0]), [10.0, 10.0], [30.0, 5.0], &extent),
        [60.0, 20.0]
    );
    assert_eq!(
        framed_point(Some([95.0, 5.0]), [10.0, 10.0], [30.0, 0.0], &extent),
        [100.0, 0.0]
    );
    assert_eq!(framed_point(None, [0.0, 0.0], [-3.0, 70.0], &extent), [0.0, 50.0]);
    let up = Extent { y_up: true, ..extent };
    assert_eq!(
        framed_point(None, [0.0, 0.0], [-3.0, 70.0], &up),
        [0.0, 50.0],
        "a held point is in frame units either way up"
    );
}

#[test]
fn a_target_fits_a_drag_when_the_record_has_one_optional_field_of_its_type() {
    let c = checked();
    let cards = shown(&c, "cards", None);
    let (_, shift) = spec_of(&c, &cards, 0);
    let (_, plain) = spec_of(&c, &cards, 3);
    let column = over_at(&c, &cards, "doing");
    let before = {
        let g = cards.node(spec_of(&c, &cards, 1).0).unwrap().gestures.as_ref().unwrap();
        OverValue::read(&c, g.over.as_ref().unwrap()).unwrap()
    };
    assert!(
        shift.fits(&column) && shift.fits(&before),
        "a column and a card to go before"
    );
    assert!(plain.fits(&column));
    assert!(!plain.fits(&before), "a target that does not fit is another drag's");
    let roll = shown(&c, "roll", Some(&FRAME));
    let (_, slide) = spec_of(&c, &roll, 1);
    assert!(!slide.fits(&column), "the point is no slot");
}

#[test]
fn a_drag_needs_a_target_when_its_record_has_a_slot_and_a_point_or_a_plain_field_never_needs_one() {
    let c = checked();
    let cards = shown(&c, "cards", None);
    assert!(spec_of(&c, &cards, 0).1.needs_target(), "column and before are slots");
    assert!(spec_of(&c, &cards, 3).1.needs_target());
    let roll = shown(&c, "roll", Some(&FRAME));
    assert!(
        !spec_of(&c, &roll, 1).1.needs_target(),
        "a point fills the record: it commits wherever it is let go"
    );
    let pinned = shown(&c, "pinned", None);
    assert!(
        !spec_of(&c, &pinned, 0).1.needs_target(),
        "a field with no `?` is the handle's own"
    );
}

#[test]
fn the_start_is_from_else_at_else_none() {
    let c = checked();
    let roll = shown(&c, "roll", Some(&FRAME));
    // an element with an `at` is lifted out of the geometry, so it comes after the shapes drawn in place
    assert_eq!(spec_of(&c, &roll, 1).1.start, Some([50.0, 40.0]), "at");
    assert_eq!(
        spec_of(&c, &roll, 0).1.start,
        Some([1.0, 2.0]),
        "from, which draws nothing"
    );
    assert_eq!(spec_of(&c, &roll, 2).1.start, Some([20.0, 30.0]), "from wins over at");
    let cards = shown(&c, "cards", None);
    assert_eq!(spec_of(&c, &cards, 0).1.start, None);
    let from_rect = all(roll.dom().unwrap())
        .into_iter()
        .find(|n| n.tag() == Some("rect"))
        .unwrap();
    assert!(
        !from_rect.attrs.contains_key("from"),
        "`from` is the kit's and draws nothing"
    );
}

#[test]
fn the_target_is_the_first_over_at_or_around_the_hits_top_first_skipping_the_dragged_thing_and_what_it_holds() {
    let c = checked();
    let view = shown(&c, "cards", None);
    let (one, shift) = spec_of(&c, &view, 0);
    let (two, _) = spec_of(&c, &view, 1);
    let (copy, _) = spec_of(&c, &view, 2);
    let (five, plain) = spec_of(&c, &view, 3);
    let label = with_text(&view, "one");
    let found = |hits: &[u32], spec: &wb_ui::drag::DragSpec| {
        target_under(&c, &view, hits, spec).map(|t| (t.node, t.over.field))
    };
    let todo_div = with_over(&c, &view, &Field::Member("todo".into()));
    // looked down through the dragged thing: its label and itself are skipped, the column it sits in is found
    assert_eq!(
        found(&[label, one, todo_div], &shift),
        Some((todo_div, Field::Member("todo".into())))
    );
    // the nearest, alone: the other card's `before` is not merged with its column
    assert_eq!(found(&[two, todo_div], &shift), Some((two, Field::Int(6))));
    // the same drag is the dragged thing, whatever its own target
    assert_eq!(
        found(&[copy, todo_div], &shift),
        Some((todo_div, Field::Member("todo".into())))
    );
    // a target that does not fit is passed over, for one around it
    assert_eq!(found(&[two], &plain), Some((todo_div, Field::Member("todo".into()))));
    let _ = five;
    // outside the view, and the host itself
    assert_eq!(found(&[9_999], &shift), None);
    assert_eq!(found(&[view.host()], &shift), None);
    assert_eq!(found(&[], &shift), None);
}

#[test]
fn a_drag_built_by_hand_with_no_record_is_refused_with_n012_never_trusted() {
    let c = checked();
    let view = shown(&c, "junk", None);
    let g = all(view.dom().unwrap())
        .into_iter()
        .find_map(|n| n.gestures.as_ref().and_then(|g| g.drag.as_ref()))
        .expect("a drag");
    let err = wb_ui::drag::DragSpec::read(&c, g, None).unwrap_err();
    assert_eq!(err.code, "N012");
    let check = wb_ui::check_drag::check_drags(&c, &view, &[], None);
    assert_eq!(
        check.findings.iter().map(|f| f.code).collect::<Vec<_>>(),
        ["W009"],
        "the check says so too"
    );
}

#[test]
fn a_pointer_events_ids_and_frame_point_come_from_the_event_the_page_forwarded() {
    use wb_abi::Event;
    use wb_abi::schema::event;
    use wb_ui::dragger::Pointer;
    let ev = |kind: u32, under: &[u32]| Event {
        node: 3,
        target: 4,
        kind,
        mods: 0,
        pointer: 1,
        x: 50.0,
        y: 25.0,
        box_w: 100.0,
        box_h: 50.0,
        value: String::new(),
        under: under.to_vec(),
    };
    let frame = Extent {
        min: [0.0, 0.0],
        max: [10.0, 10.0],
        y_up: false,
        fit: Default::default(),
    };
    let p = Pointer::of(&ev(event::POINTER_MOVE, &[9, 4, 2]), Some(&frame)).expect("a pointer event");
    assert_eq!(
        (p.px, p.frame, p.under),
        ([50.0, 25.0], Some([5.0, 5.0]), vec![9, 4, 2])
    );
    assert_eq!(
        Pointer::of(&ev(event::POINTER_MOVE, &[]), None).unwrap().frame,
        None,
        "no frame, no point"
    );
    assert!(
        Pointer::of(&ev(event::INPUT, &[9]), Some(&frame)).is_none(),
        "not a pointer event"
    );
}

#[test]
fn only_a_field_typed_as_a_point_is_the_drags_point_never_a_plain_vec2() {
    use bench_check::{DeclRef, FileId};
    use wb_ui::drag_schema::DragSchema;
    let ck = checked_from(
        "bench 1
frame F: 2
type Spot = point2 @ F
record Aim { card: int in 0...9, dir: vec2 = vec2(0.0, -1.0) }
record Mixed { at: point2 @ F = vec2(1.0, 1.0), dir: vec2 = vec2(0.0, -1.0) }
record Twin { a: point2 @ F = vec2(1.0, 1.0), b: point2 @ F = vec2(1.0, 1.0) }
record Named { at: Spot = vec2(1.0, 1.0) }
record Vect { v: vec2 @ F = vec2(1.0, 1.0) }
record St { n: int }
pub builder B { title: String }
pub language B {
  fn init(p: B) -> St { return St(n: 0) }
  fn step(st: inout St, p: B, a: [Aim max 2], m: [Mixed max 2], t: [Twin max 2], n: [Named max 2], v: [Vect max 2]) {}
}
",
    );
    let point_of = |name: &str| {
        let i = ck.files[0]
            .parsed
            .file
            .decls
            .iter()
            .position(|d| matches!(d, bench_syntax::ast::Decl::Record { head, .. } if head.name == name))
            .expect("declared");
        let d = DeclRef {
            file: FileId(0),
            index: i as u32,
        };
        DragSchema::of_decl(&ck, d)
            .expect("a record")
            .point()
            .map(str::to_owned)
    };
    assert_eq!(point_of("Aim"), None);
    assert_eq!(point_of("Mixed").as_deref(), Some("at"));
    assert_eq!(point_of("Twin"), None);
    assert_eq!(point_of("Named").as_deref(), Some("at"));
    assert_eq!(point_of("Vect"), None);
}

#[test]
fn an_alias_of_an_alias_of_a_point_is_still_the_point() {
    use bench_check::{DeclRef, FileId};
    use wb_ui::drag_schema::DragSchema;
    let ck = checked_from(
        "bench 1
frame F: 2
type Spot = point2 @ F
type Pt = Spot
record Chain { at: Pt = vec2(1.0, 1.0) }
record St { n: int }
pub builder B { title: String }
pub language B {
  fn init(p: B) -> St { return St(n: 0) }
  fn step(st: inout St, p: B, c: [Chain max 2]) {}
}
",
    );
    let i = ck.files[0]
        .parsed
        .file
        .decls
        .iter()
        .position(|d| matches!(d, bench_syntax::ast::Decl::Record { head, .. } if head.name == "Chain"))
        .unwrap();
    let d = DeclRef {
        file: FileId(0),
        index: i as u32,
    };
    let p = DragSchema::of_decl(&ck, d).unwrap().point().map(str::to_owned);
    assert_eq!(p.as_deref(), Some("at"));
}
