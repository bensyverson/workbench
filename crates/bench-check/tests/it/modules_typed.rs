//! MODULES.md "Names that carry a type": the declaring field fixes a name's type, a read gives the
//! entry's own type, `<Name>.Value` for an untyped name, and generics meet the per-entry `<T>`.

use crate::common;

use bench_check::*;

/// A kind that lists three types, the per-entry alias and a builder declaring names in three ways.
macro_rules! module {
    () => {
        concat!(
            "name Key<T in f64, String, bool> shared\ntype Bag = [Key<T>: T]\n",
            "pub builder B { num: [Key<f64>: f64], text: [Key<String>: String], calc: [Key<T>: (Bag) -> T] }\n",
            "pub language B {}\n"
        )
    };
}

macro_rules! program {
    ($tail:literal) => {
        concat!(module!(), "pub let p = B()", $tail)
    };
}

// ---- [typed.declaring-field] the field that declares a name fixes its type ----
ok!(
    typed_declaring_ok,
    "typed.declaring-field",
    program!(".num(a, 1.5).text(b, \"x\").calc(c, (bag) => 2.5)")
);
bad!(
    typed_declaring_bad,
    "typed.declaring-field",
    codes::NAME_KIND,
    "name Key<T in f64, String>\nbuilder B { num: [Key<int>: f64] }"
);

// A loop over a map field that declares typed names hands out typed names: `Col<f64>` goes where `Col<f64>` does.
ok!(
    typed_declaring_loop_ok,
    "typed.declaring-field",
    "name Col<T in f64, String>\nrecord Row { nums: [Col<f64>: f64] }\npub builder B { num: [Col<f64>: int], text: [Col<String>: int] }\npub language B {}\nfn f(p: B, r: inout Row) { for (c, n) in p.num { r.nums[c] = f64(n) } }"
);
bad!(
    typed_declaring_loop_bad,
    "typed.declaring-field",
    codes::MISMATCH,
    "name Col<T in f64, String>\nrecord Row { nums: [Col<f64>: f64] }\npub builder B { num: [Col<f64>: int], text: [Col<String>: int] }\npub language B {}\nfn f(p: B, r: inout Row) { for (c, n) in p.text { r.nums[c] = f64(n) } }"
);

// A core map function that never sees the value type on its own (`contains`, `remove`) works on a per-entry map.
ok!(
    typed_per_entry_core_calls_ok,
    "typed.per-entry",
    "name Col<T in f64, String> shared\ntype Row = [Col<T>: T]\nfn a(r: Row, c: Col) -> bool { return r.contains(c) }\nfn b(r: inout Row, c: Col) { r.remove(c) }"
);
bad!(
    typed_per_entry_core_call_key_bad,
    "typed.per-entry",
    codes::MISMATCH,
    "name Col<T in f64, String> shared\ntype Row = [Col<T>: T]\nfn a(r: Row) -> bool { return r.contains(1) }"
);

// `[<Name><T>: (<P>) -> <T>?]`: a lambda that may give nothing declares as `-> <T>` does, in a builder field and
// in a case's map field.
ok!(
    typed_declaring_optional_result_ok,
    "typed.declaring-field",
    "name Key<T in f64, String> shared\ntype Bag = [Key<T>: T]\nunion Step { many(made: [Key<T>: (Bag) -> T?]) }\npub builder B { calc: [Key<T>: (Bag) -> T?], step: [Step] }\npub language B {}\npub let p = B().calc(a, (b) => 2.5).calc(c, (b) => \"x\").many([d: (b) => 1.5, e: (b) => \"y\"])"
);
bad!(
    typed_declaring_optional_result_unlisted_bad,
    "typed.declaring-field",
    codes::LITERAL_RANGE,
    "name Key<T in f64, String> shared\ntype Bag = [Key<T>: T]\npub builder B { calc: [Key<T>: (Bag) -> T?] }\npub language B {}\npub let p = B().calc(a, (b) => true)"
);

