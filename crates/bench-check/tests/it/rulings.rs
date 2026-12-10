//! The main thread's rulings added to LANGUAGE.md after the checker landed
//! (2026-12-04): each has a passing and a refusing test, as tests/it/coverage.rs requires.

use crate::common;

use bench_check::*;
use common::{accepts, run};

ok!(
    inference_arguments_float_literal_settles_call_ok,
    "decide.inference-arguments",
    "fn f() -> f64 {\nlet b: f64 = min(1, 2.5)\nlet a: f64 = sqrt(2)\nreturn a + b\n}"
);
bad!(
    inference_arguments_float_literal_settles_call_bad,
    "decide.inference-arguments",
    codes::MISMATCH,
    "fn f() -> int {\nlet b: int = min(1, 2.5)\nreturn b\n}"
);

ok!(
    try_needs_failure_ok,
    "decide.try-needs-failure",
    "fn g(x: int) -> int fails {\nif x < 0 { fail(\"negative\") }\nreturn x\n}\nfn f(x: int) -> int fails {\nreturn try g(x)\n}"
);
bad!(
    try_needs_failure_bad,
    "decide.try-needs-failure",
    codes::FAIL_CONTEXT,
    "fn g(x: int) -> int { return x }\nfn f(x: int) -> int fails {\nreturn try g(x)\n}"
);

ok!(
    count_is_a_property_ok,
    "decide.count-is-a-property",
    "fn f(xs: [int]) -> int { return xs.count }"
);
bad!(
    count_is_a_property_bad,
    "decide.count-is-a-property",
    codes::PROPERTY_CALLED,
    "fn f(xs: [int]) -> int { return xs.count() }"
);

// ---- Ben, 2026-12-05 ----

// A statement match arm may be a bare assignment.
const ARMS: &str = "union Shape { circle(r: f64), dot }\nenum Color { red, green }\n";
ok!(
    match_statement_arm_assignment_ok,
    "rec.match-assign",
    "union Shape { circle(r: int), rect(w: int, h: int), dot }\nfn f(sh: Shape) -> int {\nvar t = 0\nvar ms: [String: int] = []\nmatch sh {\n.circle(r) => t = r\n.rect(w, h) => ms[\"a\"] = t + w\n.dot => t += 3\n}\nreturn t\n}"
);
bad!(
    match_statement_arm_assignment_type_bad,
    "rec.match-assign",
    codes::MISMATCH,
    "enum Color { red, green }\nfn f(col: Color) {\nvar t = 0\nmatch col {\n.red => t = \"x\"\n_ => t = 2\n}\n}"
);
#[test]
fn match_expression_arm_assignment_is_a_parse_error() {
    let src =
        format!("{ARMS}fn f(col: Color) -> int {{\nvar t = 0\nreturn match col {{\n.red => t = 1\n_ => 2\n}}\n}}");
    let c = run(&src);
    assert!(c.codes().contains(&"E001"), "{:?}", c.codes());
}

// ---- the checker review's rulings (2026-12-04) ----

// 1. Polymorphic recursion.
ok!(
    polymorphic_recursion_same_type_ok,
    "decide.polymorphic-recursion",
    "fn f<T>(x: T, n: int) -> int {\nif n == 0 { return 0 }\nreturn f(x, n - 1)\n}\nfn g<A, B>(a: A, b: B, n: int) -> int {\nif n == 0 { return 0 }\nreturn g(b, a, n - 1)\n}\nfn h<T>(x: T, n: int) -> int {\nif n == 0 { return 0 }\nreturn h(1, n - 1)\n}\nfn k<T>(x: T) -> [T] { return [x] }\nfn m<T>(x: T) -> [[T]] { return [k(x)] }"
);
bad!(
    polymorphic_recursion_self_bad,
    "decide.polymorphic-recursion",
    codes::POLY_RECURSION,
    "fn f<T>(x: T, n: int) -> int {\nif n == 0 { return 0 }\nreturn f([x], n - 1)\n}",
    "f"
);
bad!(
    polymorphic_recursion_mutual_bad,
    "decide.polymorphic-recursion",
    codes::POLY_RECURSION,
    "fn f<T>(x: T, n: int) -> int {\nif n == 0 { return 0 }\nreturn g(x, n)\n}\nfn g<T>(x: T, n: int) -> int {\nreturn f([x], n - 1)\n}"
);
bad!(
    polymorphic_recursion_tuple_bad,
    "decide.polymorphic-recursion",
    codes::POLY_RECURSION,
    "fn f<T>(x: T, n: int) -> int {\nif n == 0 { return 0 }\nreturn f((x, 1), n - 1)\n}"
);

