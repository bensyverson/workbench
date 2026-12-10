//! What each budget counts (`[decide.budgets]`) and the trap names (`[decide.trap-names]`).
//! A tight budget is the probe: a program that fits exactly passes, one unit less traps.

use crate::common;

use bench_eval::{Budget, TrapKind};

const WIDE: Budget = Budget {
    steps: 10_000_000,
    depth: 372,
    cells: 10_000_000,
};

fn steps(src: &str, n: u64) -> String {
    common::show_with(src, Budget { steps: n, ..WIDE })
}
fn depth(src: &str, n: u32) -> String {
    common::show_with(src, Budget { depth: n, ..WIDE })
}
fn cells(src: &str, n: u64) -> String {
    common::show_with(src, Budget { cells: n, ..WIDE })
}

// ---- steps ----

#[test]
fn a_while_pass_is_charged_after_its_test() {
    let _rule = "decide.budgets";
    // main is one step; the test that fails ends the loop without a pass.
    let src = "fn main() -> int { var i = 0\nwhile i < 3 { i += 1 }\nreturn i }";
    assert_eq!(steps(src, 4), "3");
    assert_eq!(steps(src, 3), "trap:steps");
}

#[test]
fn a_for_pass_is_one_step() {
    let _rule = "decide.budgets";
    let src = "fn main() -> int { var t = 0\nfor i in 0 ..< 3 { t += i }\nreturn t }";
    assert_eq!(steps(src, 4), "3");
    assert_eq!(steps(src, 3), "trap:steps");
}

#[test]
fn a_call_is_charged_after_its_arguments_are_evaluated() {
    let _rule = "decide.budgets";
    // The argument's own call and the division by zero come before f's entry is charged.
    let src =
        "fn zero() -> int { return 0 }\nfn f(a: int) -> int { return a }\nfn main() -> int { return f(1 / zero()) }";
    assert_eq!(steps(src, 2), "trap:division-by-zero");
}

#[test]
fn a_lambda_call_is_one_step() {
    let _rule = "decide.budgets";
    let src = "fn main() -> int { return [1, 2, 3].map((x) => x).count }";
    assert_eq!(steps(src, 4), "3");
    assert_eq!(steps(src, 3), "trap:steps");
}

#[test]
fn a_core_function_through_a_function_value_is_not_a_step() {
    let _rule = "decide.budgets";
    let src = "fn main() -> int { let xs: [int] = [-1, -2]\nreturn xs.map(abs).count }";
    assert_eq!(steps(src, 1), "2");
}

// ---- depth ----

#[test]
fn depth_counts_functions_and_lambdas_and_not_core_functions() {
    let _rule = "decide.budgets";
    let core = "fn main() -> int { let xs: [int] = [-1]\nreturn xs.map(abs).count }";
    assert_eq!(depth(core, 1), "1");
    let lam = "fn main() -> int { return [1].map((x) => x).count }";
    assert_eq!(depth(lam, 2), "1");
    assert_eq!(depth(lam, 1), "trap:depth");
}

// ---- cells ----

#[test]
fn literals_copies_and_assignment_charge_nothing() {
    let _rule = "decide.budgets";
    let src = "fn main() -> int { var xs = [1, 2, 3]\nlet m: [String: int] = [\"a\": 1]\nlet s = \"abc\"\nvar b = xs\nb[0] = 9\nxs = b\nlet t = (xs, s, m)\nreturn t.0.count }";
    assert_eq!(cells(src, 0), "3");
}

#[test]
fn push_and_concatenation_charge_only_what_they_add() {
    let _rule = "decide.budgets";
    let push = "fn main() -> int { var xs = [1, 2, 3]\nxs.push(4)\nreturn xs.count }";
    assert_eq!(cells(push, 1), "4");
    assert_eq!(cells(push, 0), "trap:cells");
    let cat = "fn main() -> int { let xs = [1, 2, 3]\nlet ys = xs + [4]\nreturn ys.count }";
    assert_eq!(cells(cat, 1), "4");
    assert_eq!(cells(cat, 0), "trap:cells");
    let s = "fn main() -> int { var s = \"abc\"\ns += \"de\"\nreturn s.chars.count }";
    // 2 added to the string, then 5 for `chars`.
    assert_eq!(cells(s, 7), "5");
    assert_eq!(cells(s, 6), "trap:cells");
}

