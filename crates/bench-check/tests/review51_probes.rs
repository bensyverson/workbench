//! rev51-mod: probes of commits 9d38aa32 and 675c8de9. Each asserts what MODULES.md says.

mod common;

use bench_check::*;

macro_rules! module {
    () => {
        concat!(
            "name Op\n",
            "pub builder B { title: String, note: String?, gain: f64 = 0.5, op: [new Op] }\n",
            "pub language B {}\n"
        )
    };
}

// A074 reads "the builder a step function takes first": a second, finished B is no partial builder.
#[test]
#[ignore = "red probe: f8VexL"]
fn red_probe_partial_other_builder_param() {
    common::accepts(concat!(
        module!(),
        "fn like(p: B, other: B) -> B { return p.with(gain: f64(other.title.chars.count)) }\n",
        "pub let base = B().title(\"t\")\n",
        "pub let p = B().title(\"t\").like(base)"
    ));
}

// A function that takes and returns a B but is never called in a chain is no step; it is
// called in a hook on a finished value.
#[test]
#[ignore = "red probe: f8VexL"]
fn red_probe_partial_plain_fn_on_finished_value() {
    common::accepts(concat!(
        module!(),
        "fn shout(p: B) -> B { return p.with(gain: f64(p.title.chars.count)) }\n",
        "pub let p = B().title(\"t\")\n",
        "pub fn again(q: B) -> B { return shout(q) }"
    ));
}

#[test]
fn partial_optional_and_default_ok() {
    common::accepts(concat!(
        module!(),
        "fn peek(p: B) -> B { if p.note != none {\n return p.with(gain: 1.0)\n }\n return p.with(gain: p.gain) }\n",
        "pub let p = B().title(\"t\").peek()"
    ));
}

// The checker goes by type, so an alias is seen as well.
#[test]
fn partial_alias_seen() {
    common::refuses(
        concat!(
            module!(),
            "fn peek(p: B) -> B { let q = p\n return p.with(gain: f64(q.title.chars.count)) }\n",
            "pub let p = B().peek().title(\"t\")"
        ),
        codes::PARTIAL_BUILDER,
    );
}

// A nested closure and `with` args are seen.
#[test]
fn partial_closure_seen() {
    common::refuses(
        concat!(
            module!(),
            "fn peek(p: B) -> B { let f = () => p.title\n return p.with(gain: f64(f().chars.count)) }\n",
            "pub let p = B().peek().title(\"t\")"
        ),
        codes::PARTIAL_BUILDER,
    );
}

macro_rules! typed {
    ($fns:expr) => {
        concat!(
            "name Col<T in f64, String>\n",
            "record Row { nums: [Col<f64>: f64] }\n",
            "pub builder T { num: [Col<f64>: int], list: [new Col<f64>], text: [Col<String>: int] }\n",
            "pub language T {}\n",
            $fns
        )
    };
}

// [typed.is-a-name]: typed names read from builder fields go where untyped names go.
#[test]
fn typed_read_into_untyped_list_and_fn() {
    common::accepts(typed!(
        "fn plain(c: Col) -> String { return String(c) }\nfn f(p: T) -> [Col] {\n var l: [Col] = []\n for c in p.list {\n l.push(c)\n let s = plain(c)\n }\n for (c, n) in p.num {\n l.push(c)\n }\n for c in p.num.keys {\n l.push(c)\n }\n return l\n}"
    ));
}

#[test]
fn typed_compare_with_untyped() {
    common::accepts(typed!(
        "fn f(p: T, d: Col) -> bool {\n for c in p.list {\n if c == d {\n return true\n }\n }\n return false\n}"
    ));
}

#[test]
fn typed_wrong_type_refused() {
    common::refuses(
        typed!(
            "fn g(c: Col<String>) -> int { return 1 }\nfn f(p: T) -> int {\n for c in p.list {\n return g(c)\n }\n return 0\n}"
        ),
        codes::MISMATCH,
    );
}

#[test]
#[ignore = "red probe: f8VexL"]
fn red_probe_typed_list_field_as_list_of_names() {
    common::accepts(typed!("fn f(p: T) -> [Col] { return p.list }"));
}

#[test]
fn typed_list_elem_text() {
    common::accepts(typed!(
        "fn f(p: T) -> String {\n var s = \"\"\n for c in p.list {\n s = \"{s}{c}\"\n }\n return s\n}"
    ));
}

#[test]
#[ignore = "red probe: f8VexL"]
fn red_probe_typed_map_to_untyped_map_param() {
    common::accepts(typed!(
        "fn n(m: [Col: int]) -> int { return m.count }\nfn f(p: T) -> int { return n(p.num) }"
    ));
}

#[test]
fn typed_index_untyped_key_refused() {
    common::refuses(
        typed!("fn f(p: T, c: Col) -> int? { return p.num[c] }"),
        codes::MISMATCH,
    );
}

// Consistency: a `[Col<f64>]` from a local also does not go to `[Col]`, so the whole-list refusal
// is the language's rule, but before 675c8de9 a builder's `[new Col<f64>]` field read as `[Col]`.
#[test]
fn typed_local_list_to_untyped_list_refused() {
    common::refuses(typed!("fn f(l: [Col<f64>]) -> [Col] { return l }"), codes::MISMATCH);
}

