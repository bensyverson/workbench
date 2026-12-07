//! The dock's layout as data, with no DOM (`dock.rs` draws it): tiles that hold tabbed panes, and splits of tiles in a row
//! or a column. Every operation takes a layout and returns a new, normalized one; the argument is never changed. A pane is
//! an opaque number: the model knows no pane's name, and the caller says which exist (`known`).
//!
//! A layout is a root and `closed`. `closed` names the panes the person closed, so that `normalize` can tell a pane they
//! closed from a pane the layout has never heard of (one that has just been added): the second opens in the first tile,
//! the first stays closed.

use std::collections::HashSet;

/// A pane, as the caller numbers them.
pub type PaneId = u32;

/// The least share of a split a kid may be dragged down to.
pub const MIN_FRACTION: f64 = 0.06;

/// What `serialize` writes, and the only version `deserialize` reads.
pub const VERSION: u32 = 1;

/// Node ids start over from the layout's own largest below this; a stored id at or above it is renumbered.
const ID_LIMIT: u32 = 1 << 31;

/// A layout nested deeper than this is not one a person drew.
pub const MAX_DEPTH: usize = 48;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Row,
    Col,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    Left,
    Right,
    Top,
    Bottom,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tile {
    pub id: u32,
    pub views: Vec<PaneId>,
    /// One of `views`, or `None` when there are none.
    pub active: Option<PaneId>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Split {
    pub id: u32,
    pub dir: Dir,
    pub kids: Vec<Node>,
    /// One share for each kid, summing to one.
    pub sizes: Vec<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    Tile(Tile),
    Split(Split),
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Layout {
    pub root: Option<Node>,
    pub closed: Vec<PaneId>,
}

impl Node {
    /// A tile of these panes, the first active, for building a layout (`normalize` repairs what is wrong with it).
    pub fn tile(id: u32, views: &[PaneId]) -> Node {
        Node::Tile(Tile {
            id,
            views: views.to_vec(),
            active: views.first().copied(),
        })
    }

    /// A split, for building a layout; `sizes` are shares, which `normalize` makes sum to one.
    pub fn split(id: u32, dir: Dir, kids: Vec<Node>, sizes: &[f64]) -> Node {
        Node::Split(Split {
            id,
            dir,
            kids,
            sizes: sizes.to_vec(),
        })
    }

    pub fn id(&self) -> u32 {
        match self {
            Node::Tile(t) => t.id,
            Node::Split(s) => s.id,
        }
    }

    fn collect<'a>(&'a self, out: &mut Vec<&'a Tile>) {
        match self {
            Node::Tile(t) => out.push(t),
            Node::Split(s) => s.kids.iter().for_each(|k| k.collect(out)),
        }
    }

    /// The largest node id the layout can keep: an id from `ID_LIMIT` up (a stored number no person's layout reaches) does
    /// not count, so `max_id() + 1` never overflows, and `unique_ids` gives such a node a new one.
    fn max_id(&self) -> u32 {
        let ok = |id: u32| if id < ID_LIMIT { id } else { 0 };
        match self {
            Node::Tile(t) => ok(t.id),
            Node::Split(s) => s.kids.iter().map(Node::max_id).fold(ok(s.id), u32::max),
        }
    }

    fn find_mut(&mut self, id: u32) -> Option<&mut Node> {
        if self.id() == id {
            return Some(self);
        }
        match self {
            Node::Tile(_) => None,
            Node::Split(s) => s.kids.iter_mut().find_map(|k| k.find_mut(id)),
        }
    }

    fn tiles_mut<'a>(&'a mut self, out: &mut Vec<&'a mut Tile>) {
        match self {
            Node::Tile(t) => out.push(t),
            Node::Split(s) => s.kids.iter_mut().for_each(|k| k.tiles_mut(out)),
        }
    }
}

impl Layout {
    pub fn new(root: Node) -> Layout {
        Layout {
            root: Some(root),
            closed: Vec::new(),
        }
    }

    /// The tiles in reading order.
    pub fn tiles(&self) -> Vec<&Tile> {
        let mut out = Vec::new();
        if let Some(r) = &self.root {
            r.collect(&mut out);
        }
        out
    }

    pub fn tile_of(&self, view: PaneId) -> Option<&Tile> {
        self.tiles().into_iter().find(|t| t.views.contains(&view))
    }

    /// Every open pane, in reading order.
    pub fn open_views(&self) -> Vec<PaneId> {
        self.tiles().iter().flat_map(|t| t.views.iter().copied()).collect()
    }

    /// Whether the layout has the pane, open or closed by a person.
    pub fn knows(&self, view: PaneId) -> bool {
        self.closed.contains(&view) || self.tile_of(view).is_some()
    }

    /// Every known pane, in `known`'s order, and whether it is open.
    pub fn choices(&self, known: &[PaneId]) -> Vec<(PaneId, bool)> {
        let open = self.open_views();
        known.iter().map(|&p| (p, open.contains(&p))).collect()
    }

    /// An id no node of the layout has.
    fn fresh_id(&self) -> u32 {
        self.root.as_ref().map_or(0, Node::max_id) + 1
    }

