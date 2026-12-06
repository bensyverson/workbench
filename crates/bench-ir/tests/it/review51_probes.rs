//! Probes from the independent review of commit ae8dbc10 (rev51-ir): the core bodies' charges at
//! every cut budget, closure unions, trapping constants, entry defaults. Accounts are compared
//! strictly (no `agree` tolerance) so a widened span shows.

use crate::run_common;

use bench_rt::{Budget, Val};
use run_common::*;

/// Both engines under `budget`, strictly equal accounts, or the difference as `Err`.
fn try_cut(src: &str, entry: &str, args: &[Val], budget: Budget) -> Result<String, String> {
    let c = checked(src);
    let p = match bench_ir::lower(&c, &[entry]) {
        Ok(p) => p,
        Err(e) => return Err(format!("does not lower: {e}\n{src}")),
    };
    let found = bench_ir::verify(&p);
    if !found.is_empty() {
        return Err(format!(
            "verifier: {:?}\n{src}",
            found.iter().map(|f| f.to_string()).collect::<Vec<_>>()
        ));
    }
    let t = tree(&c, entry, args.to_vec(), budget);
    let i = ir(&c, &p, entry, args.to_vec(), budget);
    if account(&t) != account(&i) {
        return Err(format!(
            "budget {budget:?}\n tree {}\n   ir {}\n{src}",
            account(&t),
            account(&i)
        ));
    }
    Ok(account(&t))
}

/// Every budget cut: default; steps, depth, cells each from 0 to a bit past what the run needs.
fn sweep(src: &str) {
    let mut bad = Vec::new();
    let full = Budget::default();
    if let Err(e) = try_cut(src, "main", &[], full) {
        bad.push(e);
    }
    for n in 0..60 {
        for b in [
            Budget { steps: n, ..full },
            Budget {
                depth: (n / 4) as u32,
                ..full
            },
            Budget { cells: n, ..full },
            Budget {
                steps: n * 3,
                cells: n,
                ..full
            },
        ] {
            if let Err(e) = try_cut(src, "main", &[], b) {
                bad.push(e);
            }
        }
    }
    assert!(bad.is_empty(), "{} disagree, first:\n{}", bad.len(), bad[0]);
}

#[test]
fn flat_map_trapping_in_the_middle_of_a_batch() {
    sweep("fn main() -> [int] { return [1, 2, 3, 0, 5].flatMap((x) => [10 / x, 2, 3]) }");
    sweep("fn main() -> [int] { return [1, 2, 3].flatMap((x) => List(x, (i) => i)) }");
    sweep("fn main() -> [int] { var e: [int] = []\nreturn e.flatMap((x) => [x]) }");
    sweep("fn main() -> [int] { return [4].flatMap((x) => [x, x, x, x]) }");
}

#[test]
fn sorted_with_a_trapping_less_and_equal_keys() {
    sweep("fn main() -> [int] { return [5, 3, 0, 9, 1, 7].sorted((a, b) => 100 / a < 100 / b) }");
    sweep("fn main() -> [int] { return [5, 3, 1, 9, 1, 7].sorted((a, b) => 100 / (a - 7) < 100 / (b - 7)) }");
    sweep("fn main() -> [int] { var e: [int] = []\nreturn e.sorted((a, b) => a < b) }");
    sweep("fn main() -> [int] { return [4].sorted((a, b) => a < b) }");
    sweep("fn main() -> [int] { return [3, 1].sorted((a, b) => a < b) }");
    sweep("fn main() -> [int] { return [3, 1, 2].sorted((a, b) => a < b) }");
}

#[test]
fn sorted_is_stable_for_equal_keys() {
    let src = "fn main() -> [(int, int)] { return [(2, 0), (1, 1), (2, 2), (1, 3), (2, 4), (1, 5), (0, 6)].sorted((a, b) => a.0 < b.0) }";
    sweep(src);
    let r = try_cut(src, "main", &[], Budget::default()).expect("agree");
    assert!(
        r.contains("(0, 6), (1, 1), (1, 3), (1, 5), (2, 0), (2, 2), (2, 4)"),
        "{r}"
    );
    sweep("fn main() -> [int] { return List(9, (i) => i % 3).sorted((a, b) => a <= b) }");
}

