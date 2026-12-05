//! Shows a function's result by its type: text for a scalar or a string, a table for a list of
//! records, a plot for a list of number pairs (a list of `vec2` is one). Generic: nothing here
//! knows what the numbers mean.

use crate::nodes::Nodes;
use wb_base::json::number_text;
use wb_base::{Value, canonical};

/// Rows of a table shown; a longer list says how many more there were.
pub const MAX_ROWS: usize = 200;
/// Points of a plot drawn.
pub const MAX_POINTS: usize = 20_000;
const PLOT_SIZE: f64 = 420.0;
const PLOT_PAD: f64 = 28.0;

/// What a run came to.
#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    /// Nothing to show yet (no function chosen, or not run).
    Idle(String),
    Value(Value),
    /// The function failed with a value (`fail`/`throw`).
    Failed(Value),
    /// The run stopped: a trap, a budget, or a message for the reader.
    Stopped(String),
}

/// How a value is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Text,
    Table,
    Plot,
}

fn is_pair(v: &Value) -> bool {
    matches!(v.as_array(), Some([Value::Number(_), Value::Number(_)]))
}

pub fn classify(v: &Value) -> Shape {
    match v {
        Value::Array(a) if !a.is_empty() && a.iter().all(|x| matches!(x, Value::Object(_))) => Shape::Table,
        Value::Array(a) if !a.is_empty() && a.iter().all(is_pair) => Shape::Plot,
        _ => Shape::Text,
    }
}

/// A value as a reader wants to see it in a cell or a line: a string without quotes.
pub fn plain(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => number_text(*n),
        Value::Null => String::new(),
        other => canonical(other),
    }
}

pub fn render(n: &mut Nodes, parent: u32, outcome: &Outcome) {
    match outcome {
        Outcome::Idle(why) => {
            n.el_text(parent, "p", &[("class", "wb-note")], why);
        }
        Outcome::Stopped(why) => {
            n.el_text(parent, "pre", &[("class", "wb-stopped")], why);
        }
        Outcome::Failed(v) => {
            n.el_text(
                parent,
                "pre",
                &[("class", "wb-stopped")],
                &format!("failed: {}", plain(v)),
            );
        }
        Outcome::Value(v) => match classify(v) {
            Shape::Table => table(n, parent, v),
            Shape::Plot => plot(n, parent, v),
            Shape::Text => {
                n.el_text(parent, "pre", &[("class", "wb-text")], &plain(v));
            }
        },
    }
}

fn table(n: &mut Nodes, parent: u32, v: &Value) {
    let rows = v.as_array().unwrap_or(&[]);
    let mut columns: Vec<&str> = Vec::new();
    for r in rows {
        if let Value::Object(o) = r {
            for k in o.keys() {
                if !columns.contains(&k.as_str()) {
                    columns.push(k);
                }
            }
        }
    }
    let t = n.el(parent, "table", &[("class", "wb-table")]);
    let head = n.el(t, "tr", &[]);
    for c in &columns {
        n.el_text(head, "th", &[], c);
    }
    for r in rows.iter().take(MAX_ROWS) {
        let tr = n.el(t, "tr", &[]);
        for c in &columns {
            let cell = r.get(c).map(plain).unwrap_or_default();
            let numeric = matches!(r.get(c), Some(Value::Number(_)));
            n.el_text(tr, "td", &[("class", if numeric { "num" } else { "" })], &cell);
        }
    }
    if rows.len() > MAX_ROWS {
        n.el_text(
            parent,
            "p",
            &[("class", "wb-note")],
            &format!("{} more rows not shown.", rows.len() - MAX_ROWS),
        );
    }
}

