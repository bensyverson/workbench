//! A picture of an inspected panel as PNG bytes: the cell as a person first sees it, with what spills past its edge,
//! and beside it all that each scrolling box holds. Only problems are outlined, numbered as the text numbers them
//! (the retired JS panel module's picture.js).

use crate::canvas::{Canvas, Ink, Rect};
use crate::measure::LINE;
use crate::node::NodeType;
use crate::paint::{View, overfull, paint, shown};
use crate::png::png;
use crate::solve::{Inspected, Problem, SolvedBox};
use crate::tree::every;
use std::collections::{HashMap, HashSet};

/// Room around the drawing for outlines and numbers, and between the cell and what is drawn beside it.
const MARGIN: f64 = 10.0;
const GAP: f64 = 16.0;
/// The most that is drawn along one side, in layout px: a longer list says it is cut.
const LIMIT: f64 = 4000.0;
const TAG: f64 = 10.0;
/// The most pictures of one panel: each tab past the first takes one, and a picture can be megabytes.
pub const PICTURES: usize = 32;

/// One picture. `suffix` is "" for the first tab of every tabs box, else a name for the tab shown. `problems` are the
/// numbers marked in it, and `cut` says the content was too long to draw whole. `undrawn`, on the first picture, names
/// the tabs past the limit of pictures, which have none.
#[derive(Clone, Debug)]
pub struct Picture {
    pub suffix: String,
    pub png: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub problems: Vec<usize>,
    pub cut: bool,
    pub undrawn: Vec<String>,
}

/// The boxes a view shows.
fn visible<'a>(b: &'a SolvedBox, view: &View) -> Vec<&'a SolvedBox> {
    let mut out = vec![b];
    for c in shown(b, view) {
        out.extend(visible(c, view));
    }
    out
}

/// How far the first drawing reaches; a scrolling box holds its own.
fn reach(b: &SolvedBox, view: &View) -> (f64, f64) {
    let (mut right, mut bottom) = (b.x + b.w, b.y + b.h);
    if !b.props.scroll() {
        for c in shown(b, view) {
            let (r, d) = reach(c, view);
            right = right.max(r);
            bottom = bottom.max(d);
        }
    }
    (right, bottom)
}

/// A part of the picture: the cell, or all a scrolling box holds.
struct Part {
    root: SolvedBox,
    view: View,
    label: Option<String>,
    left: f64,
    width: f64,
    height: f64,
}

fn tag(c: &mut Canvas, text: &str, x: f64, y: f64, right: f64, taken: &mut Vec<Rect>) {
    let w = Canvas::measure(text) + 2.0;
    let mut place = Rect {
        x: x.min(right - w).max(0.0),
        y: y.max(0.0),
        w,
        h: TAG,
    };
    let hits = |p: &Rect, taken: &[Rect]| {
        taken
            .iter()
            .any(|t| p.x < t.x + t.w && t.x < p.x + p.w && p.y < t.y + t.h && t.y < p.y + p.h)
    };
    while hits(&place, taken) {
        if place.x >= place.w + 1.0 {
            place.x -= place.w + 1.0;
        } else {
            place.y += place.h + 1.0;
        }
    }
    taken.push(place);
    c.fill(place, Ink::Mark);
    c.text(place.x + 1.0, place.y - (LINE - TAG) / 2.0, text, Ink::Paper, false);
}

/// Each box wholly below the bottom of a box that scrolls, with the path of the scrolling box that hides it. A header
/// row stays at the top, so neither it nor its cells are among them.
fn hidden(root: &SolvedBox) -> HashMap<String, String> {
    fn walk(b: &SolvedBox, scroller: Option<&SolvedBox>, out: &mut HashMap<String, String>) {
        if b.props.flag("header") {
            return;
        }
        if let Some(s) = scroller
            && b.y >= s.y + s.h
        {
            out.insert(b.path.clone(), s.path.clone());
        }
        let tighter = if b.props.scroll() && scroller.is_none_or(|s| b.y + b.h < s.y + s.h) {
            Some(b)
        } else {
            scroller
        };
        for c in &b.children {
            walk(c, tighter, out);
        }
    }
    let mut out = HashMap::new();
    walk(root, None, &mut out);
    out
}

