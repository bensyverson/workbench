//! The author's own words about fit (Ben, 2026-12-08): a box sized `.fit` that overflows, or a `.px(n)` box the cell
//! squeezes, is a fault the author said must not happen; every other finding is information.

use wb_base::Value;
use wb_panel::{Child, Monospace, ProblemKind, declared, inspect, ui};

fn n(x: f64) -> Value {
    Value::Number(x)
}
fn s(x: &str) -> Value {
    Value::string(x)
}
fn p<const N: usize>(entries: [(&str, Value); N]) -> Value {
    ui::props(entries)
}

const LONG: &str = "a label too long for a narrow pane";

/// A column holding one row of a long text, the row's width as the author wrote it (`None`: left out).
fn column(row_width: Option<Value>) -> wb_panel::Node {
    let row_props = match row_width {
        Some(w) => p([("width", w)]),
        None => p([]),
    };
    let row = ui::row(
        Some(&row_props),
        vec![
            ui::text(LONG, Some(&p([]))).into(),
            ui::button("Apply", Some(&p([]))).into(),
        ],
    );
    ui::col(Some(&p([])), vec![Child::Node(row)])
}

fn faults(node: &wb_panel::Node, width: f64) -> Vec<declared::Fault> {
    let i = inspect(node, width, 200.0, &Monospace).unwrap();
    declared::faults(&i.solved.root, &i.problems)
}

#[test]
fn an_overflow_of_a_box_nobody_said_must_fit_is_no_declared_fault() {
    let panel = column(None);
    let i = inspect(&panel, 120.0, 200.0, &Monospace).unwrap();
    assert!(
        i.problems.iter().any(|p| p.kind == ProblemKind::Overflow),
        "the fixture overflows: {:?}",
        i.problems
    );
    assert!(faults(&panel, 120.0).is_empty());
}

#[test]
fn an_overflow_of_a_fit_box_is_a_declared_fault_that_names_the_box() {
    let panel = column(Some(s("fit")));
    let found = faults(&panel, 120.0);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].kind, ProblemKind::Overflow);
    assert!(found[0].path.starts_with("col/row"), "{}", found[0].path);
    assert!(found[0].declared.contains("fit"), "{}", found[0].declared);
}

#[test]
fn a_fit_box_that_fits_is_no_fault() {
    assert!(faults(&column(Some(s("fit"))), 900.0).is_empty());
}

/// The solver keeps a `px` box at its pixels; a meter, a slider or a scrolling box too small to use is "squeezed".
fn meter_in_row(width: Option<Value>) -> wb_panel::Node {
    let mut entries = vec![("min", n(0.0)), ("max", n(1.0)), ("value", n(0.5))];
    if let Some(w) = width {
        entries.push(("width", w));
    }
    let props = Value::object(entries.into_iter().map(|(k, v)| (k.to_string(), v)));
    let row = ui::row(Some(&p([])), vec![Child::Node(ui::meter(Some(&props)))]);
    ui::col(Some(&p([])), vec![Child::Node(row)])
}

#[test]
fn a_px_box_too_small_to_use_is_a_declared_fault_and_a_filled_one_is_not() {
    let small = meter_in_row(Some(n(20.0)));
    let i = inspect(&small, 300.0, 200.0, &Monospace).unwrap();
    assert!(
        i.problems.iter().any(|p| p.kind == ProblemKind::Squeezed),
        "{:?}",
        i.problems
    );
    let found = faults(&small, 300.0);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].kind, ProblemKind::Squeezed);
    assert_eq!(found[0].declared, "width .px(20)");
    assert!(faults(&meter_in_row(Some(n(200.0))), 300.0).is_empty(), "room enough");
    // squeezed by the cell, not by a number the author wrote: information
    let by_cell = faults(&meter_in_row(None), 20.0);
    assert!(by_cell.is_empty(), "{by_cell:?}");
}