fn fmt(x: f64) -> String {
    let s = format!("{x:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn plot(n: &mut Nodes, parent: u32, v: &Value) {
    let pts: Vec<(f64, f64)> = v
        .as_array()
        .unwrap_or(&[])
        .iter()
        .filter_map(|p| match p.as_array() {
            Some([Value::Number(x), Value::Number(y)]) if x.is_finite() && y.is_finite() => Some((*x, *y)),
            _ => None,
        })
        .collect();
    let total = v.as_array().map_or(0, <[Value]>::len);
    if pts.is_empty() {
        n.el_text(parent, "pre", &[("class", "wb-text")], &plain(v));
        return;
    }
    let (mut x0, mut x1, mut y0, mut y1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
    for (x, y) in &pts {
        (x0, x1, y0, y1) = (x0.min(*x), x1.max(*x), y0.min(*y), y1.max(*y));
    }
    // One scale for both axes, so a round pattern is drawn round; the box is centered.
    let inner = PLOT_SIZE - 2.0 * PLOT_PAD;
    let span = (x1 - x0).max(y1 - y0);
    // One point, or points all alike, have no extent to scale: draw them at the center.
    let scale = if span > 0.0 && (inner / span).is_finite() {
        inner / span
    } else {
        1.0
    };
    let (ox, oy) = (
        PLOT_PAD + (inner - (x1 - x0) * scale) / 2.0,
        PLOT_PAD + (inner - (y1 - y0) * scale) / 2.0,
    );
    let px = |x: f64| ox + (x - x0) * scale;
    let py = |y: f64| PLOT_SIZE - (oy + (y - y0) * scale);
    n.el_text(
        parent,
        "p",
        &[("class", "wb-note")],
        &format!(
            "{} points; x {} to {}, y {} to {}{}",
            pts.len().min(MAX_POINTS),
            fmt(x0),
            fmt(x1),
            fmt(y0),
            fmt(y1),
            if total > pts.len() {
                " (non-finite points left out)"
            } else {
                ""
            }
        ),
    );
    let size = fmt(PLOT_SIZE);
    let svg = n.svg(
        parent,
        "svg",
        &[
            ("class", "wb-plot"),
            ("viewBox", &format!("0 0 {size} {size}")),
            ("width", &size),
            ("height", &size),
        ],
    );
    n.svg(
        svg,
        "rect",
        &[
            ("x", &fmt(PLOT_PAD / 2.0)),
            ("y", &fmt(PLOT_PAD / 2.0)),
            ("width", &fmt(PLOT_SIZE - PLOT_PAD)),
            ("height", &fmt(PLOT_SIZE - PLOT_PAD)),
            ("class", "wb-plot-frame"),
        ],
    );
    // Axes through the origin when it is inside the data's box.
    if x0 <= 0.0 && x1 >= 0.0 {
        let (a, b) = (fmt(px(0.0)), fmt(PLOT_PAD / 2.0));
        let c = fmt(PLOT_SIZE - PLOT_PAD / 2.0);
        n.svg(
            svg,
            "line",
            &[
                ("x1", &a),
                ("y1", &b),
                ("x2", &a),
                ("y2", &c),
                ("class", "wb-plot-axis"),
            ],
        );
    }
    if y0 <= 0.0 && y1 >= 0.0 {
        let (a, b) = (fmt(py(0.0)), fmt(PLOT_PAD / 2.0));
        let c = fmt(PLOT_SIZE - PLOT_PAD / 2.0);
        n.svg(
            svg,
            "line",
            &[
                ("x1", &b),
                ("y1", &a),
                ("x2", &c),
                ("y2", &a),
                ("class", "wb-plot-axis"),
            ],
        );
    }
    // Every point in one path: a zero-length segment with round caps is a dot.
    let mut d = String::new();
    for (x, y) in pts.iter().take(MAX_POINTS) {
        d.push_str(&format!("M{} {}h0", fmt(px(*x)), fmt(py(*y))));
    }
    n.svg(svg, "path", &[("d", &d), ("class", "wb-plot-dots")]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use wb_abi::Patch;
    use wb_base::parse;

    fn shape(json: &str) -> Shape {
        classify(&parse(json).unwrap())
    }

    #[test]
    fn values_are_classified_by_shape() {
        assert_eq!(shape("3.5"), Shape::Text);
        assert_eq!(shape("\"hi\""), Shape::Text);
        assert_eq!(shape("[]"), Shape::Text);
        assert_eq!(shape("[1, 2, 3]"), Shape::Text);
        assert_eq!(shape("[{\"a\": 1}, {\"a\": 2, \"b\": \"x\"}]"), Shape::Table);
        assert_eq!(shape("[[1, 2], [3, 4.5]]"), Shape::Plot);
        assert_eq!(shape("[[1, 2], [3]]"), Shape::Text, "a ragged list is not a plot");
        assert_eq!(shape("[[1, 2, 3]]"), Shape::Text, "a vec3 is not a pair");
        assert_eq!(shape("[{\"a\": 1}, 2]"), Shape::Text);
    }

    fn render_json(json: &str) -> Vec<Patch> {
        let mut n = Nodes::new(0);
        render(&mut n, 10, &Outcome::Value(parse(json).unwrap()));
        n.patches
    }

    fn attr(ps: &[Patch], name: &str) -> Vec<String> {
        ps.iter()
            .filter_map(|p| match p {
                Patch::Attr { name: n, value, .. } if n == name => Some(value.clone()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_table_has_the_union_of_keys_as_columns_in_first_seen_order() {
        let ps = render_json("[{\"a\": 1}, {\"a\": 2, \"b\": \"x\"}]");
        let texts: Vec<&str> = ps
            .iter()
            .filter_map(|p| match p {
                Patch::Text { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(texts, vec!["a", "b", "1", "", "2", "x"]);
    }

    #[test]
    fn a_long_table_is_cut_and_says_so() {
        let rows: Vec<String> = (0..MAX_ROWS + 5).map(|i| format!("{{\"i\": {i}}}")).collect();
        let ps = render_json(&format!("[{}]", rows.join(",")));
        let tds = ps
            .iter()
            .filter(|p| matches!(p, Patch::Create { tag, .. } if tag == "td"))
            .count();
        assert_eq!(tds, MAX_ROWS);
        assert!(
            ps.iter()
                .any(|p| matches!(p, Patch::Text { text, .. } if text == "5 more rows not shown."))
        );
    }

    #[test]
    fn a_plot_is_one_path_of_dots_scaled_equally_and_flipped() {
        let ps = render_json("[[0, 0], [2, 0], [2, 1]]");
        let d = &attr(&ps, "d")[0];
        // Wider than tall: x fills the inner box (28..392); y is centered and flipped.
        assert!(d.starts_with("M28 "), "{d}");
        assert!(d.contains("M392 "), "{d}");
        assert_eq!(d.matches("h0").count(), 3);
        assert!(
            ps.iter()
                .any(|p| matches!(p, Patch::Create { svg: true, tag, .. } if tag == "svg"))
        );
        // The origin is inside the box, so both axes are drawn.
        assert_eq!(
            ps.iter()
                .filter(|p| matches!(p, Patch::Create { tag, .. } if tag == "line"))
                .count(),
            2
        );
    }

    #[test]
    fn a_plot_leaves_out_non_finite_points_and_a_single_point_does_not_divide_by_zero() {
        let mut n = Nodes::new(0);
        let v = Value::Array(vec![
            Value::Array(vec![Value::Number(1.0), Value::Number(1.0)]),
            Value::Array(vec![Value::Number(f64::NAN), Value::Number(1.0)]),
        ]);
        render(&mut n, 10, &Outcome::Value(v));
        let d = &attr(&n.patches, "d")[0];
        assert_eq!(d.matches("h0").count(), 1);
        assert!(!d.contains("NaN") && !d.contains("inf"), "{d}");
    }

    #[test]
    fn scalars_strings_and_stops_are_plain_text() {
        let mut n = Nodes::new(0);
        render(&mut n, 10, &Outcome::Value(Value::string("hello")));
        render(&mut n, 10, &Outcome::Value(Value::Number(2.5)));
        render(&mut n, 10, &Outcome::Stopped("trap".into()));
        let texts: Vec<_> = n
            .patches
            .iter()
            .filter_map(|p| match p {
                Patch::Text { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(texts, vec!["hello", "2.5", "trap"]);
    }
}
