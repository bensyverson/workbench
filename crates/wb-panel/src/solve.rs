//! A panel's tree solved in a cell: `solve` gives every box its place as plain data (what a page draws); `inspect`
//! also lists what does not fit, with fixes (what a preview and a check say).

use crate::fixes::fix_for;
use crate::layout::{Layout, TAB_HEIGHT, TAB_PAD, layout};
use crate::measure::{LINE, Measure, text_width};
use crate::node::{Node, NodeType};
use crate::problems::{Axis, Found, ProblemKind};
use crate::props::Props;
use crate::tree::{DATA, LOOKS, canonical, every, hidden};
use crate::ui::child_path;
use crate::values::MOST;
use std::collections::{HashMap, HashSet};

/// One line of text with the place of its top left, 15 px high. Draw it there; do not measure it again.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub w: f64,
}

/// One label of a tabs strip: the area a person presses, and its text.
#[derive(Clone, Debug, PartialEq)]
pub struct TabLabel {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub label: Line,
}

/// A solved box. Places are pixels from the cell's top left, as if nothing were scrolled.
#[derive(Clone, Debug)]
pub struct SolvedBox {
    pub kind: NodeType,
    pub path: String,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    /// The column of a gridRow's cell.
    pub col: Option<usize>,
    pub props: Props,
    /// A text's whole string or a button's whole label.
    pub text: Option<String>,
    /// What shows of `text`, wrapped and cut.
    pub lines: Option<Vec<Line>>,
    /// A tabs box's labels.
    pub strip: Option<Vec<TabLabel>>,
    /// A grid's column widths.
    pub columns: Option<Vec<f64>>,
    /// A scrolling box's content height, pad included.
    pub content: Option<f64>,
    /// A tabs box holds every child, at one place; the host shows one at a time.
    pub children: Vec<SolvedBox>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Diagnostic {
    pub code: String,
    pub message: String,
    pub fix: String,
    /// The node's place: `<node>/<node>[<index>]`; in a gridRow the index is the column.
    pub path: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    pub number: usize,
    pub kind: ProblemKind,
    pub axis: Option<Axis>,
    /// The worst of the boxes it is at.
    pub path: String,
    /// Every box it is at.
    pub paths: Vec<String>,
    pub detail: String,
    pub fix: String,
    /// Every box it is at is below what a scrolling box shows.
    pub unseen: bool,
}

#[derive(Clone, Debug)]
pub struct Solved {
    pub width: f64,
    pub height: f64,
    pub root: SolvedBox,
    pub diagnostics: Vec<Diagnostic>,
}

#[derive(Clone, Debug)]
pub struct Inspected {
    pub solved: Solved,
    pub problems: Vec<Problem>,
}

/// A cell whose sides are not numbers from 0 to 1,000,000: a mistake of the caller.
#[derive(Clone, Debug, PartialEq)]
pub struct CellError(pub String);

impl std::fmt::Display for CellError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

fn strip(l: &Layout, id: usize) -> Vec<TabLabel> {
    let b = &l.items[id];
    let mut x = b.x;
    b.node
        .props
        .labels()
        .into_iter()
        .map(|text| {
            let tw = text_width(l.measure, &text);
            let w = tw + 2.0 * TAB_PAD;
            let tab = TabLabel {
                x,
                y: b.y,
                w,
                h: TAB_HEIGHT,
                label: Line {
                    text,
                    x: x + TAB_PAD,
                    y: b.y + ((TAB_HEIGHT - LINE) / 2.0).floor(),
                    w: tw,
                },
            };
            x += w;
            tab
        })
        .collect()
}

/// The solved box as plain data.
fn plain(l: &Layout, id: usize) -> SolvedBox {
    let b = &l.items[id];
    let node = b.node;
    let in_row = b.parent.is_some_and(|p| l.items[p].node.kind == NodeType::GridRow);
    let mut out = SolvedBox {
        kind: node.kind,
        path: b.path.clone(),
        x: b.x,
        y: b.y,
        w: b.w,
        h: b.h,
        col: in_row.then_some(b.col),
        props: node.props.clone(),
        text: None,
        lines: None,
        strip: None,
        columns: None,
        content: None,
        children: b.children.iter().map(|&c| plain(l, c)).collect(),
    };
    if matches!(node.kind, NodeType::Text | NodeType::Button) {
        out.text = Some(node.text.clone());
        out.lines = Some(
            b.lines
                .iter()
                .enumerate()
                .map(|(i, line)| {
                    let (x, y, w) = l.line_at(id, line);
                    Line {
                        text: line.clone(),
                        x,
                        y: y + i as f64 * LINE,
                        w,
                    }
                })
                .collect(),
        );
    }
    if node.kind == NodeType::Tabs {
        out.strip = Some(strip(l, id));
    }
    if node.kind == NodeType::Grid {
        out.columns = Some(b.columns.clone());
    }
    if node.props.scroll() {
        let (_, pady) = node.props.pads();
        out.content = Some(
            b.children
                .iter()
                .fold(b.y, |low, &c| low.max(l.items[c].y + l.items[c].h + pady))
                - b.y,
        );
    }
    out
}

/// Every structural mistake of a tree, with its path.
fn mistakes(node: &Node, path: &str, out: &mut Vec<Diagnostic>) {
    for i in &node.issues {
        out.push(Diagnostic {
            code: i.code.to_string(),
            message: i.message.clone(),
            fix: i.fix.clone(),
            path: path.to_string(),
        });
    }
    for (child, i) in node.kids() {
        mistakes(child, &child_path(path, child, i), out);
    }
}

fn solved<'a>(
    node: &'a Node,
    width: f64,
    height: f64,
    measure: &'a dyn Measure,
) -> Result<(Layout<'a>, Solved), CellError> {
    if ![width, height].iter().all(|s| (0.0..=MOST).contains(s)) {
        return Err(CellError(format!(
            "a cell is {{ width, height }}, each from 0 to {} px; got {} x {}",
            crate::values::num(MOST),
            crate::values::num(width),
            crate::values::num(height)
        )));
    }
    let l = layout(node, width, height, measure);
    let mut diagnostics = Vec::new();
    mistakes(node, node.kind.as_str(), &mut diagnostics);
    if node.kind == NodeType::GridRow {
        diagnostics.insert(
            0,
            Diagnostic {
                code: "G007".into(),
                message: "the panel is a gridRow, which only a grid holds".into(),
                fix: "return ui.grid({ columns: [<size>, …] }, <gridRow>, …), or use ui.row".into(),
                path: node.kind.as_str().into(),
            },
        );
    }
    let root = plain(&l, 0);
    Ok((
        l,
        Solved {
            width,
            height,
            root,
            diagnostics,
        },
    ))
}

