//! Probes from the independent review of commit 4e47687d (rev50-mod). Each is red on that commit
//! and names the rule it holds. A probe passes when the checker does what MODULES.md says.

use crate::common;

use bench_check::*;
use common::*;

/// Two kinds of name and a builder that declares one of them, as modules_programs.rs does.
const COL: &str = "name Col\npub builder Tab { a: [Col: int] }\npub language Tab {}\n";

/// A typed kind with the per-entry alias and a builder whose lambdas make the entries.
const KEY: &str = "name Key<T in f64, String> shared\ntype Bag = [Key<T>: T]\npub builder B { calc: [Key<T>: (Bag) -> T] }\npub language B {}\n";

// ---- [settle.name-where]: "a function ... cannot write a Program's name" and "a chain held in a
// `let` that is not a Program may declare no names". Today a chain in a function declares names
// freely, and so does a top-level `let` of a builder that is no language's root.

#[test]
fn name_where_a_function_may_not_declare_names() {
    let c = run(&format!("{COL}fn mk() -> Tab {{ return Tab().a(x, 1) }}"));
    assert!(!c.ok(), "a chain in a function declared the name `x`: accepted");
}

#[test]
fn name_where_a_let_of_a_non_root_builder_may_not_declare_names() {
    let c = run("name Col\nbuilder Sub { a: [Col: int] }\npub let s = Sub().a(x, 1)");
    assert!(
        !c.ok(),
        "a chain of a non-root builder in a `let` declared `x`: accepted"
    );
}

// ---- [decide.plain-read]: plain only when the field is the ONLY field, case field or `new`
// parameter that declares the kind. A union-list case that declares the kind makes the read `<T>?`,
// but `plain_name_read` counts only builder fields (names.rs, `declaring`).

#[test]
fn plain_read_is_optional_when_a_case_also_declares_the_kind() {
    refuses(
        "name Col\nunion Step { derive(c: new Col, f: (f64) -> f64) }\npub builder Tab { col: [Col: int], step: [Step] }\npub language Tab {}\nfn rev(p: Tab, c: Col) -> int { return p.col[c] }",
        codes::NOT_NARROWED,
    );
}

// ---- [typed.declaring-field]: "each name's type is its own lambda's result type". Only a number
// literal result is accepted today (entry_literal); any other result is refused "Expected `T`".

#[test]
fn typed_declaring_a_computed_lambda_result_is_the_names_type() {
    accepts(&format!("{KEY}pub let p = B().calc(a, (bag) => f64(1))"));
}

#[test]
fn typed_declaring_a_string_result_is_the_names_type() {
    accepts(&format!("{KEY}pub let p = B().calc(a, (bag) => \"s\")"));
}

// ---- [typed.shared]: "A second declaration with another type is refused." A name declared by a
// `[<Name><T>: lambda]` field has its type recorded as unknown (chain.rs `declare_name` gets
// `known: None`), so the comparison with a later or earlier declaration is skipped.

#[test]
fn typed_shared_a_lambda_declared_name_keeps_its_type() {
    refuses(
        &format!(
            "{KEY}pub builder C {{ calc: [Key<T>: (Bag) -> T], text: [Key<String>: String] }}\npub let q = C().calc(a, (bag) => 1.5).text(a, \"x\")"
        ),
        codes::NAME_DECLARED,
    );
}

// ---- [name.place] / [typed.is-a-name]: a bare identifier in a place typed `<Name><f64>` is a name
// of that kind. `name_place` only recognizes a place typed `NameKind`, so a field typed `K<f64>`
// (as opposed to `[K<f64>]` or `K`) says "`a` is not defined here".

#[test]
fn name_place_a_field_typed_with_a_typed_name_takes_a_bare_name() {
    accepts(
        "name K<T in f64, String>\npub builder B { n: [K<f64>: f64], by: K<f64> }\npub language B {}\npub let p = B().n(a, 1.0).by(a)",
    );
}

// ---- [name.text]: a name prints as its identifier and `String(<n>)` gives it. A typed name is a
// name of its kind (`[typed.is-a-name]`), but `"{c}"` and `String(c)` are refused for `K<f64>`.

#[test]
fn name_text_of_a_typed_name() {
    accepts("name K<T in f64, String>\nfn f(c: K<f64>) -> String { return \"{c}\" + String(c) }");
}

// ---- [typed.is-a-name]: "A typed name ... goes wherever a `<Name>` is expected". `==` of a typed
// name with an untyped one (a loop's `<c>: <Name>` against a `<Name><f64>`) is refused today.
// Lower confidence: the spec does not name `==` among the places.

#[test]
fn typed_is_a_name_compares_with_an_untyped_name() {
    accepts("name K<T in f64, String>\nfn f(c: K<f64>, d: K) -> bool { return c == d }");
}

// ---- [pkg.clash]: "any declaration is qualified by its package's name, `<package>.<X>`", builders
// included. A qualified type works (`a.Tab`), a qualified chain start does not (A010).

