//! rev59's probes of the `.triggers` checks (1c92f2f8): a guard must not refuse a record the run can honor.

use bench_check::*;

fn codes_of(rec: &str, control: &str) -> Vec<String> {
    let text = format!(
        "bench 1
use \"view\" {{ Node, View, text }}
{rec}
pub record State {{ n: int }}
pub builder Lens {{ title: String }}
pub language Lens {{
  fn init(p: Lens) -> State {{ return State(n: 0) }}
  fn step(st: inout State, p: Lens, t: [T max 8]) {{ for _x in t {{ st.n += 1 }} }}
  fn text(st: State, p: Lens) -> String {{ return p.title }}
}}
pub ui Lens {{
  {control}
}}
"
    );
    check_source(&text)
        .diagnostics
        .iter()
        .map(|d| d.diagnostic.code.to_string())
        .collect()
}

#[test]
fn a_velocity_that_fits_zero_to_one_is_not_refused() {
    for v in ["f64 in 0...1", "f64 in 0.0...1.0", "f64 in 0.25...1", "f64 in 0...0.5"] {
        let rec = format!("record T {{ index: int, on: bool, velocity: {v} }}");
        let got = codes_of(&rec, "control t = .triggers(count: 4)");
        assert!(got.is_empty(), "{v}: {got:?}");
    }
    let rec = "record T { index: int in 0...127, on: bool, velocity: f64 in 0...1 }";
    let got = codes_of(rec, "control t = .triggers(count: 4)");
    assert!(got.is_empty(), "{got:?}");
}

#[test]
fn a_velocity_that_does_not_fit_is_refused() {
    for v in ["f64", "f64 in -1...1", "f64 in 0...1.5", "f64 in -0.1...1"] {
        let rec = format!("record T {{ index: int, on: bool, velocity: {v} }}");
        let got = codes_of(&rec, "control t = .triggers(count: 4)");
        assert!(got.iter().any(|c| c == "A086"), "{v}: {got:?}");
    }
}

#[test]
fn keys_against_count_edges() {
    let rec = "record T { index: int, on: bool, velocity: f64 in 0...1 }";
    for (c, ok) in [
        ("control t = .triggers(count: 3, keys: [.keyA, .keyB, .keyC])", true),
        ("control t = .triggers(count: 3, keys: [])", true),
        (
            "control t = .triggers(count: 3, keys: [.keyA, .keyB, .keyC, .keyD])",
            false,
        ),
        ("control t = .triggers(keys: [.keyA, .keyB], count: 2)", true),
        (
            "control t = .triggers(count: 2, first: 5, keys: [.keyA, .keyB, .keyC])",
            false,
        ),
    ] {
        let got = codes_of(rec, c);
        assert_eq!(got.is_empty(), ok, "{c}: {got:?}");
    }
}
