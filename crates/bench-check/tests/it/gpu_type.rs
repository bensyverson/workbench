//! The `gpu (<P>) -> <R>` function type: a type of its own that a plain function value can flow
//! into (the check of what it holds is the IR's, `bench_ir::gpu_slots`) and that goes where a plain
//! function is wanted. These tests do not name the rule `decide.gpu`, which stays PENDING in
//! `coverage_modules.rs` until the subset text is final.

use crate::common::*;
use bench_check::*;

/// A builder with a `gpu` field, a union case with one and a function taking one.
const MODULE: &str = "pub builder Shader { pixel: (gpu (vec2f) -> vec4f)?, nodes: [Node] }\n\
pub language Shader {}\n\
union Node { surface(shade: gpu (vec2f) -> vec4f), empty }\n\
fn run(f: gpu (vec2f) -> vec4f) -> vec4f { return f(vec2f(0.0, 0.0)) }\n\
fn plain(f: (vec2f) -> vec4f) -> vec4f { return f(vec2f(0.0, 0.0)) }\n\
fn shade(uv: vec2f) -> vec4f { return vec4f(uv.x, uv.y, 0.0, 1.0) }\n";

fn with(tail: &str) -> String {
    format!("{MODULE}{tail}")
}

fn sites(c: &Checked) -> Vec<(String, String)> {
    let f = &c.files[0];
    f.gpu_sites
        .iter()
        .map(|s| {
            let sp = f.parsed.ast[s.expr].span;
            (
                f.parsed.file.decls[s.decl.index as usize].head().name.clone(),
                f.text[sp.start..sp.end].to_string(),
            )
        })
        .collect()
}

#[test]
fn a_lambda_in_a_builder_field_is_a_site() {
    let c = accepts(&with("pub let p = Shader().pixel((uv) => vec4f(uv.x, uv.y, 0.0, 1.0))"));
    assert_eq!(
        sites(&c),
        [("p".to_string(), "(uv) => vec4f(uv.x, uv.y, 0.0, 1.0)".to_string())]
    );
}

#[test]
fn a_lambda_in_a_union_case_field_is_a_site() {
    let c = accepts(&with(
        "pub let s = Shader().surface((uv) => vec4f(uv.x, uv.y, 0.0, 1.0))",
    ));
    assert_eq!(sites(&c).len(), 1, "{:?}", sites(&c));
}

#[test]
fn a_function_name_and_a_lambda_passed_to_a_gpu_parameter_are_sites() {
    let c = accepts(&with(
        "fn a() -> vec4f { return run(shade) }\nfn b() -> vec4f { return run((uv) => vec4f(uv.x, 0.0, 0.0, 1.0)) }",
    ));
    let s = sites(&c);
    assert_eq!(s.len(), 2, "{s:?}");
    assert_eq!(s[0], ("a".to_string(), "shade".to_string()));
}

#[test]
fn a_gpu_function_goes_where_a_plain_one_is_wanted_and_is_no_new_site() {
    let c = accepts(&with(
        "fn a(g: gpu (vec2f) -> vec4f) -> vec4f { return plain(g) }\nfn b(g: gpu (vec2f) -> vec4f) -> vec4f { return run(g) }",
    ));
    assert!(sites(&c).is_empty(), "{:?}", sites(&c));
}

#[test]
fn a_plain_function_place_takes_a_lambda_with_no_site() {
    let c = accepts(&with(
        "fn a() -> vec4f { return plain((uv) => vec4f(uv.x, 0.0, 0.0, 1.0)) }",
    ));
    assert!(sites(&c).is_empty());
}

#[test]
fn a_gpu_place_still_wants_its_own_parameter_and_result_types() {
    refuses(
        &with("fn a() -> vec4f { return run((uv: vec3f) => vec4f(0.0, 0.0, 0.0, 1.0)) }"),
        codes::MISMATCH,
    );
    refuses(&with("fn a() -> vec4f { return run((uv) => 1.5) }"), codes::MISMATCH);
}

#[test]
fn a_gpu_function_type_prints_with_its_word() {
    let c = refuses(&with("fn a() -> vec4f { return run(3) }"), codes::MISMATCH);
    let shown = c
        .diagnostics
        .iter()
        .map(|d| d.diagnostic.message.clone())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(shown.contains("gpu (vec2f) -> vec4f"), "{shown}");
}