#[test]
fn pkg_clash_a_qualified_builder_starts_a_chain() {
    let m = MemorySources::new().with_package_files(
        "a",
        &[(
            "a.bench",
            "bench 1\nexport name Col\nexport builder Tab { a: [Col: int] }\npub language Tab {}\n",
        )],
    );
    let c = check(
        "main.bench",
        "bench 1\nuse \"a\"\npub let p: a.Tab = a.Tab().a(x, 1)\n",
        &m,
    );
    assert!(c.ok(), "a qualified chain start was refused:\n{}", describe(&c));
}

// ---- [typed.kind]: `<Name><X>` on a kind that carries no type is a real refusal, not "a stage 2
// construct not built yet" (A059, the pending-syntax code), which tells the writer to wait.

#[test]
fn typed_kind_a_type_argument_on_an_untyped_kind_is_not_pending() {
    let c = run("name Col\nfn f(v: Col<f64>) -> int { return 1 }");
    assert!(!c.ok());
    assert!(
        !c.codes().contains(&codes::MODULE_SYNTAX_PENDING),
        "refused with the pending-syntax code {:?}:\n{}",
        c.codes(),
        describe(&c)
    );
}

// ---- [typed.value]: `<Name>.Value` is the value of a kind that carries types. An untyped
// `name Col` has none, but `Col.Value` resolves silently (typeres.rs `resolve_named`).

#[test]
fn typed_value_of_an_untyped_kind_is_refused() {
    let c = run("name Col\nfn f(v: Col.Value) -> int { return 1 }");
    assert!(!c.ok(), "`Col.Value` of an untyped kind was accepted");
}

// ---- [typed.generic]: "Inside it, `<T>` is one of the kind's listed types, so a `<T>` from it may
// also use `<` when every listed type orders." Refused today with A025.

#[test]
fn typed_generic_t_orders_when_every_listed_type_orders() {
    accepts(
        "name K<T in f64, String> shared\nfn lt<T>(a: [K<T>: T], c: K<T>, d: K<T>) -> bool { if a[c] != none && a[d] != none { return a[c] < a[d] }\n return false }",
    );
}

// ---- [typed.per-entry] / [settle.typed-values]: a type that holds `<T>` is "complete as written".
// `.values` reads T as `<Name>.Value` ("a list of `(<P>) -> <Name>.Value`"): P is `Bag`, whose own
// `<T>` is its own. `subst_entry` replaces the `Entry` inside the parameter's alias too, so the
// function cannot be called with the `Bag` it was declared to take.

#[test]
fn typed_values_of_lambdas_keep_their_parameter_type() {
    accepts(&format!(
        "{KEY}fn run(p: B, bag: Bag) -> int {{ for f in p.calc.values {{ let v = f(bag) }}\n return 1 }}"
    ));
}

#[test]
fn typed_read_of_a_lambda_by_a_typed_name_keeps_its_parameter_type() {
    // Not `shared`, so the read is plain (`[decide.plain-read]`) and the lambda is called at once.
    accepts(
        "name K<T in f64, String>\ntype Bag = [K<T>: T]\npub builder B { c: [K<T>: (Bag) -> T] }\npub language B {}\nfn run(p: B, c: K<f64>, bag: Bag) -> f64 { return p.c[c](bag) }",
    );
}

// ---- [case.one-field-binder]: binds the field "under any name": `.<case>(<local>)`. A label that
// is not the field's (`.add(zz: q)`) is a pattern by field name (`[rec.pattern-binding]`) with no
// such field, and must be refused as it is for a case of two fields. Lower confidence.

#[test]
fn case_one_field_binder_a_wrong_label_is_refused() {
    refuses(
        "union Step { add(by: int), pair(a: int, b: int) }\nfn f(s: Step) -> int { return match s { .add(zz: q) => q\n .pair(a, b) => a } }",
        codes::BAD_PATTERN,
    );
}

// ---- [typed.value]: copies into another such map once the read is known to be there. (Ruled
// 2026-12-05: the checker was right; the spec example was corrected to test the read first.)

#[test]
fn typed_value_copies_a_read_into_another_map() {
    accepts(
        "name K<T in f64, String> shared\ntype Bag = [K<T>: T]\nfn cp(a: Bag, b: inout Bag, c: K) { if a[c] != none { b[c] = a[c] } }",
    );
}

// ---- [fn.lambda] (overlaps the known [decide.function-holders] gap, but at the type): a map of
// lambdas keyed by a name is exempt from "a function cannot be stored in a map" everywhere, not
// only as a builder field, so a record or a `var` may hold one.

#[test]
fn a_map_of_lambdas_keyed_by_a_name_is_not_storable_in_a_record() {
    let c = run("name Col\nrecord R { m: [Col: (f64) -> f64] }");
    assert!(!c.ok(), "a record holds a map of lambdas");
}
