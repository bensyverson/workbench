//! Each R code the crate emits: a program that earns it, with the code and the span it points at,
//! and the near miss that must still lower.

use crate::common::*;
use bench_gpu::*;
use bench_ir::{ExprKind, FuncBuilder, ParamMode, SrcSpan, StmtKind as Sk, TypeId, Value};

/// Wraps `body` in `fn p(uv: vec2f) -> vec4f` with `extra` declared before it.
fn shader(extra: &str, body: &str) -> String {
    format!("{extra}\nfn p(uv: vec2f) -> vec4f {{\n{body}\n}}\n")
}

fn refusals(extra: &str, body: &str) -> (Built, Vec<NotLowered>) {
    let b = build(&shader(extra, body), &["p"]);
    let r = b.refusals(b.entry("p", 0));
    (b, r)
}

fn has(b: &Built, r: &[NotLowered], code: Code, text: &str) {
    assert!(
        r.iter().any(|n| n.code == code && b.at(n.span) == text),
        "want {code} at `{text}`, got {:?}",
        r.iter().map(|n| (n.code, b.at(n.span))).collect::<Vec<_>>()
    );
}

fn lowers(extra: &str, body: &str) -> Module {
    let b = build(&shader(extra, body), &["p"]);
    b.module(b.entry("p", 0))
}

const COLOR: &str = "return vec4f(uv.x, uv.y, 0.0, 1.0)";

#[test]
fn r001_an_f64_the_shader_depends_on() {
    let (b, r) = refusals("", "let t = 1.5 * 2.0\nreturn vec4f(f32(t), 0.0, 0.0, 1.0)");
    has(&b, &r, Code::R001, "1.5 * 2.0");
    // The narrowed forms still lower: a literal, and a widened f32.
    lowers("", "let t: f32 = f32(1.5)\nreturn vec4f(t, f32(f64(uv.x)), 0.0, 1.0)");
}

#[test]
fn r001_an_f64_vector() {
    let (b, r) = refusals("", "let v = vec2(1.0, 2.0)\nreturn vec4f(f32(v.x), 0.0, 0.0, 1.0)");
    assert!(r.iter().any(|n| n.code == Code::R001), "{r:?}");
    let _ = b;
}

#[test]
fn r001_a_param_read_without_its_narrowing() {
    let (b, r) = refusals(
        "let gain = param(0.5, in: 0.0...1.0)",
        "let g = gain.value\nreturn vec4f(f32(g), 0.0, 0.0, 1.0)",
    );
    has(&b, &r, Code::R001, "gain.value");
    // Narrowed on the spot it lowers, and is a uniform of the table.
    let m = lowers(
        "let gain = param(0.5, in: 0.0...1.0)",
        "return vec4f(f32(gain.value), 0.0, 0.0, 1.0)",
    );
    assert_eq!(m.uniforms.len(), 1);
    assert_eq!(m.uniforms[0].leaf, "gain");
}

#[test]
fn r002_a_while_loop() {
    let (b, r) = refusals(
        "",
        "var n: f32 = 0.0\nwhile n < 3.0 { n += 1.0 }\nreturn vec4f(n, 0.0, 0.0, 1.0)",
    );
    assert!(
        r.iter()
            .any(|n| n.code == Code::R002 && b.at(n.span).starts_with("while n < 3.0")),
        "{r:?}"
    );
    // The counted loop still lowers.
    lowers(
        "",
        "var n: f32 = 0.0\nfor i in 0 ..< 3 { n += f32(i) }\nreturn vec4f(n, 0.0, 0.0, 1.0)",
    );
}

#[test]
fn r002_a_string_an_unbounded_list_and_a_map() {
    // (A record, an optional and a list with a `max` have a form now: tests/it/aggregates.rs.)
    for body in [
        "let s = \"a\"\nreturn vec4f(0.0, 0.0, 0.0, 1.0)",
        "let xs: [f32] = [1.0]\nreturn vec4f(xs[0], 0.0, 0.0, 1.0)",
        "let m: [String: f32] = [String: f32]()\nreturn vec4f(0.0, 0.0, 0.0, 1.0)",
    ] {
        let (_, r) = refusals("", body);
        assert!(r.iter().any(|n| n.code == Code::R002), "{body}: {r:?}");
    }
}

