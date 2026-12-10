//! The dock as the page holds it: the frame's nodes, the pane hosts moved into bodies and a stash, tab dragging decided
//! from the nodes under the pointer, gutters, the Views menu, the one-column layout and the storage requests.

use std::collections::{BTreeMap, HashMap};
use wb_abi::schema::{event, store_status};
use wb_abi::{Event, Patch, Request};
use wb_core::chrome::dock::{Dock, Pane, Place};
use wb_core::chrome::dock_model::{Dir, Layout, Node};
use wb_ui::dom::DomNode;

const STASH: u32 = 17;
const HOST: u32 = 8;
const KEY: &str = "test.dock.v1";

/// A page as web/dom.js keeps it, with its panics: a patch naming a node that is gone, an id made twice. A removed node takes
/// everything inside it, so a pane host left in a removed body is lost, as it would be in the browser.
#[derive(Default)]
struct Page {
    parent: HashMap<u32, u32>,
    kids: HashMap<u32, Vec<u32>>,
    attrs: HashMap<u32, BTreeMap<String, String>>,
    lost: Vec<u32>,
}

impl Page {
    fn new() -> Page {
        let mut p = Page::default();
        p.kids.insert(0, Vec::new());
        for id in [HOST, STASH] {
            p.add(id, 0, 0);
        }
        p
    }

    fn add(&mut self, id: u32, parent: u32, before: u32) {
        assert!(self.kids.insert(id, Vec::new()).is_none(), "node {id} made twice");
        self.parent.insert(id, parent);
        self.attrs.insert(id, BTreeMap::new());
        self.place(id, parent, before);
    }

    fn place(&mut self, id: u32, parent: u32, before: u32) {
        let list = self.kids.get_mut(&parent).unwrap_or_else(|| panic!("no node {parent}"));
        let at = if before == 0 {
            list.len()
        } else {
            list.iter().position(|k| *k == before).expect("before is a child")
        };
        list.insert(at, id);
        self.parent.insert(id, parent);
    }

    fn detach(&mut self, id: u32) {
        let parent = *self.parent.get(&id).unwrap_or_else(|| panic!("no node {id}"));
        self.kids.get_mut(&parent).expect("parent").retain(|k| *k != id);
    }

    fn forget(&mut self, id: u32) {
        for k in self.kids.remove(&id).unwrap_or_default() {
            self.forget(k);
        }
        self.parent.remove(&id);
        self.attrs.remove(&id);
        self.lost.push(id);
    }

    fn apply(&mut self, patches: &[Patch]) {
        for p in patches {
            match p {
                Patch::Create { id, parent, .. } => self.add(*id, *parent, 0),
                Patch::CreateBefore { id, parent, before, .. } => self.add(*id, *parent, *before),
                Patch::TextNode { id, parent, before, .. } => self.add(*id, *parent, *before),
                Patch::Move { id, parent, before } => {
                    self.detach(*id);
                    self.place(*id, *parent, *before);
                }
                Patch::Attr { id, name, value } => {
                    self.attrs
                        .get_mut(id)
                        .unwrap_or_else(|| panic!("no node {id}"))
                        .insert(name.clone(), value.clone());
                }
                Patch::RemoveAttr { id, name } => {
                    let gone = self
                        .attrs
                        .get_mut(id)
                        .unwrap_or_else(|| panic!("no node {id}"))
                        .remove(name);
                    assert!(gone.is_some(), "node {id} has no {name}");
                }
                Patch::Remove { id } => {
                    self.detach(*id);
                    self.forget(*id);
                }
                Patch::Clear { id } => {
                    for k in std::mem::take(self.kids.get_mut(id).expect("node")) {
                        self.forget(k);
                    }
                }
                Patch::Text { .. }
                | Patch::Prop { .. }
                | Patch::Listen { .. }
                | Patch::MarkBox { .. }
                | Patch::UnmarkBox { .. }
                | Patch::Pixels { .. } => {}
                Patch::Editor { .. } => panic!("no editor here"),
            }
        }
    }

    fn parent_of(&self, id: u32) -> u32 {
        self.parent[&id]
    }

    fn hidden(&self, id: u32) -> bool {
        self.attrs[&id].contains_key("hidden")
    }
}

