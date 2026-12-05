//! Red probes from the independent review of commit 47f6b2f4 (rev50-ho). One test per finding,
//! named for it; each fails today for the reason in its doc comment.

mod run_common;

use bench_rt::Budget;
use run_common::*;

/// Lowers `src`'s `main`, verifies it, runs both engines under `budget`, and reports any
/// disagreement as an `Err`.
fn try_same(src: &str, budget: Budget) -> Result<(), String> {
    let full = format!("bench 1\n{src}\n");
    let c = checked(src);
    let p = bench_ir::lower(&c, &["main"]).map_err(|e| format!("does not lower: {e}\n{src}"))?;
    let found = bench_ir::verify(&p);
    if !found.is_empty() {
        return Err(format!(
            "verifier: {:?}\n{src}",
            found.iter().map(|f| f.to_string()).collect::<Vec<_>>()
        ));
    }
    let t = tree(&c, "main", Vec::new(), budget);
    let i = ir(&c, &p, "main", Vec::new(), budget);
    if agree(&full, &t, &i).is_none() {
        return Err(format!("tree {}\n  ir {}\n{src}", account(&t), account(&i)));
    }
    Ok(())
}

fn same(src: &str) {
    if let Err(e) = try_same(src, Budget::default()) {
        panic!("{e}");
    }
}

/// Two function parameters of one function that both grow get one closure union each, and both
/// types are named `closures` at the same site, so the verifier refuses the program (V105
/// duplicate-name). `defun.rs` `union_for` names the type by `declare_closures(site)` with the
/// call's span only.
#[test]
#[ignore = "red probe: HNH82j"]
fn red_probe_two_growing_function_parameters_get_distinct_closure_type_names() {
    same(
        "fn f(g: (int) -> int, h: (int) -> int, n: int) -> int {\nif n == 0 { return g(0) + h(0) }\nreturn f((x) => g(x) + n, (x) => h(x) * 2, n - 1)\n}\nfn main() -> int { return f((x) => x, (x) => x + 1, 4) }",
    );
}

/// The same defect from one growing parameter of a generic function called at two type
/// arguments: one union per copy, both named `closures` at the one call site.
#[test]
#[ignore = "red probe: HNH82j"]
fn red_probe_a_growing_generic_function_at_two_type_arguments_verifies() {
    same(
        "fn f<T>(g: (T) -> T, x: T, n: int) -> T { if n == 0 { return g(x) }\nreturn f((y) => g(g(y)), x, n - 1) }\nfn main() -> (int, String) { return (f((v) => v + 1, 0, 3), f((v) => v + \"a\", \"\", 2)) }",
    );
}

/// A growing recursion that passes one function parameter on in the place of another
/// (`f(h, (x) => g(x) + n, ..)`) gives one parameter's union value to the other parameter, and
/// lowering refuses with "a function value of one closure union passed as another's"
/// (`defun.rs` `defunctionalize`). The program is ordinary and bench-eval runs it.
#[test]
#[ignore = "red probe: HNH82j"]
fn red_probe_a_function_value_of_one_closure_union_may_be_passed_as_anothers() {
    same(
        "fn f(g: (int) -> int, h: (int) -> int, n: int) -> int {\nif n == 0 { return g(0) + h(0) }\nreturn f(h, (x) => g(x) + n, n - 1)\n}\nfn main() -> int { return f((x) => x, (x) => x + 1, 4) }",
    );
}

/// `List(n, f)` with a cells budget below `n`: bench-eval charges all `n` cells at once and
/// reports `cells 4` at the trap; the IR's `hof_List` charges one map key at a time and stops
/// at the budget (`cells 1`, `2`, `3` for budgets 0, 1, 2). The counts at a trap differ, which
/// the brief of the budgets section forbids (`core_bodies.bench` `hof_List`).
#[test]
#[ignore = "red probe: HNH82j"]
fn red_probe_list_traps_with_bench_evals_cell_count() {
    let mut bad = Vec::new();
    for n in 0..4 {
        let b = Budget {
            cells: n,
            ..Budget::default()
        };
        if let Err(e) = try_same("fn main() -> [int] { return List(4, (i) => i) }", b) {
            bad.push(e);
        }
    }
    assert!(bad.is_empty(), "{} disagree, first:\n{}", bad.len(), bad[0]);
}

