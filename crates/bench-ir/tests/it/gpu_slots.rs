//! The `gpu` slot check: a function value in a `gpu (<P>) -> <R>` place is held to the GPU's
//! subset from its summed needs. Each refusal has its code, the span of its cause and the chain of
//! functions it came through; the same function written the allowed way passes.

use crate::run_common::*;
use bench_ir::{Need, ProfileFinding, check_gpu_slots};

/// A builder with a `gpu` field, a function taking a `gpu` function, and a top-level param.
const MODULE: &str = "pub builder Shader { pixel: gpu (vec2f) -> vec4f }\n\
pub language Shader {}\n\
let gain = param(0.5, in: 0.0...1.0)\n\
fn run(f: gpu (vec2f) -> vec4f) -> vec4f { return f(vec2f(0.0, 0.0)) }\n\
fn grey(v: f32) -> vec4f { return vec4f(v, v, v, 1.0) }\n";

fn findings(tail: &str) -> (Vec<ProfileFinding>, String) {
    let c = checked(&format!("{MODULE}{tail}"));
    let text = c.files[0].text.clone();
    (check_gpu_slots(&c), text)
}

fn clean(tail: &str) {
    let (f, _) = findings(tail);
    assert!(f.is_empty(), "{tail}\n{f:#?}");
}

/// The one finding of `tail`: its code, the source text of its cause and its via chain.
fn one(tail: &str) -> (&'static str, String, Vec<String>) {
    let (f, text) = findings(tail);
    assert_eq!(f.len(), 1, "{tail}\n{f:#?}");
    let s = &f[0];
    (
        s.code,
        text[s.span.range.start..s.span.range.end].to_string(),
        s.via.clone(),
    )
}

fn pixel(body: &str) -> String {
    format!("pub let p = Shader().pixel((uv) => {body})")
}

#[test]
fn a_lambda_of_f32_vectors_and_wrapping_integers_passes() {
    clean(&pixel("grey(uv.x * 2.0 + uv.y)"));
    clean(&pixel("{ var n: int = 3\nn = n +% 4\nreturn grey(f32(n) * uv.x) }"));
    clean(&pixel("vec4f(uv.x, uv.y, 0.0, 1.0)"));
}

#[test]
fn an_f64_is_refused_r001_at_its_span() {
    let (code, at, via) = one(&pixel("grey(f32(f64(uv.x) * 2.0))"));
    assert_eq!(code, "R001");
    assert!(at.contains("f64"), "{at}");
    assert!(via.is_empty());
}

#[test]
fn a_string_is_refused_r002() {
    let (f, _) = findings(&pixel(
        "{ let s = \"a\"\nreturn grey(if s == \"b\" { 1.0 } else { 0.0 }) }",
    ));
    assert!(
        f.iter().any(|s| s.need == Some(Need::Text) && s.code == "R002"),
        "{f:#?}"
    );
}

#[test]
fn a_while_is_refused_r002_and_a_for_over_a_range_is_not() {
    let (code, at, _) = one(&pixel(
        "{ var n: int = 0\nwhile n < 3 { n = n +% 1 }\nreturn grey(f32(n)) }",
    ));
    assert_eq!(code, "R002");
    assert!(at.starts_with("while"), "{at}");
    clean(&pixel(
        "{ var t: f32 = 0.0\nfor i in 0 ..< 4 { t += uv.x }\nreturn grey(t) }",
    ));
}

#[test]
fn recursion_is_refused_r004_with_the_chain() {
    let tail = format!(
        "fn down(n: int) -> int {{ if n == 0 {{ return 0 }}\nreturn down(n -% 1) }}\n{}",
        pixel("grey(f32(down(3)))")
    );
    let (code, _, via) = one(&tail);
    assert_eq!(code, "R004");
    // The second is the call that closes the cycle.
    assert_eq!(via, ["down", "down"]);
}

#[test]
fn an_integer_plus_is_refused_r007_directly_and_three_calls_down() {
    let (code, at, via) = one(&pixel("{ let n: int = 2147483647\nreturn grey(f32(n + 1)) }"));
    assert_eq!(code, "R007");
    assert_eq!(at, "n + 1");
    assert!(via.is_empty());
    let tail = format!(
        "fn c(x: int) -> int {{ return x + 1 }}\nfn b(x: int) -> int {{ return c(x) }}\nfn a(x: int) -> int {{ return b(x) }}\n{}",
        pixel("grey(f32(a(2)))")
    );
    let (code, at, via) = one(&tail);
    assert_eq!(code, "R007");
    assert_eq!(at, "x + 1");
    assert_eq!(via, ["a", "b", "c"]);
}

#[test]
fn the_same_lambda_with_wrapping_operators_and_f32_passes() {
    let tail = format!(
        "fn c(x: int) -> int {{ return x +% 1 }}\nfn b(x: int) -> int {{ return c(x) }}\nfn a(x: int) -> int {{ return b(x) }}\n{}",
        pixel("grey(f32(a(2)))")
    );
    clean(&tail);
}

#[test]
fn the_one_f64_is_a_narrowed_param_read() {
    clean(&pixel("grey(f32(gain.value) * uv.x)"));
    let (code, _, _) = one(&pixel("grey(f32(gain.value * 2.0))"));
    assert_eq!(code, "R001");
}

