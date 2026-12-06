//! For one fault of one box, the changes worth trying: each is data (what to set, where) and the words for it.
//! `fixes.rs` solves with a change and offers it only if that adds no new fault.

use crate::layout::{BUTTON_HEIGHT, Layout, TAB_PAD, height_of, max, one_line, pads, strip_width, width_of};
use crate::measure::{LINE, text_width};
use crate::node::NodeType;
use crate::problems::{Axis, Found, MIN_BAR, ProblemKind, px};
use crate::values::{Size, num};
use wb_base::Value;

/// One change to a tree, at a path: props to set (`None` takes one away), a grid column to size, the box left out,
/// or the box put inside a scrolling column.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Edit {
    pub path: String,
    pub set: Vec<(String, Option<Value>)>,
    pub column: Option<(usize, Size)>,
    pub remove: bool,
    pub wrap: bool,
}

/// `id` says what kind of change it is, so that repeats of a fault can take the same one. `keep` is a box that must
/// still be this high afterwards: a box that scrolls in a sliver is no fix.
#[derive(Clone, Debug, PartialEq)]
pub struct Candidate {
    pub id: String,
    pub text: String,
    pub edits: Vec<Edit>,
    pub keep: Option<(String, f64)>,
}

/// What of `path` is past `from`, as `path.slice(from.length)` is: empty when `from` is the longer, as it is when the
/// column around a grid that is too tall is the box to scroll.
fn below<'a>(path: &'a str, from: &str) -> &'a str {
    path.get(from.len()..).unwrap_or("")
}

fn up(n: f64) -> f64 {
    (n - 1e-6).ceil()
}
fn down(n: f64) -> f64 {
    (n + 1e-6).floor()
}

fn cand(id: impl Into<String>, text: impl Into<String>, edits: Vec<Edit>) -> Candidate {
    Candidate {
        id: id.into(),
        text: text.into(),
        edits,
        keep: None,
    }
}

fn set(path: &str, entries: Vec<(&str, Value)>) -> Edit {
    Edit {
        path: path.into(),
        set: entries.into_iter().map(|(k, v)| (k.to_string(), Some(v))).collect(),
        ..Edit::default()
    }
}

fn column(path: &str, at: usize, size: Size) -> Edit {
    Edit {
        path: path.into(),
        column: Some((at, size)),
        ..Edit::default()
    }
}

fn n(v: f64) -> Value {
    Value::Number(v)
}
fn s(v: &str) -> Value {
    Value::string(v)
}

