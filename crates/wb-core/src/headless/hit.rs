//! What is under a point of a headless view (the wb run design, section 3): an element's bounds from the shapes it draws,
//! the element that takes a gesture at a point, and the point an element is named by. A group (`<g>`) has no position of
//! its own, so its bounds are its shapes'. A `transform` moves the shapes it holds: `translate`, `scale`, a quarter-turn
//! `rotate` and an axis-aligned `matrix` keep a rectangle a rectangle. One that does not (a skew, a turn by another
//! angle) is not guessed at: the element it holds is refused (`Entry::refusal`) rather than hit in the wrong place.

use super::addressing::{Entry, Takes, num};
use wb_ui::dom::DomNode;

/// An element's bounds in the view's units: `[min x, min y, max x, max y]`.
pub(super) type Bounds = [f64; 4];

/// A transform as SVG's `matrix(a b c d e f)`: `x' = a x + c y + e`, `y' = b x + d y + f`.
pub(super) type Affine = [f64; 6];

pub(super) const IDENTITY: Affine = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

/// `a` applied after `b`.
pub(super) fn then(a: Affine, b: Affine) -> Affine {
    [
        a[0] * b[0] + a[2] * b[1],
        a[1] * b[0] + a[3] * b[1],
        a[0] * b[2] + a[2] * b[3],
        a[1] * b[2] + a[3] * b[3],
        a[0] * b[4] + a[2] * b[5] + a[4],
        a[1] * b[4] + a[3] * b[5] + a[5],
    ]
}

pub(super) fn apply_point(m: Affine, p: [f64; 2]) -> [f64; 2] {
    [m[0] * p[0] + m[2] * p[1] + m[4], m[1] * p[0] + m[3] * p[1] + m[5]]
}

pub(super) fn apply(m: Affine, b: Bounds) -> Bounds {
    let a = apply_point(m, [b[0], b[1]]);
    let z = apply_point(m, [b[2], b[3]]);
    [a[0].min(z[0]), a[1].min(z[1]), a[0].max(z[0]), a[1].max(z[1])]
}

/// A `transform` attribute as a matrix, or the step (as written) the hit test cannot honor.
pub(super) fn transform_of(text: &str) -> Result<Affine, String> {
    let mut m = IDENTITY;
    let mut rest = text.trim();
    while !rest.is_empty() {
        let (name, after) = rest.split_once('(').ok_or_else(|| rest.to_owned())?;
        let (args, tail) = after.split_once(')').ok_or_else(|| rest.to_owned())?;
        let step = format!("{}({})", name.trim(), args.trim());
        let n: Vec<f64> = args
            .split(|c: char| c == ',' || c.is_whitespace())
            .filter(|a| !a.is_empty())
            .map(|a| a.parse().map_err(|_| step.clone()))
            .collect::<Result<_, _>>()?;
        let one = match (name.trim(), n.as_slice()) {
            ("translate", [x]) => [1.0, 0.0, 0.0, 1.0, *x, 0.0],
            ("translate", [x, y]) => [1.0, 0.0, 0.0, 1.0, *x, *y],
            ("scale", [s]) => [*s, 0.0, 0.0, *s, 0.0, 0.0],
            ("scale", [x, y]) => [*x, 0.0, 0.0, *y, 0.0, 0.0],
            ("rotate", [d]) if d.rem_euclid(90.0) == 0.0 => {
                let (c, s) = match (d.rem_euclid(360.0) / 90.0) as u8 {
                    0 => (1.0, 0.0),
                    1 => (0.0, 1.0),
                    2 => (-1.0, 0.0),
                    _ => (0.0, -1.0),
                };
                [c, s, -s, c, 0.0, 0.0]
            }
            ("matrix", [a, b, c, d, e, f]) if (*b == 0.0 && *c == 0.0) || (*a == 0.0 && *d == 0.0) => {
                [*a, *b, *c, *d, *e, *f]
            }
            _ => return Err(step),
        };
        m = then(m, one);
        rest = tail.trim_start_matches([',', ' ']).trim_start();
    }
    Ok(m)
}

/// `kid`'s transform inside `parent`. The frame's flip (`scale(1 -1)` on a child of the `frame` layer) is the frame's own,
/// already in the extent, so it is no transform here.
pub(super) fn own_transform(parent: &DomNode, kid: &DomNode) -> Result<Affine, String> {
    let Some(t) = kid.attrs.get("transform") else {
        return Ok(IDENTITY);
    };
    let flip = parent.attrs.get("wb-layer").is_some_and(|l| l == "frame") && t.replace(' ', "") == "scale(1-1)";
    if flip { Ok(IDENTITY) } else { transform_of(t) }
}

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

/// The box the element's own shape draws (not its children's), `None` for one that draws none.
pub(super) fn own_shape(n: &DomNode) -> Option<Bounds> {
    shape(n).or_else(|| round(n))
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
    let mut all = shape(n).or_else(|| round(n));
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
    let mut all: Vec<Bounds> = shape(n).or_else(|| round(n)).into_iter().collect();
    for k in &n.kids {
        let m = own_transform(n, k)?;
        all.extend(regions_of(k)?.into_iter().map(|b| apply(m, b)));
    }
    Ok(all)
}

pub(super) fn contains(b: &Bounds, p: [f64; 2]) -> bool {
    b[0] <= p[0] && p[0] <= b[2] && b[1] <= p[1] && p[1] <= b[3]
}

/// The element that takes a gesture at `p`: of those whose bounds hold it, the one drawn last (entries are in drawing
/// order, a parent before its children), as a person's pointer finds it.
pub(super) fn topmost(entries: &[Entry], p: [f64; 2]) -> Option<usize> {
    entries.iter().rposition(|e| e.takes != Takes::Nothing && e.holds(p))
}

/// What a pointer finds at `p` of one layer: the element that takes a gesture there, and in a layer that takes every hit
/// (`blocks`, `hits: .all`) also a shape that takes none, which stops the pointer all the same. The one drawn last wins, so
/// a shape over a handle covers it. An element's own shape under a listener is the listener's.
pub(super) fn under(entries: &[Entry], blocks: bool, p: [f64; 2]) -> Option<usize> {
    entries.iter().rposition(|e| {
        let takes = e.takes != Takes::Nothing && e.holds(p);
        let stops =
            blocks && e.takes == Takes::Nothing && e.chain.is_empty() && e.shape.is_some_and(|b| contains(&b, p));
        takes || stops
    })
}

/// Points to try for one that shows an element: each shape it draws, its center first, then a grid over it.
pub(super) fn candidates(e: &Entry) -> Vec<[f64; 2]> {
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
    }
    tries
}

/// A point of entry `i` that `topmost` hands back to it: its bounds' center, else the first point of a grid over them that
/// no element drawn over it covers; `None` when the bounds are all covered.
pub(super) fn landed(entries: &[Entry], i: usize) -> Option<[f64; 2]> {
    entries[i].bounds?;
    candidates(&entries[i])
        .into_iter()
        .find(|p| topmost(entries, *p) == Some(i))
}