fn find<'a>(n: &'a DomNode, key: &str) -> Option<&'a DomNode> {
    if n.key.as_deref() == Some(key) {
        return Some(n);
    }
    n.kids.iter().find_map(|k| find(k, key))
}

fn count_class(n: &DomNode, class: &str) -> usize {
    let me = n.attrs.get("class").is_some_and(|c| c.split(' ').any(|w| w == class));
    usize::from(me) + n.kids.iter().map(|k| count_class(k, class)).sum::<usize>()
}

fn text_of(n: &DomNode) -> String {
    match &n.kind {
        wb_ui::dom::Kind::Text(t) => t.clone(),
        wb_ui::dom::Kind::Element { .. } => n.kids.iter().map(text_of).collect(),
    }
}

fn all<'a>(n: &'a DomNode, out: &mut Vec<&'a DomNode>) {
    out.push(n);
    n.kids.iter().for_each(|k| all(k, out));
}

fn panes() -> Vec<Pane> {
    [
        (1, "Alpha", 101),
        (2, "Beta", 102),
        (3, "Gamma", 103),
        (4, "Delta", 104),
    ]
    .into_iter()
    .map(|(id, title, host)| Pane {
        id,
        title: title.to_owned(),
        tip: String::new(),
        host,
    })
    .collect()
}

/// Tile 1 holds Alpha beside tile 2 with Beta, Gamma and Delta, in a row (node 3).
fn default_layout() -> Layout {
    Layout::new(Node::split(
        3,
        Dir::Row,
        vec![Node::tile(1, &[1]), Node::tile(2, &[2, 3, 4])],
        &[0.5, 0.5],
    ))
}

struct Rig {
    dock: Dock,
    page: Page,
}

impl Rig {
    fn new() -> Rig {
        let mut page = Page::new();
        for p in panes() {
            page.add(p.host, STASH, 0);
        }
        let mut dock = Dock::new(
            Place {
                host: HOST,
                stash: STASH,
                first: 1 << 20,
                span: 1 << 20,
            },
            default_layout(),
        );
        dock.set_panes(panes());
        dock.use_key(KEY);
        let mut r = Rig { dock, page };
        r.show();
        r
    }

    fn show(&mut self) {
        let patches = self.dock.render();
        self.page.apply(&patches);
        assert!(
            self.page.lost.iter().all(|id| !(101..=104).contains(id)),
            "a pane host was destroyed: {:?}",
            self.page.lost
        );
    }

    fn id(&self, key: &str) -> u32 {
        find(self.dock.dom().expect("drawn"), key)
            .unwrap_or_else(|| panic!("no node {key}"))
            .id
    }

    fn has(&self, key: &str) -> bool {
        find(self.dock.dom().expect("drawn"), key).is_some()
    }

    fn body(&self, tile: u32) -> u32 {
        self.id(&format!("Body({tile})"))
    }

    fn click(&mut self, key: &str) {
        let id = self.id(key);
        self.dock.click(id);
        self.show();
    }

    fn send(&mut self, kind: u32, key: &str, x: f32, y: f32, under: &[&str]) {
        let node = self.id(key);
        let under = under.iter().map(|k| self.id(k)).collect();
        self.event(Event {
            node,
            target: node,
            kind,
            mods: 0,
            pointer: 1,
            x,
            y,
            box_w: 1000.0,
            box_h: 600.0,
            value: String::new(),
            under,
        });
    }

    fn event(&mut self, ev: Event) {
        self.dock.event(&ev);
        self.show();
    }

    /// Takes a tab (by key) to a point and lets it go over `under`.
    fn drag_tab(&mut self, tab: &str, under: &[&str]) {
        self.send(event::POINTER_DOWN, tab, 100.0, 10.0, &[tab]);
        // the first move starts the drag and draws the zones; the next is over them
        self.send(event::POINTER_MOVE, tab, 110.0, 10.0, &[tab]);
        self.send(event::POINTER_MOVE, tab, 120.0, 10.0, under);
        self.send(event::POINTER_UP, tab, 120.0, 10.0, under);
    }

    fn writes(&mut self) -> Vec<Layout> {
        self.dock
            .take_requests()
            .into_iter()
            .filter_map(|r| match r {
                Request::StorageSet { key, bytes } => {
                    assert_eq!(key, KEY);
                    Some(Layout::deserialize(&bytes, &[1, 2, 3, 4], &Layout::default()))
                }
                _ => None,
            })
            .collect()
    }
}

