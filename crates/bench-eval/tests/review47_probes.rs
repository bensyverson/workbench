//! Probes from the rev47 review of bench-eval (leaf nyE9h1). Each test names the finding it
//! reproduces; the `#[ignore]`d ones are findings filed, not fixed, and stay as their red tests.

#[macro_use]
mod common;
use common::show;

// ---- fixed ----

// A changing core function reads its other arguments before it changes the receiver: the
// receiver is not emptied until they have run.
rt!(
    push_reads_its_receiver_count,
    "decide.changing-call-reads",
    "fn main() -> [int] { var xs = [1, 2]\nxs.push(xs.count)\nreturn xs }",
    "[1, 2, 2]"
);
rt!(
    push_reads_its_receiver_item,
    "decide.changing-call-reads",
    "fn main() -> [int] { var xs = [1, 2]\nxs.push(xs[0])\nreturn xs }",
    "[1, 2, 1]"
);
rt!(
    default_entry_is_part_of_the_change,
    "decide.changing-call-reads",
    "fn main() -> int { var m: [String: [int]] = []\nm[\"a\", default: []].push(m.count)\nreturn m[\"a\", default: []][0] }",
    "0"
);
rt!(
    swap_at_reads_its_receiver_count,
    "decide.changing-call-reads",
    "fn main() -> [int] { var xs = [1, 2, 3]\nxs.swapAt(0, xs.count - 1)\nreturn xs }",
    "[3, 2, 1]"
);
rt!(
    truncate_reads_its_receiver_count,
    "decide.changing-call-reads",
    "fn main() -> [int] { var xs = [5, 6, 7]\nxs.truncate(xs.count - 1)\nreturn xs }",
    "[5, 6]"
);

#[test]
fn a_lambda_in_a_parameter_default_does_not_move_the_parameters() {
    // The checker numbers the default's lambda parameter before the function's parameters.
    assert_eq!(
        show("fn f(a: int = [1, 2, 3].map((x) => x).count) -> int { return a }\nfn main() -> int { return f() }"),
        "3"
    );
    assert_eq!(
        show(
            "fn f(a: int = [1, 2, 3].map((x) => x).count) -> int { let z = 7\nreturn a + z }\nfn main() -> int { return f(4) }"
        ),
        "11"
    );
    assert_eq!(
        show(
            "fn bump(a: int = [1].map((x) => x).count, n: inout int) { n += a }\nfn main() -> int { var v = 1\nbump(5, &v)\nreturn v }"
        ),
        "6"
    );
}

#[test]
fn shortest_text_breaks_an_exact_tie_to_the_even_digit_as_javascript_does() {
    // 1038999999999987.25 is exactly between ...87.2 and ...87.3; `String(x)` in JavaScript
    // gives ...87.2 (the even digit); Rust's shortest formatter gives ...87.3.
    let tie = f64::from_bits(0x430d_87b8_4f5f_7f9a);
    assert_eq!(tie, 1_038_999_999_999_987.2);
    assert_eq!(bench_eval::fmt::js_f64(tie), "1038999999999987.2");
    // Values that are not ties keep the shortest text.
    assert_eq!(bench_eval::fmt::js_f64(0.1), "0.1");
    assert_eq!(bench_eval::fmt::js_f64(5e-324), "5e-324");
    assert_eq!(bench_eval::fmt::js_f64(1e21), "1e+21");
    assert_eq!(
        bench_eval::fmt::js_f64(123456789012345680000.0),
        "123456789012345680000"
    );
}

// ---- filed, not fixed ----

/// To file: a deep chain of records (no list, no cell charged) overflows the native stack when
/// the chain is dropped (and in `==`, hashing, JSON). Abort, exit 134 from `wb bench run`.
#[test]
#[ignore = "finding: recursive drop of a deep value overflows the native stack"]
fn a_deep_record_chain_does_not_overflow_the_stack() {
    let src = "record N { next: N? }\nfn main() -> int { var n = N(next: none)\nfor i in 0 ..< 200000 { n = N(next: n) }\nreturn 1 }";
    let out = std::thread::Builder::new()
        .stack_size(1 << 20)
        .spawn(move || show(src))
        .unwrap()
        .join();
    assert_eq!(out.unwrap(), "1");
}

/// To file: NEST_CAP trips `depth` for a program whose call depth (300) is inside the budget
/// (372), when each call level nests about eight statements and expressions.
#[test]
#[ignore = "finding: NEST_CAP gives a false depth trap before the depth budget"]
fn call_depth_inside_the_budget_does_not_trap_for_nesting() {
    let src = "fn f(n: int) -> int { if n == 0 { return 0 }\nreturn 1 + (1 + (1 + (1 + (1 + f(n - 1))))) }\nfn main() -> int { return f(300) }";
    assert_eq!(show(src), "1500");
}
