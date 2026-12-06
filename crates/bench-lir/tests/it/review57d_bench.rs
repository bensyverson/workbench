//! Review 57d: Bench programs shaped to stress liveness (a value that survives a nested loop's back
//! edge, `continue` and `break` from inner loops, early `return` out of loops, a variable declared
//! after a `break` path, heap values dup'd and dropped across loops, a fail path), held to
//! bench-eval after the lowering and after each default pass, at every cut budget
//! (`lir_common::parity_passes`).

use crate::lir_common;
use bench_rt::Budget;
use lir_common::*;

const B: Budget = Budget {
    steps: 50_000,
    depth: 100,
    cells: 50_000,
};

fn holds(src: &str) {
    if let Err(f) = parity_passes(src, B, &bench_lir::pass::default_pipeline()) {
        panic!("after `{}`: {}\n{src}", f.pass, f.detail);
    }
}

#[test]
fn a_value_survives_nested_loops_continue_and_break() {
    holds(
        "fn main() -> int { var a = 5\nvar acc = 0\nvar i = 0\nwhile i < 4 { var j = 0\nwhile j < 3 { j += 1\nif j == 2 { continue }\nacc += a + j }\ni += 1\nif i == 3 { break }\nvar t = i * 2\nacc += t }\nreturn acc + a }",
    );
}

#[test]
fn early_returns_leave_later_declarations_unwritten() {
    holds(
        "fn f(n: int) -> int { var s = 0\nvar i = 0\nwhile i < n { var k = i * 3\nif k > 10 { return s + k }\ns += k\ni += 1 }\nvar z = s + 1\nreturn z }\nfn main() -> int { return f(2) * 100 + f(9) }",
    );
}

#[test]
fn a_float_and_an_int_cross_a_loop() {
    holds(
        "fn main() -> f64 { var x = 1.5\nvar n = 0\nvar y = 0.0\nfor i in 0 ..< 6 { n += i\nif n > 8 { break }\ny += x * f64(n) }\nreturn y + f64(n) }",
    );
}

#[test]
fn heap_values_are_dropped_across_loops_and_branches() {
    holds(
        "fn main() -> int { var xs = [1, 2, 3]\nvar keep = xs\nvar n = 0\nfor i in 0 ..< 4 { var tmp = xs + [i]\nif i == 2 { keep = tmp\ncontinue }\nn += tmp.count }\nreturn n + keep.count + xs.count }",
    );
}

#[test]
fn a_failing_call_in_a_loop_and_a_trap_in_a_late_iteration() {
    holds(
        "enum E { done }\nfn f(k: int) -> int fails E { if k == 0 { fail(E.done) }\nreturn k }\nfn main() -> int { var s = 0\nfor i in 0 ..< 3 { s += match f(i) {\n.ok(v) => v\n.failed(e) => 100\n} }\nreturn s }",
    );
    holds("fn main() -> int { var s = 7\nvar i = 0\nwhile i < 5 { s += 100 / (3 - i)\ni += 1 }\nreturn s }");
}

#[test]
fn recursion_with_loops_and_many_temporaries() {
    holds(
        "fn g(n: int) -> int { var s = 0\nvar i = 0\nwhile i < n { let a = i + 1\nlet b = a * 2\nlet c = b - a\nif c > 3 { s += g(n - 1) } else { s += c }\ni += 1 }\nreturn s + n }\nfn main() -> int { return g(4) }",
    );
}