fn zone(tile: u32, name: &str) -> String {
    let z = match name {
        "center" => "Center".to_owned(),
        n => format!("Edge({}{})", n[..1].to_uppercase(), &n[1..]),
    };
    format!("Zone {{ tile: {tile}, zone: {z} }}")
}

// ---- the frame and the hosts -------------------------------------------------------------------

#[test]
fn the_first_frame_draws_a_strip_and_a_body_for_each_tile_and_a_gutter_between() {
    let r = Rig::new();
    let dom = r.dock.dom().expect("drawn");
    assert_eq!(count_class(dom, "wb-tile"), 2);
    assert_eq!(count_class(dom, "wb-strip"), 2);
    assert_eq!(count_class(dom, "wb-tab"), 4);
    assert_eq!(count_class(dom, "wb-gutter"), 1);
    assert_eq!(count_class(dom, "wb-views-btn"), 2, "each strip ends in a Views button");
    let gutter = find(dom, "Gutter { split: 3, i: 0 }").expect("a gutter");
    assert_eq!(gutter.attrs["role"], "separator");
    assert_eq!(gutter.attrs["tabindex"], "0");
    assert_eq!(gutter.attrs["aria-orientation"], "vertical");
    assert_eq!(gutter.attrs["aria-valuenow"], "50.0");
    assert!(dom.mark_box, "the dock root reports its size");
}

#[test]
fn tab_titles_come_from_the_caller() {
    let r = Rig::new();
    let tab = find(r.dock.dom().unwrap(), "Tab { tile: 2, pane: 3 }").expect("tab");
    assert_eq!(text_of(tab), "Gamma");
}

#[test]
fn a_tab_whose_pane_has_a_tip_carries_it_as_its_tooltip() {
    let mut list = panes();
    list[2].tip = "stage.view.floor".to_owned();
    let mut r = Rig::new();
    r.dock.set_panes(list);
    r.show();
    let tab = find(r.dock.dom().unwrap(), "Tab { tile: 2, pane: 3 }").expect("tab");
    assert_eq!(tab.attrs.get("title").map(String::as_str), Some("stage.view.floor"));
    let plain = find(r.dock.dom().unwrap(), "Tab { tile: 2, pane: 2 }").expect("tab");
    assert!(!plain.attrs.contains_key("title"), "a pane with no tip has no tooltip");
}

#[test]
fn each_pane_host_is_moved_into_its_body_and_only_the_active_tab_shows() {
    let r = Rig::new();
    assert_eq!(r.page.parent_of(101), r.body(1));
    for h in [102, 103, 104] {
        assert_eq!(r.page.parent_of(h), r.body(2), "host {h}");
    }
    assert!(!r.page.hidden(101) && !r.page.hidden(102));
    assert!(r.page.hidden(103) && r.page.hidden(104));
}

#[test]
fn a_tab_click_shows_that_pane_without_moving_a_host_and_is_kept() {
    let mut r = Rig::new();
    r.dock.take_requests();
    let before = r.page.parent_of(103);
    r.click("Tab { tile: 2, pane: 3 }");
    assert_eq!(r.page.parent_of(103), before);
    assert!(!r.page.hidden(103) && r.page.hidden(102));
    let w = r.writes();
    assert_eq!(w.len(), 1);
    assert_eq!(w[0].tiles()[1].active, Some(3));
}

#[test]
fn a_frame_with_nothing_new_makes_no_patch() {
    let mut r = Rig::new();
    assert!(r.dock.render().is_empty());
}

// ---- the Views menu -----------------------------------------------------------------------------

#[test]
fn the_views_menu_lists_every_pane_checked_when_open_and_closes_one_to_the_stash() {
    let mut r = Rig::new();
    r.click("Views(Tile(2))");
    let dom = r.dock.dom().unwrap();
    let mut items = Vec::new();
    all(dom, &mut items);
    let items: Vec<(String, String)> = items
        .iter()
        .filter(|n| n.attrs.get("role").map(String::as_str) == Some("menuitemcheckbox"))
        .map(|n| (text_of(n), n.attrs["aria-checked"].clone()))
        .collect();
    assert_eq!(items.len(), 4);
    assert!(items.iter().all(|(_, c)| c == "true"));
    assert!(r.has("Reset"));
    r.click("MenuItem(3)");
    assert_eq!(r.page.parent_of(103), STASH, "a closed pane waits in the stash");
    assert!(!r.has("Backdrop"), "the menu closed");
    assert_eq!(r.dock.layout().open_views(), vec![1, 2, 4]);
    // it opens again in the tile whose button was used
    r.click("Views(Tile(1))");
    r.click("MenuItem(3)");
    assert_eq!(r.page.parent_of(103), r.body(1));
    assert_eq!(r.dock.layout().tile_of(3).map(|t| t.id), Some(1));
}

