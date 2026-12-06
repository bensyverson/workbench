//! Where every box goes: widths first, then heights and places, so wrapped text can make its box taller.
//!
//! A box is "definite" on an axis when its size there does not come from its content. Fill children share what is
//! left of a definite box; in a box that is as large as its content they take their content's size.

use crate::measure::{LINE, Measure, text_width, truncate, wrap};
use crate::node::{Node, NodeType};
use crate::ui::child_path;
use crate::values::{Size, round};

pub const BAR: f64 = 15.0;
/// The width of a scroll bar, kept at the right of every box with `scroll`: a page's bar must be exactly this.
pub const SCROLLBAR: f64 = 8.0;
pub const BUTTON_PAD: f64 = 8.0;
pub const BUTTON_HEIGHT: f64 = 19.0;
pub const TAB_PAD: f64 = 6.0;
pub const TAB_HEIGHT: f64 = 19.0;

/// A box while it is being solved, in an arena: a box is named by its index in `Layout::items`.
pub struct Work<'a> {
    pub node: &'a Node,
    pub path: String,
    pub parent: Option<usize>,
    pub col: usize,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub def_w: bool,
    pub def_h: bool,
    pub children: Vec<usize>,
    /// A text's or a button's shown strings.
    pub lines: Vec<String>,
    pub columns: Vec<f64>,
    natural: Option<f64>,
    content: Option<f64>,
}

pub struct Layout<'a> {
    pub items: Vec<Work<'a>>,
    pub measure: &'a dyn Measure,
}

pub fn sum(list: impl IntoIterator<Item = f64>) -> f64 {
    list.into_iter().sum()
}
pub fn max(list: impl IntoIterator<Item = f64>) -> f64 {
    list.into_iter().fold(0.0, f64::max)
}
pub fn gaps(count: usize, gap: f64) -> f64 {
    count.saturating_sub(1) as f64 * gap
}
fn clean(s: &str) -> String {
    s.replace('\t', " ")
}
pub fn one_line(s: &str) -> String {
    clean(s).replace("\r\n", " ").replace('\n', " ")
}

/// A box's `pad` as (sides, top and bottom).
pub fn pads(node: &Node) -> (f64, f64) {
    node.props.pads()
}

/// The width a box keeps from its children for its scroll bar, whether or not it has one yet, so nothing moves when a
/// list grows.
pub fn gutter(node: &Node) -> f64 {
    if node.props.scroll() { SCROLLBAR } else { 0.0 }
}

pub fn width_of(node: &Node) -> Size {
    node.props.width().unwrap_or(match node.kind {
        NodeType::Row
        | NodeType::Col
        | NodeType::Grid
        | NodeType::GridRow
        | NodeType::Tabs
        | NodeType::Slider
        | NodeType::Meter => Size::Fill,
        _ => Size::Fit,
    })
}

pub fn height_of(node: &Node) -> Size {
    node.props.height().unwrap_or(match node.kind {
        NodeType::Slider | NodeType::Meter => Size::Px(BAR),
        _ => Size::Fit,
    })
}

pub fn strip_width(m: &dyn Measure, node: &Node) -> f64 {
    sum(node.props.labels().iter().map(|l| text_width(m, l) + 2.0 * TAB_PAD))
}

fn offset(how: Option<&str>, spare: f64) -> f64 {
    if spare <= 0.0 {
        0.0
    } else {
        match how {
            Some("center") => (spare / 2.0).floor(),
            Some("end") => spare,
            _ => 0.0,
        }
    }
}

/// The sizes of things side by side along one axis: `room` is what the box has for them, gaps taken out.
fn share(items: &[(Size, f64)], room: f64, definite: bool) -> Vec<f64> {
    let mut taken: Vec<f64> = items
        .iter()
        .map(|&(s, natural)| {
            if let Size::Px(n) = s {
                n
            } else if s.weight() > 0.0 {
                0.0
            } else {
                natural
            }
        })
        .collect();
    let filling: Vec<(usize, f64, f64)> = items
        .iter()
        .enumerate()
        .filter(|(_, (s, _))| s.weight() > 0.0)
        .map(|(at, &(s, natural))| (at, s.weight(), natural))
        .collect();
    if !definite && sum(taken.iter().copied()) + sum(filling.iter().map(|f| f.2)) <= room {
        for f in &filling {
            taken[f.0] = f.2;
        }
        return taken;
    }
    let spare = (room - sum(taken.iter().copied())).floor().max(0.0);
    let weights = sum(filling.iter().map(|f| f.1));
    let mut left = spare;
    for f in &filling {
        taken[f.0] = (spare * f.1 / weights).floor();
        left -= taken[f.0];
    }
    for f in &filling {
        if left > 0.0 {
            taken[f.0] += 1.0;
            left -= 1.0;
        }
    }
    taken
}

