//! The alias conversion of a ranged type ('[decide.range-conversion]', the trapping alternative
//! to '.clamped()'): the trap path, the range edges and the operand's width give the same values,
//! the same 'conversion' trap and the same counts on the tree walker, the IR interpreter and the
//! LIR interpreter.

use crate::lir_common::*;
use crate::run_common::*;
use bench_rt::Budget;

const B: Budget = Budget {
    steps: 400_000,
    depth: 60,
    cells: 400_000,
};

/// Each case: a 'main', and what it shows ('value <show>' or 'trap <code>').
const CASES: &[(&str, &str)] = &[
    // An f64 range: in range, at the edges, and the operand's width.
    ("fn main() -> f64 { return Unit(0.75) }", "value 0.75"),
    ("fn main() -> f64 { return Unit(0.0) }", "value 0"),
    ("fn main() -> f64 { return Unit(1.0) }", "value 1"),
    ("fn main() -> f64 { let u: Unit = Unit(0.5)\nreturn u + u }", "value 1"),
    // One past each end: -1e-15 and 1 + 1e-15 are past the bounds.
    ("fn main() -> f64 { return Unit(-1e-15) }", "trap conversion"),
    ("fn main() -> f64 { return Unit(1.0 + 1e-15) }", "trap conversion"),
    // A nan fails every comparison, so it traps ('[decide.range-conversion]').
    ("fn main() -> f64 { return Unit(nan) }", "trap conversion"),
    // An infinity is past the bounds.
    ("fn main() -> f64 { return Unit(inf) }", "trap conversion"),
    ("fn main() -> f64 { return Unit(1e308 * 10) }", "trap conversion"),
    // Integer operands: in range by value, past it by value.
    ("fn main() -> f64 { return Unit(1) }", "value 1"),
    ("fn main() -> f64 { return Unit(0) }", "value 0"),
    ("fn main() -> f64 { return Unit(5) }", "trap conversion"),
    ("fn main() -> f64 { let x: f32 = 0.5\nreturn Unit(x) }", "value 0.5"),
    ("fn main() -> f64 { let x: u8 = 1\nreturn Unit(x) }", "value 1"),
    ("fn main() -> f64 { let x: i64 = 1\nreturn Unit(x) }", "value 1"),
    // An int range: whole numbers only, the bounds an 'int' holds.
    ("fn main() -> int { return Pct(50) }", "value 50"),
    ("fn main() -> int { return Pct(0) }", "value 0"),
    ("fn main() -> int { return Pct(100) }", "value 100"),
    ("fn main() -> int { return Pct(101) }", "trap conversion"),
    ("fn main() -> int { return Pct(-1) }", "trap conversion"),
    ("fn main() -> int { return Pct(50.5) }", "trap conversion"),
    ("fn main() -> int { return Pct(50.0) }", "value 50"),
    ("fn main() -> int { return Pct(nan) }", "trap conversion"),
    ("fn main() -> int { return Pct(inf) }", "trap conversion"),
    ("fn main() -> int { let x: int = 7\nreturn Pct(x) }", "value 7"),
    ("fn main() -> int { let x: u8 = 200\nreturn Pct(x) }", "trap conversion"),
    ("fn main() -> int { let x: i64 = 50\nreturn Pct(x) }", "value 50"),
];

/// The two aliases every case checks against.
fn with_types(src: &str) -> String {
    format!("type Unit = f64 in 0...1\ntype Pct = int in 0...100\n{src}")
}

/// The tree's account for 'src', and that the IR interpreter agrees with it.
fn tree_ir(src: &str) -> String {
    let c = checked(src);
    let p = lowered(&c, "main").unwrap_or_else(|e| panic!("{src}: {e}"));
    let t = tree(&c, "main", Vec::new(), B);
    let i = ir(&c, &p, "main", Vec::new(), B);
    assert!(agree(&t, &i), "{src}\n  tree {}\n  ir   {}", account(&t), account(&i));
    account(&t)
}

fn expect(account: &str, want: &str, src: &str) {
    let shown = account.split("; steps").next().unwrap_or(account);
    let ok = if want.starts_with("value ") || want.starts_with("trap ") {
        shown.starts_with(want)
    } else {
        shown.contains(want)
    };
    assert!(ok, "{src}\n  want {want}\n  got  {account}");
}

#[test]
fn tree_and_ir_give_the_range_conversion_values() {
    for (src, want) in CASES {
        expect(&tree_ir(&with_types(src)), want, src);
    }
}

#[test]
fn lir_gives_the_tree_values_traps_and_counts() {
    for (src, want) in CASES {
        let got = same_program(&with_types(src), B);
        expect(&got, want, src);
    }
}
