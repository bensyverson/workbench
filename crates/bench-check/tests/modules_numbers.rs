//! MODULES.md "Number ranges" and the range rulings of "Settled" and "Decided at promotion":
//! `[range.*]`, `[settle.range-*]`, `[settle.clamped]`, `[decide.range-*]`.

mod common;

use bench_check::*;

// ---- [range.type] ----
ok!(
    range_type_ok,
    "range.type",
    "record R { rate: f64 in 0...1, steps: int in 1...8, bias: f64 in -1...1 }\nfn f() -> R { return R(rate: 0.5, steps: 4, bias: -0.25) }"
);
bad!(
    range_type_bad,
    "range.type",
    codes::RANGE_BOUNDS,
    "record R { rate: f64 in 1...0 }"
);

// ---- [range.subtype] a ranged number is still a number ----
ok!(
    range_subtype_ok,
    "range.subtype",
    "fn half(x: f64) -> f64 { return x / 2.0 }\nfn f(r: f64 in 0...1) -> f64 { return half(r) + r }"
);
bad!(
    range_subtype_bad,
    "range.subtype",
    codes::RANGE_PLACE,
    "fn put(r: f64 in 0...1) {}\nfn f(x: f64) { put(x) }"
);

// ---- [range.default] ----
ok!(
    range_default_ok,
    "range.default",
    "record R { rate: f64 in 0...1 = 0.5, steps: int in 1...8 = 2 }\nfn f() -> R { return R() }"
);
bad!(
    range_default_bad,
    "range.default",
    codes::LITERAL_RANGE,
    "record R { rate: f64 in 0...1 = 1.5 }"
);

// ---- [range.function-types] ----
ok!(
    range_function_types_ok,
    "range.function-types",
    "fn f() -> f64 {\n  let g: (f64 in 0...1) -> f64 in 0...1 = (x) => x\n  return g(0.5)\n}"
);
bad!(
    range_function_types_bad,
    "range.function-types",
    codes::RANGE_PLACE,
    "fn f() -> f64 {\n  let g: (f64 in 0...1) -> f64 in 0...1 = (x) => x + 0.1\n  return g(0.5)\n}"
);

// ---- [range.literal] ----
ok!(
    range_literal_ok,
    "range.literal",
    "fn f() -> f64 {\n  let a: f64 in 0...1 = 1.0\n  let b: int in 0...9 = 9\n  return a + f64(b)\n}"
);
bad!(
    range_literal_bad,
    "range.literal",
    codes::LITERAL_RANGE,
    "fn f() {\n  let a: f64 in 0...1 = 1.5\n}"
);
bad!(
    range_literal_int_bad,
    "range.literal",
    codes::LITERAL_RANGE,
    "fn f() {\n  let a: int in 0...9 = -1\n}"
);

// ---- [range.into] a plain number into a ranged place ----
ok!(
    range_into_ok,
    "range.into",
    "fn put(r: f64 in 0...1) {}\nfn f(x: f64) { put(x.clamped()) }"
);
bad!(
    range_into_bad,
    "range.into",
    codes::RANGE_PLACE,
    "fn put(r: f64 in 0...1) {}\nfn f(x: f64) { put(x) }",
    "clamped"
);

// ---- [settle.range-bounds] ----
ok!(
    range_bounds_ok,
    "settle.range-bounds",
    "let TOP: f64 = 2.5\nrecord R { a: f64 in -TOP...TOP, b: int in 0...10, c: f64 in 0...3 }"
);
bad!(
    range_bounds_bad,
    "settle.range-bounds",
    codes::RANGE_BOUNDS,
    "record R { b: int in 0...1.5 }"
);
bad!(
    range_bounds_computed_bad,
    "settle.range-bounds",
    codes::RANGE_BOUNDS,
    "record R { a: f64 in 0...(1.0 + 1.0) }"
);

// ---- [settle.range-anywhere] ----
ok!(
    range_anywhere_ok,
    "settle.range-anywhere",
    "type Unit = f64 in 0...1\nrecord R { xs: [f64 in 0...1 max 4], pair: (String, f64 in 0...1), maybe: f64 in 0...1?, u: Unit, m: [String: int in 0...9] }"
);
bad!(
    range_anywhere_bad,
    "settle.range-anywhere",
    codes::LITERAL_RANGE,
    "fn f() {\n  let a: f64 in 0...1? = 2.0\n}"
);

// ---- [settle.range-arithmetic] ----
ok!(
    range_arithmetic_ok,
    "settle.range-arithmetic",
    "fn f(a: f64 in 0...1, b: f64 in 0...1) -> f64 {\n  let c: f64 = a + b\n  return c\n}"
);
bad!(
    range_arithmetic_bad,
    "settle.range-arithmetic",
    codes::RANGE_PLACE,
    "fn f(a: f64 in 0...1, b: f64 in 0...1) {\n  let c: f64 in 0...1 = a + b\n}"
);
ok!(
    range_inside_ok,
    "settle.range-arithmetic",
    "fn f(a: f64 in 0.25...0.5) {\n  let c: f64 in 0...1 = a\n}"
);

// ---- [settle.range-containers] ----
ok!(
    range_containers_ok,
    "settle.range-containers",
    "fn total(xs: [f64]) -> f64 { return xs.reduce(0.0, (a, b) => a + b) }\nfn f(xs: [f64 in 0...1]) -> f64 { return total(xs) }"
);
bad!(
    range_containers_bad,
    "settle.range-containers",
    codes::MISMATCH,
    "fn bump(xs: inout [f64]) { xs.push(2.0) }\nfn f() {\n  var xs: [f64 in 0...1] = []\n  bump(&xs)\n}"
);

// ---- [settle.clamped] ----
ok!(
    clamped_ok,
    "settle.clamped",
    "fn f(x: f64) -> f64 in 0...1 { return x.clamped() }"
);
bad!(
    clamped_bad,
    "settle.clamped",
    codes::CLAMPED_PLACE,
    "fn f(x: f64) -> f64 { return x.clamped() }"
);

// ---- [decide.range-conversion] ----
ok!(
    range_conversion_ok,
    "decide.range-conversion",
    "type Unit = f64 in 0...1\nfn f(x: f64) -> Unit { return Unit(x) }"
);
bad!(
    range_conversion_bad,
    "decide.range-conversion",
    codes::MISMATCH,
    "type Unit = f64 in 0...1\nfn f() -> Unit { return Unit(\"a\") }"
);

// ---- [decide.range-literals] ----
ok!(
    range_literals_ok,
    "decide.range-literals",
    "fn put(r: f64 in 0...1) {}\nfn f() {\n  let k: f64 in 0...1 = 0.5\n  put(k)\n  put(0.25)\n  put(-0.0)\n}"
);
bad!(
    range_literals_bad,
    "decide.range-literals",
    codes::RANGE_PLACE,
    "fn put(r: f64 in 0...1) {}\nfn f() {\n  let k = 0.5\n  put(k)\n}"
);

// ---- [decide.range-function-types] ----
ok!(
    range_function_types_exact_ok,
    "decide.range-function-types",
    "fn run(g: (f64 in 0...1) -> f64) -> f64 { return g(0.5) }\nfn f() -> f64 { return run((x) => x * 2.0) }"
);
bad!(
    range_function_types_exact_bad,
    "decide.range-function-types",
    codes::MISMATCH,
    "fn id(x: f64) -> f64 { return x }\nfn run(g: (f64 in 0...1) -> f64) -> f64 { return g(0.5) }\nfn f() -> f64 { return run(id) }"
);
