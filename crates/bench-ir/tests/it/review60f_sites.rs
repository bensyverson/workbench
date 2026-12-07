//! rev60f: every way a function value can reach a `gpu` place is checked or refused (R009), never
//! skipped. A function cannot be stored in a record, list, map or union, so a place is a parameter,
//! a builder field or a typed `let`.

use bench_ir::check_gpu_slots;

const MODULE: &str = "pub builder Shader { pixel: gpu (vec2f) -> vec4f }\n\
pub language Shader {}\n\
fn run(f: gpu (vec2f) -> vec4f) -> vec4f { return f(vec2f(0.0, 0.0)) }\n\
fn grey(v: f32) -> vec4f { return vec4f(v, v, v, 1.0) }\n";

fn codes(tail: &str) -> Vec<&'static str> {
    let c = bench_check::check_source(&format!("bench 1\n{MODULE}{tail}\n"));
    assert!(c.ok(), "{:?}\n{tail}", c.diagnostics);
    check_gpu_slots(&c).iter().map(|f| f.code).collect()
}

#[test]
fn a_bad_lambda_is_found_however_it_reaches_the_place() {
    let bad = "(uv) => grey(f32(f64(uv.x) * 2.0))";
    for tail in [
        format!("fn a() -> vec4f {{ return run({bad}) }}"),
        format!("fn a() -> vec4f {{ let g: gpu (vec2f) -> vec4f = {bad}\nreturn g(vec2f(0.0, 0.0)) }}"),
        format!("type Sh = gpu (vec2f) -> vec4f\nfn a() -> vec4f {{ let g: Sh = {bad}\nreturn g(vec2f(0.0, 0.0)) }}"),
        format!("fn gen<T>(x: T, f: gpu (vec2f) -> vec4f) -> vec4f {{ return f(vec2f(0.0, 0.0)) }}\nfn a() -> vec4f {{ return gen(1, {bad}) }}"),
        format!("fn a(c: bool) -> vec4f {{ return run(if c {{ {bad} }} else {{ (uv) => grey(0.0) }}) }}"),
        format!("fn a() -> Shader {{ return Shader().pixel({bad}) }}"),
        format!("fn a() -> vec4f {{ return run((uv) => run({bad})) }}"),
        "fn sh(uv: vec2f) -> vec4f { return grey(f32(f64(uv.x))) }\nfn a() -> vec4f { let g: gpu (vec2f) -> vec4f = sh\nreturn g(vec2f(0.0, 0.0)) }".to_string(),
    ] {
        assert!(codes(&tail).contains(&"R001"), "{tail}");
    }
}

#[test]
fn a_plain_function_that_reaches_a_gpu_place_is_refused_not_skipped() {
    let bad = "(uv) => grey(f32(f64(uv.x) * 2.0))";
    // The lambda goes into a plain place; its flow on into the `gpu` one cannot be followed.
    let tail = format!(
        "fn plain(f: (vec2f) -> vec4f) -> vec4f {{ return run(f) }}\nfn a() -> vec4f {{ return plain({bad}) }}"
    );
    assert_eq!(codes(&tail), ["R009"]);
}