// 2. An int literal takes a float place in arithmetic.
ok!(
    literal_operand_float_place_ok,
    "decide.literal-operands",
    "fn f(v: f64) -> f64 { return v * 2 }\nfn g(v: f64) -> f64 { return 2 * v }\nfn h() -> f64 { return 4.sqrt() }\nfn k(xs: [f64]) -> [f64] { return xs.map((x) => x * 2 + 1) }\nfn m(v: f64) -> f64 { return (v + 1) * 2 - 3 / v }"
);
bad!(
    literal_operand_int_place_bad,
    "decide.literal-operands",
    codes::LITERAL_RANGE,
    "fn f(n: int) -> int { return n * 2.5 }"
);
bad!(
    literal_operand_does_not_convert_a_typed_int_bad,
    "decide.literal-operands",
    codes::NUM_MIX,
    "fn f(n: int, v: f64) -> f64 { return v * n }"
);

// 3. `reduce`'s initial literal settles from the lambda.
ok!(
    reduce_literal_settles_from_lambda_ok,
    "decide.reduce-literal",
    "fn f(xs: [f64]) -> f64 { return xs.reduce(0, (a, b) => a + b) }\nfn g(xs: [int]) -> int { return xs.reduce(0, (a, b) => a + b) }\nfn h(xs: [f64]) -> f64 { let t = xs.reduce(0, (a, b) => a + b)\nreturn t }"
);
bad!(
    reduce_literal_wrong_result_bad,
    "decide.reduce-literal",
    codes::MISMATCH,
    "fn f(xs: [f64]) -> int { return xs.reduce(0, (a, b) => a + b) }"
);
bad!(
    reduce_literal_is_not_settled_by_the_place_bad,
    "decide.reduce-literal",
    codes::MISMATCH,
    "fn f(xs: [int]) -> f64 { return xs.reduce(0, (a, b) => a + b) }"
);

// 4. A named function that fails goes where a failing lambda does.
ok!(
    failing_function_value_ok,
    "decide.failing-function-values",
    "fn g(x: int) -> int fails {\nif x < 0 { fail(\"negative\") }\nreturn x\n}\nfn f(xs: [int]) -> [int] fails {\nreturn try xs.map(g)\n}\nfn big(x: int) -> bool fails { return x > 1 }\nfn p(xs: [int]) -> bool fails {\nreturn try xs.any(big)\n}"
);
bad!(
    failing_function_value_for_your_own_function_bad,
    "decide.failing-function-values",
    codes::MISMATCH,
    "fn g(x: int) -> int fails {\nif x < 0 { fail(\"negative\") }\nreturn x\n}\nfn app(x: int, f: (int) -> int) -> int { return f(x) }\nfn f() -> int { return app(1, g) }"
);
bad!(
    failing_function_value_with_other_failure_type_bad,
    "decide.failing-function-values",
    codes::FAILURE_TYPE,
    "enum E { a }\nfn h(x: int) -> int fails E {\nreturn x\n}\nfn f(xs: [int]) -> [int] fails {\nreturn try xs.map(h)\n}"
);

// 5b. The byte accessors.
ok!(
    bytes_accessors_ok,
    "decide.bytes-accessors",
    "fn f(b: Bytes, src: Bytes) -> f64 {\nlet a: u16 = b.u16le(0)\nlet c: u16 = b.u16be(2)\nlet d: u32 = b.u32le(0) + b.u32be(4)\nlet e: int = b.i32le(0) + b.i32be(0)\nlet g: f32 = b.f32le(0) + b.f32be(0)\nreturn b.f64le(0) + b.f64be(8) + f64(g)\n}\nfn g(b: inout Bytes, src: Bytes) {\nb.setU16le(0, 1)\nb.setU16be(0, 1)\nb.setU32le(0, 1)\nb.setU32be(0, 1)\nb.setI32le(0, -1)\nb.setI32be(0, -1)\nb.setF32le(0, 1.5)\nb.setF32be(0, 1.5)\nb.setF64le(0, 1.5)\nb.setF64be(0, 1.5)\nb.fill(0)\nb.fill(1, 2)\nb.fill(1, 2, 4)\nb.fill(1, 2, none)\nb.copy(from: src, at: 1)\nb.copy(src)\nb.copy(src, 2)\nlet z = Bytes(count: 16)\n}"
);
bad!(
    bytes_accessor_wrong_argument_bad,
    "decide.bytes-accessors",
    codes::MISMATCH,
    "fn f(b: Bytes) -> u32 { return b.u32le(\"x\") }"
);
bad!(
    bytes_accessor_wrong_result_bad,
    "decide.bytes-accessors",
    codes::MISMATCH,
    "fn f(b: Bytes) -> String { return b.u32le(0) }"
);
bad!(
    bytes_setter_wrong_value_bad,
    "decide.bytes-accessors",
    codes::MISMATCH,
    "fn f(b: inout Bytes) { b.setU16le(0, \"x\") }"
);

