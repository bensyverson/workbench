//! What is under a point of a headless view (the wb run design, section 3): an element's bounds from the shapes it draws,
//! the element that takes a gesture at a point, and the point an element is named by. A group (`<g>`) has no position of
//! its own, so its bounds are its shapes'. A `transform` moves the shapes it holds: `translate`, `scale`, a quarter-turn
//! `rotate` and an axis-aligned `matrix` keep a rectangle a rectangle. One that does not (a skew, a turn by another
//! angle) is not guessed at: the element it holds is refused (`Entry::refusal`) rather than hit in the wrong place. A
//! plain shape that covers (`Cover`) is placed through any transform, as it is only ever tested for a point.

use super::addressing::{Entry, Takes, num};
use super::affine::invert;
pub(super) use super::affine::{Affine, IDENTITY, apply_point, exact_transform, own_transform, then};
use wb_ui::dom::DomNode;

/// An element's bounds in the view's units: `[min x, min y, max x, max y]`.
pub(super) type Bounds = [f64; 4];

pub(super) fn apply(m: Affine, b: Bounds) -> Bounds {
    let a = apply_point(m, [b[0], b[1]]);
    let z = apply_point(m, [b[2], b[3]]);
    [a[0].min(z[0]), a[1].min(z[1]), a[0].max(z[0]), a[1].max(z[1])]
}

/// The box one shape draws: a `rect` by `x`, `y`, `width`, `height`, a `circle` or `ellipse` by `cx`, `cy` and its radii.
fn shape(n: &DomNode, unsaid: Option<f64>) -> Option<Bounds> {
    let at = |k: &str| num(n, k).or(unsaid);
    let (x, y, w, h) = (at("x")?, at("y")?, num(n, "width")?, num(n, "height")?);
    Some([x, y, x + w, y + h])
}

fn round(n: &DomNode, unsaid: Option<f64>) -> Option<Bounds> {
    let at = |k: &str| num(n, k).or(unsaid);
    // SVG defaults a circle's or ellipse's center to the origin, and VIEWS.md gives an ellipse rx and ry only,
    // placed by a translate ([attr.table]): a missing center is 0, not a shape with no place.
    let (cx, cy) = (at("cx").unwrap_or(0.0), at("cy").unwrap_or(0.0));
    let (rx, ry) = match (num(n, "r"), num(n, "rx"), num(n, "ry")) {
        (Some(r), ..) => (r, r),
        (None, Some(rx), Some(ry)) => (rx, ry),
        _ => return None,
    };
    Some([cx - rx, cy - ry, cx + rx, cy + ry])
}

/// A shape that takes the pointer by what it paints, where it is drawn: the page's SVG `pointer-events`.
#[derive(Clone, Copy)]
pub(super) struct Cover {
    /// An ellipse in `local`'s box, not the box.
    pub(super) round: bool,
    local: Bounds,
    /// The view's units to the shape's own.
    inverse: Affine,
    /// The box it fills in the view's units.
    pub(super) bounds: Bounds,
}

impl Cover {
    pub(super) fn holds(&self, p: [f64; 2]) -> bool {
        let q = apply_point(self.inverse, p);
        if !self.round {
            return contains(&self.local, q);
        }
        let (rx, ry) = (
            (self.local[2] - self.local[0]) / 2.0,
            (self.local[3] - self.local[1]) / 2.0,
        );
        let (dx, dy) = (q[0] - (self.local[0] + rx), q[1] - (self.local[1] + ry));
        rx > 0.0 && ry > 0.0 && (dx / rx).powi(2) + (dy / ry).powi(2) <= 1.0
    }
}

/// What `n` takes of the pointer by being drawn: a `rect`, `circle` or `ellipse` that paints a fill, `to_view` being the
/// exact transforms from the view's root down to it. A fill of `none` takes none. Not modeled, so covering nothing: a
/// stroke-only outline (the page hits its line), text and a path.
pub(super) fn cover_of(n: &DomNode, to_view: Affine) -> Option<Cover> {
    cover_with(n, to_view, None)
}