impl Layout<'_> {
    /// The boxes around one, the outer one first.
    fn above(&self, id: usize) -> Vec<usize> {
        match self.items[id].parent {
            Some(p) => {
                let mut out = self.above(p);
                out.push(p);
                out
            }
            None => Vec::new(),
        }
    }

    /// The boxes around one that need telling to take their height from outside.
    fn fit_high(&self, id: usize) -> Vec<usize> {
        self.above(id)
            .into_iter()
            .filter(|&b| {
                let node = self.items[b].node;
                !self.items[b].def_h
                    && height_of(node).weight() == 0.0
                    && node.kind != NodeType::Grid
                    && node.kind != NodeType::GridRow
            })
            .collect()
    }

    fn named(&self, boxes: &[usize]) -> String {
        boxes
            .iter()
            .map(|&b| self.items[b].path.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn widest(&self, mut boxes: Vec<usize>) -> Vec<usize> {
        boxes.sort_by(|&a, &b| self.items[b].w.total_cmp(&self.items[a].w));
        boxes
    }

    fn grid_of(&self, id: usize) -> Option<usize> {
        let p = self.items[id].parent?;
        if self.items[p].node.kind == NodeType::GridRow {
            self.items[p].parent
        } else {
            None
        }
    }

    fn numeric_width(&self, id: usize) -> Option<f64> {
        match self.items[id].node.props.width() {
            Some(Size::Px(w)) => Some(w),
            _ => None,
        }
    }

    /// Lowering something else that has a width in pixels, to make `excess` px of room.
    fn narrow_others(&self, id: usize, excess: f64) -> Vec<Candidate> {
        if let Some(g) = self.grid_of(id) {
            let col = self.items[id].col;
            return self.items[g]
                .node
                .props
                .columns()
                .iter()
                .enumerate()
                .filter_map(|(i, size)| match size {
                    Size::Px(w) if i != col && *w > excess => Some(cand(
                        format!("lower-column{i}"),
                        format!(
                            "lower columns[{i}] of {} from {} to {}",
                            self.items[g].path,
                            num(*w),
                            num(down(w - excess))
                        ),
                        vec![column(&self.items[g].path, i, Size::Px(down(w - excess)))],
                    )),
                    _ => None,
                })
                .collect();
        }
        let Some(p) = self.items[id]
            .parent
            .filter(|&p| self.items[p].node.kind == NodeType::Row)
        else {
            return Vec::new();
        };
        let kids = &self.items[p].children;
        let wide: Vec<usize> = kids
            .iter()
            .copied()
            .filter(|&c| c != id && self.numeric_width(c).unwrap_or(0.0) > excess)
            .collect();
        self.widest(wide)
            .into_iter()
            .map(|c| {
                let from = self.numeric_width(c).unwrap_or(0.0);
                let to = down(from - excess);
                let at = kids.iter().position(|&k| k == c).unwrap_or(0);
                cand(
                    format!("lower-sibling{at}"),
                    format!("lower {} width from {} to {}", self.items[c].path, num(from), num(to)),
                    vec![set(&self.items[c].path, vec![("width", n(to))])],
                )
            })
            .collect()
    }

    /// Ways to give a box `need` px of width, which is `excess` more than it has.
    fn widen(&self, id: usize, need: f64, excess: f64) -> Vec<Candidate> {
        let b = &self.items[id];
        let (path, node) = (&b.path, b.node);
        let grid = self.grid_of(id);
        let mut out = Vec::new();
        let mut own: Option<Candidate> = None;
        if self.numeric_width(id).is_some() {
            let mut c = cand(
                "own",
                format!("raise {path} width to {}", num(need)),
                vec![set(path, vec![("width", n(need))])],
            );
            if let Some(g) = grid
                && self.items[g].columns[b.col] < need
            {
                c = cand(
                    "own-column",
                    format!(
                        "{} and widen columns[{}] of {} to {}",
                        c.text,
                        b.col,
                        self.items[g].path,
                        num(need)
                    ),
                    vec![c.edits[0].clone(), column(&self.items[g].path, b.col, Size::Px(need))],
                );
            }
            own = Some(c);
        } else if let Some(g) = grid {
            let gp = &self.items[g].path;
            let text = match self.items[g].node.props.columns().get(b.col) {
                Some(Size::Px(_)) => format!("widen columns[{}] of {gp} to {}", b.col, num(need)),
                _ => format!("make columns[{}] of {gp} {} wide", b.col, num(need)),
            };
            own = Some(cand("column", text, vec![column(gp, b.col, Size::Px(need))]));
        } else if matches!(node.kind, NodeType::Slider | NodeType::Meter) {
            own = Some(cand(
                "own",
                format!("set {path} width to {}", num(need)),
                vec![set(path, vec![("width", n(need))])],
            ));
        }
        let others = self.narrow_others(id, excess);
        if let Some(o) = &own {
            out.push(o.clone());
        }
        let mut chain = self.above(id);
        chain.reverse();
        if let Some(limit) = chain.into_iter().find(|&a| self.numeric_width(a).is_some())
            && grid.is_none()
        {
            let from = self.numeric_width(limit).unwrap_or(0.0);
            out.push(cand(
                "limit",
                format!(
                    "widen {} from {} to {}",
                    self.items[limit].path,
                    num(from),
                    num(up(from + excess))
                ),
                vec![set(&self.items[limit].path, vec![("width", n(up(from + excess)))])],
            ));
        }
        for other in others {
            out.push(match &own {
                Some(o) => cand(
                    format!("own+{}", other.id),
                    format!("{} and {}", o.text, other.text),
                    o.edits.iter().chain(&other.edits).cloned().collect(),
                ),
                None => other,
            });
        }
        out
    }

    fn clipped(&self, found: &Found, need: f64, excess: f64) -> Vec<Candidate> {
        let b = &self.items[found.box_id];
        let mut out = self.widen(found.box_id, up(need), excess);
        if b.node.kind == NodeType::Text {
            let fill = b.parent.is_some_and(|p| self.items[p].node.kind == NodeType::Row)
                && b.node.props.get("width").is_none();
            let text = if fill {
                format!("give {} width: \"fill\" and wrap: true", b.path)
            } else {
                format!("set wrap: true on {}", b.path)
            };
            let entries = if fill {
                vec![("wrap", Value::Bool(true)), ("width", s("fill"))]
            } else {
                vec![("wrap", Value::Bool(true))]
            };
            out.push(cand("wrap", text, vec![set(&b.path, entries)]));
        }
        out
    }

    /// A cell of a grid wider than its column: narrow the cell, or widen the column.
    fn past_column(&self, id: usize, col_width: f64, excess: f64) -> Vec<Candidate> {
        let b = &self.items[id];
        let g = self.grid_of(id).expect("a cell past its column is in a grid");
        let gp = &self.items[g].path;
        let need = up(col_width + excess);
        let widened = cand(
            "column",
            format!("widen columns[{}] of {gp} to {}", b.col, num(need)),
            vec![column(gp, b.col, Size::Px(need))],
        );
        let mut out = vec![
            cand(
                "own",
                format!("lower {} width to {}", b.path, num(down(col_width))),
                vec![set(&b.path, vec![("width", n(down(col_width)))])],
            ),
            widened.clone(),
        ];
        for other in self.narrow_others(id, excess) {
            out.push(cand(
                format!("column+{}", other.id),
                format!("{} and {}", widened.text, other.text),
                widened.edits.iter().chain(&other.edits).cloned().collect(),
            ));
        }
        out
    }

    fn wide(&self, found: &Found, need: f64, excess: f64) -> Vec<Candidate> {
        let id = found.box_id;
        let b = &self.items[id];
        let (node, path) = (b.node, &b.path);
        if let Some(c) = found.column {
            return self.past_column(id, c, excess);
        }
        if matches!(node.kind, NodeType::Text | NodeType::Button) {
            return self.widen(id, up(need), excess);
        }
        let mut out = Vec::new();
        if found.cell {
            if let Some(w) = self.numeric_width(id) {
                out.push(cand(
                    "cell",
                    format!("lower {path} width to {} or less", num(down(w - excess))),
                    vec![set(path, vec![("width", n(down(w - excess)))])],
                ));
            }
            return out;
        }
        let kids = &b.children;
        if node.kind == NodeType::Grid {
            let sizes = node.props.columns();
            let mut columns: Vec<(f64, usize)> = b
                .columns
                .iter()
                .copied()
                .enumerate()
                .map(|(i, w)| (w, i))
                .filter(|c| c.0 > excess)
                .collect();
            columns.sort_by(|a, c| c.0.total_cmp(&a.0));
            for &(w, i) in &columns {
                if matches!(sizes.get(i), Some(Size::Px(_))) {
                    out.push(cand(
                        format!("lower-column{i}"),
                        format!(
                            "lower columns[{i}] of {path} from {} to {}",
                            px(w),
                            num(down(w - excess))
                        ),
                        vec![column(path, i, Size::Px(down(w - excess)))],
                    ));
                }
            }
            for &(_, i) in &columns {
                if sizes.get(i) != Some(&Size::Fit) {
                    continue;
                }
                let texts: Vec<usize> = kids
                    .iter()
                    .flat_map(|&r| self.items[r].children.iter().copied())
                    .filter(|&c| self.items[c].col == i && self.items[c].node.kind == NodeType::Text)
                    .collect();
                out.push(cand(
                    format!("fill-column{i}"),
                    format!("make columns[{i}] of {path} \"fill\" in place of \"fit\""),
                    vec![column(path, i, Size::Fill)],
                ));
                let mut edits = vec![column(path, i, Size::Fill)];
                edits.extend(
                    texts
                        .iter()
                        .map(|&t| set(&self.items[t].path, vec![("maxLines", n(1.0))])),
                );
                out.push(cand(format!("cut-column{i}"), format!("make columns[{i}] of {path} \"fill\" in place of \"fit\", and give its texts maxLines: 1 if a cut is meant"), edits));
            }
        }
        if node.kind == NodeType::Row {
            let texts: Vec<usize> = kids
                .iter()
                .copied()
                .filter(|&c| {
                    self.items[c].node.kind == NodeType::Text
                        && width_of(self.items[c].node) == Size::Fit
                        && self.items[c].w > excess
                })
                .collect();
            for c in self.widest(texts) {
                let at = kids.iter().position(|&k| k == c).unwrap_or(0);
                let cp = &self.items[c].path;
                out.push(cand(
                    format!("wrap-child{at}"),
                    format!("give {cp} width: \"fill\" so it takes only what is left, with wrap: true"),
                    vec![set(cp, vec![("width", s("fill")), ("wrap", Value::Bool(true))])],
                ));
                out.push(cand(
                    format!("cut-child{at}"),
                    format!(
                        "give {cp} width: \"fill\" so it takes only what is left, with maxLines: 1 if a cut is meant"
                    ),
                    vec![set(cp, vec![("width", s("fill")), ("maxLines", n(1.0))])],
                ));
            }
        }
        let numeric: Vec<usize> = kids
            .iter()
            .copied()
            .filter(|&c| self.numeric_width(c).unwrap_or(0.0) > excess)
            .collect();
        for c in self.widest(numeric) {
            let from = self.numeric_width(c).unwrap_or(0.0);
            let at = kids.iter().position(|&k| k == c).unwrap_or(0);
            out.push(cand(
                format!("lower-child{at}"),
                format!(
                    "lower {} width from {} to {}",
                    self.items[c].path,
                    num(from),
                    num(down(from - excess))
                ),
                vec![set(&self.items[c].path, vec![("width", n(down(from - excess)))])],
            ));
        }
        if let Some(w) = self.numeric_width(id) {
            out.push(cand(
                "own",
                format!("raise {path} width from {} to {}", num(w), num(up(w + excess))),
                vec![set(path, vec![("width", n(up(w + excess)))])],
            ));
        }
        let gap = node.props.gap();
        if node.kind == NodeType::Row && gap > 0.0 && kids.len() > 1 {
            let to = f64::max(0.0, down(gap - excess / (kids.len() - 1) as f64));
            out.push(cand(
                "gap",
                format!("lower {path} gap from {} to {}", num(gap), num(to)),
                vec![set(path, vec![("gap", n(to))])],
            ));
        }
        let (padx, pady) = pads(node);
        if padx > 0.0 {
            let to = f64::max(0.0, down(padx - excess / 2.0));
            out.push(cand(
                "pad",
                format!("lower {path} pad at the sides to {}", num(to)),
                vec![set(path, vec![("pad", Value::Array(vec![n(pady), n(to)]))])],
            ));
        }
        if node.kind == NodeType::Tabs
            && strip_width(self.measure, node) > b.w
            && max(kids.iter().map(|&c| self.items[c].w)) <= b.w
        {
            let longest = max(node
                .props
                .labels()
                .iter()
                .map(|l| text_width(self.measure, l) + 2.0 * TAB_PAD));
            out.push(cand(
                "labels",
                format!(
                    "shorten the labels of {path}, the longest is {} px with its sides",
                    num(longest)
                ),
                Vec::new(),
            ));
        }
        out
    }

    /// The change that lets `target` take what is left and scroll, with every box around it that must say so.
    fn scrolling(&self, target: usize, from: usize) -> Option<Candidate> {
        let t = &self.items[target];
        if !matches!(t.node.kind, NodeType::Col | NodeType::Row) {
            return None;
        }
        let size = height_of(t.node);
        let scroll = !t.node.props.scroll();
        let fill = size.weight() == 0.0;
        let outer = self.fit_high(target);
        let mut edits: Vec<Edit> = outer
            .iter()
            .map(|&b| set(&self.items[b].path, vec![("height", s("fill"))]))
            .collect();
        if scroll || fill {
            let mut entries = vec![("scroll", Value::Bool(true))];
            if fill {
                entries.push(("height", s("fill")));
            }
            edits.push(set(&t.path, entries));
        }
        let mut own: Vec<String> = Vec::new();
        if scroll {
            own.push("scroll: true".into());
        }
        if fill {
            own.push(match size {
                Size::Px(h) => format!("height: \"fill\" in place of {}", num(h)),
                _ => "height: \"fill\"".into(),
            });
        }
        let mut steps = Vec::new();
        if !own.is_empty() {
            steps.push(format!("give {} {}", t.path, own.join(" and ")));
        }
        if !outer.is_empty() {
            steps.push(format!(
                "{}give {} height: \"fill\"",
                if steps.is_empty() { "" } else { "also " },
                self.named(&outer)
            ));
        }
        if steps.is_empty() {
            return None;
        }
        let rel = below(&t.path, &self.items[from].path);
        Some(Candidate {
            id: format!("scroll{rel}"),
            text: steps.join("; "),
            edits,
            keep: Some((t.path.clone(), 2.0 * LINE)),
        })
    }

    /// Putting a grid, which cannot scroll, in a box that does.
    fn wrapped(&self, grid: usize, from: usize) -> Candidate {
        let outer = self.fit_high(grid);
        let gp = &self.items[grid].path;
        let also = if outer.is_empty() {
            String::new()
        } else {
            format!("; also give {} height: \"fill\"", self.named(&outer))
        };
        let mut edits: Vec<Edit> = outer
            .iter()
            .map(|&b| set(&self.items[b].path, vec![("height", s("fill"))]))
            .collect();
        edits.push(Edit {
            path: gp.clone(),
            wrap: true,
            ..Edit::default()
        });
        cand(
            format!("wrap-grid{}", below(gp, &self.items[from].path)),
            format!("put {gp} inside ui.col({{ height: \"fill\", scroll: true }}, <that grid>){also}"),
            edits,
        )
    }

    /// Content `excess` px taller than its box: the box lowest down the tallest path that can scroll comes first.
    fn tall(&self, found: &Found, need: f64, excess: f64) -> Vec<Candidate> {
        let id = found.box_id;
        let b = &self.items[id];
        let (node, path) = (b.node, &b.path);
        let mut stacks: Vec<usize> = Vec::new();
        let mut grid = None;
        let mut at = Some(id);
        while let Some(a) = at {
            let w = &self.items[a];
            if w.node.kind == NodeType::Grid {
                grid = (w.h > excess).then_some(a);
                break;
            }
            if ((w.node.kind == NodeType::Col && w.children.len() > 1) || w.node.props.scroll()) && w.h > excess {
                stacks.insert(0, a);
            }
            at = w
                .children
                .iter()
                .copied()
                .fold(None, |best: Option<usize>, c| match best {
                    Some(x) if self.items[c].h <= self.items[x].h => Some(x),
                    _ => Some(c),
                });
        }
        let mut out: Vec<Option<Candidate>> = stacks.iter().map(|&a| self.scrolling(a, id)).collect();
        if let Some(g) = grid {
            let holder = self.items[g].parent;
            out.push(match holder {
                Some(h) if self.items[h].node.kind == NodeType::Col && self.items[h].children.len() == 1 => {
                    self.scrolling(h, id)
                }
                _ => Some(self.wrapped(g, id)),
            });
        }
        out.push(self.scrolling(id, id));
        if node.kind == NodeType::Text {
            out.push(Some(cand(
                "own",
                format!("remove {path} height"),
                vec![Edit {
                    path: path.clone(),
                    set: vec![("height".into(), None)],
                    ..Edit::default()
                }],
            )));
        } else if let Some(Size::Px(h)) = node.props.height() {
            out.push(Some(cand(
                "own",
                format!("raise {path} height from {} to {}", num(h), num(up(need))),
                vec![set(path, vec![("height", n(up(need)))])],
            )));
        }
        let gap = node.props.gap();
        if node.kind == NodeType::Col && gap > 0.0 && b.children.len() > 1 {
            let to = f64::max(0.0, down(gap - excess / (b.children.len() - 1) as f64));
            out.push(Some(cand(
                "gap",
                format!("lower {path} gap from {} to {}", num(gap), num(to)),
                vec![set(path, vec![("gap", n(to))])],
            )));
        }
        let (padx, pady) = pads(node);
        if pady > 0.0 {
            let to = f64::max(0.0, down(pady - excess / 2.0));
            out.push(Some(cand(
                "pad",
                format!("lower {path} pad at top and bottom to {}", num(to)),
                vec![set(path, vec![("pad", Value::Array(vec![n(to), n(padx)]))])],
            )));
        }
        out.into_iter().flatten().collect()
    }

    /// A space that sends and has no area: it was written to be pressed, so it is given room, never left out.
    fn press_room(&self, id: usize) -> Vec<Candidate> {
        let b = &self.items[id];
        [("fill", s("fill")), ("19", n(BUTTON_HEIGHT))]
            .into_iter()
            .map(|(name, width)| {
                let mut entries: Vec<(&str, Value)> = Vec::new();
                if b.w <= 0.0 {
                    entries.push(("width", width));
                }
                if b.h <= 0.0 {
                    entries.push(("height", n(LINE)));
                }
                let words: Vec<String> = entries
                    .iter()
                    .map(|(k, v)| format!("{k}: {}", crate::values::stringify(v)))
                    .collect();
                cand(
                    format!("room-{name}"),
                    format!("give {} {}", b.path, words.join(" and ")),
                    vec![set(&b.path, entries)],
                )
            })
            .collect()
    }

    /// A box with no width or no height.
    fn empty(&self, found: &Found) -> Vec<Candidate> {
        let id = found.box_id;
        let b = &self.items[id];
        let node = b.node;
        let wide = b.w <= 0.0;
        let dim = if wide { "width" } else { "height" };
        let size = if wide { width_of(node) } else { height_of(node) };
        let definite = |x: usize| if wide { self.items[x].def_w } else { self.items[x].def_h };
        let mut out = Vec::new();
        if size.weight() > 0.0
            && let Some(p) = b.parent
            && !definite(p)
        {
            let outer: Vec<usize> = self
                .above(id)
                .into_iter()
                .filter(|&x| !definite(x) && !matches!(self.items[x].node.kind, NodeType::Grid | NodeType::GridRow))
                .collect();
            if !outer.is_empty() && !definite(id) {
                out.push(cand(
                    "fill",
                    format!(
                        "{dim} \"fill\" has nothing to share here: give {} {dim}: \"fill\"",
                        self.named(&outer)
                    ),
                    outer
                        .iter()
                        .map(|&x| set(&self.items[x].path, vec![(dim, s("fill"))]))
                        .collect(),
                ));
            }
        }
        if node.kind == NodeType::Space {
            out.extend(self.press_room(id));
        } else if b.parent.is_some_and(|p| self.items[p].node.kind != NodeType::Tabs)
            && (if node.kind == NodeType::Text {
                one_line(&node.text).is_empty()
            } else {
                b.children.is_empty()
            })
        {
            let text = if node.kind == NodeType::Text && node.text.is_empty() {
                format!(
                    "leave {} out when its string is empty: <condition> ? <node> : null",
                    b.path
                )
            } else {
                format!("leave {} out: <condition> ? <node> : null", b.path)
            };
            out.push(cand(
                "remove",
                text,
                vec![Edit {
                    path: b.path.clone(),
                    remove: true,
                    ..Edit::default()
                }],
            ));
        }
        out
    }

    /// A box too low: one that scrolls and shows less than a line, or a bar.
    fn sliver(&self, id: usize, need: f64) -> Vec<Candidate> {
        let b = &self.items[id];
        let edits = vec![set(&b.path, vec![("height", n(up(need)))])];
        if let Some(Size::Px(h)) = b.node.props.height() {
            return vec![cand(
                "own",
                format!("raise {} height from {} to {}", b.path, num(h), num(up(need))),
                edits,
            )];
        }
        if matches!(b.node.kind, NodeType::Meter | NodeType::Slider) {
            return vec![cand(
                "own",
                format!("set {} height to {}", b.path, num(up(need))),
                edits,
            )];
        }
        Vec::new()
    }

    /// The changes worth trying for one fault, best first. `need` and `excess` are those of the worst of its repeats.
    pub fn candidates(&self, found: &Found, need: f64, excess: f64) -> Vec<Candidate> {
        match found.kind {
            ProblemKind::Clipped => self.clipped(found, need, excess),
            ProblemKind::Squeezed if found.axis == Some(Axis::High) => self.sliver(found.box_id, need),
            ProblemKind::Squeezed => self.widen(found.box_id, MIN_BAR, excess),
            ProblemKind::Overflow if found.axis == Some(Axis::Wide) => self.wide(found, need, excess),
            ProblemKind::Overflow => self.tall(found, need, excess),
            ProblemKind::Empty => self.empty(found),
            ProblemKind::Unmeasured => Vec::new(),
        }
    }
}