impl<'a> Layout<'a> {
    fn add(&mut self, node: &'a Node, path: String, parent: Option<usize>, col: usize) -> usize {
        let id = self.items.len();
        self.items.push(Work {
            node,
            path: path.clone(),
            parent,
            col,
            x: 0.0,
            y: 0.0,
            w: 0.0,
            h: 0.0,
            def_w: false,
            def_h: false,
            children: Vec::new(),
            lines: Vec::new(),
            columns: Vec::new(),
            natural: None,
            content: None,
        });
        for (child, i) in node.kids() {
            let at = self.add(child, child_path(&path, child, i), Some(id), i);
            self.items[id].children.push(at);
        }
        id
    }

    fn natural_width(&mut self, id: usize) -> f64 {
        if let Some(n) = self.items[id].natural {
            return n;
        }
        let n = self.wanted_width(id);
        self.items[id].natural = Some(n);
        n
    }

    fn wanted_width(&mut self, id: usize) -> f64 {
        let node = self.items[id].node;
        let size = width_of(node);
        if let Size::Px(n) = size {
            return n;
        }
        let m = self.measure;
        let (x, _) = pads(node);
        let gap = node.props.gap();
        let children = self.items[id].children.clone();
        match node.kind {
            NodeType::Text if node.props.flag("wrap") => max(clean(&node.text).split('\n').map(|l| text_width(m, l))),
            NodeType::Text => text_width(m, &one_line(&node.text)),
            NodeType::Button => text_width(m, &one_line(&node.text)) + 2.0 * BUTTON_PAD,
            NodeType::Space | NodeType::Slider | NodeType::Meter => 0.0,
            NodeType::Row => {
                let kids: Vec<f64> = children.iter().map(|&c| self.natural_width(c)).collect();
                sum(kids.iter().copied()) + gaps(kids.len(), gap) + 2.0 * x + gutter(node)
            }
            NodeType::Col => max(children.iter().map(|&c| self.natural_width(c))) + 2.0 * x + gutter(node),
            NodeType::Tabs => strip_width(m, node).max(max(children.iter().map(|&c| self.natural_width(c)))),
            NodeType::GridRow => sum(children.iter().map(|&c| self.natural_width(c))),
            NodeType::Grid => {
                let columns = self.natural_columns(id);
                sum(columns.iter().copied()) + gaps(columns.len(), gap) + 2.0 * x
            }
        }
    }

    fn natural_columns(&mut self, id: usize) -> Vec<f64> {
        let cells: Vec<usize> = self.items[id]
            .children
            .iter()
            .flat_map(|&r| self.items[r].children.clone())
            .collect();
        let sizes = self.items[id].node.props.columns();
        sizes
            .iter()
            .enumerate()
            .map(|(col, size)| match size {
                Size::Px(n) => *n,
                _ => max(cells
                    .iter()
                    .filter(|&&c| self.items[c].col == col)
                    .copied()
                    .collect::<Vec<_>>()
                    .into_iter()
                    .map(|c| self.natural_width(c))),
            })
            .collect()
    }

    /// A width across a box: fixed as asked, fill all of it, fit no wider than it.
    fn across(&mut self, id: usize, room: f64) {
        let size = width_of(self.items[id].node);
        let w = match size {
            Size::Px(n) => n,
            s if s.weight() > 0.0 => room,
            _ => self.natural_width(id).min(room),
        };
        self.items[id].w = w;
        self.items[id].def_w = size != Size::Fit;
    }