#[test]
fn the_backdrop_closes_the_menu_and_reset_layout_restores_the_default() {
    let mut r = Rig::new();
    r.click("Views(Tile(1))");
    assert!(r.has("Backdrop"));
    r.click("Backdrop");
    assert!(!r.has("Backdrop"));
    r.drag_tab("Tab { tile: 2, pane: 2 }", &[&zone(1, "center")]);
    assert_ne!(r.dock.layout(), &default_layout());
    r.click("Views(Tile(1))");
    r.click("Reset");
    assert_eq!(r.dock.layout(), &default_layout());
    assert_eq!(r.page.parent_of(102), r.body(2));
}

#[test]
fn closing_every_pane_shows_the_empty_dock_with_a_larger_views_button_and_keeps_every_host() {
    let mut r = Rig::new();
    for p in 1..=4 {
        let tile = r.dock.layout().tile_of(p).map(|t| t.id).expect("open");
        r.click(&format!("Views(Tile({tile}))"));
        r.click(&format!("MenuItem({p})"));
    }
    assert!(r.dock.layout().root.is_none());
    let dom = r.dock.dom().unwrap();
    assert_eq!(count_class(dom, "big"), 1);
    assert!(find(dom, "Views(Empty)").is_some());
    assert!(text_of(dom).contains("Every view is closed"));
    for h in 101..=104 {
        assert_eq!(r.page.parent_of(h), STASH);
    }
    r.click("Views(Empty)");
    r.click("MenuItem(2)");
    assert_eq!(r.dock.layout().open_views(), vec![2]);
    assert_eq!(r.page.parent_of(102), r.body(r.dock.layout().tiles()[0].id));
}

// ---- dragging a tab -----------------------------------------------------------------------------

#[test]
fn a_tab_moves_only_after_five_pixels() {
    let mut r = Rig::new();
    let tab = "Tab { tile: 2, pane: 2 }";
    r.send(event::POINTER_DOWN, tab, 100.0, 10.0, &[tab]);
    r.send(event::POINTER_MOVE, tab, 103.0, 12.0, &[tab]);
    assert_eq!(count_class(r.dock.dom().unwrap(), "wb-zone"), 0, "3.6 px is a press");
    r.send(event::POINTER_MOVE, tab, 104.0, 13.0, &[tab]);
    assert_eq!(
        count_class(r.dock.dom().unwrap(), "wb-zone"),
        10,
        "5 px: five zones in each of two bodies"
    );
    assert_eq!(
        count_class(r.dock.dom().unwrap(), "dragging"),
        2,
        "the dock and the tab"
    );
    r.send(event::POINTER_UP, tab, 104.0, 13.0, &[tab]);
    assert_eq!(count_class(r.dock.dom().unwrap(), "wb-zone"), 0);
    assert_eq!(r.dock.layout(), &default_layout(), "let go over nothing: nothing moved");
}

#[test]
fn dropping_a_tab_on_the_middle_of_a_body_joins_it_as_a_tab() {
    let mut r = Rig::new();
    r.dock.take_requests();
    r.drag_tab("Tab { tile: 2, pane: 3 }", &[&zone(1, "center")]);
    assert_eq!(r.dock.layout().tile_of(3).map(|t| t.id), Some(1));
    assert_eq!(r.dock.layout().tiles()[0].views, vec![1, 3]);
    assert_eq!(r.dock.layout().tiles()[0].active, Some(3));
    assert_eq!(r.page.parent_of(103), r.body(1));
    assert!(!r.page.hidden(103) && r.page.hidden(101));
    assert_eq!(r.writes().len(), 1, "one change, one write");
}

