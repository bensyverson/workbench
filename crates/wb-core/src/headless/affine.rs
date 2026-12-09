//! The transforms of a headless view's tree (the wb run design, section 3): a `transform` attribute as a matrix. A handle can
//! be aimed at through the steps that keep a rectangle a rectangle (`translate`, `scale`, a quarter-turn `rotate`, an
//! axis-aligned `matrix`); a shape that only covers is placed by any step, whatever it turns.

use wb_ui::dom::DomNode;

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

/// The matrix that undoes `m`, `None` for one that flattens the plane.
pub(super) fn invert(m: Affine) -> Option<Affine> {
    let det = m[0] * m[3] - m[1] * m[2];
    (det != 0.0 && det.is_finite()).then(|| {
        let (a, b, c, d) = (m[3] / det, -m[1] / det, -m[2] / det, m[0] / det);
        [a, b, c, d, -(a * m[4] + c * m[5]), -(b * m[4] + d * m[5])]
    })
}

/// The turn by `d` degrees, exact for a quarter turn so a rectangle stays one to the last bit.
fn turn(d: f64) -> Affine {
    let (s, c) = if d.rem_euclid(90.0) == 0.0 {
        match (d.rem_euclid(360.0) / 90.0) as u8 {
            0 => (0.0, 1.0),
            1 => (1.0, 0.0),
            2 => (0.0, -1.0),
            _ => (-1.0, 0.0),
        }
    } else {
        d.to_radians().sin_cos()
    };
    [c, s, -s, c, 0.0, 0.0]
}

/// One step of a `transform` as a matrix, and whether it keeps a rectangle a rectangle (axes stay axes).
fn step_matrix(name: &str, n: &[f64]) -> Option<(Affine, bool)> {
    let shift = |x: f64, y: f64| [1.0, 0.0, 0.0, 1.0, x, y];
    Some(match (name, n) {
        ("translate", [x]) => (shift(*x, 0.0), true),
        ("translate", [x, y]) => (shift(*x, *y), true),
        ("scale", [s]) => ([*s, 0.0, 0.0, *s, 0.0, 0.0], true),
        ("scale", [x, y]) => ([*x, 0.0, 0.0, *y, 0.0, 0.0], true),
        ("rotate", [d]) => (turn(*d), d.rem_euclid(90.0) == 0.0),
        ("rotate", [d, cx, cy]) => (
            then(shift(*cx, *cy), then(turn(*d), shift(-cx, -cy))),
            d.rem_euclid(90.0) == 0.0,
        ),
        ("skewX", [d]) => ([1.0, 0.0, d.to_radians().tan(), 1.0, 0.0, 0.0], false),
        ("skewY", [d]) => ([1.0, d.to_radians().tan(), 0.0, 1.0, 0.0, 0.0], false),
        ("matrix", [a, b, c, d, e, f]) => (
            [*a, *b, *c, *d, *e, *f],
            (*b == 0.0 && *c == 0.0) || (*a == 0.0 && *d == 0.0),
        ),
        _ => return None,
    })
}

/// A `transform` attribute as a matrix, or the step (as written) that cannot be read. With `rects_only`, a step that
/// turns a rectangle into a parallelogram is that step too.
fn parse_transform(text: &str, rects_only: bool) -> Result<Affine, String> {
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
        match step_matrix(name.trim(), &n) {
            Some((one, keeps)) if keeps || !rects_only => m = then(m, one),
            _ => return Err(step),
        }
        rest = tail.trim_start_matches([',', ' ']).trim_start();
    }
    Ok(m)
}

/// `kid`'s transform inside `parent`. The frame's flip (`scale(1 -1)` on a child of the `frame` layer) is the frame's own,
/// already in the extent, so it is no transform here.
fn transform_in(parent: &DomNode, kid: &DomNode, rects_only: bool) -> Result<Affine, String> {
    let Some(t) = kid.attrs.get("transform") else {
        return Ok(IDENTITY);
    };
    let flip = parent.attrs.get("wb-layer").is_some_and(|l| l == "frame") && t.replace(' ', "") == "scale(1-1)";
    if flip {
        Ok(IDENTITY)
    } else {
        parse_transform(t, rects_only)
    }
}

/// `kid`'s transform inside `parent`, or the step the hit test cannot aim a handle through.
pub(super) fn own_transform(parent: &DomNode, kid: &DomNode) -> Result<Affine, String> {
    transform_in(parent, kid, true)
}

/// `kid`'s transform inside `parent`, whatever it turns: where a shape is drawn, for what it covers.
pub(super) fn exact_transform(parent: &DomNode, kid: &DomNode) -> Result<Affine, String> {
    transform_in(parent, kid, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_turn_by_another_angle_is_read_exactly_and_refused_for_rectangles() {
        assert!(parse_transform("rotate(45)", true).is_err());
        let m = parse_transform("rotate(45)", false).expect("read");
        let p = apply_point(m, [1.0, 0.0]);
        assert!((p[0] - 0.5_f64.sqrt()).abs() < 1e-12 && (p[1] - 0.5_f64.sqrt()).abs() < 1e-12);
        assert_eq!(parse_transform("rotate(90)", true), Ok([0.0, 1.0, -1.0, 0.0, 0.0, 0.0]));
    }

    #[test]
    fn a_turn_about_a_point_and_a_skew_are_read() {
        let m = parse_transform("rotate(90 10 10)", true).expect("read");
        assert_eq!(apply_point(m, [20.0, 10.0]), [10.0, 20.0]);
        assert!(parse_transform("skewX(30)", true).is_err());
        assert!(parse_transform("skewX(30)", false).is_ok());
        assert!(parse_transform("wobble(1)", false).is_err());
    }

    #[test]
    fn a_matrix_undoes_itself() {
        let m = parse_transform("translate(5 6) rotate(30) scale(2 3)", false).expect("read");
        let q = apply_point(invert(m).expect("invertible"), apply_point(m, [1.5, -2.0]));
        assert!((q[0] - 1.5).abs() < 1e-12 && (q[1] + 2.0).abs() < 1e-12);
        assert_eq!(invert([0.0; 6]), None);
    }
}