    /// Gives a box's descendants their widths; the box has its own.
    fn widths(&mut self, id: usize) {
        let node = self.items[id].node;
        let (padx, _) = pads(node);
        let inner = (self.items[id].w - 2.0 * padx - gutter(node)).max(0.0);
        let gap = node.props.gap();
        let children = self.items[id].children.clone();
        let def_w = self.items[id].def_w;
        match node.kind {
            NodeType::Row => {
                let items: Vec<(Size, f64)> = children
                    .iter()
                    .map(|&c| {
                        let size = width_of(self.items[c].node);
                        let natural = self.natural_width(c);
                        (size, if size == Size::Fit { natural.min(inner) } else { natural })
                    })
                    .collect();
                let got = share(&items, inner - gaps(items.len(), gap), def_w);
                for (i, &c) in children.iter().enumerate() {
                    let size = items[i].0;
                    self.items[c].w = got[i];
                    self.items[c].def_w = matches!(size, Size::Px(_)) || (size.weight() > 0.0 && def_w);
                }
            }
            NodeType::Grid => {
                let sizes = node.props.columns();
                let natural = self.natural_columns(id);
                let items: Vec<(Size, f64)> = sizes.iter().enumerate().map(|(i, &s)| (s, natural[i])).collect();
                let columns = share(&items, inner - gaps(sizes.len(), gap), def_w);
                for &row in &children {
                    self.items[row].w = inner.max(sum(columns.iter().copied()) + gaps(columns.len(), gap));
                    self.items[row].def_w = true;
                    for c in self.items[row].children.clone() {
                        let col = self.items[c].col;
                        self.across(c, columns[col]);
                    }
                }
                self.items[id].columns = columns;
            }
            NodeType::GridRow => {}
            _ => {
                for &c in &children {
                    self.across(c, inner);
                }
            }
        }
        for c in children {
            self.widths(c);
        }
    }

    /// The lines a text shows at its width.
    fn text_lines(&self, id: usize) -> Vec<String> {
        let b = &self.items[id];
        let m = self.measure;
        if !b.node.props.flag("wrap") {
            return vec![truncate(m, &one_line(&b.node.text), b.w).0];
        }
        if b.w <= 0.0 {
            return Vec::new();
        }
        let all: Vec<String> = clean(&b.node.text)
            .split('\n')
            .flat_map(|s| {
                if s.is_empty() {
                    vec![String::new()]
                } else {
                    wrap(m, s, b.w)
                }
            })
            .collect();
        match b.node.props.number("maxLines") {
            Some(n) if all.len() as f64 > n => {
                let n = n as usize;
                let mut shown: Vec<String> = all[..n].to_vec();
                shown[n - 1] = truncate(m, &format!("{}…", shown[n - 1]), b.w).0;
                shown
            }
            _ => all,
        }
    }

    /// The height a box takes in its parent's column, at its width.
    fn natural_height(&mut self, id: usize) -> f64 {
        match height_of(self.items[id].node) {
            Size::Px(n) => n,
            _ => self.content_height(id),
        }
    }

    /// What a box's content needs, whatever height it was given. Widths are settled before the first call.
    pub fn content_height(&mut self, id: usize) -> f64 {
        if let Some(n) = self.items[id].content {
            return n;
        }
        let n = self.wanted_height(id);
        self.items[id].content = Some(n);
        n
    }

    fn wanted_height(&mut self, id: usize) -> f64 {
        let node = self.items[id].node;
        let (_, y) = pads(node);
        let gap = node.props.gap();
        let children = self.items[id].children.clone();
        match node.kind {
            NodeType::Text => self.text_lines(id).len() as f64 * LINE,
            NodeType::Button => BUTTON_HEIGHT,
            NodeType::Slider | NodeType::Meter => BAR,
            NodeType::Space => 0.0,
            NodeType::Row => max(children.iter().map(|&c| self.natural_height(c))) + 2.0 * y,
            NodeType::GridRow => max(children.iter().map(|&c| self.natural_height(c))),
            NodeType::Col | NodeType::Grid => {
                sum(children.iter().map(|&c| self.natural_height(c))) + gaps(children.len(), gap) + 2.0 * y
            }
            NodeType::Tabs => TAB_HEIGHT + max(children.iter().map(|&c| self.natural_height(c))),
        }
    }

    /// A height across a box: fixed as asked, fill all of it, fit its content.
    fn upright(&mut self, id: usize, room: f64) {
        let size = height_of(self.items[id].node);
        let h = match size {
            Size::Px(n) => n,
            s if s.weight() > 0.0 => room,
            _ => self.content_height(id),
        };
        self.items[id].h = h;
        self.items[id].def_h = size != Size::Fit;
    }