#[test]
fn list_with_a_trapping_f() {
    sweep("fn main() -> [int] { return List(6, (i) => 10 / (3 - i)) }");
    sweep("fn main() -> [int] { return List(0, (i) => i) }");
    sweep("fn main() -> [int] { return List(1, (i) => i) }");
}

#[test]
fn split_before_with_a_trapping_test() {
    sweep("fn main() -> [String] { return \"ab1cd2e\".splitBefore((c) => 10 / (c.code - 100) > 0) }");
    sweep("fn main() -> [String] { return \"ab1cd2e\".splitBefore((c) => c.isDigit) }");
    sweep("fn main() -> [String] { return \"1\".splitBefore((c) => c.isDigit) }");
    sweep("fn main() -> [String] { return \"\".splitBefore((c) => c.isDigit) }");
    sweep("fn main() -> [String] { return \"12\".splitBefore((c) => c.isDigit) }");
    sweep("fn main() -> [String] { return \"a\u{e9}1\u{1F600}2\".splitBefore((c) => c.isDigit) }");
}

#[test]
fn map_filter_trapping() {
    sweep("fn main() -> [int] { return [1, 2, 0, 4].map((x) => 12 / x) }");
    sweep("fn main() -> [int] { return [1, 2, 0, 4].filter((x) => 12 / x > 2) }");
    sweep("fn main() -> [int] { return [1, 2, 3, 4].filter((x) => x > 2) }");
}

#[test]
fn bytes_filter_and_sorted() {
    sweep("fn main() -> Bytes { return Bytes([5, 3, 9, 1, 3]).sorted((a, b) => a < b) }");
    sweep("fn main() -> Bytes { return Bytes([5, 3, 9, 1]).filter((b) => b > 2) }");
    sweep("fn main() -> Bytes { return Bytes([]).filter((b) => b > 2) }");
    sweep("fn main() -> Bytes { return Bytes([]).sorted((a, b) => a < b) }");
    sweep("fn main() -> Bytes { return Bytes([7]).sorted((a, b) => a < b) }");
    sweep("fn main() -> Bytes { return Bytes([5, 3, 9, 1]).filter((b) => 100 / (b - 9) > 0) }");
    sweep("fn main() -> Bytes { return Bytes([5, 3, 9, 1]).sorted((a, b) => 100 / (a - 9) < b) }");
}

#[test]
fn a_constant_that_traps_alongside_one_that_does_not() {
    sweep("let A: int = 7\nlet K: int = [1, 2, 3][5]\nfn main() -> int { return A }");
    sweep("let A: int = 7\nlet K: int = [1, 2, 3][5]\nfn main() -> int { return K }");
    sweep("let A: int = 7\nlet K: int = A / (A - 7)\nlet B: int = K + 1\nfn main() -> int { return A + B }");
    sweep("let A: int = 7\nfn main() -> int { return A }");
}

#[test]
fn closure_unions_three_levels() {
    sweep(
        "fn f(g: (int) -> int, h: (int) -> int, n: int) -> int {\nif n == 0 { return g(0) + h(0) }\nreturn f(h, (x) => g(x) + n, n - 1)\n}\nfn main() -> int { return f((x) => x, (x) => x + 1, 4) }",
    );
    sweep(
        "fn f(g: (int) -> int, h: (int) -> int, k: (int) -> int, n: int) -> int {\nif n == 0 { return g(0) + h(0) + k(0) }\nreturn f(k, g, (x) => h(x) + n, n - 1)\n}\nfn main() -> int { return f((x) => x, (x) => x + 1, (x) => x * 2, 6) }",
    );
    sweep(
        "fn f(g: (int) -> int, n: int) -> int {\nif n == 0 { return g(1) }\nreturn f((x) => g(g(x)) + n, n - 1)\n}\nfn main() -> int { return f((x) => x + 1, 3) }",
    );
}