/// Outlines each problem's boxes in one part, and writes its number beside the first. In the cell, a box scrolled out
/// of sight is marked "↓" and the number at the bottom of the box that scrolls. Gives the numbers marked.
fn mark(
    c: &mut Canvas,
    problems: &[Problem],
    part: &Part,
    gone: &HashMap<String, String>,
    taken: &mut Vec<Rect>,
    right: f64,
) -> Vec<usize> {
    let (view, boxes) = (
        &part.view,
        visible(&part.root, &part.view)
            .into_iter()
            .map(|b| (b.path.as_str(), b))
            .collect::<HashMap<_, _>>(),
    );
    c.clip(None);
    let mut marked = Vec::new();
    for p in problems {
        let here: Vec<&SolvedBox> = p
            .paths
            .iter()
            .filter_map(|path| boxes.get(path.as_str()).copied())
            .collect();
        if here.is_empty() {
            continue;
        }
        marked.push(p.number);
        let seen: Vec<&&SolvedBox> = here.iter().filter(|b| !gone.contains_key(&b.path)).collect();
        for b in &seen {
            let out = Rect {
                x: b.x + view.dx - 1.0,
                y: b.y + view.dy - 1.0,
                w: b.w.max(1.0) + 2.0,
                h: b.h.max(1.0) + 2.0,
            };
            c.stroke(out, Ink::Mark, false);
        }
        if let Some(first) = seen.first() {
            tag(
                c,
                &p.number.to_string(),
                first.x + first.w + view.dx + 1.0,
                first.y + view.dy,
                right,
                taken,
            );
        } else if let Some(holder) = gone.get(&here[0].path).and_then(|h| boxes.get(h.as_str())) {
            tag(
                c,
                &format!("↓{}", p.number),
                holder.x + holder.w + view.dx,
                holder.y + holder.h - TAG + view.dy,
                right,
                taken,
            );
        }
    }
    marked
}

