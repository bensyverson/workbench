//! Review probes (rev72a): comparison across number types and between typed-name values.

use super::common::*;

const KEY: &str = "name Key<T in f64, String, bool> shared\ntype Bag = [Key<T>: T]\n";

fn with_key(tail: &str) -> String {
    format!("{KEY}{tail}")
}

/// Two reads by one index are of one type only when the index is a name: an `int` or a value used
/// as the key reads values of any type.
#[test]
fn reads_by_a_non_name_index_are_not_one_name() {
    for tail in [
        "fn f(a: [Key.Value], b: [Key.Value], i: int) -> bool { return a[i] == b[i] }",
        "fn f(a: [Key.Value: Key.Value], b: [Key.Value: Key.Value], v: Key.Value) -> bool { return a[v] == b[v] }",
        "fn f(a: [int: Key.Value], b: [int: Key.Value], i: int) -> bool { return a[i] != b[i] }",
        "fn f(a: [int: Key.Value], b: [int: Key.Value], i: int) -> bool { let x = a[i]\n return x == b[i] }",
    ] {
        let c = run(&with_key(tail));
        assert!(c.codes().contains(&"A036"), "{tail}\n{}", describe(&c));
    }
}

#[test]
fn reads_by_a_loop_name_still_compare() {
    accepts(&with_key(
        "fn f(a: Bag, b: Bag, c: Key) -> bool { for k in [c] { return a[k] == b[k] }\n return false }",
    ));
}

#[test]
fn number_mixes_through_optionals_fields_and_calls_are_refused() {
    for body in [
        "fn f(a: u32?, b: u16) -> bool { return a < b }",
        "fn f(a: u32?, b: u16?) -> bool { return a != b }",
        "record R { a: u32, b: f32 }\nfn f(r: R) -> bool { return r.a <= r.b }",
        "fn g() -> u16 { return 1 }\nfn f(a: u32) -> bool { return a == g() }",
    ] {
        refuses(body, "A008");
    }
}

#[test]
fn same_type_comparisons_still_check() {
    accepts("type A = u32\nfn f(a: A, b: u32, c: u32?) -> bool { return a == b && c == b && b >= a }");
    accepts("fn f(a: f64) -> bool { return a == 1 && a < 2 && 3 > a }");
}
