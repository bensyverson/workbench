//! Inputs the goldens did not reach, found by comparing the solver with the retired JS panel module on trees no one wrote
//! (rev57a's review of 9061ce3a). Each says what the retired JS panel module answers for the same tree.

use wb_base::Value;
use wb_panel::{Child, Monospace, inspect, ui};

fn n(x: f64) -> Value {
    Value::Number(x)
}
fn s(x: &str) -> Value {
    Value::string(x)
}
fn p<const N: usize>(entries: [(&str, Value); N]) -> Value {
    ui::props(entries)
}

/// JavaScript's `trimEnd` leaves U+0085 (NEL) alone; Rust's `char::is_whitespace` trims it.
#[test]
fn a_wrapped_line_keeps_a_trailing_next_line_character() {
    assert_eq!(
        wb_panel::wrap(&Monospace, "a\u{85}", 100.0),
        vec!["a\u{85}".to_string()]
    );
    assert_eq!(wb_panel::wrap(&Monospace, "\u{85}", 0.0), vec!["\u{85}".to_string()]);
}

/// A grid too tall for its own height, alone in a column: the scroll candidate for the column is named from the
/// grid, a box below it, and the JS's `path.slice(from.path.length)` is empty there where a byte range panics.
#[test]
fn a_grid_alone_in_a_column_that_is_too_tall_does_not_panic() {
    let rows: Vec<Child> = (0..8)
        .map(|_| {
            ui::grid_row(
                Some(&p([])),
                vec![ui::space(Some(&p([("height", n(40.0)), ("width", n(10.0))]))).into()],
            )
            .into()
        })
        .collect();
    let grid = ui::grid(
        Some(&p([("columns", Value::Array(vec![s("fill")])), ("height", n(200.0))])),
        rows,
    );
    let panel = ui::col(Some(&p([])), vec![grid.into()]);
    let inspected = inspect(&panel, 200.0, 300.0, &Monospace).unwrap();
    assert_eq!(inspected.problems.len(), 1);
    assert_eq!(
        inspected.problems[0].fix,
        "no one change tried here fixes this without a new problem: col/grid[0] is 120 px short in height; take something out or give it more room"
    );
}

/// A prop that is a list inside a list inside a list, thousands deep, is a G003 in the retired JS panel module (its message quotes the
/// value, or says it cannot be written when `JSON.stringify` runs out); here writing it ran the stack out and aborted.
#[test]
fn a_prop_nested_thousands_deep_is_a_mistake_and_not_an_abort() {
    let mut deep = n(1.0);
    for _ in 0..3000 {
        deep = Value::Array(vec![deep]);
    }
    let panel = ui::col(Some(&p([("gap", deep)])), vec![]);
    let solved = wb_panel::solve(&panel, 200.0, 100.0, &Monospace).unwrap();
    assert_eq!(solved.diagnostics.len(), 1);
    assert_eq!(solved.diagnostics[0].code, "G003");
    assert!(solved.diagnostics[0].message.starts_with("col gap cannot be "));
    let shallow = ui::col(
        Some(&p([("gap", Value::Array(vec![n(1.0), Value::Array(vec![s("a")])]))])),
        vec![],
    );
    let solved = wb_panel::solve(&shallow, 200.0, 100.0, &Monospace).unwrap();
    assert_eq!(solved.diagnostics[0].message, "col gap cannot be [1,[\"a\"]]");
}