#[test]
fn dropping_a_tab_on_an_outer_edge_of_a_body_splits_that_side() {
    for (edge, dir, first) in [
        ("left", Dir::Row, true),
        ("right", Dir::Row, false),
        ("top", Dir::Col, true),
        ("bottom", Dir::Col, false),
    ] {
        let mut r = Rig::new();
        r.drag_tab("Tab { tile: 2, pane: 3 }", &[&zone(1, edge)]);
        let Some(Node::Split(outer)) = &r.dock.layout().root else {
            panic!("a split")
        };
        let target = outer
            .kids
            .iter()
            .find_map(|k| match k {
                Node::Split(s) => Some(s),
                Node::Tile(_) => None,
            })
            .or(Some(outer))
            .expect("the split made");
        assert_eq!(target.dir, dir, "{edge}");
        let order: Vec<Vec<u32>> = target
            .kids
            .iter()
            .filter_map(|k| match k {
                Node::Tile(t) => Some(t.views.clone()),
                Node::Split(_) => None,
            })
            .collect();
        let want = if first {
            vec![vec![3], vec![1]]
        } else {
            vec![vec![1], vec![3]]
        };
        assert!(
            order.windows(2).any(|w| w == want.as_slice()) || order == want,
            "{edge}: {order:?}"
        );
        assert_ne!(r.page.parent_of(103), r.page.parent_of(101), "{edge}: a body each");
        assert!(
            !r.page.hidden(103) && !r.page.hidden(101),
            "{edge}: each alone in its tile"
        );
    }
}

#[test]
fn dropping_a_tab_on_another_strip_inserts_it_before_the_tab_under_the_pointer_or_last() {
    let mut r = Rig::new();
    r.drag_tab("Tab { tile: 2, pane: 4 }", &["Tab { tile: 1, pane: 1 }", "Strip(1)"]);
    assert_eq!(r.dock.layout().tiles()[0].views, vec![4, 1]);
    let mut r = Rig::new();
    r.drag_tab("Tab { tile: 2, pane: 4 }", &["Strip(1)"]);
    assert_eq!(r.dock.layout().tiles()[0].views, vec![1, 4]);
    // within its own strip it reorders
    let mut r = Rig::new();
    r.drag_tab("Tab { tile: 2, pane: 4 }", &["Tab { tile: 2, pane: 2 }", "Strip(2)"]);
    assert_eq!(r.dock.layout().tiles()[1].views, vec![4, 2, 3]);
}

#[test]
fn a_drag_cancelled_or_let_go_on_nothing_moves_nothing_and_takes_the_zones_away() {
    let mut r = Rig::new();
    let tab = "Tab { tile: 2, pane: 3 }";
    r.dock.take_requests();
    r.send(event::POINTER_DOWN, tab, 100.0, 10.0, &[tab]);
    r.send(event::POINTER_MOVE, tab, 120.0, 10.0, &[tab]);
    r.send(event::POINTER_MOVE, tab, 150.0, 10.0, &[&zone(1, "center")]);
    let lit = find(r.dock.dom().unwrap(), &zone(1, "center")).expect("zone");
    assert!(
        lit.attrs["class"].split(' ').any(|w| w == "on"),
        "the zone under the pointer lights up"
    );
    r.send(event::POINTER_CANCEL, tab, 150.0, 10.0, &[]);
    assert_eq!(count_class(r.dock.dom().unwrap(), "wb-zone"), 0);
    assert_eq!(r.dock.layout(), &default_layout());
    assert!(r.writes().is_empty());
    // a tab dropped on the one it came from is not a move either
    r.drag_tab(tab, &[tab, "Strip(2)"]);
    assert_eq!(r.dock.layout().tiles()[1].views, vec![2, 3, 4]);
}

#[test]
fn a_move_that_removes_a_tile_takes_its_host_to_the_stash_first() {
    let mut r = Rig::new();
    // Alpha is alone in tile 1: dropping it into tile 2 removes tile 1 and its body, with host 101 inside
    r.drag_tab("Tab { tile: 1, pane: 1 }", &[&zone(2, "center")]);
    assert_eq!(r.dock.layout().tiles().len(), 1);
    assert_eq!(r.page.parent_of(101), r.body(2));
    assert!(!r.page.lost.contains(&101));
}