    fn tiles_mut(&mut self) -> Vec<&mut Tile> {
        let mut out = Vec::new();
        if let Some(r) = &mut self.root {
            r.tiles_mut(&mut out);
        }
        out
    }

    /// The layout made sound: only known panes, each once; no empty tile; a split of two kids or more, none of its own
    /// direction (those merge, their shares multiplied); shares that are positive and sum to one; every node id unique; each
    /// tile's active pane one it holds. A pane that is neither open nor in `closed` joins the first tile (or makes one).
    pub fn normalize(self, known: &[PaneId]) -> Layout {
        let mut placed = HashSet::new();
        let mut root = self.root.and_then(|n| fix(n, known, &mut placed, 0));
        if let Some(r) = &mut root {
            let mut next = r.max_id() + 1;
            unique_ids(r, &mut HashSet::new(), &mut next);
        }
        let mut closed: Vec<PaneId> = Vec::new();
        for v in self.closed {
            if known.contains(&v) && !placed.contains(&v) && !closed.contains(&v) {
                closed.push(v);
            }
        }
        let fresh: Vec<PaneId> = known
            .iter()
            .copied()
            .filter(|v| !placed.contains(v) && !closed.contains(v))
            .collect();
        let mut out = Layout { root, closed };
        if !fresh.is_empty() {
            if let Some(first) = out.tiles_mut().into_iter().next() {
                first.views.extend(fresh);
            } else {
                out.root = Some(Node::tile(1, &fresh));
            }
        }
        out
    }

    /// `view` out of whichever tile holds it, which may be left empty (`normalize` drops it), and out of `closed`.
    fn take_out(&mut self, view: PaneId) {
        if let Some(t) = self.tiles_mut().into_iter().find(|t| t.views.contains(&view)) {
            let i = t.views.iter().position(|&v| v == view).unwrap_or(0);
            t.views.remove(i);
            if t.active == Some(view) {
                t.active = t.views.get(i.min(t.views.len().saturating_sub(1))).copied();
            }
        }
        self.closed.retain(|&v| v != view);
    }

    /// Puts a pane in a tile, at an index (`None`: last), and makes it that tile's active pane. A closed pane opens. With no
    /// tile at all (everything closed) the pane makes the only tile.
    pub fn move_view(&self, view: PaneId, tile: u32, index: Option<usize>, known: &[PaneId]) -> Layout {
        if !known.contains(&view) {
            return self.clone();
        }
        let mut r = self.clone();
        if r.root.is_none() {
            r.closed.retain(|&v| v != view);
            r.root = Some(Node::tile(1, &[view]));
            return r.normalize(known);
        }
        let Some(Node::Tile(dst)) = r.root.as_mut().and_then(|n| n.find_mut(tile)) else {
            return self.clone();
        };
        if let Some(i) = dst.views.iter().position(|&v| v == view) {
            dst.views.remove(i);
            let j = index.map_or(dst.views.len(), |n| if n > i { n - 1 } else { n });
            dst.views.insert(j.min(dst.views.len()), view);
            dst.active = Some(view);
        } else {
            r.take_out(view);
            if let Some(Node::Tile(dst)) = r.root.as_mut().and_then(|n| n.find_mut(tile)) {
                let at = index.map_or(dst.views.len(), |n| n.min(dst.views.len()));
                dst.views.insert(at, view);
                dst.active = Some(view);
            }
        }
        r.normalize(known)
    }

    /// A pane in a tile of its own beside `tile`, on a side of it: half the room of the tile it splits. A pane alone in the
    /// tile it is dropped on does not move.
    pub fn split_with(&self, view: PaneId, tile: u32, side: Side, known: &[PaneId]) -> Layout {
        if !known.contains(&view) {
            return self.clone();
        }
        let mut r = self.clone();
        let (made_id, split_id) = (r.fresh_id(), r.fresh_id() + 1);
        match r.root.as_mut().and_then(|n| n.find_mut(tile)) {
            Some(Node::Tile(dst)) if !(dst.views.len() == 1 && dst.views[0] == view) => {}
            _ => return self.clone(),
        }
        r.take_out(view);
        let Some(node) = r.root.as_mut().and_then(|n| n.find_mut(tile)) else {
            return self.clone();
        };
        let made = Node::tile(made_id, &[view]);
        let old = node.clone();
        let before = matches!(side, Side::Left | Side::Top);
        let dir = if matches!(side, Side::Left | Side::Right) {
            Dir::Row
        } else {
            Dir::Col
        };
        let kids = if before { vec![made, old] } else { vec![old, made] };
        *node = Node::split(split_id, dir, kids, &[0.5, 0.5]);
        r.normalize(known)
    }

    pub fn close_view(&self, view: PaneId, known: &[PaneId]) -> Layout {
        if !known.contains(&view) || self.tile_of(view).is_none() {
            return self.clone();
        }
        let mut r = self.clone();
        r.take_out(view);
        r.closed.push(view);
        r.normalize(known)
    }

