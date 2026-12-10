//! Higher-order lowering: lambdas lifted, function values specialized away, the core's
//! higher-order bodies, the closure-union fallback, and needs. Every program is lowered,
//! verified, and run through both engines (`run_common::agree`).

use crate::run_common;

use bench_ir::{Need, needs_of, print_program};
use bench_rt::Budget;
use run_common::*;

/// Runs `src`'s `main` through both engines and asserts they agree; gives the IR's account.
fn runs(src: &str) -> String {
    let (a, b) = both(src, "main", Budget::default()).unwrap_or_else(|| panic!("not lowered:\n{src}"));
    assert!(agree(&a, &b), "tree {}\n  ir {}\n{src}", account(&a), account(&b));
    account(&b)
}

fn printed(src: &str) -> String {
    let c = checked(src);
    print_program(&lowered(&c, "main").expect("lowers"))
}

#[test]
fn the_core_bodies_check() {
    let c = bench_ir::lower::core_bodies::checked();
    assert!(c.ok(), "{:?}", c.diagnostics);
}

/// Every lowering reads the bodies: they are checked once per thread, not once per lowering.
#[test]
fn the_core_bodies_are_checked_once_and_shared() {
    let (a, b) = (
        bench_ir::lower::core_bodies::shared(),
        bench_ir::lower::core_bodies::shared(),
    );
    assert!(std::rc::Rc::ptr_eq(&a, &b));
    assert!(a.ok());
    assert_eq!(printed("pub fn main() -> [int] { return [1, 2].map((x) => x + 1) }"), {
        let c = checked("pub fn main() -> [int] { return [1, 2].map((x) => x + 1) }");
        print_program(&lowered(&c, "main").expect("lowers"))
    });
}

/// Each body's signature is its core-table entry's: same parameter names and types, same result.
#[test]
fn each_core_body_has_its_core_table_signature() {
    use bench_check::DeclInfo;
    use bench_syntax::ast::Decl;
    let c = bench_ir::lower::core_bodies::checked();
    let show = |t| c.types.show(t);
    let mut compared = Vec::new();
    for (i, d) in c.file(bench_check::FileId(0)).parsed.file.decls.iter().enumerate() {
        let Decl::Fn(f) = d else { continue };
        let Some(name) = bench_ir::lower::core_bodies::core_name(&f.head.name) else {
            continue;
        };
        let Some(DeclInfo::Fn(body)) = c.decl(bench_check::DeclRef {
            file: bench_check::FileId(0),
            index: i as u32,
        }) else {
            panic!("{name} has no signature");
        };
        // The core table's entry for the generic list form (the `Bytes` rows are other overloads).
        let table = c
            .file(c.core_file)
            .parsed
            .file
            .decls
            .iter()
            .enumerate()
            .filter_map(|(j, e)| match e {
                Decl::Fn(g) if g.head.name == name => c.decl(bench_check::DeclRef {
                    file: c.core_file,
                    index: j as u32,
                }),
                _ => None,
            })
            .find_map(|d| match d {
                DeclInfo::Fn(s) if s.params.first().is_some_and(|p| !show(p.ty).contains("Bytes")) => Some(s),
                _ => None,
            });
        // `List` and `unwrap` have typing rules of their own and no table row.
        let Some(table) = table else {
            assert!(matches!(name, "List" | "unwrap"), "{name} has no core-table entry");
            continue;
        };
        let want: Vec<(String, String)> = table.params.iter().map(|p| (p.name.clone(), show(p.ty))).collect();
        let got: Vec<(String, String)> = body.params.iter().map(|p| (p.name.clone(), show(p.ty))).collect();
        assert_eq!(want, got, "{name}");
        assert_eq!(show(table.ret), show(body.ret), "{name}");
        compared.push(name.to_string());
    }
    for n in [
        "map",
        "filter",
        "flatMap",
        "reduce",
        "any",
        "all",
        "find",
        "findIndex",
        "sorted",
    ] {
        assert!(compared.iter().any(|c| c == n), "{n} not compared: {compared:?}");
    }
}

#[test]
fn a_lambda_is_lifted_and_its_captures_are_parameters() {
    let src = "fn main() -> [int] { let base = 10\nreturn [1, 2].map((x) => x + base) }";
    let r = runs(src);
    assert!(r.starts_with("value [11, 12];"), "{r}");
    let t = printed(src);
    assert!(t.contains(" lambda ") && t.contains("(l0, l1) -> i32 counted"), "{t}");
}