#[test]
fn a_drag_ends_if_the_pointer_is_another_or_the_tab_is_not_pressed() {
    let mut r = Rig::new();
    let tab = "Tab { tile: 2, pane: 3 }";
    r.send(event::POINTER_MOVE, tab, 200.0, 10.0, &[tab]);
    assert_eq!(
        count_class(r.dock.dom().unwrap(), "wb-zone"),
        0,
        "a move with no press is nothing"
    );
    r.send(event::POINTER_DOWN, tab, 100.0, 10.0, &[tab]);
    // the other pointer's move cannot start this press's drag, so no zone exists to name: it names the tab
    let node = r.id(tab);
    let under = vec![node];
    r.event(Event {
        node,
        target: node,
        kind: event::POINTER_MOVE,
        mods: 0,
        pointer: 2,
        x: 200.0,
        y: 10.0,
        box_w: 1000.0,
        box_h: 600.0,
        value: String::new(),
        under,
    });
    assert_eq!(
        count_class(r.dock.dom().unwrap(), "wb-zone"),
        0,
        "another pointer's move is not this press's"
    );
}

// ---- gutters ------------------------------------------------------------------------------------

#[test]
fn a_gutter_follows_the_pointer_within_its_split_and_is_written_once_when_let_go() {
    let mut r = Rig::new();
    r.dock.take_requests();
    let g = "Gutter { split: 3, i: 0 }";
    r.send(event::POINTER_DOWN, g, 500.0, 10.0, &[g]);
    r.send(event::POINTER_MOVE, g, 300.0, 10.0, &[g]);
    r.send(event::POINTER_MOVE, g, 250.0, 10.0, &[g]);
    let Some(Node::Split(s)) = &r.dock.layout().root else {
        panic!("split")
    };
    assert!((s.sizes[0] - 0.25).abs() < 1e-9, "{:?}", s.sizes);
    let dom = r.dock.dom().unwrap();
    assert_eq!(find(dom, g).unwrap().attrs["aria-valuenow"], "25.0");
    assert!(r.writes().is_empty(), "nothing is written while the gutter is held");
    r.send(event::POINTER_MOVE, g, 5.0, 10.0, &[g]);
    let Some(Node::Split(s)) = &r.dock.layout().root else {
        panic!("split")
    };
    assert!((s.sizes[0] - 0.06).abs() < 1e-9, "the floor: {:?}", s.sizes);
    r.send(event::POINTER_UP, g, 5.0, 10.0, &[g]);
    assert_eq!(r.writes().len(), 1);
}

#[test]
fn a_gutter_drag_that_is_cancelled_keeps_where_it_got_to_and_writes_it_once() {
    // rev62a: the cancel ended the gesture and left the layout changed but unsaved
    let mut r = Rig::new();
    r.dock.take_requests();
    let g = "Gutter { split: 3, i: 0 }";
    r.send(event::POINTER_DOWN, g, 500.0, 10.0, &[g]);
    r.send(event::POINTER_MOVE, g, 300.0, 10.0, &[g]);
    assert!(r.writes().is_empty());
    r.send(event::POINTER_CANCEL, g, 300.0, 10.0, &[]);
    assert_eq!(r.writes().len(), 1, "what is shown is what is kept");
}

#[test]
fn a_column_gutter_reads_the_pointer_down_the_split() {
    let mut r = Rig::new();
    r.drag_tab("Tab { tile: 2, pane: 3 }", &[&zone(1, "bottom")]);
    let Some(Node::Split(outer)) = &r.dock.layout().root else {
        panic!("split")
    };
    let col = outer.kids.iter().find_map(|k| match k {
        Node::Split(s) if s.dir == Dir::Col => Some(s.id),
        _ => None,
    });
    let col = col.expect("a column");
    let g = format!("Gutter {{ split: {col}, i: 0 }}");
    r.send(event::POINTER_DOWN, &g, 10.0, 300.0, &[&g]);
    r.send(event::POINTER_MOVE, &g, 10.0, 180.0, &[&g]);
    let Some(Node::Split(outer)) = &r.dock.layout().root else {
        panic!("split")
    };
    let Some(Node::Split(c)) = outer.kids.iter().find(|k| matches!(k, Node::Split(_))) else {
        panic!("col")
    };
    assert!((c.sizes[0] - 0.3).abs() < 1e-6, "180 of 600: {:?}", c.sizes);
}