    /// What a choice in the Views menu does: an open pane closes, a closed one opens in `tile` (`None`: the first tile, or a
    /// tile of its own when none is open). An unknown pane changes nothing.
    pub fn toggle_view(&self, view: PaneId, tile: Option<u32>, known: &[PaneId]) -> Layout {
        if !known.contains(&view) {
            return self.clone();
        }
        if self.tile_of(view).is_some() {
            return self.close_view(view, known);
        }
        let at = tile.or_else(|| self.tiles().first().map(|t| t.id)).unwrap_or(0);
        self.move_view(view, at, None, known)
    }

    pub fn activate(&self, tile: u32, view: PaneId) -> Layout {
        let mut r = self.clone();
        if let Some(t) = r.tiles_mut().into_iter().find(|t| t.id == tile)
            && t.views.contains(&view)
        {
            t.active = Some(view);
        }
        r
    }

    /// The gutter after kid `i` of a split moved: kid `i` is `size`, and kid `i + 1` gives or takes the difference, so no
    /// other kid changes. Neither goes under `MIN_FRACTION`. A size that is not a number moves nothing.
    pub fn resize(&self, split: u32, i: usize, size: f64) -> Layout {
        let mut r = self.clone();
        if let Some(Node::Split(s)) = r.root.as_mut().and_then(|n| n.find_mut(split))
            && i + 1 < s.kids.len()
            && size.is_finite()
        {
            let pair = s.sizes[i] + s.sizes[i + 1];
            if pair >= 2.0 * MIN_FRACTION {
                let a = size.min(pair - MIN_FRACTION).max(MIN_FRACTION);
                s.sizes[i] = a;
                s.sizes[i + 1] = pair - a;
            }
        }
        r
    }
}

/// `n` made sound (see `Layout::normalize`); `None` when nothing is left of it.
fn fix(n: Node, known: &[PaneId], placed: &mut HashSet<PaneId>, depth: usize) -> Option<Node> {
    if depth > MAX_DEPTH {
        return None;
    }
    match n {
        Node::Tile(t) => {
            let views: Vec<PaneId> = t
                .views
                .into_iter()
                .filter(|v| known.contains(v) && placed.insert(*v))
                .collect();
            let first = *views.first()?;
            let active = t.active.filter(|a| views.contains(a)).unwrap_or(first);
            Some(Node::Tile(Tile {
                id: t.id,
                views,
                active: Some(active),
            }))
        }
        Node::Split(s) => {
            let given = s.kids.len();
            let (mut kids, mut sizes) = (Vec::new(), Vec::new());
            for (i, k) in s.kids.into_iter().enumerate() {
                let Some(f) = fix(k, known, placed, depth + 1) else {
                    continue;
                };
                let share = match s.sizes.get(i) {
                    Some(&x) if x.is_finite() && x > 0.0 => x,
                    _ => 1.0 / given as f64,
                };
                match f {
                    Node::Split(inner) if inner.dir == s.dir => {
                        for (kk, ss) in inner.kids.into_iter().zip(inner.sizes) {
                            kids.push(kk);
                            sizes.push(share * ss);
                        }
                    }
                    other => {
                        kids.push(other);
                        sizes.push(share);
                    }
                }
            }
            match kids.len() {
                0 => None,
                1 => kids.pop(),
                _ => Some(Node::Split(Split {
                    id: s.id,
                    dir: s.dir,
                    sizes: shares(sizes),
                    kids,
                })),
            }
        }
    }
}

/// Shares that sum to one, none under `MIN_FRACTION`: a total that is not a finite positive number (huge stored shares sum
/// to infinity) gives equal shares, and a share under the floor is raised to it.
fn shares(sizes: Vec<f64>) -> Vec<f64> {
    let n = sizes.len() as f64;
    let total: f64 = sizes.iter().sum();
    let mut out: Vec<f64> = if total.is_finite() && total > 0.0 {
        sizes.iter().map(|x| x / total).collect()
    } else {
        vec![1.0 / n; sizes.len()]
    };
    if out.iter().any(|x| *x < MIN_FRACTION) {
        // raise the small ones to the floor and take the difference from the rest, in proportion
        let floor = MIN_FRACTION.min(1.0 / n);
        let small: f64 = out.iter().filter(|x| **x < floor).map(|_| floor).sum();
        let big: f64 = out.iter().filter(|x| **x >= floor).sum();
        let scale = if big > 0.0 { (1.0 - small) / big } else { 1.0 };
        out = out.iter().map(|&x| if x < floor { floor } else { x * scale }).collect();
    }
    out
}

/// Gives a repeated node id a new one, parents before kids.
fn unique_ids(n: &mut Node, seen: &mut HashSet<u32>, next: &mut u32) {
    let id = match n {
        Node::Tile(t) => &mut t.id,
        Node::Split(s) => &mut s.id,
    };
    while *id >= ID_LIMIT || !seen.insert(*id) {
        *id = *next;
        *next += 1;
    }
    if let Node::Split(s) = n {
        s.kids.iter_mut().for_each(|k| unique_ids(k, seen, next));
    }
}