#[test]
fn a_body_is_copied_per_lambda_shape_and_once_per_shape() {
    let src = "fn main() -> int { let a = [1, 2].map((x) => x + 1)\nlet b = [1, 2].map((x) => x * 2)\nlet c = [1, 2].map((x) => x + 1)\nreturn a.count + b.count + c.count }";
    assert!(runs(src).starts_with("value 6;"));
    let t = printed(src);
    // Three lambda sites, three shapes: the third is a different site, so it is its own copy.
    assert_eq!(t.matches(" hof_map<i32, i32>[").count(), 3, "{t}");
}

#[test]
fn a_function_passed_on_carries_its_shape() {
    let src = "fn twice(f: (int) -> int, x: int) -> int { return f(f(x)) }\nfn go(g: (int) -> int, x: int) -> int { return twice(g, x) }\nfn main() -> int { let k = 3\nreturn go((v) => v * k, 2) }";
    assert!(runs(src).starts_with("value 18;"));
    let t = printed(src);
    assert!(t.contains(" twice[") && t.contains(" go["), "{t}");
}

#[test]
fn a_lambda_kept_in_a_let_copies_its_captures_when_made() {
    let src = "fn main() -> int { var n = 1\nlet f = (x: int) -> int => x + n\nn = 100\nreturn f(1) }";
    let r = runs(src);
    assert!(r.starts_with("value 2;"), "{r}");
}

#[test]
fn named_and_core_functions_are_function_values() {
    let src = "fn dbl(x: int) -> int { return x * 2 }\nfn main() -> ([int], [int]) { return ([1, -2].map(dbl), [1, -2].map(abs)) }";
    assert!(runs(src).starts_with("value ([2, -4], [1, 2]);"));
}

#[test]
fn every_higher_order_core_function_runs_as_bench_eval_runs_it() {
    for src in [
        "fn main() -> [int] { return [3, 1, 2].filter((x) => x > 1) }",
        "fn main() -> [int] { return [1, 2].flatMap((x) => [x, x * 10]) }",
        "fn main() -> int { return [1, 2, 3].reduce(0, (a, x) => a + x) }",
        "fn main() -> (bool, bool) { return ([1, 2].any((x) => x > 1), [1, 2].all((x) => x > 1)) }",
        "fn main() -> (int?, int?) { return ([1, 2].find((x) => x > 1), [1, 2].findIndex((x) => x > 5)) }",
        "fn main() -> [int] { return [5, 3, 9, 1, 3].sorted((a, b) => a < b) }",
        "fn main() -> [int] { return List(4, (i) => i * i) }",
        "fn main() -> int? { let a: int? = 2\nlet b: int? = 5\nreturn unwrap(a, b, (x, y) => x + y) }",
        "fn main() -> int { let a: int? = none\nreturn unwrap(a, (x) => x + 1, else: 7) }",
    ] {
        runs(src);
    }
}

#[test]
fn sorted_is_stable_and_compares_in_the_merge_sorts_order() {
    let src =
        "fn main() -> [(int, int)] { return [(2, 0), (1, 1), (2, 2), (1, 3), (0, 4)].sorted((a, b) => a.0 < b.0) }";
    let r = runs(src);
    assert!(r.starts_with("value [(0, 4), (1, 1), (1, 3), (2, 0), (2, 2)];"), "{r}");
}

#[test]
fn a_failing_lambda_fails_the_core_call_with_its_failure() {
    let ok = "fn half(x: int) -> int fails { if x % 2 != 0 { fail(\"odd\") }\nreturn x / 2 }\nfn run(xs: [int]) -> [int] fails { return try xs.map((x) => try half(x)) }\nfn main() -> (int, String) { let a = match run([2, 4]) {\n.ok(v) => v.count\n.failed(e) => -1\n}\nlet b = match run([2, 3, 5]) {\n.ok(v) => \"ok\"\n.failed(e) => e\n}\nreturn (a, b) }";
    let r = runs(ok);
    assert!(r.starts_with("value (2, \"odd\");"), "{r}");
    let sorted = "fn cmp(a: int, b: int) -> bool fails { if a == 3 { fail(\"three\") }\nreturn a < b }\nfn main() -> String { return match [2, 3, 1].sorted(cmp) {\n.ok(v) => \"ok\"\n.failed(e) => e\n} }";
    assert!(runs(sorted).starts_with("value \"three\";"));
}

