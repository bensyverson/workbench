//! Values to and from JSON by type: how a host passes arguments in and reads a result out.

use crate::common;

use bench_eval::json::{json_to_val, val_to_json};
use bench_eval::{Budget, Outcome, Program};
use wb_base::{canonical, parse};

/// Runs `main(<args>)` of `src` where `args` is JSON text, and gives the result as canonical JSON.
fn through(src: &str, args: &str) -> Result<String, String> {
    let c = common::checked(src);
    let mut p = Program::new(&c, Budget::default()).map_err(|e| format!("{e:?}"))?;
    let bench_eval::Signature { params, ret, .. } = p.signature("main").expect("main");
    let json = parse(args).map_err(|e| format!("{e:?}"))?;
    let items = json.as_array().expect("an array of arguments");
    let mut vals = Vec::new();
    for (item, (_, ty)) in items.iter().zip(&params) {
        vals.push(json_to_val(&c, *ty, item)?);
    }
    match p.call("main", vals).map_err(|e| format!("{e:?}"))? {
        Outcome::Value(v) => val_to_json(&c, ret, &v).map(|j| canonical(&j)),
        Outcome::Failed(_) => Err("failed".into()),
    }
}

#[test]
fn numbers_strings_bools_and_chars() {
    let src = "fn main(a: int, b: f64, c: String, d: bool, e: Char) -> (int, f64, String, bool, Char) { return (a, b, c, d, e) }";
    assert_eq!(
        through(src, r#"[1, 2.5, "x", true, "z"]"#).unwrap(),
        r#"[1,2.5,"x",true,"z"]"#
    );
}

#[test]
fn an_f32_result_prints_as_its_shortest_decimal() {
    let src = "fn main(a: f32) -> f32 { return a + 0.2 }";
    assert_eq!(through(src, "[0.1]").unwrap(), "0.3");
}

#[test]
fn lists_tuples_sets_and_bytes_are_arrays() {
    let src = "fn main(a: [int], b: (int, String), c: Set<int>, d: Bytes) -> ([int], (int, String), Set<int>, Bytes) { return (a, b, c, d) }";
    assert_eq!(
        through(src, r#"[[1, 2], [3, "x"], [4, 5], [6, 7]]"#).unwrap(),
        r#"[[1,2],[3,"x"],[4,5],[6,7]]"#
    );
}

#[test]
fn every_map_is_a_list_of_pairs_in_insertion_order() {
    let src = "fn main(a: [String: int], b: [int: String]) -> ([String: int], [int: String]) { return (a, b) }";
    assert_eq!(
        through(src, r#"[[["b", 2], ["a", 1]], [[2, "y"], [1, "x"]]]"#).unwrap(),
        r#"[[["b",2],["a",1]],[[2,"y"],[1,"x"]]]"#
    );
}

#[test]
fn optionals_are_null_or_the_value() {
    let src = "fn main(a: int?, b: int?) -> (int?, int?) { return (a, b) }";
    assert_eq!(through(src, "[null, 3]").unwrap(), "[null,3]");
}

#[test]
fn records_enums_and_unions() {
    let src = "record P { x: int, y: int = 7 }\nenum C { red, green }\nunion U { a(n: int), b }\nfn main(p: P, c: C, u: U, v: U) -> (P, C, U, U) { return (p, c, u, v) }";
    let args = r#"[{"x": 1}, "green", {"a": {"n": 4}}, "b"]"#;
    assert_eq!(
        through(src, args).unwrap(),
        r#"[{"x":1,"y":7},"green",{"a":{"n":4}},"b"]"#
    );
}

#[test]
fn vectors_are_arrays_of_numbers() {
    let src = "fn main(a: vec3) -> vec3 { return a * 2.0 }";
    assert_eq!(through(src, "[[1, 2, 3]]").unwrap(), "[2,4,6]");
}

#[test]
fn f32_vectors_are_arrays_of_f32_numbers() {
    let _rule = "decide.vectors-f32";
    let src = "fn main(a: vec3f) -> vec3f { return a * 2.0 }";
    assert_eq!(through(src, "[[0.1, 2, 3]]").unwrap(), "[0.2,4,6]");
}

#[test]
fn a_wrong_shape_is_refused_with_a_message() {
    let c = common::checked("fn main(a: int) -> int { return a }");
    let p = Program::new(&c, Budget::default()).unwrap();
    let bench_eval::Signature { params, .. } = p.signature("main").unwrap();
    let bad = parse(r#""x""#).unwrap();
    let err = json_to_val(&c, params[0].1, &bad).unwrap_err();
    assert!(err.contains("int"), "{err}");
    let big = parse("3000000000").unwrap();
    assert!(json_to_val(&c, params[0].1, &big).is_err());
    let frac = parse("1.5").unwrap();
    assert!(json_to_val(&c, params[0].1, &frac).is_err());
}

#[test]
fn a_record_missing_a_field_without_a_default_is_refused() {
    let c = common::checked("record P { x: int, y: int }\nfn main(p: P) -> int { return p.x }");
    let p = Program::new(&c, Budget::default()).unwrap();
    let bench_eval::Signature { params, .. } = p.signature("main").unwrap();
    let json = parse(r#"{"x": 1}"#).unwrap();
    let err = json_to_val(&c, params[0].1, &json).unwrap_err();
    assert!(err.contains("y"), "{err}");
}

// A builder value passed as JSON has no Program behind it: the record JSON reads for a builder
// type carries the same hidden parts a run-time chain without a Program carries (the empty name,
// the site that names none), so `.name` reads like it does on a chain instead of indexing past
// the record's fields (leaf MOnZjl: it panicked, "index out of bounds").

#[test]
fn a_json_builder_record_reads_its_name_as_empty() {
    let src = "pub builder Pt { x: f64 }\nfn main(p: Pt) -> String { return p.name }";
    assert_eq!(through(src, r#"[{"x": 1.0}]"#).unwrap(), r#""""#);
}

#[test]
fn a_json_builder_record_reads_its_fields_and_a_chain_keeps_its_name() {
    let src = "pub builder Pt { x: f64, tag: String = \"t\" }\npub let origin = Pt().x(1.0)\nfn main(p: Pt) -> (f64, String, String) { return (p.x, p.tag, origin.name) }";
    assert_eq!(through(src, r#"[{"x": 2.5}]"#).unwrap(), r#"[2.5,"t","origin"]"#);
}

#[test]
fn a_json_builder_record_fills_nested_builder_values_too() {
    let src = "pub builder Inner { v: f64 }\npub builder Outer { inner: Inner, items: [Inner] }\nfn main(o: Outer) -> (String, String, int) { return (o.inner.name, o.name, o.items.count) }";
    assert_eq!(
        through(src, r#"[{"inner": {"v": 1.0}, "items": []}]"#).unwrap(),
        r#"["","",0]"#
    );
}

#[test]
fn a_json_builder_record_may_leave_out_what_is_optional_or_defaulted() {
    let src = "pub builder Q { a: f64, b: f64?, c: String = \"d\" }\nfn main(q: Q) -> (f64?, String, String) { return (q.b, q.c, q.name) }";
    assert_eq!(through(src, r#"[{"a": 1.0}]"#).unwrap(), r#"[null,"d",""]"#);
}

#[test]
fn a_json_builder_record_still_refuses_a_missing_or_unknown_field() {
    let src = "pub builder Pt { x: f64, y: f64 }\nfn main(p: Pt) -> String { return p.name }";
    assert!(through(src, "[{}]").is_err());
    assert!(through(src, r#"[{"x": 1.0, "y": 2.0, "z": 3.0}]"#).is_err());
}
