//! The dock: the layout a person arranges, drawn as nodes the page shows, and what they do to it (a tab clicked or dragged,
//! a gutter dragged, a Views choice). It names no pane: the caller passes the list (`set_panes`), with each pane's tab title
//! and the fixed node that holds what it shows, and may change the list at any time.
//!
//! The diff draws the frame only (`dock_draw.rs`). A pane's host is never inside it: after the diff the host is moved
//! into its body, or into the stash when its pane is closed, and a host whose body the diff is about to remove is moved to
//! the stash first, in the same frame, so a textarea or a custom element keeps its state.
//!
//! The arrangement is kept through the page's storage under a key the caller names: asked for once (`use_key`), written
//! on each change. It is not logged and not state of the thing built.

use super::dock_draw::{Anchor, Drop, Role};
use super::dock_events::Gesture;
use super::dock_model::{Layout, PaneId, Side};
use std::collections::{BTreeMap, HashMap, HashSet};
use wb_abi::Request;
use wb_abi::schema::store_status;
use wb_ui::dom::DomNode;
use wb_ui::view::View;

pub use super::dock_draw::Pane;

/// The nodes the dock works in, all the caller's: the page makes them and names their ids.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    /// The node the dock's frame is made in.
    pub host: u32,
    /// A hidden node a closed pane's host waits in.
    pub stash: u32,
    /// The ids the frame's nodes take: `first..first + span`.
    pub first: u32,
    pub span: u32,
}

/// Where a pane's host is now, as far as the dock has moved it.
#[derive(Clone, Copy, Debug)]
pub(super) struct Placed {
    pub(super) parent: u32,
    pub(super) hidden: bool,
}

pub struct Dock {
    pub(super) place: Place,
    pub(super) default: Layout,
    pub(super) layout: Layout,
    pub(super) panes: Vec<Pane>,
    pub(super) narrow: bool,
    pub(super) menu: Option<Anchor>,
    pub(super) gesture: Gesture,
    pub(super) hover: Option<Drop>,
    pub(super) view: View,
    /// The role of each node of the frame the page holds, by node id.
    pub(super) roles: HashMap<u32, Role>,
    /// The body node of each open pane, and every body's id.
    pub(super) body_of: HashMap<PaneId, u32>,
    pub(super) bodies: HashSet<u32>,
    /// Where each pane host is, by host node id.
    pub(super) placed: BTreeMap<u32, Placed>,
    pub(super) key: Option<String>,
    /// What the page held under the key, kept so that panes that arrive later (a view the Program declares) find their saved
    /// places; dropped once the person arranges anything.
    pub(super) stored_raw: Option<Vec<u8>>,
    /// Panes that join the tile of another when the arrangement has not seen them: `(pane, the pane whose tile it joins)`.
    pub(super) tabbed: Vec<(PaneId, PaneId)>,
    /// The pane a pane new to the arrangement opens beside (`set_panes_placing`).
    pub(super) beside: PaneId,
    /// The tag of the storage read out, if any, and whether the person has changed the layout since the question.
    pub(super) asked: Option<u32>,
    pub(super) tags: u32,
    pub(super) touched: bool,
    pub(super) saved: bool,
    pub(super) requests: Vec<Request>,
    pub(super) dirty: bool,
}

impl Dock {
    /// A dock with no panes, that arranges them as `default` until a person does otherwise.
    pub fn new(place: Place, default: Layout) -> Dock {
        Dock {
            view: View::new(place.host, place.first, place.span),
            place,
            layout: default.clone(),
            default,
            panes: Vec::new(),
            narrow: false,
            menu: None,
            gesture: Gesture::Idle,
            hover: None,
            roles: HashMap::new(),
            body_of: HashMap::new(),
            bodies: HashSet::new(),
            placed: BTreeMap::new(),
            key: None,
            stored_raw: None,
            tabbed: Vec::new(),
            beside: 0,
            asked: None,
            tags: 0,
            touched: false,
            saved: true,
            requests: Vec::new(),
            dirty: false,
        }
    }

    pub(super) fn known(&self) -> Vec<PaneId> {
        self.panes.iter().map(|p| p.id).collect()
    }