#[test]
fn function_value_chosen_at_run_time() {
    sweep(
        "fn main() -> int { var t = 0\nfor i in 0 ..< 4 { let f = if i % 2 == 0 { (x: int) => x + 1 } else { (x: int) => x * 10 }\nt += f(i) }\nreturn t }",
    );
    sweep(
        "fn d(x: int) -> int { return 10 / x }\nfn main() -> int { let f = if true { d } else { (x: int) => x }\nreturn f(0) }",
    );
}

#[test]
fn defaults_with_several_defaulted_parameters() {
    let src = "fn k(x: int) -> int { return x + 1 }\nlet C: int = 40\nfn p(a: int, b: int = k(1), c: [int] = [C, 2, 3], d: int = C / 0) -> int { return a + b + c.count + d }\nfn q(a: int, b: int = k(1), c: int = C, d: int = 5) -> int { return a + b + c + d }\nfn main() -> int { return 0 }";
    for entry in ["p", "q"] {
        for args in [
            vec![],
            vec![Val::Int(1)],
            vec![Val::Int(1), Val::Int(2)],
            vec![Val::Int(1), Val::Int(2), Val::list(vec![Val::Int(1)])],
            vec![Val::Int(1), Val::Int(2), Val::Int(3)],
            vec![Val::Int(1), Val::Int(2), Val::Int(3), Val::Int(4)],
        ] {
            for steps in [0u64, 1, 2, 3, 4, 5, 6, 8, 100] {
                for cells in [0u64, 1, 2, 3, 100] {
                    let b = Budget {
                        steps,
                        cells,
                        ..Budget::default()
                    };
                    if let Err(e) = try_cut(src, entry, &args, b) {
                        panic!("{entry} with {} args: {e}", args.len());
                    }
                }
            }
        }
    }
}

/// A host passing a value that is not a trailing prefix cannot happen (arguments are positional),
/// but a default that reads a constant, and a default that depends on an earlier parameter, must
/// agree.
#[test]
fn a_default_reading_an_earlier_parameter_is_refused_by_the_checker_or_agrees() {
    let src = "fn q(a: int, b: int = a) -> int { return a + b }\nfn main() -> int { return 0 }";
    let full = format!("bench 1\n{src}\n");
    let c = bench_check::check_source(&full);
    if c.ok() {
        let _ = try_cut(src, "q", &[Val::Int(1)], Budget::default()).unwrap();
    }
}

/// `charge`, `reserve`, `charsOf`, `joinChars`, `rawBytes` must not be reachable from a program:
/// calling one is a check error, and a user function of that name is the user's own.
#[test]
fn body_primitives_are_not_reachable_by_users() {
    for call in [
        "charge(5)",
        "reserve(5)",
        "charsOf(\"a\")",
        "joinChars(['a'], 0, 1)",
        "rawBytes([1])",
    ] {
        let src = format!("bench 1\nfn main() -> int {{\n{call}\nreturn 0 }}\n");
        let c = bench_check::check_source(&src);
        assert!(!c.ok(), "{call} checks in user code");
    }
}

#[test]
fn a_user_function_named_like_a_body_primitive_is_the_users() {
    for name in ["charge", "reserve", "charsOf", "joinChars", "rawBytes"] {
        let src = format!(
            "fn {name}(n: int) -> int {{ return n + 1 }}\nfn main() -> int {{ return {name}(41) + [1, 2, 3].map((x) => x + 1).count + [3, 1].sorted((a, b) => a < b).count }}"
        );
        let r = try_cut(&src, "main", &[], Budget::default()).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(r.starts_with("value 47;"), "{name}: {r}");
        sweep(&src);
    }
}

