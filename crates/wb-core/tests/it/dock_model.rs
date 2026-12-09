//! The dock's layout model, by the behavior the retired JS page module's host's dock-model.js had: tiles and splits, move, split with, close,
//! toggle, resize with its floor, normalize, and serialize with its garbage fallback. Panes are opaque numbers.

use wb_core::chrome::dock_model::{Dir, Layout, MIN_FRACTION, Node, Side, Tile};

const KNOWN: [u32; 4] = [1, 2, 3, 4];

fn tile_node(id: u32, views: &[u32]) -> Node {
    Node::tile(id, views)
}

/// Two tiles side by side: tile 10 holds 1 and 2, tile 11 holds 3 and 4.
fn two() -> Layout {
    Layout::new(Node::split(
        20,
        Dir::Row,
        vec![tile_node(10, &[1, 2]), tile_node(11, &[3, 4])],
        &[0.5, 0.5],
    ))
}

fn views_of(l: &Layout, tile: u32) -> Vec<u32> {
    l.tiles()
        .iter()
        .find(|t| t.id == tile)
        .map(|t| t.views.clone())
        .unwrap_or_default()
}

fn tile(l: &Layout, tile: u32) -> Tile {
    (*l.tiles().iter().find(|t| t.id == tile).expect("a tile with that id")).clone()
}

fn sizes_of(l: &Layout) -> Vec<f64> {
    match &l.root {
        Some(Node::Split(s)) => s.sizes.clone(),
        other => panic!("not a split: {other:?}"),
    }
}

// ---- reading -----------------------------------------------------------------------------------

#[test]
fn tiles_come_in_reading_order_and_a_pane_finds_its_tile() {
    let l = two();
    assert_eq!(l.tiles().iter().map(|t| t.id).collect::<Vec<_>>(), vec![10, 11]);
    assert_eq!(l.open_views(), vec![1, 2, 3, 4]);
    assert_eq!(l.tile_of(3).map(|t| t.id), Some(11));
    assert!(l.tile_of(9).is_none());
}

#[test]
fn choices_list_every_known_pane_with_whether_it_is_open() {
    let l = two().close_view(2, &KNOWN);
    assert_eq!(
        l.choices(&[1, 2, 3, 4, 5]),
        vec![(1, true), (2, false), (3, true), (4, true), (5, false)]
    );
}

// ---- move --------------------------------------------------------------------------------------

#[test]
fn move_puts_a_pane_in_another_tile_at_an_index_and_makes_it_active() {
    let l = two().move_view(1, 11, Some(1), &KNOWN);
    assert_eq!(views_of(&l, 11), vec![3, 1, 4]);
    assert_eq!(tile(&l, 11).active, Some(1));
    assert_eq!(views_of(&l, 10), vec![2]);
    assert_eq!(
        tile(&l, 10).active,
        Some(2),
        "the source tile's active pane is repaired"
    );
}

#[test]
fn move_with_no_index_goes_last() {
    let l = two().move_view(1, 11, None, &KNOWN);
    assert_eq!(views_of(&l, 11), vec![3, 4, 1]);
}

#[test]
fn move_inside_a_tile_reorders_it_and_an_index_past_the_pane_counts_without_it() {
    let l = Layout::new(tile_node(10, &[1, 2, 3]));
    let k = [1, 2, 3];
    assert_eq!(views_of(&l.move_view(1, 10, Some(3), &k), 10), vec![2, 3, 1]);
    assert_eq!(views_of(&l.move_view(3, 10, Some(0), &k), 10), vec![3, 1, 2]);
    assert_eq!(views_of(&l.move_view(1, 10, Some(2), &k), 10), vec![2, 1, 3]);
    assert_eq!(views_of(&l.move_view(2, 10, None, &k), 10), vec![1, 3, 2]);
}