    /// The panes there are now, in the Views menu's order. A pane not in the list is dropped from the layout, one new to it
    /// opens in the first tile, and a pane the person closed stays closed. A new pane's host waits in the stash.
    pub fn set_panes(&mut self, panes: Vec<Pane>) {
        self.hold(panes);
        let known = self.known();
        self.layout = std::mem::take(&mut self.layout).normalize(&known);
        self.default = std::mem::take(&mut self.default).normalize(&known);
        self.menu = None;
        self.dirty = true;
    }

    /// As `set_panes`, for a list that changes while the page runs, with `default` the arrangement for the new list. A layout
    /// still at the default (or the saved one, which is read again against the new list) takes it whole; one a person made
    /// keeps its places, drops the panes that are gone, and opens each pane it has never heard of: one named in `tabbed` as a
    /// tab in the tile of the pane it names, any other beside `beside` (the first splits that pane's tile to the right and the
    /// rest join it as tabs). A saved arrangement that predates a pane places it the same way.
    pub fn set_panes_placing(
        &mut self,
        panes: Vec<Pane>,
        default: Layout,
        beside: PaneId,
        tabbed: &[(PaneId, PaneId)],
    ) {
        let at_default = !self.touched && self.layout == self.default.clone().normalize(&self.known());
        self.hold(panes);
        self.tabbed = tabbed.to_vec();
        let known = self.known();
        self.default = default.normalize(&known);
        self.menu = None;
        self.dirty = true;
        self.beside = beside;
        if !self.touched
            && let Some(raw) = self.stored_raw.clone()
        {
            self.layout = self.read_stored(&raw);
            return;
        }
        if at_default {
            self.layout = self.default.clone();
            return;
        }
        let kept: Vec<PaneId> = known.iter().copied().filter(|&p| self.layout.knows(p)).collect();
        let layout = std::mem::take(&mut self.layout).normalize(&kept);
        let fresh: Vec<PaneId> = known.iter().copied().filter(|p| !kept.contains(p)).collect();
        self.layout = self.place_fresh(layout, &fresh);
    }

    /// A stored arrangement read against the panes now: the panes it names keep their places, the ones it has never heard
    /// of are placed as `place_fresh` says.
    pub(super) fn read_stored(&self, raw: &[u8]) -> Layout {
        let known = self.known();
        let seen: Vec<PaneId> = known
            .iter()
            .copied()
            .filter(|&p| super::dock_store::mentions(raw, p))
            .collect();
        if seen.is_empty() || seen.len() == known.len() {
            return Layout::deserialize(raw, &known, &self.default);
        }
        let fresh: Vec<PaneId> = known.iter().copied().filter(|p| !seen.contains(p)).collect();
        self.place_fresh(Layout::deserialize(raw, &seen, &self.default), &fresh)
    }

    fn place_fresh(&self, mut layout: Layout, fresh: &[PaneId]) -> Layout {
        let known = self.known();
        let mut home: Option<u32> = None;
        for &p in fresh {
            let tab_of = self.tabbed.iter().find(|(t, _)| *t == p).map(|(_, with)| *with);
            let tile = tab_of.and_then(|w| layout.tile_of(w).map(|t| t.id));
            layout = match (tile, home, layout.tile_of(self.beside).map(|t| t.id)) {
                (Some(t), _, _) => layout.move_view(p, t, None, &known),
                (None, Some(t), _) => layout.move_view(p, t, None, &known),
                (None, None, Some(t)) => layout.split_with(p, t, Side::Right, &known),
                (None, None, None) => layout.move_view(p, 1, None, &known),
            };
            if tile.is_none() {
                home = home.or_else(|| layout.tile_of(p).map(|t| t.id));
            }
        }
        layout.normalize(&known)
    }

    /// Changes the tabs' titles (a count in one), for the same panes: the layout, the menu and a gesture are untouched.
    /// A list of other panes is `set_panes`' business and is ignored here.
    pub fn retitle(&mut self, panes: Vec<Pane>) {
        let same = panes.len() == self.panes.len()
            && panes
                .iter()
                .zip(&self.panes)
                .all(|(a, b)| a.id == b.id && a.host == b.host);
        if same && panes != self.panes {
            self.panes = panes;
            self.dirty = true;
        }
    }

    fn hold(&mut self, panes: Vec<Pane>) {
        for p in &panes {
            self.placed.entry(p.host).or_insert(Placed {
                parent: self.place.stash,
                hidden: false,
            });
        }
        self.panes = panes;
    }