// A map of lambdas keyed by a typed name of one fixed type, `[<Name><f64>: (<P>) -> <R>]`, is a name-keyed map of
// lambdas as `[<Name>: (<P>) -> <R>]` is: a builder field, a case's field and a parameter may hold it.
ok!(
    typed_fixed_key_lambda_map_ok,
    "typed.declaring-field",
    "name Col<T in f64, int> shared\nrecord G { n: int = 0 }\nunion Step { group(nums: [Col<f64>: (G) -> f64?], counts: [Col<int>: (G) -> int]) }\npub builder B { step: [Step], calc: [Col<f64>: (G) -> f64] }\npub language B {}\nfn f(rows: [G], nums: [Col<f64>: (G) -> f64?]) -> int { return rows.count + nums.count }\npub let p = B().group(nums: [a: (g) => 1.5], counts: [b: (g) => g.n]).calc(c, (g) => 2.5)"
);
bad!(
    typed_fixed_key_lambda_map_unnamed_bad,
    "typed.declaring-field",
    codes::FN_VALUE,
    "record G { n: int = 0 }\nfn f(rows: [G], nums: [int: (G) -> f64]) -> int { return rows.count }"
);

// A list of new typed names, `[new <Name><f64>]`, reads as typed names: a loop over it writes a `<Name><f64>` place.
ok!(
    typed_declaring_new_list_loop_ok,
    "typed.declaring-field",
    "name Col<T in f64, String> shared\nrecord Row { nums: [Col<f64>: f64] }\npub builder B { num: [new Col<f64>], text: [new Col<String>] }\npub language B {}\nfn f(p: B, r: inout Row) { for c in p.num { r.nums[c] = 1.5 } }"
);
bad!(
    typed_declaring_new_list_loop_bad,
    "typed.declaring-field",
    codes::MISMATCH,
    "name Col<T in f64, String> shared\nrecord Row { nums: [Col<f64>: f64] }\npub builder B { num: [new Col<f64>], text: [new Col<String>] }\npub language B {}\nfn f(p: B, r: inout Row) { for c in p.text { r.nums[c] = 1.5 } }"
);

// ---- [typed.per-entry] the per-entry <T> belongs to each entry; the type stands anywhere ----
ok!(
    typed_per_entry_ok,
    "typed.per-entry",
    concat!(
        module!(),
        "fn count(r: Bag, make: [Key<T>: (Bag) -> T?]) -> int { return r.count + make.count }"
    )
);
bad!(
    typed_per_entry_bad,
    "typed.per-entry",
    codes::UNKNOWN_TYPE,
    concat!(module!(), "fn f(c: Key<T>) -> int { return 1 }")
);

// ---- [typed.read] with a typed name the read is that type's optional; untyped gives Key.Value? ----
ok!(
    typed_read_ok,
    "typed.read",
    concat!(
        module!(),
        "fn r(b: Bag, c: Key<f64>) -> f64 { return b[c] ?? 0.0 }\nfn q(b: Bag, c: Key) -> bool { return b[c] != none }"
    )
);
bad!(
    typed_read_bad,
    "typed.read",
    codes::MISMATCH,
    concat!(module!(), "fn r(b: Bag, c: Key<f64>) -> String { return b[c] ?? \"\" }")
);

