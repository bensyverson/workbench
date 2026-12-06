//! What of a solved tree does not fit, box by box.

use crate::layout::{
    BUTTON_HEIGHT, BUTTON_PAD, Layout, TAB_HEIGHT, gaps, gutter, max, one_line, pads, strip_width, sum,
};
use crate::measure::{LINE, text_width};
use crate::node::NodeType;
use crate::values::{num, round, stringify};
use wb_base::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProblemKind {
    Overflow,
    Clipped,
    Empty,
    Squeezed,
    Unmeasured,
}

impl ProblemKind {
    pub fn as_str(self) -> &'static str {
        match self {
            ProblemKind::Overflow => "overflow",
            ProblemKind::Clipped => "clipped",
            ProblemKind::Empty => "empty",
            ProblemKind::Squeezed => "squeezed",
            ProblemKind::Unmeasured => "unmeasured",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    Wide,
    High,
}

impl Axis {
    pub fn as_str(self) -> &'static str {
        match self {
            Axis::Wide => "wide",
            Axis::High => "high",
        }
    }
}

/// One fault of one box. `excess` is how many px short, and orders repeats; `need` is the size wanted. `cell` marks a
/// root larger than the cell, which is not the same fault as content larger than the root. `column` is the width of
/// the grid column a box is wider than.
#[derive(Clone, Debug)]
pub struct Found {
    pub kind: ProblemKind,
    pub axis: Option<Axis>,
    pub cell: bool,
    pub column: Option<f64>,
    pub box_id: usize,
    pub detail: String,
    pub excess: f64,
    pub need: f64,
}

/// A bar narrower than this does not read as a number.
pub const MIN_BAR: f64 = 32.0;
/// The least height of a meter: a frame 2 px inside its box with the fill 1 px inside that, so under 7 px no fill shows.
pub const METER_HIGH: f64 = 7.0;
/// The least height of a slider: it is pressed over its whole box and shows a knob 3 px lower than it on a 3 px track;
/// 11 px, the type's size, leaves a knob that stands out and a strip a pointer can hit.
pub const SLIDER_HIGH: f64 = 11.0;

pub fn px(n: f64) -> String {
    num(round(n * 10.0) / 10.0)
}

/// A string as a message quotes it.
fn quote(s: &str) -> String {
    stringify(&Value::string(s))
}