#[test]
fn moving_the_last_pane_out_of_a_tile_drops_the_tile_and_the_split_collapses() {
    let l = Layout::new(Node::split(
        20,
        Dir::Row,
        vec![tile_node(10, &[1]), tile_node(11, &[2])],
        &[0.5, 0.5],
    ));
    let l = l.move_view(1, 11, None, &[1, 2]);
    assert!(matches!(l.root, Some(Node::Tile(ref t)) if t.id == 11 && t.views == vec![2, 1]));
}

#[test]
fn move_opens_a_closed_pane_and_forgets_that_it_was_closed() {
    let l = two().close_view(3, &KNOWN);
    assert_eq!(l.closed, vec![3]);
    let l = l.move_view(3, 10, None, &KNOWN);
    assert_eq!(views_of(&l, 10), vec![1, 2, 3]);
    assert!(l.closed.is_empty());
}

#[test]
fn move_with_nothing_open_makes_the_pane_the_only_tile() {
    let l = Layout::new(tile_node(10, &[1])).close_view(1, &[1]);
    assert!(l.root.is_none(), "closing the last pane leaves no tile");
    let l = l.move_view(1, 99, None, &[1]);
    assert_eq!(l.open_views(), vec![1]);
    assert!(l.closed.is_empty());
}

#[test]
fn move_changes_nothing_for_an_unknown_pane_or_a_tile_that_is_not_there() {
    let l = two();
    assert_eq!(l.move_view(9, 10, None, &KNOWN), l);
    assert_eq!(l.move_view(1, 99, None, &KNOWN), l);
    assert_eq!(l.move_view(1, 20, None, &KNOWN), l, "a split is not a tile");
}

// ---- split with --------------------------------------------------------------------------------

#[test]
fn split_with_makes_a_tile_of_its_own_beside_the_target_on_each_side() {
    let one = Layout::new(tile_node(10, &[1, 2]));
    for (side, dir, first) in [
        (Side::Left, Dir::Row, true),
        (Side::Right, Dir::Row, false),
        (Side::Top, Dir::Col, true),
        (Side::Bottom, Dir::Col, false),
    ] {
        let l = one.split_with(2, 10, side, &[1, 2]);
        let Some(Node::Split(s)) = &l.root else {
            panic!("a split for {side:?}")
        };
        assert_eq!(s.dir, dir);
        assert_eq!(s.sizes, vec![0.5, 0.5], "half the room of the tile it splits");
        let ids = |n: &Node| match n {
            Node::Tile(t) => t.views.clone(),
            Node::Split(_) => panic!("a tile"),
        };
        let (a, b) = (ids(&s.kids[0]), ids(&s.kids[1]));
        if first {
            assert_eq!((a, b), (vec![2], vec![1]), "{side:?}");
        } else {
            assert_eq!((a, b), (vec![1], vec![2]), "{side:?}");
        }
    }
}

#[test]
fn split_with_the_only_pane_of_its_own_tile_does_not_move_it() {
    let l = Layout::new(tile_node(10, &[1]));
    assert_eq!(l.split_with(1, 10, Side::Left, &KNOWN), l);
}

#[test]
fn split_with_into_a_split_of_its_own_direction_merges_the_shares() {
    let l = two().split_with(1, 11, Side::Right, &KNOWN);
    let Some(Node::Split(s)) = &l.root else {
        panic!("a split")
    };
    assert_eq!(s.kids.len(), 3, "one flat row: {:?}", s.kids);
    let total: f64 = s.sizes.iter().sum();
    assert!((total - 1.0).abs() < 1e-9);
    assert!((s.sizes[0] - 0.5).abs() < 1e-9);
    assert!((s.sizes[1] - 0.25).abs() < 1e-9 && (s.sizes[2] - 0.25).abs() < 1e-9);
}

#[test]
fn split_with_across_the_other_direction_nests() {
    let l = two().split_with(1, 11, Side::Bottom, &KNOWN);
    let Some(Node::Split(s)) = &l.root else {
        panic!("a split")
    };
    assert_eq!(s.dir, Dir::Row);
    assert!(matches!(&s.kids[1], Node::Split(inner) if inner.dir == Dir::Col));
}