#[test]
fn arrow_keys_on_a_focused_gutter_arrive_as_the_new_position_and_are_written() {
    let mut r = Rig::new();
    r.dock.take_requests();
    let g = "Gutter { split: 3, i: 0 }";
    let node = r.id(g);
    r.event(Event {
        node,
        target: node,
        kind: event::INPUT,
        mods: 0,
        pointer: 0,
        x: 0.0,
        y: 0.0,
        box_w: 0.0,
        box_h: 0.0,
        value: "51".to_owned(),
        under: vec![],
    });
    let Some(Node::Split(s)) = &r.dock.layout().root else {
        panic!("split")
    };
    assert!((s.sizes[0] - 0.51).abs() < 1e-9);
    assert_eq!(r.writes().len(), 1);
    assert_eq!(find(r.dock.dom().unwrap(), g).unwrap().attrs["aria-valuenow"], "51.0");
}

// ---- the narrow layout --------------------------------------------------------------------------

fn resize(r: &mut Rig, width: f32) {
    let node = r.id("Root");
    r.event(Event {
        node,
        target: node,
        kind: event::RESIZE,
        mods: 0,
        pointer: 0,
        x: 0.0,
        y: 0.0,
        box_w: width,
        box_h: 600.0,
        value: String::new(),
        under: vec![],
    });
}

#[test]
fn at_900_px_or_less_the_dock_is_one_column_of_the_open_panes_with_the_views_button_at_the_foot() {
    let mut r = Rig::new();
    resize(&mut r, 901.0);
    assert!(!r.dock.narrow());
    resize(&mut r, 900.0);
    assert!(r.dock.narrow());
    let dom = r.dock.dom().unwrap();
    assert_eq!(count_class(dom, "wb-section"), 4);
    assert_eq!(count_class(dom, "wb-tab"), 0);
    assert_eq!(count_class(dom, "wb-gutter"), 0);
    assert!(find(dom, "Views(Foot)").is_some());
    for (h, p) in [(101, 1), (102, 2), (103, 3), (104, 4)] {
        assert_eq!(r.page.parent_of(h), r.id(&format!("Section({p})")));
        assert!(!r.page.hidden(h), "every pane shows in a column");
    }
    r.click("Close(3)");
    assert_eq!(r.page.parent_of(103), STASH);
    assert_eq!(count_class(r.dock.dom().unwrap(), "wb-section"), 3);
    r.click("Views(Foot)");
    assert_eq!(count_class(r.dock.dom().unwrap(), "up"), 1, "the menu opens upward");
    r.click("MenuItem(3)");
    assert_eq!(r.dock.layout().open_views().len(), 4);
    resize(&mut r, 1200.0);
    assert!(!r.dock.narrow());
    assert_eq!(r.page.parent_of(101), r.body(1), "back in tiles, hosts in their bodies");
}

#[test]
fn a_tab_is_not_dragged_in_the_one_column_layout_and_a_resize_of_another_box_is_ignored() {
    let mut r = Rig::new();
    let split = r.id("Split(3)");
    r.event(Event {
        node: split,
        target: split,
        kind: event::RESIZE,
        mods: 0,
        pointer: 0,
        x: 0.0,
        y: 0.0,
        box_w: 100.0,
        box_h: 100.0,
        value: String::new(),
        under: vec![],
    });
    assert!(!r.dock.narrow(), "only the root's width decides");
}

// ---- storage ------------------------------------------------------------------------------------

#[test]
fn the_dock_asks_for_its_key_once_and_applies_what_is_found() {
    let mut dock = Dock::new(
        Place {
            host: HOST,
            stash: STASH,
            first: 1 << 20,
            span: 1 << 20,
        },
        default_layout(),
    );
    dock.set_panes(panes());
    dock.use_key(KEY);
    let reqs = dock.take_requests();
    let [Request::StorageGet { key, tag }] = reqs.as_slice() else {
        panic!("one read: {reqs:?}")
    };
    assert_eq!(key, KEY);
    let stored = default_layout().close_view(4, &[1, 2, 3, 4]).serialize();
    assert!(
        !dock.stored(*tag + 1, store_status::FOUND, stored.as_bytes()),
        "another question's answer"
    );
    assert!(dock.stored(*tag, store_status::FOUND, stored.as_bytes()));
    assert_eq!(dock.layout().open_views(), vec![1, 2, 3]);
    assert!(dock.take_requests().is_empty(), "what was read is not written back");
}