#[test]
fn small_integers_failure_and_unbounded_lists_are_refused_r002() {
    let (f, _) = findings(&pixel("{ let b = u8(3)\nreturn grey(f32(int(b))) }"));
    assert!(
        f.iter().any(|s| s.need == Some(Need::SmallInt) && s.code == "R002"),
        "{f:#?}"
    );
    let tail = "fn t(x: int) -> bool fails { return x > 0 }\n\
        fn a() -> vec4f { return run((uv) => { let ok = match t(1) {\n.ok(v) => v\n.failed(e) => false\n}\nreturn grey(if ok { 1.0 } else { 0.0 }) }) }";
    let (f, _) = findings(tail);
    assert!(
        f.iter().any(|s| s.need == Some(Need::Fail) && s.code == "R002"),
        "{f:#?}"
    );
    let (f, _) = findings(&pixel("{ let xs: [int] = [1, 2]\nreturn grey(f32(xs.count)) }"));
    assert!(
        f.iter().any(|s| s.need == Some(Need::Heap) && s.code == "R002"),
        "{f:#?}"
    );
}

#[test]
fn captured_values_and_named_functions_in_a_gpu_parameter_are_checked() {
    // A captured `f32` is a uniform: it passes.
    clean("fn a(k: f32) -> vec4f { return run((uv) => grey(uv.x * k)) }");
    // A captured `f64` does not.
    let (code, _, _) = one("fn a(k: f64) -> vec4f { return run((uv) => grey(f32(k) * uv.x)) }");
    assert_eq!(code, "R001");
    // A function used by name is checked from its own definition.
    clean("fn shade(uv: vec2f) -> vec4f { return grey(uv.x) }\nfn a() -> vec4f { return run(shade) }");
    let (code, at, _) =
        one("fn shade(uv: vec2f) -> vec4f { return grey(f32(f64(uv.x))) }\nfn a() -> vec4f { return run(shade) }");
    assert_eq!(code, "R001");
    assert!(at.contains("f64"), "{at}");
}

#[test]
fn a_function_value_the_check_cannot_follow_is_refused_r008() {
    let (code, at, _) = one("fn a() -> vec4f {\nlet g = (uv: vec2f) => grey(uv.x)\nreturn run(g)\n}");
    assert_eq!(code, "R009");
    assert_eq!(at, "g");
}

#[test]
fn a_gpu_function_passed_on_is_not_checked_again() {
    // `f` is already a `gpu` function inside `again`: its origin was checked where it entered.
    clean("fn again(f: gpu (vec2f) -> vec4f) -> vec4f { return run(f) }");
}

#[test]
fn a_file_with_no_gpu_place_has_no_findings() {
    clean(
        "fn plain(f: (vec2f) -> vec4f) -> vec4f { return f(vec2f(1.0, 2.0)) }\nfn a() -> vec4f { return plain((uv) => vec4f(f32(f64(uv.x)), 0.0, 0.0, 1.0)) }",
    );
}

#[test]
fn a_lambda_that_captures_a_function_is_refused_r009_by_name_and_does_not_fail_its_neighbors() {
    let tail = "fn plain() -> Shader { return Shader().pixel((uv) => grey(uv.x)) }\n\
        fn bad() -> Shader {\n  let twice = (x: f32) => x * 2.0\n  return Shader().pixel((uv) => grey(twice(uv.x)))\n}";
    let (f, _) = findings(tail);
    assert_eq!(f.len(), 1, "{f:#?}");
    assert_eq!(f[0].code, "R009");
    assert!(f[0].message.contains("captures a function `twice`"), "{}", f[0].message);
}

/// The lifted function's name of the one `gpu` site of `MODULE` + `tail`.
fn lifted_name(tail: &str) -> String {
    let c = checked(&format!("{MODULE}{tail}"));
    let (p, slots) = bench_ir::lower_gpu_slots(&c).expect("lowers");
    let func = slots.iter().find_map(|s| s.func).expect("a lifted function");
    p.funcs[func.index()].name.clone()
}

#[test]
fn a_lifted_lambdas_name_does_not_move_when_a_literal_before_it_changes_length() {
    let short = lifted_name("let gap: f32 = 2.4\nlet pic = Shader().pixel((uv) => grey(uv.x))");
    let long = lifted_name("let gap: f32 = 10.512345\nlet pic = Shader().pixel((uv) => grey(uv.x))");
    assert_eq!(short, long);
}

#[test]
fn two_lambdas_of_one_declaration_get_their_own_names() {
    let c = checked(&format!(
        "{MODULE}fn two() -> Shader {{ let a = Shader().pixel((uv) => grey(uv.x))\nreturn Shader().pixel((uv) => grey(uv.y)) }}"
    ));
    let (p, slots) = bench_ir::lower_gpu_slots(&c).expect("lowers");
    let names: Vec<_> = slots
        .iter()
        .filter_map(|s| s.func)
        .map(|f| p.funcs[f.index()].name.clone())
        .collect();
    assert_eq!(names.len(), 2);
    assert_ne!(names[0], names[1], "{names:?}");
}
