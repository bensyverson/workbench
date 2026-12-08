//! What is under a point of a headless view (the wb run design, section 3): an element's bounds from the shapes it draws,
//! the topmost element that takes a gesture at a point, and the point an element is named by. A group (`<g>`) has no
//! position of its own, so its bounds are its shapes'; a transform on it is not applied (the kit's own views draw their
//! shapes in the frame's units).

use super::addressing::{Entry, Takes, num};
use wb_ui::dom::DomNode;

/// An element's bounds in the view's units: `[min x, min y, max x, max y]`.
pub(super) type Bounds = [f64; 4];

/// The box one shape draws: a `rect` by `x`, `y`, `width`, `height`, a `circle` or `ellipse` by `cx`, `cy` and its radii.
fn shape(n: &DomNode) -> Option<Bounds> {
    let (x, y, w, h) = (num(n, "x")?, num(n, "y")?, num(n, "width")?, num(n, "height")?);
    Some([x, y, x + w, y + h])
}

fn round(n: &DomNode) -> Option<Bounds> {
    let (cx, cy) = (num(n, "cx")?, num(n, "cy")?);
    let (rx, ry) = match (num(n, "r"), num(n, "rx"), num(n, "ry")) {
        (Some(r), ..) => (r, r),
        (None, Some(rx), Some(ry)) => (rx, ry),
        _ => return None,
    };
    Some([cx - rx, cy - ry, cx + rx, cy + ry])
}

fn union(a: Option<Bounds>, b: Bounds) -> Option<Bounds> {
    Some(match a {
        None => b,
        Some(a) => [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])],
    })
}

/// The union of the shapes `n` and everything inside it draw, `None` for an element with none.
pub(super) fn bounds_of(n: &DomNode) -> Option<Bounds> {
    let own = shape(n).or_else(|| round(n));
    n.kids.iter().filter_map(bounds_of).fold(own, union)
}

pub(super) fn contains(b: &Bounds, p: [f64; 2]) -> bool {
    b[0] <= p[0] && p[0] <= b[2] && b[1] <= p[1] && p[1] <= b[3]
}

fn area(b: &Bounds) -> f64 {
    (b[2] - b[0]) * (b[3] - b[1])
}

/// The element that takes a gesture at `p`: the smallest whose bounds hold it, the one drawn later (over) on a tie.
pub(super) fn topmost(entries: &[Entry], p: [f64; 2]) -> Option<usize> {
    let mut best: Option<(usize, f64)> = None;
    for (i, e) in entries.iter().enumerate() {
        let Some(b) = e.bounds.filter(|_| e.takes != Takes::Nothing) else {
            continue;
        };
        if contains(&b, p) && best.is_none_or(|(_, a)| area(&b) <= a) {
            best = Some((i, area(&b)));
        }
    }
    best.map(|(i, _)| i)
}

/// A point of entry `i` that `topmost` hands back to it: its bounds' center, else the first point of a grid over them that
/// no element drawn over it covers; `None` when the bounds are all covered.
pub(super) fn landed(entries: &[Entry], i: usize) -> Option<[f64; 2]> {
    let b = entries[i].bounds?;
    const STEPS: usize = 8;
    let at = |u: f64, v: f64| [b[0] + u * (b[2] - b[0]), b[1] + v * (b[3] - b[1])];
    let mut tries = vec![at(0.5, 0.5)];
    for r in 0..=STEPS {
        for c in 0..=STEPS {
            tries.push(at(c as f64 / STEPS as f64, r as f64 / STEPS as f64));
        }
    }
    tries.into_iter().find(|p| topmost(entries, *p) == Some(i))
}
