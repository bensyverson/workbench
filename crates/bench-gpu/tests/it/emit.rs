//! The emitter and the lowering's uniform table: captures, guarded spellings, legal names, the
//! line map and literals.

use crate::common::*;
use crate::lir_interp::V;
use crate::scalar::rig;
use bench_gpu::*;

const TINT: &str = "fn tint() -> [vec4f] {
  let s: f32 = 2.0
  let k: f32 = 0.5
  let n: int = 3
  let flag: bool = true
  let c: vec3f = vec3f(0.1, 0.2, 0.3)
  let seeds: [vec2f] = [vec2f(0.0, 0.0)]
  return seeds.map((p) => vec4f(p.x * s + k, f32(n), if flag { c.x } else { c.y }, 1.0))
}";

#[test]
fn captures_are_uniforms_named_for_the_capture_with_word_offsets() {
    let b = build(TINT, &["tint"]);
    let lam = b.lambda();
    let captures = b.prog.funcs[lam.index()].params.len() - 1;
    assert_eq!(captures, 5);
    let e = Entry { func: lam, captures };
    let (m, glsl) = compile(&b.prog, e).expect("lowers");
    let rows: Vec<(&str, &str, GType, u32, UniformSource)> = m
        .uniforms
        .iter()
        .map(|u| (u.leaf.as_str(), u.name.as_str(), u.ty, u.offset, u.source))
        .collect();
    assert_eq!(
        rows,
        [
            ("s", "u_s", GType::F32, 0, UniformSource::Capture(0)),
            ("k", "u_k", GType::F32, 1, UniformSource::Capture(1)),
            ("n", "u_n", GType::I32, 2, UniformSource::Capture(2)),
            ("flag", "u_flag", GType::Bool, 3, UniformSource::Capture(3)),
            ("c", "u_c", GType::Vec(3), 4, UniformSource::Capture(4)),
        ]
    );
    assert_eq!(m.words(), 7);
    for line in [
        "uniform float u_s;",
        "uniform int u_n;",
        "uniform bool u_flag;",
        "uniform vec3 u_c;",
    ] {
        assert!(glsl.source.contains(line), "{line}\n{}", glsl.source);
    }
    // Held to the IR interpreter with the captured values.
    let caps = [V::F(2.0), V::F(0.5), V::I(3), V::B(true), V::Vec(vec![0.1, 0.2, 0.3])];
    for j in 0..4 {
        for i in 0..4 {
            let uv = V::Vec(vec![i as f32 / 4.0, j as f32 / 4.0]);
            agree(&b, &m, e, &caps, &[uv], "tint");
        }
    }
    let other = [
        V::F(-1.5),
        V::F(9.0),
        V::I(-7),
        V::B(false),
        V::Vec(vec![5.0, 6.0, 7.0]),
    ];
    agree(&b, &m, e, &other, &[V::Vec(vec![0.3, 0.9])], "tint, other captures");
}

#[test]
fn a_capture_that_is_not_a_uniform_type_is_refused() {
    let b = build(
        "fn tint() -> [vec4f] {
  let words: [f32] = [1.0, 2.0]
  let seeds: [vec2f] = [vec2f(0.0, 0.0)]
  return seeds.map((p) => vec4f(words[0], p.y, 0.0, 1.0))
}",
        &["tint"],
    );
    let lam = b.lambda();
    let captures = b.prog.funcs[lam.index()].params.len() - 1;
    let r = b.refusals(Entry { func: lam, captures });
    assert!(r.iter().any(|n| n.code == Code::R002), "{r:?}");
}

#[test]
fn guarded_spellings_where_glsl_leaves_undefined_what_bench_defines() {
    let r = rig(
        "fn guards(x: f32, y: f32, i: int, u: u32, v: vec3f) -> f32 {
  let a = pow(x, y) + sqrt(x) + log(y) + atan2(x, y)
  let b = roundHalfUp(x) + roundHalfAway(y) + roundHalfEven(x) + hypot(x, y) + hypot(x, y, 1.0)
  let c = length(normalize(v)) + dot(mix(v, v, 0.5), v) + f32(pi) + f32(inf) * 0.0 + f32(nan)
  let d = f32((i << u32_to_int()) +% (i >> 3)) + f32(u << i) + f32(-2147483648)
  return a + b + c + d + f32(0.1) + f32(1e-7) + f32(123456789.0) + (-f32(0.0)) + f32(1e20)
}
fn u32_to_int() -> int { return 31 }",
        "return vec4f(guards(1.0, 2.0, 3, 4, vec3f(1.0, 2.0, 3.0)), 0.0, 0.0, 1.0)",
    );
    let glsl = emit(&r.m);
    golden("guards.glsl", &glsl.source);
    golden("guards.linemap", &glsl.show_line_map());
    for needle in [
        "float wb_pow(",
        "wb_sqrt(",
        "wb_log(",
        "wb_atan2(",
        "wb_round_half_up(",
        "wb_round_half_away(",
        "roundEven(",
        "vec3 wb_normalize(vec3 v)",
        "vec3 wb_mix(vec3 a, vec3 b, float t)",
        "& 31)",
        "(-2147483647 - 1)",
        "uintBitsToFloat(0x7fc00000u)",
        "0.1",
        "1e-7",
        "1e20",
    ] {
        assert!(glsl.source.contains(needle), "missing `{needle}`:\n{}", glsl.source);
    }
    // Held to the IR interpreter too.
    for x in [-2.5f32, 0.0, 0.3, 7.0] {
        for y in [-1.5f32, 0.0, 2.0] {
            r.agree(
                "guards",
                &[V::F(x), V::F(y), V::I(-9), V::U(40), V::Vec(vec![1.0, -2.0, 0.5])],
            );
        }
    }
}