#[test]
fn typed_untyped_name_list_field_untyped() {
    common::accepts(concat!(
        "name Col\n",
        "pub builder T { list: [new Col] }\n",
        "pub language T {}\n",
        "fn f(p: T) -> [Col] { return p.list }"
    ));
}

const LAM: &str = concat!(
    "pub builder L { f: ((f64) -> f64)?, g: ((f64) -> f64)?, h: (f64) -> f64 = (x) => x }\n",
    "pub language L {}\n",
);

#[test]
fn lambda_optional_call_after_test_ok() {
    common::accepts(&format!(
        "{LAM}fn a(p: L) -> f64 {{\n if p.f != none {{\n return p.f(1.0)\n }}\n return p.h(2.0)\n}}"
    ));
}

#[test]
fn lambda_optional_call_after_other_field_test_refused() {
    common::refuses(
        &format!("{LAM}fn a(p: L) -> f64 {{\n if p.g != none {{\n return p.f(1.0)\n }}\n return 0.0\n}}"),
        codes::NOT_NARROWED,
    );
}

#[test]
fn lambda_optional_call_where_known_none_refused() {
    common::refuses(
        &format!("{LAM}fn a(p: L) -> f64 {{\n if p.f != none {{\n return 1.0\n }}\n return p.f(1.0)\n}}"),
        codes::NOT_NARROWED,
    );
}

#[test]
fn lambda_optional_call_other_value_refused() {
    common::refuses(
        &format!("{LAM}fn a(p: L, q: L) -> f64 {{\n if p.f != none {{\n return q.f(1.0)\n }}\n return 0.0\n}}"),
        codes::NOT_NARROWED,
    );
}

const BAG: &str = concat!(
    "name Col<T in f64, String> shared\n",
    "type Bag = [Col<T>: T]\n",
    "fn same<T>(a: T, b: T) -> T { return a }\n",
);

// A per-entry value of an untyped name is no String: it may be an f64.
#[test]
fn entry_second_arg_string_refused() {
    let c = common::run(&format!(
        "{BAG}fn f(row: Bag, c: Col) -> String {{\n if row[c] != none {{\n return same(\"x\", row[c])\n }}\n return \"\"\n}}"
    ));
    assert!(!c.ok(), "Col.Value passed as a String (string first)");
}

#[test]
fn entry_first_then_string_refused() {
    let c = common::run(&format!(
        "{BAG}fn f(row: Bag, c: Col) -> String {{\n if row[c] != none {{\n return same(row[c], \"x\")\n }}\n return \"\"\n}}"
    ));
    assert!(!c.ok(), "Col.Value passed as a String (entry first): accepted");
}

#[test]
fn entry_alone_binds_to_entry() {
    let c = common::run(&format!(
        "{BAG}fn f(row: Bag, c: Col) -> String {{\n if row[c] != none {{\n return same(row[c], row[c])\n }}\n return \"\"\n}}"
    ));
    assert!(!c.ok(), "Col.Value returned as String: accepted");
}

macro_rules! nu {
    ($chain:expr) => {
        concat!(
            "name A\nname B\nunion From { a(x: A), b(y: B) }\n",
            "union Step { mk(n: new A, from: From), mkb(n: new B) }\n",
            "pub builder T { step: [Step] }\nrecord St { x: int = 0 }\n",
            "pub language T { fn init(p: T) -> St { return St() } }\n",
            "pub let p = T()",
            $chain
        )
    };
}

// [settle.name-union-shape]: the case form is refused for a case's labeled name-union field too.
#[test]
fn name_union_field_case_form_refused() {
    let c = common::run(nu!(".mk(a1, from: .a(a1)).mkb(b1)"));
    assert!(!c.ok(), "the case form `.a(a1)` was accepted for a name-union field");
}

// A spelling that is a name of two kinds is ambiguous.
#[test]
fn name_union_field_ambiguous_refused() {
    common::refuses(nu!(".mk(a1, from: z).mk(z, from: a1).mkb(z)"), codes::NAME_AMBIGUOUS);
}

// A bare name that is also a top-level function or constant in scope is not a name here.
#[test]
fn name_union_field_scope_name_shadows() {
    let c = common::run(nu!(".mk(a1, from: a1).mkb(b1)\nfn a1() -> int { return 1 }"));
    // Recorded behavior: a same-named top-level function makes the bare name refused (A007) in a
    // case's name-union field, where the list-step form takes the bare name regardless.
    assert!(!c.ok());
}

// A string literal or other non-name expression for the field is refused.
#[test]
fn name_union_field_string_refused() {
    let c = common::run(nu!(".mk(a1, from: \"a1\")"));
    assert!(!c.ok());
}

// Outside a chain (a plain record construction) the bare name is not a name.
#[test]
fn name_union_field_outside_chain_refused() {
    let c = common::run(concat!(
        "name A\nname B\nunion From { a(x: A), b(y: B) }\n",
        "record R { f: From }\n",
        "fn g() -> R { return R(f: q) }"
    ));
    assert!(!c.ok());
}
