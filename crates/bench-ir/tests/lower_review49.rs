//! Probes from the independent review of the lowering commit (rev49-lower). A passing probe
//! pins a property the review confirmed; a `red_probe_*` is an open finding.

use bench_check::check_source;
use bench_ir::*;

fn lowered(body: &str, entries: &[&str]) -> (Program, String) {
    let src = format!("bench 1\n{body}\n");
    let c = check_source(&src);
    assert!(c.ok(), "does not check: {:?}\n{src}", c.diagnostics);
    let p = match lower(&c, entries) {
        Ok(p) => p,
        Err(e) => panic!("{e}\n{src}"),
    };
    let text = print_program(&p);
    let found = verify(&p);
    assert!(
        found.is_empty(),
        "verifier: {:?}\n{text}",
        found.iter().map(|f| f.to_string()).collect::<Vec<_>>()
    );
    (p, text)
}

/// A constant's `match` binder is numbered in the constant's own body, not the function that
/// uses it: the binder must not take the place of the function's own local.
#[test]
fn a_constant_with_a_match_binder_leaves_the_function_locals_alone() {
    let (_, t) = lowered(
        "union S { c(r: int), d }\nlet K: int = match S.c(r: 5) {\n  .c(r) => r + 1\n  .d => 0\n}\nfn pre(a: int) -> int {\n  let x = K\n  return a * 100 + x\n}",
        &["pre"],
    );
    // `a` is still l0 after the constant; the binder is its own local.
    assert!(t.contains("int.mul.i32(l0, 100:i32)"), "{t}");
}

/// A parameter default's `match` binder, likewise.
#[test]
fn a_parameter_default_with_a_match_binder_leaves_the_caller_locals_alone() {
    let (_, t) = lowered(
        "union S { c(r: int), d }\nfn f(p: int, q: int = match S.c(r: 5) {\n  .c(r) => r\n  .d => 0\n}) -> int { return p + q }\nfn main(a: int) -> int {\n  let x = f(a)\n  return a * 100 + x\n}",
        &["main"],
    );
    assert!(t.contains("int.mul.i32(l0, 100:i32)"), "{t}");
}

/// A record field default's `match` binder, likewise.
#[test]
fn a_field_default_with_a_match_binder_leaves_the_caller_locals_alone() {
    let (_, t) = lowered(
        "union S { c(r: int), d }\nrecord R { n: int = match S.c(r: 5) {\n  .c(r) => r\n  .d => 0\n} }\nfn main(a: int) -> int {\n  let x = R()\n  return a * 100 + x.n\n}",
        &["main"],
    );
    assert!(t.contains("int.mul.i32(l0, 100:i32)"), "{t}");
}

/// `x += f(&x)`: the value runs before the old value is read (`[decide.assign-order]`), so the
/// old value cannot be an operand to the left of the call in the same tree.
#[test]
fn a_compound_assignment_reads_the_old_value_after_a_call_that_changes_it() {
    let (_, t) = lowered(
        "fn bump(n: inout int) -> int {\n  n += 10\n  return 1\n}\nfn main() -> int {\n  var x = 1\n  x += bump(&x)\n  return x\n}",
        &["main"],
    );
    let line = t.lines().find(|l| l.contains("call f1(")).expect("the call");
    assert!(
        !line.contains("int.add.i32(l0, call f1"),
        "the old value l0 is read before the call runs: {line}\n{t}"
    );
}

/// A plain compound assignment keeps its one-line shape when nothing can change the target.
#[test]
fn a_compound_assignment_of_a_pure_value_is_not_spilled() {
    let (_, t) = lowered(
        "fn main() -> int {\n  var x = 1\n  x += 2 * 3\n  return x\n}",
        &["main"],
    );
    assert!(t.contains("set l0 = int.add.i32(l0, int.mul.i32(2:i32, 3:i32))"), "{t}");
}

/// RED, to file. `[decide.assign-order]` and eval: the default (a key expression of the place)
/// runs before the bounds check of `l[5]`, so `1 / 0` traps `division-by-zero` in bench-eval
/// (`wb bench run`: "trap division-by-zero"). Lowering reads the parent map, bounds check
/// included, in the `get` ahead of the default, so the IR would trap `index` first.
#[test]
#[ignore = "red probe (rev49-lower), see its leaf"]
fn red_probe_a_map_default_runs_before_the_parents_bounds_check() {
    let (_, t) = lowered(
        "record R { m: [String: int] }\nfn main() -> int {\n  var l: [R] = []\n  l[5].m[\"k\", default: 1 / 0] += 1\n  return 0\n}",
        &["main"],
    );
    let div = t.find("int.div.i32").expect("the default");
    let read = t.find("read l0[").expect("the parent read");
    assert!(div < read, "the bounds-checked read of l[5] comes first:\n{t}");
}

/// RED, to file. bench-eval counts a `while` pass after its test (`[decide.budgets]`); a `while`
/// whose test needs statements (`while try t(n)`) is lowered to a bare `Loop`, which charges a
/// step as each pass begins (design, "Budgets"): one extra step at the exit, and a `steps` trap
/// where bench-eval has none when the budget is exactly spent. No interpreter exists to run it,
/// so the probe states the shape: no counted `loop` for a `while`.
#[test]
#[ignore = "red probe (rev49-lower), see its leaf"]
fn red_probe_a_while_with_a_hoisted_test_is_not_a_counted_loop() {
    let (_, t) = lowered(
        "fn t(x: int) -> bool fails { return x > 0 }\nfn main() -> int fails {\n  var n = 0\n  while try t(n) { n += 1 }\n  return n\n}",
        &["main"],
    );
    assert!(!t.contains("loop label"), "a counted Loop stands for the while:\n{t}");
}