#[test]
fn split_with_changes_nothing_for_an_unknown_pane_or_tile() {
    let l = two();
    assert_eq!(l.split_with(9, 10, Side::Left, &KNOWN), l);
    assert_eq!(l.split_with(1, 99, Side::Left, &KNOWN), l);
}

// ---- close, toggle, activate -------------------------------------------------------------------

#[test]
fn close_removes_a_pane_remembers_it_and_repairs_the_active_one() {
    let l = two().close_view(1, &KNOWN);
    assert_eq!(views_of(&l, 10), vec![2]);
    assert_eq!(l.closed, vec![1]);
    assert_eq!(tile(&l, 10).active, Some(2));
    assert_eq!(l.close_view(1, &KNOWN), l, "a closed pane closes no more");
    assert_eq!(two().close_view(9, &KNOWN), two(), "an unknown pane changes nothing");
}

#[test]
fn closing_an_active_pane_activates_the_one_that_took_its_place() {
    let l = Layout::new(tile_node(10, &[1, 2, 3]))
        .activate(10, 2)
        .close_view(2, &KNOWN);
    assert_eq!(tile(&l, 10).active, Some(3));
    let l = Layout::new(tile_node(10, &[1, 2, 3]))
        .activate(10, 3)
        .close_view(3, &KNOWN);
    assert_eq!(tile(&l, 10).active, Some(2));
}

#[test]
fn toggle_closes_an_open_pane_and_opens_a_closed_one_in_the_chosen_tile() {
    let l = two().toggle_view(1, None, &KNOWN);
    assert_eq!(l.closed, vec![1]);
    let l = l.toggle_view(1, Some(11), &KNOWN);
    assert_eq!(views_of(&l, 11), vec![3, 4, 1]);
    assert!(l.closed.is_empty());
}

#[test]
fn toggle_with_no_tile_opens_in_the_first_tile_or_a_tile_of_its_own() {
    let l = two().close_view(3, &KNOWN).toggle_view(3, None, &KNOWN);
    assert_eq!(views_of(&l, 10), vec![1, 2, 3]);
    let empty = Layout::new(tile_node(10, &[1, 2]))
        .close_view(1, &[1, 2])
        .close_view(2, &[1, 2]);
    assert!(empty.root.is_none());
    let l = empty.toggle_view(2, None, &[1, 2]);
    assert_eq!(l.open_views(), vec![2]);
    assert_eq!(two().toggle_view(9, None, &KNOWN), two());
}

#[test]
fn activate_picks_a_tab_and_ignores_what_is_not_there() {
    let l = two().activate(10, 2);
    assert_eq!(tile(&l, 10).active, Some(2));
    assert_eq!(two().activate(10, 3), two(), "3 is not in tile 10");
    assert_eq!(two().activate(99, 1), two());
}

// ---- resize ------------------------------------------------------------------------------------

#[test]
fn resize_moves_the_gutter_and_the_next_kid_gives_or_takes_the_difference() {
    let l = two().resize(20, 0, 0.7);
    let s = sizes_of(&l);
    assert!((s[0] - 0.7).abs() < 1e-9 && (s[1] - 0.3).abs() < 1e-9, "{s:?}");
}

#[test]
fn resize_never_takes_a_kid_under_the_floor() {
    let s = sizes_of(&two().resize(20, 0, 0.0));
    assert!((s[0] - MIN_FRACTION).abs() < 1e-9, "{s:?}");
    let s = sizes_of(&two().resize(20, 0, 5.0));
    assert!((s[1] - MIN_FRACTION).abs() < 1e-9, "{s:?}");
    assert!((s[0] + s[1] - 1.0).abs() < 1e-9);
}