/// A user function of a primitive's name with the primitive's own signature, called in a
/// generic function that the core also uses.
#[test]
fn user_charge_with_unit_result_does_not_become_the_primitive() {
    let src = "fn charge(n: int) { }\nfn main() -> [int] { charge(1000000)\nreturn [1, 2].map((x) => x) }";
    sweep(src);
    let r = try_cut(
        src,
        "main",
        &[],
        Budget {
            cells: 3,
            ..Budget::default()
        },
    )
    .unwrap();
    assert!(r.starts_with("value"), "{r}");
}

#[test]
fn an_entry_with_a_default_that_uses_a_hof_lowers_and_agrees() {
    let src = "fn xs() -> [int] { return [3, 1, 2] }\nfn e(a: int, b: [int] = xs().sorted((p, q) => p < q).map((v) => v * 2)) -> int { return a + b.count }";
    let c = checked(src);
    let p = lowered(&c, "e").expect("lowers");
    for args in [vec![Val::Int(1)], vec![Val::Int(1), Val::list(vec![])]] {
        for cells in [0u64, 2, 3, 4, 5, 6, 7, 8, 9, 100] {
            let b = Budget {
                cells,
                ..Budget::default()
            };
            let t = tree(&c, "e", args.clone(), b);
            let i = ir(&c, &p, "e", args.clone(), b);
            assert_eq!(account(&t), account(&i), "cells {cells} args {}", args.len());
        }
    }
}

/// The verifier must refuse a constant with no value when nothing initializes it.
#[test]
fn verifier_refuses_a_valueless_constant_with_no_initializer() {
    let c = checked("let A: int = 7\nfn main() -> int { return A }");
    let mut p = bench_ir::lower(&c, &["main"]).expect("lowers");
    p.consts[0].value = None;
    p.inits.clear();
    let found = bench_ir::verify(&p);
    assert!(!found.is_empty(), "accepted a constant that nothing sets");
}

/// Entry defaults with the wrong type, parameters, or count.
#[test]
fn verifier_refuses_malformed_entry_defaults() {
    let c = checked("fn e(a: int, b: int = 3) -> int { return a + b }");
    let good = bench_ir::lower(&c, &["e"]).expect("lowers");
    assert!(bench_ir::verify(&good).is_empty());
    let default = good.entry_defaults[0][1].expect("has default");
    let mut p = good.clone();
    p.entry_defaults[0].push(Some(default));
    assert!(!bench_ir::verify(&p).is_empty(), "past the last parameter");
    let mut p = good.clone();
    p.entry_defaults[0][1] = Some(p.entries[0].1);
    assert!(!bench_ir::verify(&p).is_empty(), "a function with parameters");
    let mut p = good.clone();
    p.entry_defaults.push(vec![]);
    assert!(!bench_ir::verify(&p).is_empty(), "more rows than entries");
    let mut p = good.clone();
    p.entry_defaults[0][1] = Some(bench_ir::FuncId(9999));
    assert!(!bench_ir::verify(&p).is_empty(), "no such function");
    let mut p = good.clone();
    p.funcs[default.index()].counted = true;
    assert!(!bench_ir::verify(&p).is_empty(), "a counted default");
}

/// A host leaving off a parameter that has no default is an arity error in both engines.
#[test]
fn a_missing_argument_without_a_default_is_an_arity_error_in_both() {
    let src = "fn e(a: int, b: int, c: int = 3) -> int { return a + b + c }";
    let c = checked(src);
    let p = lowered(&c, "e").expect("lowers");
    let args = vec![Val::Int(1)];
    let t = tree(&c, "e", args.clone(), Budget::default());
    let i = ir(&c, &p, "e", args, Budget::default());
    assert_eq!(account(&t), account(&i));
}

