//! Probes from the independent review of the first half of the checker. Each one failed on
//! commit 33d3c756 for the reason in its comment, and passes with the fix beside it.

use crate::common;

use bench_check::*;
use common::*;

// ---- a generic call inside a generic function (types were silenced) ----

// The result of a generic call that mentioned the enclosing function's type parameter had the
// error type, which fits everywhere, so a wrong use of it was accepted.
bad!(
    generic_result_in_generic_fn_is_typed_bad,
    "gen.inference",
    codes::MISMATCH,
    "fn id<T>(a: T) -> T { return a }\nfn f<U>(a: U) -> int { return id(a) }"
);
bad!(
    generic_core_result_in_generic_fn_is_typed_bad,
    "gen.inference",
    codes::MISMATCH,
    "fn f<U>(a: [U]) -> int { return a.reversed() }"
);
bad!(
    generic_result_member_in_generic_fn_bad,
    "gen.opaque",
    codes::OPAQUE,
    "fn id<T>(a: T) -> T { return a }\nfn f<U>(a: U) -> int { return id(a).foo }"
);

// A lambda parameter whose type is the enclosing function's own type parameter was reported
// as "not settled".
ok!(
    lambda_over_enclosing_type_param_ok,
    "gen.inference",
    "fn f<T>(xs: [T], y: T) -> [T] { return xs.filter((x) => x == y) }\nfn g<T>(xs: [T]) -> [T] { return xs.map((x) => x) }\nfn h<T>(xs: [T], less: (T, T) -> bool) -> [T] { return xs.sorted((a, b) => less(a, b)) }\nfn u<T>(a: T?, d: T) -> T { return unwrap(a, (x) => x, else: d) }"
);

// A generic function that calls itself: its own type parameter is the callee's.
ok!(
    generic_recursion_ok,
    "fn.recursion",
    "fn count<T>(xs: [T], n: int) -> int {\nif n == 0 { return 0 }\nreturn 1 + count(xs, n - 1)\n}"
);

// ---- generic matching that widened where it must not ----

// A function taking `int` is not a function taking `int?`: it would be called with `none`.
bad!(
    fn_value_param_is_contravariant_bad,
    "gen.inference",
    codes::MISMATCH,
    "fn g(a: int) -> int { return a }\nfn f(xs: [int?]) -> [int] { return xs.map(g) }"
);
bad!(
    fn_value_optional_param_bad,
    "gen.inference",
    codes::MISMATCH,
    "fn app<T>(x: T, f: (T?) -> int) -> int { return f(none) }\nfn g(a: int) -> int { return a }\nfn f() -> int { return app(1, g) }"
);
// `inout` is invariant: the callee may store a `none` into a `[int]`.
bad!(
    inout_list_widened_by_bound_param_bad,
    "inout.syntax",
    codes::MISMATCH,
    "fn put<T>(x: T, xs: inout [T]) { xs.push(x) }\nfn f(o: int?) -> int { var ys = [1]\nput(o, &ys)\nreturn 1 }"
);
bad!(
    inout_plain_var_for_optional_param_bad,
    "inout.syntax",
    codes::MISMATCH,
    "fn g(x: inout int?) { x = none }\nfn f() -> int { var a = 1\ng(&a)\nreturn a }"
);
// A narrowable optional stands for its plain type (a store keeps it present once it
// is narrowed).
ok!(
    inout_narrowable_optional_ok,
    "inout.syntax",
    "fn g(x: inout int) { x = 1 }\nfn f() -> int { var a: int? = 1\nif a != none { g(&a) }\nreturn 1 }"
);
// The callee stores into the caller's place under the parameter's type, so a list's `max` is the
// same on both sides: a `[int max 4]` passed as `inout [int]` ran past its max.
bad!(
    inout_max_list_for_plain_param_bad,
    "inout.syntax",
    codes::MISMATCH,
    "fn p(xs: inout [int]) { xs.push(1) }\nfn f() -> int { var ys: [int max 4] = []\np(&ys)\nreturn 1 }"
);
// `[T]` never fits `[T max 4]`, in a generic call as anywhere else.
bad!(
    generic_unbounded_list_for_max_param_bad,
    "decide.capacity",
    codes::MISMATCH,
    "fn put<T>(xs: [T max 4]) -> int { return 1 }\nfn f(ys: [int]) -> int { return put(ys) }"
);
ok!(
    generic_max_list_for_larger_max_param_ok,
    "decide.capacity",
    "fn put<T>(xs: [T max 8]) -> int { return 1 }\nfn f(ys: [int max 4]) -> int { return put(ys) }"
);

