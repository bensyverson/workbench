//! The dock's frame as a `DomNode` tree: tiles, tab strips, tab bodies, gutters, the Views menu and, during a tab drag, the
//! drop zones. No pane host is in it: a body is drawn empty and the dock moves the pane's own host into it (`dock.rs`).
//! Each node a person can act on carries a `Role` as its key, which the dock reads back from the node id an event names.

use super::dock_model::{Dir, Layout, Node, PaneId, Side, Split, Tile};
use std::collections::HashMap;
use wb_abi::schema::event;
use wb_ui::dom::DomNode;

/// The dock's width, in CSS pixels, at or under which it is one column.
pub const NARROW_PX: f32 = 900.0;

/// Where a Views button sits, which says where a pane it opens goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Anchor {
    Tile(u32),
    /// The foot of the one-column layout.
    Foot,
    /// The empty dock.
    Empty,
}

/// A part of a tile's body a dragged tab can be dropped on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Zone {
    Center,
    Edge(Side),
}

pub const ZONES: [Zone; 5] = [
    Zone::Center,
    Zone::Edge(Side::Left),
    Zone::Edge(Side::Right),
    Zone::Edge(Side::Top),
    Zone::Edge(Side::Bottom),
];

/// What a dragged tab would do if it were let go here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drop {
    Zone {
        tile: u32,
        zone: Zone,
    },
    /// Into a tile's tab strip, before tab `index` (`None`: last).
    Insert {
        tile: u32,
        index: Option<usize>,
    },
}

/// What a node is, by the key the diff matches it by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Role {
    Root,
    Tile(u32),
    Strip(u32),
    Tab {
        tile: u32,
        pane: PaneId,
    },
    Views(Anchor),
    MenuItem(PaneId),
    Reset,
    Backdrop,
    /// The tile body a pane's host is moved into.
    Body(u32),
    /// The one-column layout's body for a pane.
    Section(PaneId),
    Close(PaneId),
    Split(u32),
    Gutter {
        split: u32,
        i: usize,
    },
    Zone {
        tile: u32,
        zone: Zone,
    },
}

/// A pane as the dock needs it: its number, its tab's title and the node that holds what it shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pane {
    pub id: PaneId,
    pub title: String,
    /// What the tab says on hover, when the title is not the pane's own name: empty for none.
    pub tip: String,
    pub host: u32,
}

/// The tab being dragged, and where it would land.
#[derive(Clone, Copy, Debug)]
pub struct Dragging {
    pub pane: PaneId,
    pub hover: Option<Drop>,
}

pub struct Look<'a> {
    pub layout: &'a Layout,
    pub panes: &'a [Pane],
    pub narrow: bool,
    pub menu: Option<Anchor>,
    pub drag: Option<Dragging>,
}

pub struct Drawn {
    pub root: DomNode,
    /// Each keyed node's role, by key.
    pub roles: HashMap<String, Role>,
}

struct Ctx<'a> {
    look: &'a Look<'a>,
    roles: HashMap<String, Role>,
}

const PRESS: [u32; 4] = [
    event::POINTER_DOWN,
    event::POINTER_MOVE,
    event::POINTER_UP,
    event::POINTER_CANCEL,
];

pub fn draw(look: &Look) -> Drawn {
    let mut cx = Ctx {
        look,
        roles: HashMap::new(),
    };
    let mut root = cx.node(Role::Root, "div", "wb-dock");
    root.mark_box = true;
    if look.narrow {
        root.attrs.insert("class".into(), "wb-dock narrow".into());
    }
    if look.drag.is_some() {
        let class = format!("{} dragging", root.attrs["class"]);
        root.attrs.insert("class".into(), class);
    }
    root.kids = if look.layout.root.is_none() {
        vec![cx.empty()]
    } else if look.narrow {
        cx.column()
    } else {
        look.layout.root.iter().map(|n| cx.node_of(n)).collect()
    };
    Drawn { root, roles: cx.roles }
}

/// An element keyed by its role.
fn element(tag: &str, class: &str) -> DomNode {
    DomNode::element(tag, false).with_attr("class", class)
}