    /// Gives a box's descendants their heights and places; the box has its own.
    fn places(&mut self, id: usize) {
        let node = self.items[id].node;
        let (padx, pady) = pads(node);
        let gap = node.props.gap();
        let (bx, by, bw, bh) = (self.items[id].x, self.items[id].y, self.items[id].w, self.items[id].h);
        let inner = (
            bx + padx,
            by + pady,
            (bw - 2.0 * padx - gutter(node)).max(0.0),
            (bh - 2.0 * pady).max(0.0),
        );
        let justify = node.props.text("justifyContent");
        let align_items = node.props.text("alignItems");
        let scroll = node.props.scroll();
        let kids = self.items[id].children.clone();
        let overfull = scroll && self.content_height(id) > bh;
        match node.kind {
            NodeType::Col => {
                let items: Vec<(Size, f64)> = kids
                    .iter()
                    .map(|&c| (height_of(self.items[c].node), self.natural_height(c)))
                    .collect();
                // A scrolling box whose content is taller than it has nothing left to share.
                let definite = self.items[id].def_h && !overfull;
                let got = if definite || !scroll {
                    share(&items, inner.3 - gaps(items.len(), gap), definite)
                } else {
                    items
                        .iter()
                        .map(|&(s, natural)| if let Size::Px(n) = s { n } else { natural })
                        .collect()
                };
                for (i, &c) in kids.iter().enumerate() {
                    self.items[c].h = got[i];
                    self.items[c].def_h = matches!(items[i].0, Size::Px(_)) || (items[i].0.weight() > 0.0 && definite);
                }
            }
            NodeType::Row => {
                let room = if overfull {
                    self.content_height(id) - 2.0 * pady
                } else {
                    inner.3
                };
                for &c in &kids {
                    self.upright(c, room);
                }
            }
            NodeType::Tabs => {
                for &c in &kids {
                    self.upright(c, (bh - TAB_HEIGHT).max(0.0));
                }
            }
            _ => {}
        }
        match node.kind {
            NodeType::Row | NodeType::Col => {
                let row = node.kind == NodeType::Row;
                let along = |s: &Self, c: usize| if row { s.items[c].w } else { s.items[c].h };
                let spare = (if row { inner.2 } else { inner.3 })
                    - sum(kids.iter().map(|&c| along(self, c)))
                    - gaps(kids.len(), gap);
                let between = if justify == Some("space_between") && spare > 0.0 && kids.len() > 1 {
                    spare / (kids.len() - 1) as f64
                } else {
                    0.0
                };
                let mut at = (if row { inner.0 } else { inner.1 }) + offset(justify, spare);
                for &c in &kids {
                    if row {
                        self.items[c].x = round(at);
                        self.items[c].y = inner.1 + offset(align_items, inner.3 - self.items[c].h);
                    } else {
                        self.items[c].y = round(at);
                        self.items[c].x = inner.0 + offset(align_items, inner.2 - self.items[c].w);
                    }
                    at += along(self, c) + gap + between;
                }
            }
            NodeType::Grid => {
                let mut y = inner.1;
                let columns = self.items[id].columns.clone();
                for &r in &kids {
                    self.items[r].x = inner.0;
                    self.items[r].y = y;
                    let h = self.content_height(r);
                    self.items[r].h = h;
                    y += h + gap;
                    for c in self.items[r].children.clone() {
                        self.upright(c, h);
                        let col = self.items[c].col;
                        self.items[c].x = inner.0 + sum(columns[..col].iter().copied()) + col as f64 * gap;
                        self.items[c].y = self.items[r].y;
                    }
                }
            }
            NodeType::Tabs => {
                for &c in &kids {
                    self.items[c].x = bx;
                    self.items[c].y = by + TAB_HEIGHT;
                }
            }
            _ => {}
        }
        if node.kind == NodeType::Text {
            self.items[id].lines = self.text_lines(id);
        } else if node.kind == NodeType::Button {
            let room = (self.items[id].w - 2.0 * BUTTON_PAD).max(0.0);
            self.items[id].lines = vec![truncate(self.measure, &one_line(&node.text), room).0];
        }
        for c in kids {
            self.places(c);
        }
    }

    /// Where a line of `text` goes across a box, by its align.
    pub fn line_at(&self, id: usize, text: &str) -> (f64, f64, f64) {
        let b = &self.items[id];
        let w = text_width(self.measure, text);
        if b.node.kind == NodeType::Button {
            let x = b.x + BUTTON_PAD.max(((b.w - w) / 2.0).floor());
            return (x, b.y + ((b.h - LINE) / 2.0).floor(), w);
        }
        let spare = (b.w - (self.measure.width(text) - 1e-6).ceil()).max(0.0);
        (b.x + offset(b.node.props.text("align"), spare), b.y, w)
    }
}

/// Lays a tree out in a cell: the root is a child of a column the size of the cell.
pub fn layout<'a>(node: &'a Node, width: f64, height: f64, measure: &'a dyn Measure) -> Layout<'a> {
    let mut l = Layout {
        items: Vec::new(),
        measure,
    };
    l.add(node, node.kind.as_str().to_string(), None, 0);
    l.across(0, width);
    l.widths(0);
    l.upright(0, height);
    l.places(0);
    l
}