// ---- a default before a required parameter ----

// `f(5)` matched `a` and left `b`, which has no default, without a value.
bad!(
    default_before_required_param_call_bad,
    "call.args",
    codes::ARITY,
    "fn f(a: int = 1, b: int) -> int { return a + b }\nfn g() -> int { return f(5) }"
);

// ---- constants through record and union defaults ----

// The cycle `K` -> `R()` -> the default of `R.a` -> `K` was not seen.
bad!(
    const_cycle_through_record_default_bad,
    "settle.constant-order",
    codes::CONST_RULE,
    "record R { a: int = K }\nlet K: int = R().a"
);
bad!(
    const_cycle_through_union_default_bad,
    "settle.constant-order",
    codes::CONST_RULE,
    "union U { a(x: int = K) }\nlet K: int = match U.a() { .a(x) => x }"
);
ok!(
    const_through_record_default_ok,
    "settle.constant-order",
    "let K: int = 3\nrecord R { a: int = K }\nlet L: int = R().a"
);

// ---- the narrowing seam ----

// `<int?> == 3` is spec-valid without a test; listing it in `narrow_uses` makes the flow
// pass refuse it.
#[test]
fn equality_with_optional_is_not_a_narrow_use() {
    let c = accepts("fn f(x: int?, y: int?) -> bool { return x == 3 || 3 != x || x == y }");
    assert!(
        c.file(FileId(0)).narrow_uses.is_empty(),
        "equality needs no narrowing, but narrow_uses has {} entries",
        c.file(FileId(0)).narrow_uses.len()
    );
}
#[test]
fn ordering_with_optional_is_a_narrow_use() {
    // Flow refuses the bare use; narrowed, the program checks and the use is still listed.
    let c = run("fn f(x: int?) -> bool { return x < 3 }");
    assert_eq!(c.file(FileId(0)).narrow_uses.len(), 1);
    assert_eq!(c.codes(), vec![codes::NOT_NARROWED]);
    let c = accepts("fn f(x: int?) -> bool {\nif x != none { return x < 3 }\nreturn false\n}");
    assert_eq!(c.file(FileId(0)).narrow_uses.len(), 1);
}

// ---- `()` is no value (`[decide.function-type-unit]`) ----

// A lambda that gives nothing bound `R` to `()`, so `map` made a `[()]` that fits no declared
// type but could be kept in a `let`.
bad!(
    map_of_unit_lambda_bad,
    "decide.function-type-unit",
    codes::MISMATCH,
    "fn f(xs: [int]) -> int { let r = xs.map((x) => { return })\nreturn 1 }"
);

// ---- narrowing places (`[absent.narrowing-places]`) ----

// Only a name, a field path or a map read can be opened by a test; a list element can change
// through any call, so `<xs>[<i>]` is not a place and is refused here, not handed to flow.
bad!(
    list_element_is_not_a_narrowing_place_bad,
    "absent.narrowing-places",
    codes::MISMATCH,
    "fn f(xs: [int?]) -> int { return xs[0] }"
);
ok!(
    map_read_is_a_narrowing_place_ok,
    "absent.narrowing-places",
    "fn f(m: [String: int]) -> int { if m[\"a\"] != none { return m[\"a\"] }\nreturn 0 }"
);