// ---- [typed.value] a Key.Value compares, orders, prints, tests none ----
ok!(
    typed_value_ok,
    "typed.value",
    concat!(
        module!(),
        "fn show(v: Key.Value) -> String { return \"{v}\" }\nfn keyed(m: [Key.Value: int], v: Key.Value) -> bool { return m[v] != none }\n",
        "fn typed(b: Bag, c: Key<f64>, d: Key<f64>) -> bool {\n let x = b[c]\n let y = b[d]\n if x != none && y != none { return x < y && x != y }\n return false }"
    )
);
// A kind that lists one type: its values are all of that type, so they compare directly.
ok!(
    typed_value_one_type_compares_ok,
    "typed.value",
    "name One<T in f64> shared\ntype Row = [One<T>: T]\nfn lt(b: Row, c: One, d: One) -> bool {\n if b[c] != none && b[d] != none { return b[c] < b[d] && b[c] != b[d] }\n return false }\nfn eq(a: One.Value, z: One.Value) -> bool { return a == z }"
);
// Ben's ruling (2026-12-05): no comparison across types without an explicit conversion. A
// `<Name>.Value` of a kind that lists several types may hold any of them, so comparing two is
// refused where it is written; `typed_value_ok` compared them before the ruling.
bad!(
    typed_value_order_several_types_bad,
    "typed.value",
    codes::BAD_OPERAND,
    concat!(
        module!(),
        "fn lt(b: Bag, c: Key, d: Key) -> bool {\n if b[c] != none && b[d] != none { return b[c] < b[d] }\n return false }"
    ),
    "typed read"
);
bad!(
    typed_value_equality_several_types_bad,
    "typed.value",
    codes::BAD_OPERAND,
    concat!(module!(), "fn eq(a: Key.Value, z: Key.Value) -> bool { return a == z }")
);
bad!(
    typed_value_optional_equality_several_types_bad,
    "typed.value",
    codes::BAD_OPERAND,
    concat!(
        module!(),
        "fn ne(b: Bag, c: Key, d: Key) -> bool { return b[c] != b[d] }"
    )
);
bad!(
    typed_value_list_equality_several_types_bad,
    "typed.value",
    codes::BAD_OPERAND,
    concat!(
        module!(),
        "fn eq(a: [Key.Value], z: [Key.Value]) -> bool { return a == z }"
    )
);
// Two reads by one name are of that name's type, whichever it is: they compare (a group's key).
ok!(
    typed_value_reads_by_one_name_compare_ok,
    "typed.value",
    concat!(
        module!(),
        "fn same(a: Bag, b: Bag, by: [Key]) -> bool {\n for c in by { if a[c] != b[c] { return false } }\n return true }\n",
        "fn lt(a: Bag, b: Bag, c: Key) -> bool {\n if a[c] != none && b[c] != none { return (a[c]) < b[c] }\n return false }\n",
        "fn before(a: Bag, b: Bag, c: Key) -> bool {\n let x = a[c]\n let y = b[c]\n if x == none { return false }\n if y == none { return true }\n return x < y }"
    )
);
bad!(
    typed_value_reads_by_a_var_name_bad,
    "typed.value",
    codes::BAD_OPERAND,
    concat!(
        module!(),
        "fn same(a: Bag, b: Bag, c: Key) -> bool {\n var k = c\n let x = a[k]\n k = c\n return x == b[k] }"
    )
);
// What is not a comparison of two values stays: `== none`, a map key, printing.
ok!(
    typed_value_several_types_none_test_ok,
    "typed.value",
    concat!(
        module!(),
        "fn has(b: Bag, c: Key) -> bool { return b[c] != none && b[c] == none }"
    )
);
bad!(
    typed_value_bad,
    "typed.value",
    codes::BAD_OPERAND,
    concat!(
        module!(),
        "fn v(a: Key.Value, b: Key.Value) -> Key.Value { return a + b }"
    )
);

// ---- [typed.value-write] a Key.Value may be written by an untyped name ----
ok!(
    typed_value_write_ok,
    "typed.value-write",
    concat!(module!(), "fn cp(m: inout Bag, v: Key.Value, c: Key) { m[c] = v }")
);
bad!(
    typed_value_write_bad,
    "typed.value-write",
    codes::MISMATCH,
    concat!(module!(), "fn cp(m: inout Bag, c: Key) { m[c] = 1.5 }")
);

// ---- [typed.value-list] Key.Value? is a type like any other ----
ok!(
    typed_value_list_ok,
    "typed.value-list",
    concat!(
        module!(),
        "fn l(vs: [Key.Value?]) -> int { return vs.count }\nfn g(m: [[Key.Value?]: int]) -> int { return m.count }"
    )
);
bad!(
    typed_value_list_bad,
    "typed.value-list",
    codes::MISMATCH,
    concat!(module!(), "fn l(vs: [Key.Value?]) -> [f64] { return vs }")
);