fn draw(inspected: &Inspected, suffix: &str, tabs: &HashMap<String, usize>) -> Picture {
    let (root, cell) = (&inspected.solved.root, &inspected.solved);
    let flat = View {
        tabs: tabs.clone(),
        dx: MARGIN,
        dy: MARGIN,
    };
    let (far_right, far_bottom) = reach(root, &flat);
    let mut cut = false;
    let mut held = |n: f64| {
        cut |= n > LIMIT;
        n.min(LIMIT)
    };
    let mut parts = vec![Part {
        root: root.clone(),
        view: flat.clone(),
        label: None,
        left: 0.0,
        width: held(far_right.max(cell.width)),
        height: held(far_bottom.max(cell.height)),
    }];
    let mut left = parts[0].width + GAP;
    for b in visible(root, &flat).into_iter().filter(|b| overfull(b)) {
        let label = format!("all of {}", b.path);
        let width = held(b.w.max((label.chars().count() as f64 * 6.82).ceil()));
        let view = View {
            tabs: tabs.clone(),
            dx: MARGIN + left - b.x,
            dy: MARGIN + LINE - b.y,
        };
        // The whole of its content: the box as high as what it holds, so nothing in it is cut at its own edge.
        let all = b.content.unwrap_or(b.h);
        let mut whole = b.clone();
        whole.h = all;
        whole.content = None;
        parts.push(Part {
            root: whole,
            view,
            label: Some(label),
            left,
            width,
            height: LINE + held(all),
        });
        left += width + GAP;
    }
    cut |= left - GAP > 2.0 * LIMIT;
    let width = (left - GAP).min(2.0 * LIMIT);
    let height = parts.iter().map(|p| p.height).fold(0.0, f64::max);
    let mut c = Canvas::new(width + 2.0 * MARGIN, height + 2.0 * MARGIN);

    for part in &parts {
        let bottom = MARGIN + part.height.min(LIMIT + if part.label.is_some() { LINE } else { 0.0 });
        let clip = Rect {
            x: 0.0,
            y: 0.0,
            w: MARGIN + part.left + part.width + MARGIN,
            h: bottom,
        };
        paint(&mut c, &part.root, &part.view, Some(clip));
    }
    c.clip(None);
    // The cell's edge: what is outside it does not fit.
    for out in [1.0, 2.0] {
        c.stroke(
            Rect {
                x: MARGIN - out,
                y: MARGIN - out,
                w: cell.width + 2.0 * out,
                h: cell.height + 2.0 * out,
            },
            Ink::Edge,
            true,
        );
    }
    let first = visible(root, &flat);
    for part in &parts[1..] {
        let label = part.label.as_deref().unwrap_or("");
        c.text(MARGIN + part.left, MARGIN, label, Ink::Edge, false);
        let end = first.iter().find(|b| b.path == part.root.path).map_or(0.0, |b| b.h);
        // Where what shows of it ends.
        let mut x = 0.0;
        while x < part.width {
            c.fill(
                Rect {
                    x: MARGIN + part.left + x,
                    y: part.root.y + part.view.dy + end,
                    w: 3.0_f64.min(part.width - x),
                    h: 1.0,
                },
                Ink::Edge,
            );
            x += 6.0;
        }
    }

    let gone = hidden(root);
    let none = HashMap::new();
    let mut taken = Vec::new();
    let mut numbers = Vec::new();
    for (i, part) in parts.iter().enumerate() {
        let right = width + 2.0 * MARGIN;
        numbers.extend(mark(
            &mut c,
            &inspected.problems,
            part,
            if i == 0 { &gone } else { &none },
            &mut taken,
            right,
        ));
    }
    if cut {
        tag(
            &mut c,
            "cut here: too long to draw",
            MARGIN,
            height + MARGIN - TAG,
            width + 2.0 * MARGIN,
            &mut taken,
        );
    }
    let image = c.image();
    let mut seen = HashSet::new();
    let mut problems: Vec<usize> = numbers.into_iter().filter(|n| seen.insert(*n)).collect();
    problems.sort_unstable();
    Picture {
        suffix: suffix.to_string(),
        png: png(&image),
        width: image.width,
        height: image.height,
        problems,
        cut,
        undrawn: Vec::new(),
    }
}

/// One picture with every tabs box on its first child, then one for each other tab, up to `PICTURES`.
pub fn picture(inspected: &Inspected) -> Vec<Picture> {
    let all = every(&inspected.solved.root);
    let tabbed: Vec<&&SolvedBox> = all.iter().filter(|b| b.kind == NodeType::Tabs).collect();
    let parents: HashMap<&str, &SolvedBox> = all
        .iter()
        .flat_map(|b| b.children.iter().map(move |c| (c.path.as_str(), *b)))
        .collect();
    let mut views: Vec<(String, HashMap<String, usize>)> = vec![(String::new(), HashMap::new())];
    for (t, b) in tabbed.iter().enumerate() {
        for i in 1..b.children.len() {
            let mut tabs = HashMap::from([(b.path.clone(), i)]);
            // The tabs boxes around it show the child that leads to it.
            let (mut below, mut parent) = (**b, parents.get(b.path.as_str()).copied());
            while let Some(p) = parent {
                if p.kind == NodeType::Tabs
                    && let Some(at) = p.children.iter().position(|c| c.path == below.path)
                {
                    tabs.insert(p.path.clone(), at);
                }
                below = p;
                parent = parents.get(p.path.as_str()).copied();
            }
            let name = format!(
                "{}tab{}",
                if tabbed.len() > 1 {
                    format!("tabs{}-", t + 1)
                } else {
                    String::new()
                },
                i + 1
            );
            views.push((name, tabs));
        }
    }
    // One at a time: a picture's pixels can be 100 MB, free again once it is a PNG.
    let mut out: Vec<Picture> = views
        .iter()
        .take(PICTURES)
        .map(|(suffix, tabs)| draw(inspected, suffix, tabs))
        .collect();
    out[0].undrawn = views.iter().skip(PICTURES).map(|v| v.0.clone()).collect();
    out
}
