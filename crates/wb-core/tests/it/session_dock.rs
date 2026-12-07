//! The page's chrome is the dock, with the editor, the views, the run's result and the findings as its panes: the first frame
//! asks for the saved arrangement, a pointer on the dock's nodes reaches the session through `chrome_event`, and an
//! undo or redo key still does what it did.

use wb_abi::schema::{event, mods, store_status};
use wb_abi::{Event, Frame, Patch, Request};
use wb_core::Session;
use wb_core::page;
use wb_ui::dom::DomNode;

fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn find<'a>(n: &'a DomNode, key: &str) -> Option<&'a DomNode> {
    if n.key.as_deref() == Some(key) {
        return Some(n);
    }
    n.kids.iter().find_map(|k| find(k, key))
}

fn id(s: &Session, key: &str) -> u32 {
    find(s.dock().dom().expect("the dock is drawn"), key)
        .unwrap_or_else(|| panic!("no node {key}"))
        .id
}

fn pointer(kind: u32, node: u32, x: f32, under: Vec<u32>) -> Event {
    Event {
        node,
        target: node,
        kind,
        mods: 0,
        pointer: 1,
        x,
        y: 10.0,
        box_w: 1000.0,
        box_h: 600.0,
        value: String::new(),
        under,
    }
}

fn moves(f: &Frame) -> Vec<(u32, u32)> {
    f.patches
        .iter()
        .filter_map(|p| match p {
            Patch::Move { id, parent, .. } => Some((*id, *parent)),
            _ => None,
        })
        .collect()
}

#[test]
fn the_first_frame_asks_for_the_arrangement_under_the_pages_key_and_places_every_pane() {
    let mut s = Session::new();
    let f = s.init();
    let gets: Vec<_> = f
        .requests
        .iter()
        .filter_map(|r| match r {
            Request::StorageGet { key, tag } => Some((key.clone(), *tag)),
            _ => None,
        })
        .collect();
    assert_eq!(gets.len(), 1);
    assert_eq!(gets[0].0, page::DOCK_KEY);
    let placed = moves(&f);
    for host in [page::EDITOR_HOST, page::RUN_HOST, page::DIAG_HOST] {
        let at = placed
            .iter()
            .find(|(id, _)| *id == host)
            .unwrap_or_else(|| panic!("host {host} is placed"));
        assert_ne!(at.1, page::STASH, "host {host} is in a body");
    }
    assert!(!page::DOCK_KEY.is_empty());
}

#[test]
fn the_default_layout_shows_the_four_fixed_panes() {
    let mut s = Session::new();
    s.init();
    let mut open = s.dock().layout().open_views();
    open.sort_unstable();
    assert_eq!(
        open,
        vec![
            page::PANE_EDITOR,
            page::PANE_RUN,
            page::PANE_DIAGNOSTICS,
            page::PANE_TIMELINE
        ]
    );
}

#[test]
fn a_saved_arrangement_that_closed_a_pane_moves_its_host_to_the_stash() {
    let mut s = Session::new();
    let f = s.init();
    let tag = f
        .requests
        .iter()
        .find_map(|r| match r {
            Request::StorageGet { tag, .. } => Some(*tag),
            _ => None,
        })
        .expect("a read");
    let known = [
        page::PANE_EDITOR,
        page::PANE_RUN,
        page::PANE_DIAGNOSTICS,
        page::PANE_TIMELINE,
        page::PANE_DEBUGGER,
    ];
    let saved = s.dock().layout().close_view(page::PANE_RUN, &known).serialize();
    let f = s
        .stored(tag, store_status::FOUND, saved.as_bytes(), 0.0)
        .expect("a frame");
    assert!(moves(&f).contains(&(page::RUN_HOST, page::STASH)), "{:?}", moves(&f));
    assert_eq!(s.dock().layout().open_views().len(), 3);
}

#[test]
fn a_refused_or_missing_answer_changes_nothing_and_asks_for_no_frame() {
    let mut s = Session::new();
    s.init();
    assert!(s.stored(1, store_status::REFUSED, &[], 0.0).is_none());
    assert!(s.stored(1, store_status::MISSING, &[], 0.0).is_none());
}

#[test]
fn a_click_on_a_tab_reaches_the_dock_and_the_change_is_asked_to_be_kept() {
    let mut s = Session::new();
    s.init();
    // the right-hand column holds two tiles; join Run to the Diagnostics tile by dragging its tab
    let tab = id(&s, "Tab { tile: 3, pane: 3 }");
    let down = pointer(event::POINTER_DOWN, tab, 100.0, vec![tab]);
    assert!(s.chrome_event(&down, 0.0).is_none(), "a press changes nothing yet");
    let first = pointer(event::POINTER_MOVE, tab, 120.0, vec![tab]);
    let f = s.chrome_event(&first, 1.0).expect("zones are drawn");
    assert!(!f.patches.is_empty());
    let zone = id(&s, "Zone { tile: 4, zone: Center }");
    let over = pointer(event::POINTER_MOVE, tab, 140.0, vec![zone]);
    s.chrome_event(&over, 2.0);
    let up = pointer(event::POINTER_UP, tab, 140.0, vec![zone]);
    let f = s.chrome_event(&up, 3.0).expect("the drop is a frame");
    let writes: Vec<_> = f
        .requests
        .iter()
        .filter(|r| matches!(r, Request::StorageSet { key, .. } if key == page::DOCK_KEY))
        .collect();
    assert_eq!(writes.len(), 1);
    assert_eq!(
        s.dock().layout().tile_of(page::PANE_RUN).map(|t| t.views.len()),
        Some(2)
    );
    assert!(moves(&f).iter().any(|(h, _)| *h == page::RUN_HOST));
}

#[test]
fn the_pickers_change_and_the_downloads_click_still_work() {
    let mut s = Session::new();
    s.init();
    s.load("a.bench", &units("bench 1\n"), 0.0);
    let f = s.event(s.pane_node("download").unwrap(), event::CLICK, 0, 1.0);
    assert!(f.requests.iter().any(|r| matches!(r, Request::NeedWasm)));
}

#[test]
fn undo_and_redo_keys_still_go_through_chrome_event() {
    let mut s = Session::new();
    s.init();
    s.load("a.bench", &units("bench 1\n"), 0.0);
    s.edit(8, 8, &units("a"), 1.0).unwrap();
    let key = Event {
        node: 0,
        target: 0,
        kind: event::KEY_DOWN,
        mods: mods::META,
        pointer: 1, // the table's first entry, Cmd+Z
        x: 0.0,
        y: 0.0,
        box_w: 0.0,
        box_h: 0.0,
        value: "KeyZ".to_owned(),
        under: vec![],
    };
    let f = s.chrome_event(&key, 2.0).expect("an undo");
    assert!(f.edit.is_some(), "the step for the editor to apply");
}

#[test]
fn a_pointer_on_nothing_the_dock_made_changes_nothing() {
    let mut s = Session::new();
    s.init();
    assert!(
        s.chrome_event(&pointer(event::POINTER_MOVE, 999_999, 5.0, vec![]), 0.0)
            .is_none()
    );
}