// ---- [typed.together] a name and its value that come out together keep their shared type ----
ok!(
    typed_together_ok,
    "typed.together",
    concat!(
        module!(),
        "fn t(made: [Key<T>: (Bag) -> T], out: inout Bag) { for (c, f) in made { out[c] = f(out) } }"
    )
);
bad!(
    typed_together_bad,
    "typed.together",
    codes::MISMATCH,
    concat!(
        module!(),
        "fn t(made: [Key<T>: (Bag) -> T], out: inout Bag, v: f64) { for (c, f) in made { out[c] = v } }"
    )
);

ok!(
    typed_together_bag_values_ok,
    "typed.together",
    concat!(
        module!(),
        "fn t(b: Bag) -> [Key.Value] {\n var out: [Key.Value] = []\n for (c, v) in b { out.push(v) }\n return out\n}"
    )
);
bad!(
    typed_together_bag_values_bad,
    "typed.together",
    codes::MISMATCH,
    concat!(
        module!(),
        "fn t(b: Bag) -> [f64] {\n var out: [f64] = []\n for (c, v) in b { out.push(v) }\n return out\n}"
    )
);

// ---- [typed.is-a-name] a typed name goes where a Key goes; not the other way ----
ok!(
    typed_is_a_name_ok,
    "typed.is-a-name",
    concat!(module!(), "fn l(c: Key<f64>) -> [Key] { return [c] }")
);
bad!(
    typed_is_a_name_bad,
    "typed.is-a-name",
    codes::MISMATCH,
    concat!(module!(), "fn l(c: Key) -> Key<f64> { return c }")
);

// ---- [typed.generic] a typed name may be passed to a generic function ----
ok!(
    typed_generic_ok,
    "typed.generic",
    concat!(
        module!(),
        "fn get<T>(m: [Key<T>: T], c: Key<T>) -> T? { return m[c] }\nfn uses(b: Bag, c: Key<f64>) -> f64? { return get(b, c) }"
    )
);
bad!(
    typed_generic_bad,
    "typed.generic",
    codes::MISMATCH,
    concat!(
        module!(),
        "fn get<T>(m: [Key<T>: T], c: Key<T>) -> T? { return m[c] }\nfn uses(b: Bag, c: Key<String>) -> f64? { return get(b, c) }"
    )
);

// ---- [typed.generic-alias] a function's <T> and the alias's per-entry <T> meet at the read ----
ok!(
    typed_generic_alias_ok,
    "typed.generic-alias",
    concat!(module!(), "fn put<T>(row: inout Bag, c: Key<T>, v: T) { row[c] = v }")
);
bad!(
    typed_generic_alias_bad,
    "typed.generic-alias",
    codes::MISMATCH,
    concat!(
        module!(),
        "fn put(row: inout Bag, c: Key<f64>, v: String) { row[c] = v }"
    )
);

// ---- [typed.shared] one name declared in several places, each time with one type ----
ok!(
    typed_shared_ok,
    "typed.shared",
    program!(".num(a, 1.5).calc(a, (bag) => 2.5)")
);
bad!(
    typed_shared_bad,
    "typed.shared",
    codes::NAME_DECLARED,
    program!(".num(a, 1.5).text(a, \"x\")")
);
bad!(
    typed_not_shared_bad,
    "typed.shared",
    codes::NAME_DECLARED,
    "name Col<T in f64>\nname Row\npub builder B { x: [Col<f64>: f64], y: [Col<f64>: f64] }\npub language B {}\npub let p = B().x(a, 1.0).y(a, 2.0)"
);