/// A constant that traps (`let K: int = [1, 2, 3][5]`) stops lowering ("a constant cannot be
/// computed"), though the commit says constants now run as initializers under the run's budget
/// so that a trapping one stops the program as in bench-eval, and the interpreter has code for
/// exactly that (`interp/mod.rs` `run_entry`). `const_id` runs bench-eval at lowering with the
/// default budget and turns its trap into a `LowerError`, so that path is reachable only for a
/// constant that traps on the budget.
#[test]
#[ignore = "red probe: HNH82j"]
fn red_probe_a_trapping_constant_lowers_and_traps_at_run() {
    same("let K: int = [1, 2, 3][5]\nfn main() -> int { return K }");
}

/// A function parameter of function type left to its default (`f: (int) -> int = (v) => v + 1`)
/// is refused ("a function parameter left to its default", `hof.rs` `inst_call`); the default
/// is a lambda the callee's shape could hold.
#[test]
#[ignore = "red probe: HNH82j"]
fn red_probe_a_function_parameter_may_be_left_to_its_default() {
    same(
        "fn app(x: int, f: (int) -> int = (v) => v + 1) -> int { return f(x) }\nfn main() -> int { return app(3) + app(3, (v) => v * 10) }",
    );
    same(
        "fn pick(xs: [int], f: (int) -> bool = (x) => x > 1) -> [int] { return xs.filter(f) }\nfn main() -> [int] { return pick([1, 2, 3]) + pick([1, 2, 3], (x) => x < 3) }",
    );
}

/// A store through a list index (`xs[i] = 5`, a `Set` whose place has `Step::Index`) traps
/// `index` at run time, but `needs_of` records `trap` only for `ExprKind::Index`, integer
/// operations, checked conversions and `Change` (`needs.rs` `go`), so a function that can only
/// trap this way is offered to a target that grants no traps. (A place *read* through a list
/// index is covered, because lowering emits `ExprKind::Index` there.)
#[test]
#[ignore = "red probe: HNH82j"]
fn red_probe_a_store_through_an_index_place_needs_trap() {
    let src = "fn main() -> int { var xs: [int max 4] = [1, 2]\nlet i = xs.count\nxs[i] = 5\nreturn 0 }";
    let c = checked(src);
    let p = bench_ir::lower(&c, &["main"]).expect("lowers");
    let ns: Vec<bench_ir::Need> = bench_ir::needs_of(&p, p.entries[0].1)
        .into_iter()
        .map(|n| n.need)
        .collect();
    assert!(ns.contains(&bench_ir::Need::Trap), "{ns:?}");
}

/// `sorted` is `hof_sorted` in `core_bodies.bench`: an in-place merge that moves each right-run
/// element left by repeated `swapAt` (a rotation), so a merge costs O(n * run) swaps where the
/// merge sort bench-eval runs costs O(n). The core is uncounted, so no budget bounds the work and
/// the counts still match. A reversed list of 2,000 takes ~10 s in a debug build against
/// bench-eval's few milliseconds (6,000 took 40 s). Timing based, as the repo's other linear
/// tests are: four times the list should cost about four to five times the time; quadratic
/// costs sixteen.
#[test]
#[ignore = "red probe: HNH82j"]
fn red_probe_sorted_is_not_quadratic_in_the_list_length() {
    fn run(n: usize) -> f64 {
        let src = format!(
            "fn main() -> int {{ let xs = List({n}, (i) => {n} - i)\nreturn xs.sorted((a, b) => a < b).count }}"
        );
        let c = checked(&src);
        let p = bench_ir::lower(&c, &["main"]).expect("lowers");
        let b = Budget {
            steps: 2_000_000_000,
            depth: 372,
            cells: 2_000_000_000,
        };
        let t = std::time::Instant::now();
        let r = ir(&c, &p, "main", Vec::new(), b);
        assert!(account(&r).starts_with(&format!("value {n};")), "{}", account(&r));
        t.elapsed().as_secs_f64()
    }
    let small = run(300);
    let large = run(1200);
    let ratio = large / small.max(1e-6);
    assert!(
        ratio < 9.0,
        "4x the list took {ratio:.1}x the time ({small:.3}s, {large:.3}s)"
    );
}
