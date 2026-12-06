//! Probes from the independent review of commit 533b1c8f (rev47-check, leaf Ge2XNS).

use crate::common;

use bench_check::*;
use common::*;

// A polymorphic cycle that passes through a call with no type parameter in it starts over from
// fixed types, so it makes finitely many copies: `f<T>` -> `g<[T]>` -> `f<int>` -> `g<[int]>` ...
ok!(
    poly_recursion_reset_by_a_concrete_call_ok,
    "decide.polymorphic-recursion",
    "fn f<T>(x: T, n: int) -> int {\nif n == 0 { return 0 }\nreturn g([x], n)\n}\nfn g<U>(y: U, n: int) -> int {\nreturn f(1, n - 1)\n}\nfn a<T>(x: T) -> int { return b(1) }\nfn b<U>(y: U) -> int { return a([y]) }"
);
// A concrete call elsewhere does not excuse a cycle that still grows.
bad!(
    poly_recursion_pumping_edge_beside_a_reset_bad,
    "decide.polymorphic-recursion",
    codes::POLY_RECURSION,
    "fn f<T>(x: T, n: int) -> int {\nif n == 0 { return g(1, n) }\nreturn f([x], n - 1)\n}\nfn g<U>(y: U, n: int) -> int {\nreturn f(1, n - 1)\n}"
);
// One type argument reset, another growing, is still growth.
bad!(
    poly_recursion_partial_reset_bad,
    "decide.polymorphic-recursion",
    codes::POLY_RECURSION,
    "fn f<T, A>(x: T, a: A, n: int) -> int {\nif n == 0 { return 0 }\nreturn f(1, [a], n - 1)\n}"
);

// `Color.red` and `.red` are one key.
bad!(
    map_duplicate_qualified_enum_key_bad,
    "decide.map-duplicate-keys",
    codes::DUPLICATE_KEY,
    "enum C { red, blue }\nfn f() -> [C: int] { return [C.red: 1, C.red: 2] }"
);
bad!(
    map_duplicate_mixed_enum_key_bad,
    "decide.map-duplicate-keys",
    codes::DUPLICATE_KEY,
    "enum C { red, blue }\nfn f() -> [C: int] { return [C.red: 1, .red: 2] }"
);
ok!(
    map_distinct_enum_keys_ok,
    "decide.map-duplicate-keys",
    "enum C { red, blue }\nfn f() -> [C: int] { return [C.red: 1, .blue: 2] }"
);

// The tip names the changing call it was given.
#[test]
fn map_read_changing_call_tip_names_the_call() {
    let c = refuses(
        "fn f(m: inout [String: [int]]) { m[\"a\"].push(2) }",
        codes::MAP_COMPOUND,
    );
    let tip = &c.diagnostics[0].diagnostic.tip;
    assert!(tip.contains("].push(...)") && !tip.contains('{'), "{tip}");
}

// Only a retry spends the reduce-literal budget: many clean first tries must not starve a later
// literal that needs the float.
#[test]
fn many_integer_reduces_do_not_starve_a_float_one() {
    let mut body = String::from("fn f(xs: [f64], ys: [int]) -> f64 {\nvar t = 0\n");
    for _ in 0..40 {
        body.push_str("t += ys.reduce(0, (a, b) => a + b)\n");
    }
    body.push_str("return xs.reduce(0, (a, b) => a + b)\n}");
    accepts(&body);
}

// A literal receiver follows the first argument of the plain call.
ok!(
    literal_receiver_with_float_argument_ok,
    "decide.literal-operands",
    "fn f() -> f64 { return 5.min(2.5) + min(5, 2.5) + 5.max(1.5) }"
);
bad!(
    literal_receiver_int_variable_with_float_argument_bad,
    "decide.literal-operands",
    codes::LITERAL_RANGE,
    "fn f(n: int) -> int { return n.min(2.5) }"
);

// An expression statement that holds a call gets the tip and no edit: removing the line would
// drop the call's effects.
#[test]
fn expression_statement_holding_a_call_has_no_edit() {
    let c = refuses("fn g() -> int { return 1 }\nfn f() {\ng() + 1\n}", codes::NOT_A_CALL);
    assert!(
        c.diagnostics.iter().all(|d| d.diagnostic.edits.is_empty()),
        "{}",
        describe(&c)
    );
}

#[test]
fn expression_statement_without_a_call_keeps_its_edit() {
    fixes("fn f(x: int) -> int {\nx + 1\nreturn x\n}", codes::NOT_A_CALL, &[]);
}

// A retried lambda leaves no generic call of its first try behind.
#[test]
fn retried_lambda_records_its_generic_call_once() {
    let src = "fn f<T>(x: T, xs: [f64]) -> f64 {\nreturn xs.reduce(0, (a, b) => f([x], xs) + b + a)\n}";
    let c = run(src);
    assert_eq!(c.codes().iter().filter(|c| **c == codes::POLY_RECURSION).count(), 1);
}