// ---- [settle.typed-binder] <X> is the per-entry binder unless it names a type in scope ----
ok!(
    typed_binder_ok,
    "settle.typed-binder",
    concat!(
        module!(),
        "fn f(c: Key<bool>, m: [Key<U>: U]) -> int { return m.count }"
    )
);
bad!(
    typed_binder_bad,
    "settle.typed-binder",
    codes::NAME_KIND,
    concat!(module!(), "fn f(c: Key<int>) -> int { return 1 }")
);

// ---- [settle.typed-values] .keys gives [Key]; .values reads <T> as Key.Value ----
ok!(
    typed_values_ok,
    "settle.typed-values",
    concat!(
        module!(),
        "fn k(b: Bag) -> [Key] { return b.keys }\nfn v(b: Bag) -> [Key.Value] { return b.values }"
    )
);
bad!(
    typed_values_bad,
    "settle.typed-values",
    codes::MISMATCH,
    concat!(module!(), "fn v(b: Bag) -> [f64] { return b.values }")
);

// ---- [settle.typed-literal] a literal result takes the core's default, which the kind must list ----
ok!(
    typed_literal_ok,
    "settle.typed-literal",
    program!(".calc(c, (bag) => 2.5)")
);
bad!(
    typed_literal_bad,
    "settle.typed-literal",
    codes::LITERAL_RANGE,
    program!(".calc(c, (bag) => 2)")
);

// A literal reaches a per-entry <T> only as a lambda's result in a typed map field.
ok!(
    typed_literal_case_field_ok,
    "settle.typed-literal",
    concat!(
        "name Key<T in f64, String, bool> shared\ntype Bag = [Key<T>: T]\n",
        "union Step { many(made: [Key<T>: (Bag) -> T]) }\npub builder B { step: [Step] }\npub language B {}\n",
        "pub let p = B().many([a: (bag) => 2.5, b: (bag) => true])"
    )
);
bad!(
    typed_literal_map_value_bad,
    "settle.typed-literal",
    codes::MISMATCH,
    concat!(module!(), "fn f(c: Key) -> Bag { return [c: 1.5] }"),
    "per-entry"
);
// A result that is not a bare literal is typed as it is: its type names the entry's.
ok!(
    typed_literal_computed_result_ok,
    "settle.typed-literal",
    program!(".calc(c, (bag) => 1.5 + 2.5)")
);
bad!(
    typed_literal_computed_result_unlisted_bad,
    "settle.typed-literal",
    codes::LITERAL_RANGE,
    program!(".calc(c, (bag) => int(1))")
);

// ---- [settle.value-sources] a Key.Value comes only from a read by an untyped name ----
ok!(
    value_sources_ok,
    "settle.value-sources",
    concat!(module!(), "fn f(b: Bag, c: Key) -> Key.Value? { return b[c] }")
);
bad!(
    value_sources_bad,
    "settle.value-sources",
    codes::MISMATCH,
    concat!(module!(), "fn f() -> Key.Value { return 1.5 }")
);

// ---- the worked example of MODULES.md, with its placeholders filled ----
const WORKED: &str = "name Key<T in f64, String, bool> shared\ntype Bag = [Key<T>: T]\nunion Step {\n  one(k: new Key<T>, make: (Bag) -> T),\n  many(made: [Key<T>: (Bag) -> T]),\n  keep((Bag) -> bool),\n}\npub builder B { step: [Step] }\nfn apply(p: B, bag: Bag) -> Bag? {\n  var out = bag\n  for s in p.step {\n    match s {\n      .one(k, make) => out[k] = make(out)\n      .many(made) => {\n        for (k, f) in made { out[k] = f(out) }\n      }\n      KEEP\n    }\n  }\n  return out\n}\nfn namesMade(s: Step) -> [Key] {\n  return match s {\n    .one(k) => [k]\n    .many(made) => made.keys\n    .keep => []\n  }\n}\n";

#[test]
fn the_worked_example_checks_with_a_braced_statement_arm() {
    common::accepts(&WORKED.replace("KEEP", ".keep(test) => { if !test(out) { return none } }"));
}