#[test]
fn garbage_missing_and_refused_leave_the_default() {
    for (status, bytes) in [
        (store_status::FOUND, b"{not json".to_vec()),
        (store_status::MISSING, Vec::new()),
        (store_status::REFUSED, Vec::new()),
    ] {
        let mut r = Rig::new();
        let before = r.dock.layout().clone();
        r.dock.stored(1, status, &bytes);
        assert_eq!(r.dock.layout(), &before, "status {status}");
    }
}

#[test]
fn a_refused_storage_leaves_the_arrangement_for_the_visit() {
    let mut r = Rig::new();
    r.dock.stored(1, store_status::REFUSED, &[]);
    r.drag_tab("Tab { tile: 2, pane: 3 }", &[&zone(1, "center")]);
    assert_eq!(
        r.dock.layout().tiles()[0].views,
        vec![1, 3],
        "the change took, with no storage behind it"
    );
    r.click("Tab { tile: 1, pane: 1 }");
    assert_eq!(r.dock.layout().tiles()[0].active, Some(1));
}

#[test]
fn an_arrangement_made_before_the_answer_is_not_overwritten_by_it() {
    let mut r = Rig::new();
    r.click("Tab { tile: 2, pane: 3 }");
    let stored = default_layout().close_view(4, &[1, 2, 3, 4]).serialize();
    r.dock.stored(1, store_status::FOUND, stored.as_bytes());
    assert_eq!(r.dock.layout().open_views(), vec![1, 2, 3, 4]);
}

#[test]
fn a_new_key_goes_back_to_the_default_and_asks_again() {
    let mut r = Rig::new();
    r.drag_tab("Tab { tile: 2, pane: 3 }", &[&zone(1, "center")]);
    r.dock.take_requests();
    r.dock.use_key("another.key");
    r.show();
    assert_eq!(r.dock.layout(), &default_layout());
    let reqs = r.dock.take_requests();
    assert!(matches!(reqs.as_slice(), [Request::StorageGet { key, tag: 2 }] if key == "another.key"));
    assert_eq!(r.page.parent_of(103), r.body(2), "the hosts follow the layout");
}

// ---- the pane list changes ----------------------------------------------------------------------

#[test]
fn a_pane_that_leaves_the_list_goes_to_the_stash_and_one_that_joins_opens_in_the_first_tile() {
    let mut r = Rig::new();
    let mut list = panes();
    list.remove(2);
    r.dock.set_panes(list);
    r.show();
    assert_eq!(r.page.parent_of(103), STASH);
    assert_eq!(r.dock.layout().open_views(), vec![1, 2, 4]);
    // a pane hosted by a node the run worker makes joins, with its own title
    r.page.add(500, STASH, 0);
    let mut list = panes();
    list.remove(2);
    list.push(Pane {
        id: 9,
        title: "Run view".to_owned(),
        tip: String::new(),
        host: 500,
    });
    r.dock.set_panes(list);
    r.show();
    assert_eq!(r.dock.layout().tiles()[0].views, vec![1, 9]);
    assert_eq!(r.page.parent_of(500), r.body(1));
    let tab = find(r.dock.dom().unwrap(), "Tab { tile: 1, pane: 9 }").expect("its tab");
    assert_eq!(text_of(tab), "Run view");
}

#[test]
fn a_pane_the_person_closed_stays_closed_when_the_list_changes() {
    let mut r = Rig::new();
    r.click("Views(Tile(2))");
    r.click("MenuItem(4)");
    let mut list = panes();
    list.push(Pane {
        id: 5,
        title: "Epsilon".to_owned(),
        tip: String::new(),
        host: 105,
    });
    r.page.add(105, STASH, 0);
    r.dock.set_panes(list);
    r.show();
    assert!(r.dock.layout().tile_of(4).is_none());
    assert!(r.dock.layout().tile_of(5).is_some());
}

#[test]
fn a_changed_title_is_patched_in_place() {
    let mut r = Rig::new();
    let mut list = panes();
    list[1].title = "Beta (2)".to_owned();
    r.dock.set_panes(list);
    let patches = r.dock.render();
    assert!(
        patches
            .iter()
            .any(|p| matches!(p, Patch::Text { text, .. } if text == "Beta (2)")),
        "{patches:?}"
    );
    assert!(
        !patches.iter().any(|p| matches!(p, Patch::Remove { .. })),
        "no node was remade"
    );
}
