//! The higher-order forms that were left unlowered (leaf b8GYEY): a generic function used by name
//! as a value, a function value chosen at run time, `splitBefore` and `Bytes` `filter`/`sorted`.
//! Each program must lower, verify and agree with bench-eval (values, traps and counts).

mod run_common;

use bench_rt::Budget;
use run_common::*;

fn same_under(src: &str, budget: Budget) {
    let full = format!("bench 1\n{src}\n");
    let c = checked(src);
    let p = match bench_ir::lower(&c, &["main"]) {
        Ok(p) => p,
        Err(e) => panic!("does not lower: {e}\n{src}"),
    };
    let found = bench_ir::verify(&p);
    assert!(found.is_empty(), "verifier: {found:?}\n{src}");
    let t = tree(&c, "main", Vec::new(), budget);
    let i = ir(&c, &p, "main", Vec::new(), budget);
    assert!(
        agree(&full, &t, &i).is_some(),
        "tree {}\n  ir {}\n{src}",
        account(&t),
        account(&i)
    );
}

fn same(src: &str) {
    same_under(src, Budget::default());
}

/// Run `src` under the default budget and under each cut of steps, depth and cells.
fn same_cut(src: &str) {
    same(src);
    for n in 0..6 {
        same_under(
            src,
            Budget {
                steps: n,
                ..Budget::default()
            },
        );
        same_under(
            src,
            Budget {
                depth: n as u32,
                ..Budget::default()
            },
        );
        same_under(
            src,
            Budget {
                cells: n,
                ..Budget::default()
            },
        );
    }
}

#[test]
fn a_function_value_chosen_at_run_time_is_defunctionalized() {
    same_cut(
        "fn main() -> [int] { let n = 3\nlet f = if n > 2 { (x: int) => x + 1 } else { (x: int) => x * 2 }\nreturn [1, 2].map(f) }",
    );
    same_cut(
        "fn inc(x: int) -> int { return x + 1 }\nfn dbl(x: int) -> int { return x * 2 }\nfn main() -> int { let f = if 3 > 2 { inc } else { dbl }\nlet g = if 1 > 2 { inc } else { dbl }\nreturn f(5) + g(5) }",
    );
    same_cut(
        "fn main() -> int { let k = 10\nlet g = match 2 {\n1 => (x: int) => x + k\n2 => (x: int) => x - k\n_ => (x: int) => x\n}\nreturn g(5) }",
    );
}

#[test]
fn split_before_lowers() {
    same_cut("fn main() -> [String] { return \"a1b22c\".splitBefore((c) => c.isDigit) }");
    same_cut("fn main() -> [String] { return \"\".splitBefore((c) => c == 'x') }");
}

#[test]
fn bytes_filter_and_sorted_lower() {
    same_cut("fn main() -> Bytes { return Bytes([5, 3, 9, 1]).sorted((a, b) => a < b) }");
    same_cut("fn main() -> Bytes { return Bytes([5, 3, 9, 1]).filter((b) => b > 2) }");
}

#[test]
fn a_function_default_that_is_a_name_or_generic_lowers() {
    same(
        "fn inc(x: int) -> int { return x + 1 }\nfn app(x: int, f: (int) -> int = inc) -> int { return f(x) }\nfn main() -> int { return app(3) + app(3, (v) => v * 10) }",
    );
}