#[test]
fn a_statement_arm_that_is_a_bare_if_is_refused() {
    assert!(!bench_syntax::parse(&WORKED.replace("KEEP", ".keep(test) => if !test(out) { return none }")).ok());
}

// ---- [decide.value-write] a Value written by an untyped name checks; the type test is a trap at run time ----
ok!(
    value_write_ok,
    "decide.value-write",
    concat!(
        module!(),
        "fn cp(m: inout Bag, m2: Bag, c: Key) {\n  if m2[c] != none {\n    m[c] = m2[c]\n  }\n}"
    )
);
bad!(
    value_write_other_kind_bad,
    "decide.value-write",
    codes::MISMATCH,
    concat!(
        module!(),
        "name Other<T in f64, String>\ntype OBag = [Other<T>: T]\nfn cp(m: inout Bag, o: OBag, k: Other, c: Key) {\n  if o[k] != none {\n    m[c] = o[k]\n  }\n}"
    )
);

// ---- [case.type-var] a call of such a case fixes its <T> from the lambda's result ----
const CASE_VAR: &str = "name Key<T in f64, String, bool> shared\ntype Bag = [Key<T>: T]\nunion Step {\n  one(k: new Key<T>, make: (Bag) -> T),\n  many(made: [Key<T>: (Bag) -> T]),\n  keep((Bag) -> bool),\n}\npub builder B { step: [Step] }\npub language B {}\n";

fn case_var(tail: &str) -> String {
    format!("{CASE_VAR}pub let p = B(){tail}")
}

#[test]
fn a_type_var_case_call_with_a_computed_result_checks() {
    common::accepts(&case_var(".one(a, make: (b) => 1.5 + 2.5)"));
}
#[test]
fn a_type_var_case_call_with_a_literal_result_checks() {
    common::accepts(&case_var(
        ".one(a, make: (b) => 2.5).one(c, make: (b) => \"x\").one(d, make: (b) => true)",
    ));
}
#[test]
fn a_type_var_case_call_reading_an_earlier_name_checks() {
    common::accepts(&case_var(
        ".one(a, make: (b) => 1.5 + 0.0).one(c, make: (b) => 3.5).keep((b) => b[a] != none)",
    ));
}
#[test]
fn a_type_var_case_call_with_an_unlisted_result_is_refused() {
    common::refuses(&case_var(".one(a, make: (b) => int(1))"), codes::LITERAL_RANGE);
}
#[test]
fn a_type_var_case_name_declared_twice_is_refused() {
    common::refuses(
        &case_var(".one(a, make: (b) => \"x\").one(a, make: (b) => 1.5 + 2.5)"),
        codes::NAME_DECLARED,
    );
}

// ---- [typed.declaring-field] a bare name in a Program has its declaring field's type wherever it is used ----
macro_rules! reading {
    ($tail:literal) => {
        concat!(
            "name Col<T in f64, String> shared\ntype Row = [Col<T>: T]\n",
            "pub builder B { num: [Col<f64>: int], text: [Col<String>: int], keep: (Row) -> bool, calc: [Col<T>: (Row) -> T?] }\n",
            "pub language B {}\n",
            "pub let p = B()",
            $tail
        )
    };
}

// The read comes after the declaring step, or before it; either way `r[a]` is an `f64?`.
ok!(
    typed_name_read_after_declaration_ok,
    "typed.declaring-field",
    reading!(".num(a, 1).keep((r) => (r[a] ?? 0.0) > 1.0)")
);
ok!(
    typed_name_read_before_declaration_ok,
    "typed.declaring-field",
    reading!(".keep((r) => (r[a] ?? 0.0) > 1.0).num(a, 1)")
);
ok!(
    typed_name_read_text_ok,
    "typed.declaring-field",
    reading!(".keep((r) => (r[s] ?? \"\") == \"x\").text(s, 1)")
);
bad!(
    typed_name_read_before_declaration_bad,
    "typed.declaring-field",
    codes::MISMATCH,
    reading!(".keep((r) => (r[a] ?? \"\") == \"x\").num(a, 1)"),
    "f64"
);
bad!(
    typed_name_read_after_declaration_bad,
    "typed.declaring-field",
    codes::MISMATCH,
    reading!(".text(s, 1).keep((r) => (r[s] ?? 0.0) > 1.0)"),
    "String"
);
// A name a lambda's result declares is known after its step, by the lambda's own type.
ok!(
    typed_name_read_by_result_ok,
    "typed.declaring-field",
    reading!(".calc(c, (r) => 2.5).keep((r) => (r[c] ?? 0.0) > 1.0)")
);