#[test]
fn r002_a_64_bit_integer_is_refused() {
    for ty in ["i64", "u64"] {
        let body = format!("let n: {ty} = 5\nreturn vec4f(f32(f64RoundHalfEven(n + 1)), 0.0, 0.0, 1.0)");
        let (_, r) = refusals("", &body);
        assert!(
            r.iter().any(|n| n.code == Code::R002 && n.message.contains(ty)),
            "{ty}: {r:?}"
        );
    }
}

#[test]
fn r002_a_pixel_input_or_result_of_the_wrong_shape() {
    let b = build(
        "fn p(x: f32) -> vec4f { return vec4f(x, 0.0, 0.0, 1.0) }\nfn q(uv: vec2f) -> f32 { return uv.x }",
        &["p", "q"],
    );
    for name in ["p", "q"] {
        let r = b.refusals(b.entry(name, 0));
        assert!(r.iter().all(|n| n.code == Code::R002), "{name}: {r:?}");
        assert_eq!(r.len(), 1);
    }
    // A vec3f color is a shader too.
    let b = build("fn p(uv: vec2f) -> vec3f { return vec3f(uv.x, uv.y, 0.0) }", &["p"]);
    let (_, glsl) = compile(&b.prog, b.entry("p", 0)).expect("lowers");
    assert!(
        glsl.source.contains("wb_color = vec4(p(wb_uv), 1.0);"),
        "{}",
        glsl.source
    );
}

#[test]
fn r003_a_core_function_with_no_gpu_form() {
    let (b, r) = refusals("", "let s = trim(\"a\")\nreturn vec4f(0.0, 0.0, 0.0, 1.0)");
    assert!(
        r.iter().any(|n| n.code == Code::R003 && b.at(n.span).contains("trim")),
        "{r:?}"
    );
}

#[test]
fn r004_recursion() {
    let (b, r) = refusals(
        "fn down(x: f32) -> f32 { if x < 0.0 { return 0.0 }\nreturn down(x - 1.0) }",
        "return vec4f(down(uv.x), 0.0, 0.0, 1.0)",
    );
    has(&b, &r, Code::R004, "down(x - 1.0)");
    assert_eq!(r[0].via.len(), 1, "the chain names `down`");
    assert_eq!(b.prog.funcs[r[0].via[0].index()].name, "down");
}

#[test]
fn r006_a_float_remainder() {
    let (b, r) = refusals("", "let k = uv.x % 0.25\nreturn vec4f(k, 0.0, 0.0, 1.0)");
    has(&b, &r, Code::R006, "uv.x % 0.25");
    // A floored remainder written out lowers (swirl's pmod).
    lowers(
        "",
        "let k = uv.x - 0.25 * floor(uv.x / 0.25)\nreturn vec4f(k, 0.0, 0.0, 1.0)",
    );
}

#[test]
fn r007_an_operation_that_can_trap_names_its_way_out() {
    let cases: [(&str, &str, &str); 6] = [
        (
            "let n: int = 2147483647\nlet m = n + 1\nreturn vec4f(f32(m), 0.0, 0.0, 1.0)",
            "n + 1",
            "+%",
        ),
        (
            "let n: int = 2147483647\nlet m = n * 2\nreturn vec4f(f32(m), 0.0, 0.0, 1.0)",
            "n * 2",
            "*%",
        ),
        (
            "let n: int = -3\nlet m = n / 2\nreturn vec4f(f32(m), 0.0, 0.0, 1.0)",
            "n / 2",
            "divides by zero",
        ),
        (
            "let n = int(uv.x)\nreturn vec4f(f32(n), 0.0, 0.0, 1.0)",
            "int(uv.x)",
            "can trap",
        ),
        (
            "let j: int = 5\nlet k = uv[j]\nreturn vec4f(k, 0.0, 0.0, 1.0)",
            "uv[j]",
            "component",
        ),
        (
            "let n: int = -2147483648\nlet m = abs(n)\nreturn vec4f(f32(m), 0.0, 0.0, 1.0)",
            "abs(n)",
            "can trap",
        ),
    ];
    for (body, text, hint) in cases {
        let (b, r) = refusals("", body);
        has(&b, &r, Code::R007, text);
        let n = r.iter().find(|n| n.code == Code::R007 && b.at(n.span) == text).unwrap();
        assert!(n.message.contains(hint), "{}", n.message);
    }
    // The wrapping forms lower.
    lowers(
        "",
        "let n: int = 3\nlet m = (n +% 1) *% 2 -% 1\nreturn vec4f(f32(m), 0.0, 0.0, 1.0)",
    );
}