#[test]
fn larger_lists_at_every_cells_cut() {
    sweep("fn main() -> [int] { return List(20, (i) => (i * 7) % 11).sorted((a, b) => a < b) }");
    sweep("fn main() -> [int] { return List(20, (i) => i).flatMap((i) => [i, i + 1]).filter((x) => x % 3 != 0) }");
    sweep("fn main() -> [String] { return \"ab1cd2ef3gh4ij5kl6mn7op8\".splitBefore((c) => c.isDigit) }");
    sweep("fn main() -> Bytes { return Bytes(List(25, (i) => u8((i * 7) % 11))).sorted((a, b) => a > b) }");
}

#[test]
fn core_bodies_nested_in_each_others_lambdas() {
    sweep("fn main() -> [[int]] { return [3, 1, 2].map((n) => List(n, (i) => 10 / (2 - i)).sorted((a, b) => a < b)) }");
    sweep(
        "fn main() -> [int] { return [[3, 1], [2, 0], [5]].sorted((a, b) => a.sorted((x, y) => x < y).count < b.map((v) => 6 / v).count).flatMap((l) => l) }",
    );
    sweep(
        "fn main() -> [String] { return [\"a1b\", \"c2\", \"3d\"].flatMap((s) => s.splitBefore((c) => c.isDigit)).sorted((a, b) => a < b) }",
    );
}

#[test]
fn sorted_of_strings_and_records() {
    sweep("fn main() -> [String] { return [\"pear\", \"fig\", \"apple\", \"fig\", \"kiwi\"].sorted((a, b) => a < b) }");
    sweep(
        "record P { n: int, k: int }\nfn main() -> [P] { return [P(n: 1, k: 2), P(n: 2, k: 1), P(n: 3, k: 2), P(n: 4, k: 1)].sorted((a, b) => a.k < b.k) }",
    );
}

#[test]
fn sorted_with_a_function_value_chosen_at_run_time() {
    sweep(
        "fn main() -> [int] { let by = if [1, 2].count > 1 { (a: int, b: int) => a > b } else { (a: int, b: int) => a < b }\nreturn [3, 1, 2, 5, 4].sorted(by) }",
    );
}

#[test]
fn chosen_function_value_case_0() {
    sweep(
        "fn app<T>(f: (T) -> T, x: T) -> T { return f(x) }\nfn main() -> (int, String) { let c = [1, 2].count == 2\nlet f = if c { (v: int) => v + 1 } else { (v: int) => v - 1 }\nlet g = if c { (s: String) => s + \"a\" } else { (s: String) => s }\nreturn (app(f, 1), app(g, \"z\")) }",
    );
}

#[test]
fn chosen_function_value_case_3() {
    sweep(
        "enum E { a, b, c }\nfn main() -> int { let e = E.b\nlet n = 7\nlet f = match e { E.a => (x: int) => x\nE.b => (x: int) => x + n\nE.c => (x: int) => 10 / (x - x) }\nreturn f(1) + f(2) }",
    );
}

/// Lowering with a deadline: a hang is reported as a failure, not waited out. The thread is left
/// running (the process ends with the test run).
fn lower_within(src: &'static str, secs: u64) -> Result<bool, String> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::Builder::new()
        .stack_size(64 << 20)
        .spawn(move || {
            let c = checked(src);
            let r = bench_ir::lower(&c, &["main"]);
            let _ = tx.send(r.is_ok());
        })
        .expect("spawn");
    rx.recv_timeout(std::time::Duration::from_secs(secs))
        .map_err(|_| format!("lowering did not finish in {secs}s:\n{src}"))
}

/// FINDING (high): lowering never ends (found by a 20 s deadline; memory grows). Each lowering of the
/// choice expression makes a fresh closure union (`choice_union`), the recursive call is then asked for
/// a copy keyed by that new union, whose body makes another, without end. bench-eval runs it.
/// Recursion that passes on a function chosen at run time between a growing lambda and the
/// parameter itself: lowering must end (with a program or a refusal).
#[test]
fn growing_recursion_through_a_chosen_function_value_hangs_lowering() {
    let r = lower_within(
        "fn r(f: (int) -> int, n: int) -> int { if n == 0 { return f(0) }\nlet k = n\nlet g = if n % 2 == 0 { (x: int) => f(x) + k } else { f }\nreturn r(g, n - 1) }\nfn main() -> int { return r((x) => x + 1, 5) }",
        20,
    );
    assert!(r.is_ok(), "{}", r.unwrap_err());
}

