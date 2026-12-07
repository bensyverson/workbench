//! A workbench file's page tree as the default arrangement of its panes (leaf 4jWnye): `page::workbench_layout`.

use wb_abi::PageCell;
use wb_core::chrome::dock_model::{Dir, Layout, Node, PaneId};
use wb_core::page::{PANE_ASK, PANE_DIAGNOSTICS, PANE_EDITOR, PANE_RUN, PANE_TIMELINE, view_pane_id, workbench_layout};

fn pane(name: &str) -> PageCell {
    PageCell::Pane(name.into())
}

fn views(names: &[&str]) -> Vec<(PaneId, String)> {
    names.iter().map(|n| (view_pane_id(n), (*n).to_owned())).collect()
}

/// Each split's direction and shares.
type Splits = Vec<(Dir, Vec<f64>)>;

/// The panes of each tile, in reading order, and each split's direction and shares, depth first.
fn shape(l: &Layout) -> (Vec<Vec<PaneId>>, Splits) {
    fn walk(n: &Node, splits: &mut Splits) {
        if let Node::Split(s) = n {
            let sizes = s.sizes.iter().map(|x| (x * 1000.0).round() / 1000.0).collect();
            splits.push((s.dir, sizes));
            for k in &s.kids {
                walk(k, splits);
            }
        }
    }
    let mut splits = Vec::new();
    walk(l.root.as_ref().expect("a root"), &mut splits);
    (l.tiles().iter().map(|t| t.views.clone()).collect(), splits)
}

#[test]
fn the_designed_cameras_tree_places_its_parts_and_controls_beside_the_editor() {
    let v = views(&["design", "stage", ".controls"]);
    let tree = PageCell::Row(vec![
        (10_000, pane("design")),
        (
            4_000,
            PageCell::Column(vec![(3_000, pane("stage")), (1_000, pane(".controls"))]),
        ),
    ]);
    let (tiles, splits) = shape(&workbench_layout(&tree, &v));
    // the tree names no editor: the editor, the run, the timeline and the findings take a tile left of it
    assert_eq!(
        tiles,
        vec![
            vec![PANE_EDITOR, PANE_RUN, PANE_TIMELINE, PANE_ASK, PANE_DIAGNOSTICS],
            vec![v[0].0],
            vec![v[1].0],
            vec![v[2].0],
        ]
    );
    assert_eq!(
        splits,
        vec![
            (Dir::Row, vec![0.35, 0.65]),
            (Dir::Row, vec![0.714, 0.286]),
            (Dir::Col, vec![0.75, 0.25]),
        ]
    );
}

#[test]
fn a_tree_that_places_the_editor_and_findings_keeps_them_where_it_says() {
    let v = views(&["ground", ".controls", "log"]);
    let tree = PageCell::Column(vec![
        (
            1_000,
            PageCell::Row(vec![(1_000, pane(".editor")), (1_000, pane(".diagnostics"))]),
        ),
        (
            2_000,
            PageCell::Tabs(vec![pane("ground"), pane("log"), pane(".controls")]),
        ),
    ]);
    let (tiles, splits) = shape(&workbench_layout(&tree, &v));
    // the run and timeline panes, which the tree cannot name, join the editor's tile
    assert_eq!(
        tiles,
        vec![
            vec![PANE_EDITOR, PANE_RUN, PANE_TIMELINE, PANE_ASK],
            vec![PANE_DIAGNOSTICS],
            vec![v[0].0, v[2].0, v[1].0],
        ]
    );
    assert_eq!(splits, vec![(Dir::Col, vec![0.333, 0.667]), (Dir::Row, vec![0.5, 0.5])]);
}

#[test]
fn a_cell_naming_no_pane_is_left_out_and_a_lone_cell_is_one_tile() {
    let v = views(&["a"]);
    let tree = PageCell::Row(vec![(1_000, pane("a")), (1_000, pane(".readouts"))]);
    let (tiles, _) = shape(&workbench_layout(&tree, &v));
    assert_eq!(
        tiles,
        vec![
            vec![PANE_EDITOR, PANE_RUN, PANE_TIMELINE, PANE_ASK, PANE_DIAGNOSTICS],
            vec![v[0].0]
        ]
    );
}