/// `cover_of` for a shape of a lifted layer, which most often says no place: SVG puts it at the layer's point.
pub(super) fn lifted_cover(n: &DomNode, to_view: Affine) -> Option<Cover> {
    cover_with(n, to_view, Some(0.0))
}

/// `unsaid` stands for a place the shape does not give, `None` to leave such a shape out.
fn cover_with(n: &DomNode, to_view: Affine, unsaid: Option<f64>) -> Option<Cover> {
    if n.attrs.get("fill").is_some_and(|f| f == "none") {
        return None;
    }
    let (local, round) = match n.tag()? {
        "rect" => (shape(n, unsaid)?, false),
        "circle" | "ellipse" => (round(n, unsaid)?, true),
        _ => return None,
    };
    let corners = [
        apply_point(to_view, [local[0], local[1]]),
        apply_point(to_view, [local[2], local[1]]),
        apply_point(to_view, [local[0], local[3]]),
        apply_point(to_view, [local[2], local[3]]),
    ];
    let low = |i: usize| corners.iter().map(|c| c[i]).fold(f64::INFINITY, f64::min);
    let high = |i: usize| corners.iter().map(|c| c[i]).fold(f64::NEG_INFINITY, f64::max);
    Some(Cover {
        round,
        local,
        inverse: invert(to_view)?,
        bounds: [low(0), low(1), high(0), high(1)],
    })
}

fn union(a: Option<Bounds>, b: Bounds) -> Option<Bounds> {
    Some(match a {
        None => b,
        Some(a) => [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])],
    })
}

/// The union of the shapes `n` and everything inside it draw, in `n`'s own units (its own `transform` is its parent's to
/// apply), `None` for an element with none. The `Err` is the first transform inside it that the hit test cannot honor.
pub(super) fn bounds_of(n: &DomNode) -> Result<Option<Bounds>, String> {
    let mut all = shape(n, None).or_else(|| round(n, None));
    for k in &n.kids {
        let m = own_transform(n, k)?;
        if let Some(b) = bounds_of(k)? {
            all = union(all, apply(m, b));
        }
    }
    Ok(all)
}

/// Every shape `n` and everything inside it draws, each in `n`'s own units: where a pointer is on `n`. A group's regions are
/// its shapes', so the gap between two of them is not the group's.
pub(super) fn regions_of(n: &DomNode) -> Result<Vec<Bounds>, String> {
    let mut all: Vec<Bounds> = shape(n, None).or_else(|| round(n, None)).into_iter().collect();
    for k in &n.kids {
        let m = own_transform(n, k)?;
        all.extend(regions_of(k)?.into_iter().map(|b| apply(m, b)));
    }
    Ok(all)
}

pub(super) fn contains(b: &Bounds, p: [f64; 2]) -> bool {
    b[0] <= p[0] && p[0] <= b[2] && b[1] <= p[1] && p[1] <= b[3]
}

/// Whether `e` stands in the coordinate space `space` asks for. `None` asks for any: the two embedded `<svg>`s of an
/// HTML-flow view are placed apart by a layout headless has not, so one's shapes are no cover of the other's (leaf `5lNdTg`);
/// within one space, paint order decides as before.
fn in_space(e: &Entry, space: Option<u32>) -> bool {
    space.is_none_or(|s| e.space == s)
}

/// What a pointer finds at `p` of one view: the element that takes a gesture there, and in a view whose plain shapes take
/// the pointer (`solid`: an ordinary view, a `hits: .all` layer) also a painted shape that takes none, which stops it all the
/// same. The one drawn last wins (entries are in drawing order, a parent before its children), so a shape over a handle
/// covers it. An element's own shape under a listener is the listener's. `space` narrows the search to one coordinate space;
/// `None` weighs every entry.
pub(super) fn under(entries: &[Entry], solid: bool, space: Option<u32>, p: [f64; 2]) -> Option<usize> {
    entries.iter().rposition(|e| {
        if !in_space(e, space) {
            return false;
        }
        let takes = e.takes != Takes::Nothing && e.holds(p);
        let stops = solid && e.takes == Takes::Nothing && e.chain.is_empty() && e.cover.is_some_and(|c| c.holds(p));
        takes || stops
    })
}