#[test]
fn r007_a_range_conversion_traps_and_names_clamped() {
    let (b, r) = refusals(
        "type Unit = f32 in 0.0...1.0",
        "return vec4f(f32(Unit(uv.x)), 0.0, 0.0, 1.0)",
    );
    has(&b, &r, Code::R007, "Unit(uv.x)");
    let n = r
        .iter()
        .find(|n| n.code == Code::R007 && b.at(n.span) == "Unit(uv.x)")
        .expect("R007 at the conversion");
    assert!(n.message.contains("cannot trap"), "{}", n.message);
    assert!(n.message.contains(".clamped()"), "{}", n.message);
    // The clamped form lowers: it never traps.
    lowers(
        "type Unit = f32 in 0.0...1.0",
        "let u: Unit = (uv.x).clamped()\nreturn vec4f(f32(u), 0.0, 0.0, 1.0)",
    );
}

#[test]
fn r007_says_int_where_the_source_says_int_and_names_the_way_to_a_whole_number() {
    let (b, r) = refusals("", "let n = int(uv.x)\nreturn vec4f(f32(n), 0.0, 0.0, 1.0)");
    let n = r
        .iter()
        .find(|n| n.code == Code::R007 && b.at(n.span) == "int(uv.x)")
        .expect("R007 at the conversion");
    assert!(n.message.contains("`int(<x>)`"), "{}", n.message);
    assert!(!n.message.contains("i32"), "{}", n.message);
    for word in ["floor", "clamp", "[gpu.whole]"] {
        assert!(n.message.contains(word), "{word}: {}", n.message);
    }
    let (b, r) = refusals(
        "",
        "let n: int = 2147483647\nlet m = n + 1\nreturn vec4f(f32(m), 0.0, 0.0, 1.0)",
    );
    let n = r
        .iter()
        .find(|n| n.code == Code::R007 && b.at(n.span) == "n + 1")
        .expect("R007");
    assert!(n.message.contains(" on int "), "{}", n.message);
    // A u32 conversion keeps its own spelling.
    let (b, r) = refusals("", "let n = u32(uv.x)\nreturn vec4f(f32(n), 0.0, 0.0, 1.0)");
    let n = r
        .iter()
        .find(|n| n.code == Code::R007 && b.at(n.span) == "u32(uv.x)")
        .expect("R007");
    assert!(n.message.contains("`u32(<x>)`"), "{}", n.message);
}

#[test]
fn r007_in_a_helper_names_the_via_chain() {
    let (b, r) = refusals(
        "fn bump(n: int) -> int { return n + 1 }\nfn deep(n: int) -> int { return bump(n) }",
        "return vec4f(f32(deep(2)), 0.0, 0.0, 1.0)",
    );
    let n = r.iter().find(|n| n.code == Code::R007).expect("R007");
    assert_eq!(b.at(n.span), "n + 1");
    let via: Vec<&str> = n.via.iter().map(|f| b.prog.funcs[f.index()].name.as_str()).collect();
    assert_eq!(via, ["deep", "bump"]);
}

/// An entry of `captures` captured `vec4f`s (one row each) or `f32`s, then the pixel input.
fn wide_program(captures: usize, vec4_captures: bool) -> bench_ir::Program {
    let mut p = bench_ir::Program {
        files: vec!["t.bench".into()],
        ..bench_ir::Program::default()
    };
    let f32_: TypeId = p.types.float(bench_ir::FloatTy::F32);
    let v2 = p.types.vec(2, bench_ir::FloatTy::F32);
    let v4 = p.types.vec(4, bench_ir::FloatTy::F32);
    let span = SrcSpan::new(0, 0, 1);
    let mut b = FuncBuilder::new("wide", v4, span);
    for i in 0..captures {
        b.param(
            &format!("k{i}"),
            if vec4_captures { v4 } else { f32_ },
            ParamMode::Value,
        );
    }
    b.param("uv", v2, ParamMode::Value);
    let lits: Vec<_> = (0..4).map(|_| b.expr(f32_, ExprKind::Lit(Value::F32(0.5)))).collect();
    let color = b.expr(v4, ExprKind::MakeVec(lits));
    let ret = b.stmt(Sk::Return(Some(color)));
    b.body(vec![ret]);
    p.funcs.push(b.finish());
    p
}