// A `.keys` of a typed-name field gives typed names.
ok!(
    typed_declaring_keys_ok,
    "typed.declaring-field",
    "name Col<T in f64, String> shared\nrecord Row { nums: [Col<f64>: f64] }\npub builder B { num: [Col<f64>: int], text: [Col<String>: int] }\npub language B {}\nfn f(p: B, r: inout Row) { for c in p.num.keys { r.nums[c] = 1.5 } }"
);
bad!(
    typed_declaring_keys_bad,
    "typed.declaring-field",
    codes::MISMATCH,
    "name Col<T in f64, String> shared\nrecord Row { nums: [Col<f64>: f64] }\npub builder B { num: [Col<f64>: int], text: [Col<String>: int] }\npub language B {}\nfn f(p: B, r: inout Row) { for c in p.text.keys { r.nums[c] = 1.5 } }"
);

// A name a lambda's result declares has its type before its step too (session 52): the pre-pass
// takes the type from the lambda, when the lambda checks on what is known by then.
macro_rules! by_result {
    ($tail:literal) => {
        concat!(
            "name Col<T in f64, String> shared\ntype Row = [Col<T>: T]\n",
            "union Step { derive(c: new Col<T>, make: (Row) -> T?), filter((Row) -> bool), many(made: [Col<T>: (Row) -> T?]) }\n",
            "pub builder B { step: [Step], calc: [Col<T>: (Row) -> T?], keep: (Row) -> bool = (r) => true }\n",
            "pub language B {}\n",
            "pub let p = B()",
            $tail
        )
    };
}
ok!(
    typed_by_result_case_before_ok,
    "typed.declaring-field",
    by_result!(".filter((r) => (r[c] ?? 0.0) > 1.0).derive(c, make: (r) => 2.5)")
);
ok!(
    typed_by_result_case_text_before_ok,
    "typed.declaring-field",
    by_result!(".filter((r) => (r[s] ?? \"\") == \"x\").derive(s, make: (r) => \"x\")")
);
ok!(
    typed_by_result_map_before_ok,
    "typed.declaring-field",
    by_result!(".filter((r) => (r[c] ?? 0.0) > 1.0).many([c: (r) => 2.5, d: (r) => \"x\"])")
);
ok!(
    typed_by_result_field_before_ok,
    "typed.declaring-field",
    by_result!(".keep((r) => (r[c] ?? 0.0) > 1.0).calc(c, (r) => 2.5)")
);
ok!(
    typed_by_result_chain_of_results_ok,
    "typed.declaring-field",
    by_result!(
        ".filter((r) => (r[d] ?? 0.0) > 1.0).derive(c, make: (r) => 2.5).derive(d, make: (r) => (r[c] ?? 0.0) + 1.0)"
    )
);
// The type is the lambda's, so a read of the other type is still refused, before the step as after it.
bad!(
    typed_by_result_case_before_bad,
    "typed.declaring-field",
    codes::MISMATCH,
    by_result!(".filter((r) => (r[c] ?? \"\") == \"x\").derive(c, make: (r) => 2.5)"),
    "f64"
);
bad!(
    typed_by_result_case_after_bad,
    "typed.declaring-field",
    codes::MISMATCH,
    by_result!(".derive(c, make: (r) => 2.5).filter((r) => (r[c] ?? \"\") == \"x\")"),
    "f64"
);