/// The boxes of what an entry can stand over others with: the shapes of one that takes a gesture, the box of a plain shape that
/// covers.
pub(super) fn standing(e: &Entry) -> Vec<Bounds> {
    let mut boxes = if e.takes == Takes::Nothing {
        Vec::new()
    } else {
        e.regions.clone()
    };
    boxes.extend(e.cover.map(|c| c.bounds));
    boxes
}

/// The boxes drawn after entry `i` that could stand over it, within `space` (`None`: every entry).
pub(super) fn rivals(entries: &[Entry], space: Option<u32>, i: usize) -> Vec<Bounds> {
    entries[i + 1..]
        .iter()
        .filter(|e| in_space(e, space))
        .flat_map(standing)
        .collect()
}

/// The cut points along one axis of `lo..hi` that the `edges` of other boxes make, the ends included.
fn cuts(lo: f64, hi: f64, edges: impl Iterator<Item = f64>) -> Vec<f64> {
    let mut all: Vec<f64> = [lo, hi]
        .into_iter()
        .chain(edges.filter(|e| lo < *e && *e < hi))
        .collect();
    all.sort_by(f64::total_cmp);
    all.dedup();
    all
}

/// Points to try for one that shows an element: each shape it draws, its center first, then a grid over it, then the middle
/// of every cell the `rivals`' edges cut it into, so a bare strip narrower than the grid's step is still tried. Every
/// rival that overlaps a shape cuts it, whatever their number (leaf 5zRexY): the cells grow as the square of how many
/// overlap one shape, and `landed` stops at the first that shows the element, so a thin element among many bars tries
/// few of them.
pub(super) fn candidates(e: &Entry, rivals: &[Bounds]) -> Vec<[f64; 2]> {
    const STEPS: usize = 8;
    let mut tries = Vec::new();
    for b in &e.regions {
        let at = |u: f64, v: f64| [b[0] + u * (b[2] - b[0]), b[1] + v * (b[3] - b[1])];
        tries.push(at(0.5, 0.5));
        for r in 0..=STEPS {
            for c in 0..=STEPS {
                tries.push(at(c as f64 / STEPS as f64, r as f64 / STEPS as f64));
            }
        }
        let near: Vec<&Bounds> = rivals
            .iter()
            .filter(|r| r[0] <= b[2] && b[0] <= r[2] && r[1] <= b[3] && b[1] <= r[3])
            .collect();
        if near.is_empty() {
            continue;
        }
        let xs = cuts(b[0], b[2], near.iter().flat_map(|r| [r[0], r[2]]));
        let ys = cuts(b[1], b[3], near.iter().flat_map(|r| [r[1], r[3]]));
        for y in ys.windows(2) {
            for x in xs.windows(2) {
                tries.push([(x[0] + x[1]) / 2.0, (y[0] + y[1]) / 2.0]);
            }
        }
    }
    tries
}

/// A point of entry `i` that `under` hands back to it: its bounds' center, else the first point of a grid over them that
/// no element drawn over it covers; `None` when the bounds are all covered. Only entries in `i`'s own coordinate space are
/// weighed as covers (leaf `5lNdTg`).
pub(super) fn landed(entries: &[Entry], solid: bool, i: usize) -> Option<[f64; 2]> {
    let space = Some(entries[i].space);
    entries[i].bounds?;
    candidates(&entries[i], &rivals(entries, space, i))
        .into_iter()
        .find(|p| under(entries, solid, space, *p) == Some(i))
}