#[test]
fn resize_leaves_the_other_kids_alone_and_refuses_what_is_not_a_gutter() {
    let three = Layout::new(Node::split(
        20,
        Dir::Row,
        vec![tile_node(10, &[1]), tile_node(11, &[2]), tile_node(12, &[3])],
        &[0.2, 0.3, 0.5],
    ));
    let s = sizes_of(&three.resize(20, 1, 0.4));
    assert!(
        (s[0] - 0.2).abs() < 1e-9 && (s[1] - 0.4).abs() < 1e-9 && (s[2] - 0.4).abs() < 1e-9,
        "{s:?}"
    );
    assert_eq!(three.resize(20, 2, 0.4), three, "the last kid has no gutter after it");
    assert_eq!(three.resize(99, 0, 0.4), three);
    assert_eq!(three.resize(10, 0, 0.4), three, "a tile has no gutter");
    assert_eq!(three.resize(20, 0, f64::NAN), three);
}

// ---- normalize ---------------------------------------------------------------------------------

#[test]
fn normalize_drops_unknown_panes_duplicates_and_empty_tiles_and_collapses_one_kid_splits() {
    let raw = Layout::new(Node::split(
        20,
        Dir::Row,
        vec![tile_node(10, &[1, 9, 1]), tile_node(11, &[8])],
        &[0.5, 0.5],
    ));
    let l = raw.normalize(&KNOWN);
    // the split collapsed to the one tile left; panes 2, 3, 4 were never placed, so they join the first tile
    let Some(Node::Tile(t)) = &l.root else {
        panic!("a tile: {l:?}")
    };
    assert_eq!(t.views, vec![1, 2, 3, 4]);
}

#[test]
fn normalize_merges_a_kid_split_of_the_same_direction_and_makes_shares_sum_to_one() {
    let inner = Node::split(
        21,
        Dir::Row,
        vec![tile_node(11, &[2]), tile_node(12, &[3])],
        &[0.5, 0.5],
    );
    let raw = Layout::new(Node::split(20, Dir::Row, vec![tile_node(10, &[1]), inner], &[2.0, 2.0]));
    let l = raw.normalize(&KNOWN);
    let Some(Node::Split(s)) = &l.root else {
        panic!("a split")
    };
    assert_eq!(s.kids.len(), 3);
    assert!((s.sizes.iter().sum::<f64>() - 1.0).abs() < 1e-9);
    assert!((s.sizes[0] - 0.5).abs() < 1e-9 && (s.sizes[1] - 0.25).abs() < 1e-9);
}

#[test]
fn normalize_repairs_bad_shares_and_a_bad_active_pane() {
    let mut raw = two();
    if let Some(Node::Split(s)) = &mut raw.root {
        s.sizes = vec![-1.0, f64::NAN];
        if let Node::Tile(t) = &mut s.kids[0] {
            t.active = Some(99);
        }
    }
    let l = raw.normalize(&KNOWN);
    let s = sizes_of(&l);
    assert!((s[0] - 0.5).abs() < 1e-9 && (s[1] - 0.5).abs() < 1e-9, "{s:?}");
    assert_eq!(tile(&l, 10).active, Some(1));
}

#[test]
fn normalize_opens_a_pane_it_has_never_heard_of_in_the_first_tile_but_keeps_a_closed_one_closed() {
    let mut l = two().close_view(4, &KNOWN);
    l = l.normalize(&[1, 2, 3, 4, 5]);
    assert_eq!(views_of(&l, 10), vec![1, 2, 5], "5 is new; 4 stays closed");
    assert_eq!(l.closed, vec![4]);
    let l = Layout::default().normalize(&[1, 2]);
    assert_eq!(l.open_views(), vec![1, 2], "no layout at all: one tile of everything");
    assert!(Layout::default().normalize(&[]).root.is_none());
}