/// Every box's place in a cell of this size, and the tree's structural mistakes. A wrong prop is left out.
pub fn solve(node: &Node, width: f64, height: f64, measure: &dyn Measure) -> Result<Solved, CellError> {
    solved(node, width, height, measure).map(|(_, s)| s)
}

/// Faults of one kind at one place in like boxes are one problem, with one fix: two boxes alike are one piece of the
/// panel's code here, though the tree prints both. The rows of a grid are alike whatever they hold, since a column is
/// one thing to change.
fn group(l: &Layout, root: &SolvedBox, found: &[Found]) -> Vec<Vec<usize>> {
    let ignore: Vec<&str> = DATA.iter().chain(LOOKS.iter()).copied().collect();
    let paths = canonical(root, &ignore, 2);
    let mut index: HashMap<String, usize> = HashMap::new();
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for (i, f) in found.iter().enumerate() {
        let at = &l.items[f.box_id].path;
        let place = star_rows(&paths[at]);
        let key = format!(
            "{} {} {} {} {place}",
            f.kind.as_str(),
            f.axis.map_or("", Axis::as_str),
            if f.cell { "cell" } else { "" },
            f.column.is_some()
        );
        let n = *index.entry(key).or_insert(groups.len());
        if n == groups.len() {
            groups.push(Vec::new());
        }
        groups[n].push(i);
    }
    groups
}

/// `gridRow[<n>]/` read as `gridRow[*]/`.
fn star_rows(path: &str) -> String {
    let mut out = String::new();
    let mut rest = path;
    while let Some(at) = rest.find("gridRow[") {
        let after = &rest[at + 8..];
        let digits = after.chars().take_while(char::is_ascii_digit).count();
        if digits > 0 && after[digits..].starts_with("]/") {
            out.push_str(&rest[..at]);
            out.push_str("gridRow[*]/");
            rest = &after[digits + 2..];
        } else {
            out.push_str(&rest[..at + 8]);
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

/// A fix is found by solving the tree again for each candidate, so only the first problem lines get one.
pub const FIXED: usize = 20;
const NOT_TRIED: &str = "not tried: only the first 20 problems get a fix; fix those, then preview again";

/// The solved panel with its problems: what does not fit, one line for each fault and its repeats, with a fix.
pub fn inspect(node: &Node, width: f64, height: f64, measure: &dyn Measure) -> Result<Inspected, CellError> {
    let (l, solved) = solved(node, width, height, measure)?;
    let found = l.find(width, height);
    let groups = group(&l, &solved.root, &found);
    let gone = hidden(&solved.root);
    let boxes: HashSet<String> = every(&solved.root).iter().map(|b| b.path.clone()).collect();
    let mut problems = Vec::new();
    for (i, members) in groups.iter().enumerate() {
        // The worst of the repeats: the first to have the most excess.
        let worst = members
            .iter()
            .copied()
            .fold(members[0], |a, b| if found[b].excess > found[a].excess { b } else { a });
        let mut paths: Vec<String> = Vec::new();
        for &m in members {
            let p = &l.items[found[m].box_id].path;
            if !paths.contains(p) {
                paths.push(p.clone());
            }
        }
        let w = &found[worst];
        let fix = if i < FIXED || w.kind == ProblemKind::Unmeasured {
            let list: Vec<&Found> = members.iter().map(|&m| &found[m]).collect();
            fix_for(&l, node, width, height, &found, &list, w)
        } else {
            NOT_TRIED.to_string()
        };
        let unseen = paths.iter().all(|p| gone.contains(p) && boxes.contains(p));
        problems.push(Problem {
            number: i + 1,
            kind: w.kind,
            axis: w.axis,
            path: l.items[w.box_id].path.clone(),
            paths,
            detail: w.detail.clone(),
            fix,
            unseen,
        });
    }
    Ok(Inspected { solved, problems })
}