impl Ctx<'_> {
    fn node(&mut self, role: Role, tag: &str, class: &str) -> DomNode {
        let key = format!("{role:?}");
        self.roles.insert(key.clone(), role);
        let mut n = element(tag, class);
        n.key = Some(key);
        n
    }

    fn title(&self, pane: PaneId) -> String {
        self.look
            .panes
            .iter()
            .find(|p| p.id == pane)
            .map_or_else(String::new, |p| p.title.clone())
    }

    fn node_of(&mut self, n: &Node) -> DomNode {
        match n {
            Node::Tile(t) => self.tile(t),
            Node::Split(s) => self.split(s),
        }
    }

    fn split(&mut self, s: &Split) -> DomNode {
        let class = if s.dir == Dir::Row {
            "wb-split row"
        } else {
            "wb-split col"
        };
        let mut out = self.node(Role::Split(s.id), "div", class);
        out.mark_box = true;
        let mut before = 0.0;
        for (i, (kid, size)) in s.kids.iter().zip(&s.sizes).enumerate() {
            let mut k = self.node_of(kid);
            k.attrs.insert("style".into(), format!("flex:{size:.5} 1 0%"));
            out.kids.push(k);
            before += size;
            if i + 1 < s.kids.len() {
                out.kids.push(self.gutter(s, i, before));
            }
        }
        out
    }

    fn gutter(&mut self, s: &Split, i: usize, at: f64) -> DomNode {
        let mut g = self.node(Role::Gutter { split: s.id, i }, "div", "wb-gutter");
        // a bar between row kids is vertical, and takes the left and right arrows
        let across = if s.dir == Dir::Row { "vertical" } else { "horizontal" };
        for (k, v) in [
            ("role", "separator"),
            ("tabindex", "0"),
            ("aria-label", "Resize"),
            ("aria-orientation", across),
            ("aria-valuemin", "0"),
            ("aria-valuemax", "100"),
        ] {
            g.attrs.insert(k.into(), v.into());
        }
        g.attrs.insert("aria-valuenow".into(), format!("{:.1}", at * 100.0));
        g.listens = PRESS.to_vec();
        g
    }

    fn tile(&mut self, t: &Tile) -> DomNode {
        let drag = self.look.drag;
        let into_strip = matches!(drag.and_then(|d| d.hover), Some(Drop::Insert { tile, index: None }) if tile == t.id);
        let mut strip = self.node(
            Role::Strip(t.id),
            "div",
            if into_strip { "wb-strip into" } else { "wb-strip" },
        );
        strip.attrs.insert("role".into(), "tablist".into());
        let mut tabs = element("div", "wb-tabs");
        for (i, &pane) in t.views.iter().enumerate() {
            tabs.kids.push(self.tab(t, i, pane));
        }
        strip.kids = vec![tabs, self.views_button(Anchor::Tile(t.id))];
        let mut body = self.node(Role::Body(t.id), "div", "wb-body");
        body.attrs.insert("role".into(), "tabpanel".into());
        if drag.is_some() {
            body.kids = ZONES.iter().map(|&z| self.zone(t.id, z)).collect();
        }
        let mut tile = self.node(Role::Tile(t.id), "div", "wb-tile");
        tile.kids = vec![strip, body];
        tile
    }

    fn tab(&mut self, t: &Tile, index: usize, pane: PaneId) -> DomNode {
        let drag = self.look.drag;
        let mut class = String::from("wb-tab");
        if t.active == Some(pane) {
            class.push_str(" on");
        }
        if drag.is_some_and(|d| d.pane == pane) {
            class.push_str(" dragging");
        }
        let others = drag.is_some_and(|d| d.pane != pane);
        if others
            && matches!(drag.and_then(|d| d.hover), Some(Drop::Insert { tile, index: Some(i) }) if tile == t.id && i == index)
        {
            class.push_str(" into");
        }
        let mut tab = self.node(Role::Tab { tile: t.id, pane }, "button", &class);
        tab.attrs.insert("type".into(), "button".into());
        tab.attrs.insert("role".into(), "tab".into());
        tab.attrs
            .insert("aria-selected".into(), (t.active == Some(pane)).to_string());
        tab.listens = std::iter::once(event::CLICK).chain(PRESS).collect();
        tab.kids = vec![DomNode::text(&self.title(pane))];
        if let Some(p) = self
            .look
            .panes
            .iter()
            .find(|p| p.id == pane)
            .filter(|p| !p.tip.is_empty())
        {
            tab.attrs.insert("title".into(), p.tip.clone());
        }
        tab
    }

    fn zone(&mut self, tile: u32, zone: Zone) -> DomNode {
        let name = match zone {
            Zone::Center => "center",
            Zone::Edge(Side::Left) => "left",
            Zone::Edge(Side::Right) => "right",
            Zone::Edge(Side::Top) => "top",
            Zone::Edge(Side::Bottom) => "bottom",
        };
        let on = matches!(self.look.drag.and_then(|d| d.hover), Some(Drop::Zone { tile: t, zone: z }) if t == tile && z == zone);
        self.node(
            Role::Zone { tile, zone },
            "div",
            &format!("wb-zone {name}{}", if on { " on" } else { "" }),
        )
    }

    /// The Views button, and while its menu is open the menu with a backdrop that closes it.
    fn views_button(&mut self, anchor: Anchor) -> DomNode {
        let big = anchor == Anchor::Empty;
        let mut wrap = element("div", "wb-views-wrap");
        let mut button = self.node(
            Role::Views(anchor),
            "button",
            if big { "wb-views-btn big" } else { "wb-views-btn" },
        );
        button.attrs.insert("type".into(), "button".into());
        button.attrs.insert("aria-haspopup".into(), "menu".into());
        button
            .attrs
            .insert("aria-expanded".into(), (self.look.menu == Some(anchor)).to_string());
        button
            .attrs
            .insert("title".into(), "Choose which views are open".into());
        button.listens = vec![event::CLICK];
        button.kids = vec![DomNode::text("Views")];
        wrap.kids.push(button);
        if self.look.menu == Some(anchor) {
            let mut backdrop = self.node(Role::Backdrop, "div", "wb-backdrop");
            backdrop.listens = vec![event::CLICK];
            let class = if anchor == Anchor::Foot {
                "wb-menu up"
            } else {
                "wb-menu"
            };
            let mut menu = element("div", class);
            menu.attrs.insert("role".into(), "menu".into());
            let open = self.look.layout.open_views();
            for p in self.look.panes {
                let checked = open.contains(&p.id);
                let mut item = self.node(Role::MenuItem(p.id), "button", "wb-menu-item");
                item.attrs.insert("type".into(), "button".into());
                item.attrs.insert("role".into(), "menuitemcheckbox".into());
                item.attrs.insert("aria-checked".into(), checked.to_string());
                item.listens = vec![event::CLICK];
                item.kids = vec![DomNode::text(&p.title)];
                menu.kids.push(item);
            }
            let mut reset = self.node(Role::Reset, "button", "wb-menu-item reset");
            reset.attrs.insert("type".into(), "button".into());
            reset.attrs.insert("role".into(), "menuitem".into());
            reset.listens = vec![event::CLICK];
            reset.kids = vec![DomNode::text("Reset layout")];
            menu.kids.push(reset);
            wrap.kids.push(backdrop);
            wrap.kids.push(menu);
        }
        wrap
    }

    /// No pane is open: why, and the Views button, larger.
    fn empty(&mut self) -> DomNode {
        let mut out = element("div", "wb-empty");
        let mut say = element("p", "wb-note");
        say.kids = vec![DomNode::text("Every view is closed.")];
        out.kids = vec![say, self.views_button(Anchor::Empty)];
        out
    }

    /// The one-column layout: each open pane under a title bar with its x, and the Views button at the foot.
    fn column(&mut self) -> Vec<DomNode> {
        let mut out = Vec::new();
        for pane in self.look.layout.open_views() {
            let mut section = element("section", "wb-section");
            let mut bar = element("div", "wb-section-bar");
            let mut title = element("span", "wb-section-title");
            title.kids = vec![DomNode::text(&self.title(pane))];
            let mut close = self.node(Role::Close(pane), "button", "wb-close");
            close.attrs.insert("type".into(), "button".into());
            close
                .attrs
                .insert("aria-label".into(), format!("Close {}", self.title(pane)));
            close.listens = vec![event::CLICK];
            close.kids = vec![DomNode::text("\u{d7}")];
            bar.kids = vec![title, close];
            let body = self.node(Role::Section(pane), "div", "wb-body");
            section.kids = vec![bar, body];
            section.key = Some(format!("section{pane}"));
            out.push(section);
        }
        let mut foot = element("div", "wb-foot");
        foot.kids = vec![self.views_button(Anchor::Foot)];
        out.push(foot);
        out
    }
}