#[test]
fn normalize_makes_node_ids_unique_and_drops_closed_panes_that_are_unknown_or_open() {
    let raw = Layout {
        root: Some(Node::split(
            20,
            Dir::Row,
            vec![tile_node(20, &[1]), tile_node(20, &[2])],
            &[0.5, 0.5],
        )),
        closed: vec![1, 7, 3, 3],
    };
    let l = raw.normalize(&KNOWN);
    let mut ids: Vec<u32> = l.tiles().iter().map(|t| t.id).collect();
    if let Some(Node::Split(s)) = &l.root {
        ids.push(s.id);
    }
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), 3, "every node has an id of its own");
    assert_eq!(l.closed, vec![3], "1 is open, 7 is unknown, 3 once");
}

#[test]
fn a_pane_list_that_shrinks_drops_the_gone_pane_and_one_that_grows_opens_the_new_one() {
    let l = two();
    let shrunk = l.clone().normalize(&[1, 3]);
    assert_eq!(shrunk.open_views(), vec![1, 3]);
    let grown = shrunk.normalize(&[1, 2, 3]);
    assert_eq!(grown.open_views(), vec![1, 2, 3]);
}

// ---- serialize ---------------------------------------------------------------------------------

#[test]
fn serialize_and_deserialize_round_trip_a_layout_with_a_closed_pane() {
    let l = two().close_view(4, &KNOWN).activate(10, 2).resize(20, 0, 0.3);
    let text = l.serialize();
    assert_eq!(Layout::deserialize(text.as_bytes(), &KNOWN, &two()), l);
}

#[test]
fn deserialize_reads_only_the_panes_that_exist_now() {
    let text = two().serialize();
    let l = Layout::deserialize(text.as_bytes(), &[1, 3], &two());
    assert_eq!(l.open_views(), vec![1, 3]);
}

#[test]
fn garbage_falls_back_to_the_default() {
    let fallback = Layout::new(tile_node(7, &[1, 2, 3, 4]));
    for text in [
        "",
        "not json",
        "[]",
        "null",
        "{}",
        r#"{"v":2,"root":null,"closed":[]}"#,
        r#"{"v":1}"#,
        r#"{"v":1,"root":3,"closed":[]}"#,
        r#"{"v":1,"root":{"t":"tile","id":1,"views":[],"active":null},"closed":[]}"#,
        r#"{"v":1,"root":{"t":"tile","id":1,"views":[99],"active":99},"closed":[]}"#,
    ] {
        assert_eq!(
            Layout::deserialize(text.as_bytes(), &KNOWN, &fallback),
            fallback,
            "{text}"
        );
    }
    assert_eq!(
        Layout::deserialize(&[0xff, 0xfe], &KNOWN, &fallback),
        fallback,
        "not UTF-8"
    );
}

#[test]
fn a_stored_layout_nested_past_any_sane_depth_is_not_one_a_person_drew() {
    let mut text = String::from(r#"{"t":"tile","id":1,"views":[1],"active":1}"#);
    for i in 0..60 {
        text = format!(
            r#"{{"t":"split","id":{},"dir":"{}","kids":[{text}],"sizes":[1]}}"#,
            100 + i,
            if i % 2 == 0 { "row" } else { "col" }
        );
    }
    let fallback = Layout::new(tile_node(7, &[1, 2, 3, 4]));
    let doc = format!(r#"{{"v":1,"root":{text},"closed":[]}}"#);
    assert_eq!(Layout::deserialize(doc.as_bytes(), &KNOWN, &fallback), fallback);
}

#[test]
fn a_null_root_with_closed_panes_is_a_valid_empty_dock() {
    let l = Layout::new(tile_node(10, &[1, 2]))
        .close_view(1, &[1, 2])
        .close_view(2, &[1, 2]);
    assert!(l.root.is_none());
    let back = Layout::deserialize(l.serialize().as_bytes(), &[1, 2], &Layout::default());
    assert!(back.root.is_none(), "everything stays closed: {back:?}");
    assert_eq!(back.closed, vec![1, 2]);
}