// 5. Bytes takes every list function.
ok!(
    bytes_takes_list_functions_ok,
    "decide.bytes-lists",
    "fn f(b: Bytes, c: Bytes, xs: [u8], ys: [u8 max 4]) -> bool {\nlet lo = b.min()\nlet hi = max(b)\nlet n = b.map((x) => x + 1)\nlet i = b.indexed()\nlet s = b.reduce(0, (a, x) => a + 1)\nreturn b == xs && xs == b && b == c && xs == ys && b.any((x) => x == 1) && b.contains(1)\n}\nfn g(b: Bytes, xs: [u8]) -> int {\nlet a = b.find((x) => x > 1)\nlet c = b.findIndex((x) => x > 1)\nlet d = b.all((x) => x > 1)\nlet e = b.flatMap((x) => [x, x])\nlet h = b.indexOf(1)\nlet i = b.lastIndexOf(1)\nlet j = b.startsWith(xs)\nlet k = b.get(0)\nlet l: Bytes = b.sorted((p, q) => p < q)\nlet m: Bytes = b.filter((x) => x > 1)\nlet n: Bytes = b + b\nvar t = 0\nfor x in b { t += 1 }\nreturn b.count + b.slice(1).reversed().count + int(b[0])\n}"
);
bad!(
    bytes_is_not_a_list_of_other_numbers_bad,
    "decide.bytes-lists",
    codes::MISMATCH,
    "fn f(b: Bytes, xs: [u16]) -> bool { return b == xs }"
);
bad!(
    bytes_list_function_type_bad,
    "decide.bytes-lists",
    codes::MISMATCH,
    "fn f(b: Bytes) -> String { return b.min() }"
);
ok!(
    bytes_takes_changing_list_functions_ok,
    "decide.bytes-lists",
    "fn f(b: Bytes, xs: [u8]) -> u8 {\nvar c = b\nc.push(1)\npush(&c, 2)\nc.swapAt(0, 1)\nc.truncate(2)\nlet a = c.removeFirst()\nlet z: u8 = c.removeLast()\nvar d: [u8] = xs\nd.push(a + z)\nreturn a\n}\nfn g(b: inout Bytes, xs: inout [u8]) {\nb.push(3)\nxs.push(4)\n}"
);
bad!(
    bytes_push_wrong_item_bad,
    "decide.bytes-lists",
    codes::MISMATCH,
    "fn f(b: Bytes) -> Bytes {\nvar c = b\nc.push(\"x\")\nreturn c\n}"
);
bad!(
    bytes_to_own_inout_list_bad,
    "decide.bytes-lists",
    codes::MISMATCH,
    "fn h(xs: inout [u8]) { xs.push(1) }\nfn f(b: Bytes) -> Bytes {\nvar c = b\nh(&c)\nreturn c\n}"
);
ok!(
    list_equality_ignores_max_ok,
    "decide.bytes-lists",
    "fn f(a: [int], b: [int max 4]) -> bool { return a == b || b == a || b != a }"
);
bad!(
    list_equality_element_type_bad,
    "decide.bytes-lists",
    codes::MISMATCH,
    "fn f(a: [int], b: [f64 max 4]) -> bool { return a == b }"
);

// 6. A type parameter named like a built-in type.
ok!(
    type_param_name_ok,
    "decide.type-param-names",
    "fn f<T, Item>(a: T, b: Item) -> T { return a }"
);
bad!(
    type_param_builtin_name_bad,
    "decide.type-param-names",
    codes::RESERVED_NAME,
    "fn f<int>(a: int) -> int { return a }"
);
bad!(
    type_param_builtin_name_other_bad,
    "decide.type-param-names",
    codes::RESERVED_NAME,
    "fn f<T, String>(a: T) -> T { return a }"
);

// 7. An inout parameter has no default.
ok!(
    inout_default_ok,
    "decide.inout-no-default",
    "fn f(x: inout int, k: int = 1) { x += k }"
);
bad!(
    inout_default_bad,
    "decide.inout-no-default",
    codes::INOUT_DEFAULT,
    "fn f(x: inout int = 1) { x += 1 }"
);