#[test]
fn a_new_collection_charges_everything_new_in_it() {
    let _rule = "decide.budgets";
    let map = "fn main() -> int { return [1, 2, 3].map((x) => x).count }";
    assert_eq!(cells(map, 3), "3");
    assert_eq!(cells(map, 2), "trap:cells");
    let slice = "fn main() -> int { return [1, 2, 3, 4].slice(1, 3).count }";
    assert_eq!(cells(slice, 2), "2");
    assert_eq!(cells(slice, 1), "trap:cells");
    let keys = "fn main() -> int { let m: [String: int] = [\"a\": 1, \"b\": 2]\nreturn m.keys.count }";
    assert_eq!(cells(keys, 2), "2");
    assert_eq!(cells(keys, 1), "trap:cells");
    let list = "fn main() -> int { return List(4, (i) => i).count }";
    assert_eq!(cells(list, 4), "4");
    assert_eq!(cells(list, 3), "trap:cells");
}

#[test]
fn a_string_costs_one_cell_per_code_point() {
    let _rule = "decide.budgets";
    // Three code points, six bytes.
    let interp = "fn main() -> int { let s = \"\u{e9}\u{e9}\u{e9}\"\nlet t = \"{s}\"\nreturn t.chars.count }";
    assert_eq!(cells(interp, 6), "3");
    assert_eq!(cells(interp, 5), "trap:cells");
    let rep = "fn main() -> String { return \"\u{e9}\".repeat(3) }";
    assert_eq!(cells(rep, 3), "\"\u{e9}\u{e9}\u{e9}\"");
    assert_eq!(cells(rep, 2), "trap:cells");
}

#[test]
fn each_piece_of_a_split_is_charged() {
    let _rule = "decide.budgets";
    // Two list items and one code point in each piece.
    let src = "fn main() -> int { return \"a,b\".split(\",\").count }";
    assert_eq!(cells(src, 4), "2");
    assert_eq!(cells(src, 3), "trap:cells");
}

#[test]
fn storing_a_new_map_key_or_set_member_charges_one_and_an_old_one_nothing() {
    let _rule = "decide.budgets";
    let m = "fn main() -> int { var m: [String: int] = []\nm[\"a\"] = 1\nm[\"a\"] = 2\nm[\"a\"] = 3\nreturn m.count }";
    assert_eq!(cells(m, 1), "1");
    assert_eq!(cells(m, 0), "trap:cells");
    let s = "fn main() -> int { var s = Set<int>()\ns.insert(1)\ns.insert(1)\nreturn s.count }";
    assert_eq!(cells(s, 1), "1");
    assert_eq!(cells(s, 0), "trap:cells");
    let d = "fn main() -> int { var m: [String: int] = []\nm[\"a\", default: 0] += 1\nm[\"a\", default: 0] += 1\nreturn m.count }";
    assert_eq!(cells(d, 1), "1");
}

// ---- trap names ----

#[test]
fn the_trap_names_are_the_nine() {
    let _rule = "decide.trap-names";
    // An exhaustive match: another kind (an internal error among them) will not compile here.
    // `memory` (2026-12-10) is raised only by the engines that run the LIR; bench-eval names it.
    let all = [
        TrapKind::Index,
        TrapKind::Overflow,
        TrapKind::DivisionByZero,
        TrapKind::Conversion,
        TrapKind::Capacity,
        TrapKind::NegativeExponent,
        TrapKind::Steps,
        TrapKind::Depth,
        TrapKind::Cells,
        TrapKind::NameType,
        TrapKind::Unset,
        TrapKind::Memory,
    ];
    let names: Vec<&str> = all
        .iter()
        .map(|k| match k {
            TrapKind::Index
            | TrapKind::Overflow
            | TrapKind::DivisionByZero
            | TrapKind::Conversion
            | TrapKind::Capacity
            | TrapKind::NegativeExponent
            | TrapKind::Steps
            | TrapKind::Depth
            | TrapKind::Cells
            | TrapKind::NameType
            | TrapKind::Unset
            | TrapKind::Memory => k.code(),
        })
        .collect();
    assert_eq!(
        names,
        [
            "index",
            "overflow",
            "division-by-zero",
            "conversion",
            "capacity",
            "negative-exponent",
            "steps",
            "depth",
            "cells",
            "name-type",
            "unset",
            "memory"
        ]
    );
}