/// The same recursion with no choice (the lambda in both arms is the growing one) ends.
#[test]
fn growing_recursion_without_a_choice_lowers_in_bounded_time() {
    let r = lower_within(
        "fn r(f: (int) -> int, n: int) -> int { if n == 0 { return f(0) }\nlet k = n\nreturn r((x) => f(x) + k, n - 1) }\nfn main() -> int { return r((x) => x + 1, 5) }",
        20,
    );
    assert!(r.is_ok(), "{}", r.unwrap_err());
}

/// A choice of two function parameters passed on, no growth.
#[test]
fn chosen_parameter_passed_on_in_recursion_hangs_lowering() {
    let r = lower_within(
        "fn r(f: (int) -> int, h: (int) -> int, n: int) -> int { if n == 0 { return f(0) }\nlet g = if n % 2 == 0 { h } else { f }\nreturn r(g, h, n - 1) }\nfn main() -> int { return r((x) => x + 1, (x) => x * 2, 5) }",
        20,
    );
    assert!(r.is_ok(), "{}", r.unwrap_err());
}

/// The two programs above run in the IR and agree with bench-eval at every budget cut.
#[test]
fn a_chosen_function_value_passed_on_in_recursion_agrees_with_the_tree() {
    sweep(
        "fn r(f: (int) -> int, h: (int) -> int, n: int) -> int { if n == 0 { return f(0) }\nlet g = if n % 2 == 0 { h } else { f }\nreturn r(g, h, n - 1) }\nfn main() -> int { return r((x) => x + 1, (x) => x * 2, 5) }",
    );
    sweep(
        "fn r(f: (int) -> int, n: int) -> int { if n == 0 { return f(0) }\nlet k = n\nlet g = if n % 2 == 0 { (x: int) => f(x) + k } else { f }\nreturn r(g, n - 1) }\nfn main() -> int { return r((x) => x + 1, 5) }",
    );
}

/// A `match` choice, with and without a trap through the chosen function.
#[test]
fn a_match_choice_passed_on_in_recursion_agrees_with_the_tree() {
    sweep(
        "fn r(f: (int) -> int, h: (int) -> int, n: int) -> int { if n == 0 { return f(7) }\nlet g = match n % 3 {\n0 => h\n1 => f\n_ => (x: int) => f(x) + n\n}\nreturn r(g, h, n - 1) }\nfn main() -> int { return r((x) => 100 / (x - 7), (x) => x * 2, 7) }",
    );
    sweep(
        "fn r(f: (int) -> int, h: (int) -> int, n: int) -> int { if n == 0 { return f(7) }\nlet g = match n % 3 {\n0 => h\n1 => f\n_ => (x: int) => f(x) + n\n}\nreturn r(g, h, n - 1) }\nfn main() -> int { return r((x) => x + 1, (x) => x * 2, 7) }",
    );
}

/// The same pattern in a generic function at two type arguments: a union per type arguments.
#[test]
fn a_chosen_function_value_in_a_generic_recursion_at_two_types_agrees_with_the_tree() {
    sweep(
        "fn r<T>(f: (T) -> T, h: (T) -> T, n: int, v: T) -> T { if n == 0 { return f(v) }\nlet g = if n % 2 == 0 { h } else { f }\nreturn r(g, h, n - 1, v) }\nfn main() -> (int, String) { return (r((x: int) => x + 1, (x: int) => x * 2, 5, 3), r((s: String) => s + \"a\", (s: String) => s + \"b\", 4, \"z\")) }",
    );
}