// 8. An expression statement is a call.
ok!(
    expression_statement_call_ok,
    "decide.expression-statements",
    "fn g(x: int) -> int { return x }\nfn h(x: int) -> int fails { return x }\nfn f(o: int?, xs: inout [int]) -> int fails {\ng(1)\ntry h(1)\nxs.push(2)\no?.abs()\nreturn 1\n}"
);
bad!(
    expression_statement_arithmetic_bad,
    "decide.expression-statements",
    codes::NOT_A_CALL,
    "fn f(x: int) -> int {\nx + 1\nreturn x\n}"
);
bad!(
    expression_statement_name_bad,
    "decide.expression-statements",
    codes::NOT_A_CALL,
    "fn f(x: int) -> int {\nx\nreturn x\n}"
);

// 9. A changing call on a map read needs `default:`.
ok!(
    map_read_changing_call_default_ok,
    "decide.map-read-changing-call",
    "fn f(m: inout [String: [int]]) { m[\"a\", default: []].push(2) }"
);
bad!(
    map_read_changing_call_bad,
    "decide.map-read-changing-call",
    codes::MAP_COMPOUND,
    "fn f(m: inout [String: [int]]) { m[\"a\"].push(2) }",
    "default:"
);
// 10. A duplicate constant key in a map literal.
ok!(
    map_literal_distinct_keys_ok,
    "decide.map-duplicate-keys",
    "fn f(k: String) -> [String: int] { return [\"a\": 1, \"b\": 2, k: 3, k: 4] }\nfn g() -> [int: int] { return [1: 1, -1: 2, 2: 3] }"
);
bad!(
    map_literal_duplicate_key_bad,
    "decide.map-duplicate-keys",
    codes::DUPLICATE_KEY,
    "fn f() -> [String: int] { return [\"a\": 1, \"b\": 2, \"a\": 3] }"
);
bad!(
    map_literal_duplicate_int_key_bad,
    "decide.map-duplicate-keys",
    codes::DUPLICATE_KEY,
    "fn f() -> [int: int] { return [1: 1, 2: 2, 1: 3] }"
);

// 11. A list element is not a narrowing place, through a field either.
ok!(
    list_element_in_a_let_ok,
    "decide.narrowing-through-elements",
    "record P { x: int }\nfn f(xs: [P?]) -> int {\nlet p = xs[0]\nif p != none { return p.x }\nreturn 0\n}"
);
bad!(
    list_element_field_bad,
    "decide.narrowing-through-elements",
    codes::MISMATCH,
    "record P { x: int }\nfn f(xs: [P?]) -> int { return xs[0].x }",
    "put the element in a `let`"
);

// ---- the coverage owners the review called off ----

// `[settle.keywords]`: the parser refuses reserved words; this crate refuses redeclaring a
// built-in type name.
ok!(
    builtin_type_name_unused_ok,
    "settle.keywords",
    "record Point { x: int }\nfn f<T>(a: T) -> T { return a }"
);
bad!(
    builtin_type_name_redeclared_bad,
    "settle.keywords",
    codes::RESERVED_NAME,
    "record Set { x: int }"
);

// ---- the second try of a lambda leaves no trace of the first (`[decide.reduce-literal]`) ----

#[test]
fn reduce_literal_second_try_leaves_one_set_of_locals() {
    let c = accepts("fn f(xs: [f64], k: f64) -> f64 {\nreturn xs.reduce(0, (a, b) => a + b + k)\n}");
    let file = c.file(FileId(0));
    let locals = &file.bodies[0].locals;
    let names: Vec<&str> = locals.iter().map(|l| l.name.as_str()).collect();
    assert_eq!(names, ["xs", "k", "a", "b"], "{names:?}");
    assert!(locals[2..].iter().all(|l| l.ty == bench_check::ty::F64));
}

#[test]
fn reduce_literal_narrow_uses_are_listed_once() {
    // The first try (an `int` initial value) is refused, the second is clean, and the narrowable
    // `o` read inside the lambda must be listed once.
    let c = accepts(
        "fn f(xs: [f64], o: f64?) -> f64 {\nif o != none { return xs.reduce(0, (a, b) => a + b + o) }\nreturn 0.0\n}",
    );
    assert_eq!(c.file(FileId(0)).narrow_uses.len(), 1);
}

#[test]
fn nested_reduce_literals_stay_bounded() {
    // Every level is refused both ways; the budget keeps the work from doubling per level.
    let mut e = String::from("a + \"x\"");
    for _ in 0..40 {
        e = format!("xs.reduce(0, (a, b) => {e})");
    }
    let c = run(&format!("fn f(xs: [f64]) -> f64 {{ return {e} }}"));
    assert!(!c.ok());
}