impl Layout<'_> {
    /// The size a box's content needs, to compare with what the box has.
    fn needs(&self, id: usize) -> (f64, f64) {
        let b = &self.items[id];
        let node = b.node;
        let (padx, pady) = pads(node);
        let gap = node.props.gap();
        let ws = || b.children.iter().map(|&c| self.items[c].w);
        let hs = || b.children.iter().map(|&c| self.items[c].h);
        let n = b.children.len();
        match node.kind {
            NodeType::Row => (
                sum(ws()) + gaps(n, gap) + 2.0 * padx + gutter(node),
                max(hs()) + 2.0 * pady,
            ),
            NodeType::Col => (
                max(ws()) + 2.0 * padx + gutter(node),
                sum(hs()) + gaps(n, gap) + 2.0 * pady,
            ),
            NodeType::Tabs => (strip_width(self.measure, node).max(max(ws())), TAB_HEIGHT + max(hs())),
            NodeType::Grid => {
                // A cell wider than its column is the cell's own fault.
                let rows: Vec<f64> = b
                    .children
                    .iter()
                    .map(|&r| {
                        self.items[r]
                            .h
                            .max(max(self.items[r].children.iter().map(|&c| self.items[c].h)))
                    })
                    .collect();
                (
                    sum(b.columns.iter().copied()) + gaps(b.columns.len(), gap) + 2.0 * padx,
                    sum(rows.iter().copied()) + gaps(rows.len(), gap) + 2.0 * pady,
                )
            }
            // A line is wider than its box only where the box is narrower than a character or an ellipsis.
            NodeType::Text => (
                max(b.lines.iter().map(|l| self.measure.width(l))),
                b.lines.len() as f64 * LINE,
            ),
            NodeType::Button => (
                max(b.lines.iter().map(|l| {
                    if l.is_empty() {
                        0.0
                    } else {
                        self.measure.width(l) + 2.0 * BUTTON_PAD
                    }
                })),
                BUTTON_HEIGHT,
            ),
            // A bar holds nothing: its least size is judged by itself.
            NodeType::Slider | NodeType::Meter | NodeType::GridRow | NodeType::Space => (0.0, 0.0),
        }
    }

    /// The height of the header rows that stay at the top of a box that scrolls: the highest of its grids'.
    fn stuck(&self, id: usize) -> f64 {
        max(self.items[id].children.iter().map(|&c| {
            let child = &self.items[c];
            if child.node.props.scroll() {
                0.0
            } else if child.node.kind != NodeType::Grid {
                self.stuck(c)
            } else {
                sum(child
                    .children
                    .iter()
                    .filter(|&&r| self.items[r].node.props.flag("header"))
                    .map(|&r| self.items[r].h))
            }
        }))
    }

    fn visit(&self, id: usize, out: &mut Vec<Found>) {
        let b = &self.items[id];
        let node = b.node;
        let m = self.measure;
        let add = |out: &mut Vec<Found>, kind, detail: String, axis, excess, need| {
            out.push(Found {
                kind,
                axis,
                cell: false,
                column: None,
                box_id: id,
                detail,
                excess,
                need,
            });
        };
        let mut cut = false;
        let column = b
            .parent
            .filter(|&p| self.items[p].node.kind == NodeType::GridRow)
            .and_then(|p| self.items[p].parent)
            .and_then(|g| self.items[g].columns.get(b.col).copied());
        if let Some(column) = column
            && b.w > column + 0.01
        {
            out.push(Found {
                kind: ProblemKind::Overflow,
                axis: Some(Axis::Wide),
                cell: false,
                column: Some(column),
                box_id: id,
                detail: format!("{} px wide, its column has {}", px(b.w), px(column)),
                excess: b.w - column,
                need: b.w,
            });
        }
        if matches!(node.kind, NodeType::Text | NodeType::Button) {
            let whole = one_line(&node.text);
            let padding = if node.kind == NodeType::Button {
                2.0 * BUTTON_PAD
            } else {
                0.0
            };
            let meant =
                node.kind == NodeType::Text && (node.props.flag("wrap") || node.props.get("maxLines").is_some());
            let need = text_width(m, &whole) + padding;
            cut = !meant && b.w > 0.0 && b.lines.first().map(String::as_str) != Some(whole.as_str());
            if cut {
                add(
                    out,
                    ProblemKind::Clipped,
                    format!("{} needs {} px, has {}", quote(&whole), num(need), px(b.w)),
                    None,
                    need - b.w,
                    need,
                );
            }
        }
        // A space is only room, and none is no fault, unless a press is meant to land on it.
        if (node.kind != NodeType::Space || node.props.get("send").is_some()) && (b.w <= 0.0 || b.h <= 0.0) {
            add(
                out,
                ProblemKind::Empty,
                format!("{}x{}", px(b.w), px(b.h)),
                None,
                0.0,
                0.0,
            );
        } else if matches!(node.kind, NodeType::Meter | NodeType::Slider) {
            let t = node.kind.as_str();
            let high = if node.kind == NodeType::Meter {
                METER_HIGH
            } else {
                SLIDER_HIGH
            };
            if b.w < MIN_BAR {
                add(
                    out,
                    ProblemKind::Squeezed,
                    format!("a {t} {} px wide cannot be read", px(b.w)),
                    None,
                    MIN_BAR - b.w,
                    MIN_BAR,
                );
            }
            if b.h < high {
                let what = if node.kind == NodeType::Slider {
                    "pressed"
                } else {
                    "read"
                };
                add(
                    out,
                    ProblemKind::Squeezed,
                    format!("a {t} {} px high cannot be {what}", px(b.h)),
                    Some(Axis::High),
                    high - b.h,
                    high,
                );
            }
        } else {
            let (nw, nh) = self.needs(id);
            if nw > b.w + 0.01 && !cut {
                add(
                    out,
                    ProblemKind::Overflow,
                    format!("content needs {} px wide, has {}", px(nw), px(b.w)),
                    Some(Axis::Wide),
                    nw - b.w,
                    nw,
                );
            }
            if nh > b.h + 0.01 {
                if !node.props.scroll() {
                    add(
                        out,
                        ProblemKind::Overflow,
                        format!("content needs {} px high, has {}", px(nh), px(b.h)),
                        Some(Axis::High),
                        nh - b.h,
                        nh,
                    );
                } else {
                    // Scrolling reaches everything only if a line of it shows.
                    let header = self.stuck(id);
                    let view = b.h - header;
                    if view < LINE {
                        let under = if header > 0.0 { " under its header" } else { "" };
                        add(
                            out,
                            ProblemKind::Squeezed,
                            format!(
                                "a box that scrolls shows {} px{under}, less than a line",
                                px(view.max(0.0))
                            ),
                            Some(Axis::High),
                            LINE - view,
                            header + LINE,
                        );
                    }
                }
            }
        }
        let labels = node.props.labels();
        for text in std::iter::once(node.text.as_str()).chain(labels.iter().map(String::as_str)) {
            let odd = m.unmeasured(&one_line(text));
            if !odd.is_empty() {
                add(
                    out,
                    ProblemKind::Unmeasured,
                    format!("{} has no known width", quote(&odd.concat())),
                    None,
                    0.0,
                    0.0,
                );
            }
        }
        for &c in &b.children {
            self.visit(c, out);
        }
    }

    /// Every fault of a solved tree, the cell's own first.
    pub fn find(&self, width: f64, height: f64) -> Vec<Found> {
        let mut out = Vec::new();
        let root = &self.items[0];
        if root.w > width {
            out.push(Found {
                kind: ProblemKind::Overflow,
                axis: Some(Axis::Wide),
                cell: true,
                column: None,
                box_id: 0,
                detail: format!("{} px wide, the cell has {}", px(root.w), num(width)),
                excess: root.w - width,
                need: root.w,
            });
        }
        if root.h > height {
            out.push(Found {
                kind: ProblemKind::Overflow,
                axis: Some(Axis::High),
                cell: true,
                column: None,
                box_id: 0,
                detail: format!("{} px high, the cell has {}", px(root.h), num(height)),
                excess: root.h - height,
                need: root.h,
            });
        }
        self.visit(0, &mut out);
        out
    }
}