    /// The panes, in the Views menu's order.
    pub fn panes(&self) -> &[Pane] {
        &self.panes
    }

    /// The key the arrangement is kept under.
    pub fn key(&self) -> Option<&str> {
        self.key.as_deref()
    }

    /// The tag of the storage read the page has not answered.
    pub fn pending_read(&self) -> Option<u32> {
        self.asked
    }

    /// The arrangement is kept under `key` from now on: the layout goes back to the default, and the page is asked for what
    /// it holds under the key (`stored` answers). Nothing is written before a person changes the layout.
    pub fn use_key(&mut self, key: &str) {
        self.tags += 1;
        self.asked = Some(self.tags);
        self.key = Some(key.to_owned());
        self.stored_raw = None;
        self.touched = false;
        self.saved = true;
        self.layout = self.default.clone().normalize(&self.known());
        self.requests.push(Request::StorageGet {
            key: key.to_owned(),
            tag: self.tags,
        });
        self.dirty = true;
    }

    /// The page's answer to the storage read. Taken only if no one has arranged anything since the question; garbage is the
    /// default.
    pub fn stored(&mut self, tag: u32, status: u32, bytes: &[u8]) -> bool {
        if self.asked != Some(tag) {
            return false;
        }
        self.asked = None;
        if self.touched || status != store_status::FOUND {
            return false;
        }
        self.stored_raw = Some(bytes.to_vec());
        let layout = self.read_stored(bytes);
        let changed = layout != self.layout;
        self.layout = layout;
        self.dirty |= changed;
        changed
    }

    pub fn layout(&self) -> &Layout {
        &self.layout
    }

    pub fn narrow(&self) -> bool {
        self.narrow
    }

    /// The frame the page holds.
    pub fn dom(&self) -> Option<&DomNode> {
        self.view.dom()
    }

    /// The requests made since the last call (storage).
    pub fn take_requests(&mut self) -> Vec<Request> {
        std::mem::take(&mut self.requests)
    }

    pub(super) fn role(&self, node: u32) -> Option<Role> {
        self.roles.get(&node).copied()
    }

    /// Takes a new layout: kept for the next visit, and drawn.
    pub(super) fn arrange(&mut self, layout: Layout) {
        if layout == self.layout {
            return;
        }
        self.layout = layout;
        self.touched = true;
        self.stored_raw = None;
        self.saved = false;
        self.dirty = true;
        if !matches!(self.gesture, Gesture::Gutter { .. }) {
            self.save();
        }
    }

    pub(super) fn save(&mut self) {
        if self.saved {
            return;
        }
        self.saved = true;
        if let Some(key) = &self.key {
            self.requests.push(Request::StorageSet {
                key: key.clone(),
                bytes: self.layout.serialize().into_bytes(),
            });
        }
    }

    /// Brings `pane` to the front of its tile, opening it first when a person closed it (a book link's `show`). False when
    /// the dock has no such pane.
    pub fn show_pane(&mut self, pane: PaneId) -> bool {
        let known = self.known();
        if !known.contains(&pane) {
            return false;
        }
        let mut layout = self.layout.clone();
        if layout.tile_of(pane).is_none() {
            layout = layout.toggle_view(pane, None, &known);
        }
        if let Some(tile) = layout.tile_of(pane).map(|t| t.id) {
            layout = layout.activate(tile, pane);
        }
        self.arrange(layout);
        self.dirty = true;
        true
    }

    /// A click on a node the dock made. True when the page changed.
    pub fn click(&mut self, node: u32) -> bool {
        let known = self.known();
        match self.role(node) {
            Some(Role::Tab { tile, pane }) => self.arrange(self.layout.activate(tile, pane)),
            Some(Role::Views(a)) => self.menu = if self.menu == Some(a) { None } else { Some(a) },
            Some(Role::MenuItem(pane)) => {
                let tile = match self.menu {
                    Some(Anchor::Tile(t)) => Some(t),
                    _ => None,
                };
                self.menu = None;
                self.arrange(self.layout.toggle_view(pane, tile, &known));
            }
            Some(Role::Reset) => {
                self.menu = None;
                self.arrange(self.default.clone().normalize(&known));
            }
            Some(Role::Backdrop) => self.menu = None,
            Some(Role::Close(pane)) => self.arrange(self.layout.close_view(pane, &known)),
            _ => return false,
        }
        self.dirty = true;
        true
    }
}