#[test]
fn names_that_glsl_or_the_emitter_own_are_made_legal() {
    let r = rig(
        "fn mix2(float: f32, vec2: f32, main: f32) -> f32 {
  let texture = float + vec2
  let filter = texture * main
  let input = filter - 1.0
  let u_k = input * 2.0
  let wb_uv = u_k + 1.0
  let gl_x = wb_uv * 3.0
  let snake__case = gl_x + 1.0
  let sample = snake__case
  return sample
}
fn main(x: f32) -> f32 { return mix2(x, 1.0, 2.0) }",
        "return vec4f(main(uv.x), 0.0, 0.0, 1.0)",
    );
    let g = emit(&r.m);
    assert!(verify(&r.m).is_empty());
    for word in [
        "float",
        "vec2",
        "texture",
        "filter",
        "input",
        "sample",
        "main(",
        "gl_x",
        "wb_uv",
        "u_k",
        "snake__case",
    ] {
        // Each word appears only as GLSL itself uses it: never as a declared variable or function.
        for (line, origin) in g.source.lines().zip(&g.lines) {
            if *origin == LineOrigin::Scaffold {
                continue;
            }
            for decl in ["float ", "vec2 ", "vec4 "] {
                if let Some(rest) = line.trim_start().strip_prefix(decl) {
                    let name = rest.split(['(', ' ', ';', ',', ')']).next().unwrap_or("");
                    assert_ne!(name, word, "`{word}` declared in `{line}`");
                }
            }
        }
    }
    assert!(g.source.contains("float float_"), "{}", g.source);
    assert!(g.source.contains("main_("), "{}", g.source);
    r.agree("mix2", &[V::F(1.0), V::F(2.0), V::F(3.0)]);
    r.agree("main", &[V::F(0.25)]);
}

#[test]
fn the_line_map_covers_every_line_and_points_into_the_source() {
    let b = build(&crate::swirl::swirl_src("2.4", "75.0", "75.0"), &["shade"]);
    let (_, g) = compile(
        &b.prog,
        Entry {
            func: b.lambda(),
            captures: 0,
        },
    )
    .expect("lowers");
    let lines: Vec<&str> = g.source.trim_end_matches('\n').split('\n').collect();
    assert_eq!(g.lines.len(), lines.len());
    for (i, origin) in g.lines.iter().enumerate() {
        match origin {
            LineOrigin::Source { span, .. } => {
                assert!(
                    span.range.end <= b.text.len() && span.range.start <= span.range.end,
                    "line {}",
                    i + 1
                );
            }
            LineOrigin::Prelude(_) => assert!(
                lines[i].len() > 1 || lines[i].is_empty() || lines[i] == "}",
                "{}",
                lines[i]
            ),
            LineOrigin::Scaffold => {}
        }
        assert_eq!(g.origin(i + 1), Some(origin));
    }
    assert_eq!(g.origin(0), None);
    assert_eq!(g.origin(lines.len() + 1), None);
    // A statement's line points at its Bench text.
    let at = lines.iter().position(|l| l.contains("float th = ")).expect("th");
    let LineOrigin::Source { span, .. } = &g.lines[at] else {
        panic!()
    };
    assert_eq!(b.at(*span), "let th = pc * pc * f32(angle.value)");
}

#[test]
fn a_prelude_is_written_once_however_often_it_is_used() {
    let r = rig(
        "fn twice(x: f32) -> f32 { return pow(x, 2.0) + pow(x, 3.0) + sqrt(x) }",
        "return vec4f(twice(uv.x) + pow(uv.y, 2.0), 0.0, 0.0, 1.0)",
    );
    let g = emit(&r.m);
    assert_eq!(g.source.matches("float wb_pow(float x, float y)").count(), 1);
    assert!(g.lines.iter().any(|l| matches!(l, LineOrigin::Prelude("wb_pow"))));
}

#[test]
fn asin_acos_and_cbrt_are_guarded_and_agree_with_the_ir_interpreter() {
    let r = rig(
        "fn inverse(x: f32) -> f32 { return asin(x) + acos(x) + cbrt(x) + cbrt(-x) }",
        "return vec4f(inverse(0.5), 0.0, 0.0, 1.0)",
    );
    let glsl = emit(&r.m);
    for needle in [
        "float wb_asin(",
        "float wb_acos(",
        "float wb_cbrt(",
        "wb_asin(",
        "wb_acos(",
        "wb_cbrt(",
    ] {
        assert!(glsl.source.contains(needle), "missing `{needle}`:\n{}", glsl.source);
    }
    for x in [-0.9f32, -0.5, 0.0, 0.25, 0.5, 1.0] {
        r.agree("inverse", &[V::F(x)]);
    }
}