#[test]
fn a_recursive_function_passing_a_new_lambda_each_level_is_defunctionalized() {
    let src = "fn f(g: (int) -> int, n: int) -> int {\nif n == 0 { return g(0) }\nreturn f((x) => g(x) + n, n - 1)\n}\nfn main() -> int { return f((x) => x, 4) }";
    let r = runs(src);
    assert!(r.starts_with("value 10;"), "{r}");
    let t = printed(src);
    assert!(t.contains("closures"), "{t}");
    assert!(t.contains("apply") && t.contains("uncounted core"), "{t}");
    // Counts equal bench-eval's: the apply switch is uncounted, the lifted lambda is counted.
    assert!(r.contains("steps 11 depth 11"), "{r}");
}

#[test]
fn no_lowered_program_holds_a_function_type() {
    for src in [
        "fn main() -> int { return [1, 2].map((x) => x + 1).count }",
        "fn f(g: (int) -> int, n: int) -> int {\nif n == 0 { return g(0) }\nreturn f((x) => g(x) + n, n - 1)\n}\nfn main() -> int { return f((x) => x, 4) }",
    ] {
        let c = checked(src);
        let p = lowered(&c, "main").expect("lowers");
        for (_, t) in p.types.iter() {
            assert!(!format!("{t:?}").contains("Func"), "{t:?}");
        }
    }
}

// ---- needs ----

fn needs_of_main(src: &str) -> Vec<bench_ir::NeedAt> {
    let c = checked(src);
    let p = lowered(&c, "main").expect("lowers");
    needs_of(&p, p.entries[0].1)
}

#[test]
fn needs_carry_the_span_of_their_first_cause() {
    let src = "fn main() -> f64 { var t = 0.0\nwhile t < 1.0 { t += 0.5 }\nreturn t }";
    let ns = needs_of_main(src);
    let f64n = ns.iter().find(|n| n.need == Need::F64).expect("f64");
    let lp = ns.iter().find(|n| n.need == Need::Loop).expect("loop");
    let full = format!("bench 1\n{src}\n");
    let at = |n: &bench_ir::NeedAt| full[n.span.range.start..n.span.range.end].to_string();
    assert!(f64n.via.is_empty(), "{}", at(f64n));
    assert!(at(lp).starts_with("while"), "{}", at(lp));
}

#[test]
fn needs_sum_through_calls_with_the_via_chain() {
    let src = "fn deep(x: int) -> int { return x + 1 }\nfn mid(x: int) -> int { return deep(x) }\nfn main() -> int { return mid(1) }";
    let c = checked(src);
    let p = lowered(&c, "main").expect("lowers");
    let ns = needs_of(&p, p.entries[0].1);
    let trap = ns.iter().find(|n| n.need == Need::Trap).expect("trap");
    let names: Vec<&str> = trap.via.iter().map(|f| p.funcs[f.index()].name.as_str()).collect();
    assert_eq!(names, ["mid", "deep"]);
    let full = format!("bench 1\n{src}\n");
    assert_eq!(&full[trap.span.range.start..trap.span.range.end], "x + 1");
}

#[test]
fn needs_of_a_lambda_see_through_the_functions_it_calls() {
    // The gpu slot's question: lower the lambda's function and ask.
    let src =
        "fn pos(i: int) -> f64 { return f64(i + 1) }\nfn main() -> [f64] { return [1.0, 2.0].map((x) => x + pos(1)) }";
    let c = checked(src);
    let p = lowered(&c, "main").expect("lowers");
    let lam = p
        .funcs
        .iter()
        .position(|f| f.name.starts_with("lambda"))
        .map(|i| bench_ir::FuncId(i as u32))
        .expect("a lifted lambda");
    let ns = needs_of(&p, lam);
    let f64n = ns.iter().find(|n| n.need == Need::F64).expect("f64");
    assert!(f64n.via.is_empty());
    assert!(
        ns.iter()
            .any(|n| n.need == Need::Trap && p.funcs[n.via[0].index()].name == "pos")
    );
    assert!(!ns.is_empty());
    let granted = [Need::F32, Need::F64, Need::Trap, Need::Heap, Need::Text];
    assert!(ns.iter().all(|n| granted.contains(&n.need)));
}

#[test]
fn recursion_is_a_need_at_the_call_that_closes_the_cycle() {
    let src =
        "fn down(n: int) -> int { if n == 0 { return 0 }\nreturn down(n - 1) }\nfn main() -> int { return down(3) }";
    let ns = needs_of_main(src);
    let r = ns.iter().find(|n| n.need == Need::Recursion).expect("recursion");
    assert!(!r.via.is_empty());
}