fn lower_wide(captures: usize, vec4_captures: bool) -> Result<Module, Failure> {
    lower(
        &wide_program(captures, vec4_captures),
        Entry {
            func: bench_ir::FuncId(0),
            captures,
        },
    )
}

#[test]
fn r008_more_uniforms_than_a_fragment_shader_is_promised() {
    // A vec4f is one row. The host's `wb_resolution` and `wb_frame` take two of the 224, so 222 rows lower and 223 do not.
    let Err(Failure::Refused(r)) = lower_wide(MAX_UNIFORMS - 1, true) else {
        panic!("one row past the real limit lowered")
    };
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].code, Code::R008);
    assert!(r[0].message.contains("225"), "{}", r[0].message);
    let ok = lower_wide(MAX_UNIFORMS - 2, true).expect("the limit itself lowers");
    assert_eq!(ok.uniforms.len(), MAX_UNIFORMS - 2);
    // The promised 224 rows of captures is over the real limit: the host's uniforms are not free.
    assert!(matches!(lower_wide(MAX_UNIFORMS, true), Err(Failure::Refused(_))));
}

#[test]
fn small_scalars_share_a_row_so_many_of_them_lower() {
    // 300 f32 captures are 75 rows once packed four to a row (std140), not 300.
    let m = lower_wide(300, false).expect("packed scalars lower");
    assert_eq!(m.uniforms.len(), 300);
    assert_eq!(m.uniform_rows(), 75);
    // 888 of them are 222 rows plus the host's 2: exactly 224. 889 are one row over.
    assert!(lower_wide(888, false).is_ok());
    assert!(matches!(lower_wide(889, false), Err(Failure::Refused(_))));
}

#[test]
fn r009_an_integer_width_the_gpu_does_not_hold() {
    let (b, r) = refusals("", "let b: u8 = 3\nreturn vec4f(f32(b), 0.0, 0.0, 1.0)");
    assert!(r.iter().any(|n| n.code == Code::R002), "{r:?}");
    let _ = b;
    // u32 and i32 are held.
    lowers(
        "",
        "let a: u32 = 3\nlet b: int = 4\nreturn vec4f(f32(a), f32(b), 0.0, 1.0)",
    );
}

#[test]
fn every_refusal_is_reported_not_only_the_first() {
    let (_, r) = refusals(
        "",
        "let a = uv.x % 2.0\nlet n: int = 2147483647\nlet m = n + 1\nreturn vec4f(a, f32(m), 0.0, 1.0)",
    );
    let codes: Vec<Code> = r.iter().map(|n| n.code).collect();
    assert!(codes.contains(&Code::R006) && codes.contains(&Code::R007), "{codes:?}");
}

#[test]
fn a_clean_shader_lowers_whole() {
    let m = lowers("", COLOR);
    assert!(verify(&m).is_empty());
}

/// R005 is retired: its number stays taken, and no source file of the crate may make one.
#[test]
fn the_retired_r005_is_never_made() {
    assert_eq!(Code::R005.as_str(), "R005");
    let mut made = Vec::new();
    let mut dirs = vec![std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src")];
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(&dir).expect("src is readable") {
            let path = entry.expect("entry").path();
            if path.is_dir() {
                dirs.push(path);
            } else if path.extension().is_some_and(|e| e == "rs") {
                let text = std::fs::read_to_string(&path).expect("source is text");
                if text.contains("Code::R005") && !path.ends_with("refuse.rs") {
                    made.push(path);
                }
            }
        }
    }
    assert!(made.is_empty(), "R005 is retired, but {made:?} make it");
}

#[test]
fn an_inout_parameter_says_to_give_the_value_back() {
    let b = build(
        "fn next(s: inout u32) -> u32 { s = s *% 5
  return s }
fn p(uv: vec2f) -> vec4f {
  var s: u32 = 1
  let a = next(&s)
  return vec4f(uv.x, uv.y, 0.0, 1.0)
}",
        &["p"],
    );
    let r = b.refusals(b.entry("p", 0));
    for n in &r {
        assert_eq!(n.code, Code::R002, "{r:?}");
        assert!(n.message.contains("return the new value"), "{}", n.message);
    }
    assert!(!r.is_empty());
}
