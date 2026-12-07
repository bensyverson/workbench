//! Swirl (the Uncommon Math book's uv remap, as fields writes it) as Bench: its pixel lambda and its
//! helpers lowered, verified, emitted against goldens, and held to the IR interpreter.

use crate::common::*;
use crate::lir_interp::V;
use bench_gpu::*;

/// Swirl's source with its three params' build-time values filled in.
pub fn swirl_src(angle: &str, cx: &str, cy: &str) -> String {
    format!(
        "let angle = param({angle}, in: -8.0...8.0)
let cx = param({cx}, in: 0.0...150.0)
let cy = param({cy}, in: 0.0...150.0)

fn pmod(x: f32, n: f32) -> f32 {{ return x - n * floor(x / n) }}

fn grid(q: vec2f) -> vec4f {{
  let gx = pmod(q.x, 10.0)
  let gy = pmod(q.y, 10.0)
  let major = (pmod(floor(q.x / 10.0), 5.0) == 0.0 && gx < 1.2) || (pmod(floor(q.y / 10.0), 5.0) == 0.0 && gy < 1.2)
  if major {{ return vec4f(0.886, 0.0, 0.102, 1.0) }}
  if gx < 1.0 || gy < 1.0 {{ return vec4f(0.45, 0.45, 0.45, 1.0) }}
  if length(q - vec2f(75.0, 75.0)) < 20.0 {{ return vec4f(0.84, 0.84, 0.84, 1.0) }}
  return vec4f(1.0, 1.0, 1.0, 1.0)
}}

fn shade() -> [vec4f] {{
  let seeds: [vec2f] = [vec2f(0.0, 0.0)]
  return seeds.map((uv) => {{
    let r: f32 = 63.0
    let c = vec2f(f32(cx.value), f32(cy.value))
    var d = uv * 150.0 - c
    let dist = length(d)
    if dist < r {{
      let pc = (r - dist) / r
      let th = pc * pc * f32(angle.value)
      let s = sin(th)
      let co = cos(th)
      d = vec2f(d.x * co - d.y * s, d.x * s + d.y * co)
    }}
    return grid(d + c)
  }})
}}
"
    )
}

pub const PARAM_SETS: [(&str, &str, &str); 3] = [
    ("2.4", "75.0", "75.0"),
    ("-5.5", "40.0", "110.0"),
    ("0.0", "150.0", "0.0"),
];

fn built(set: (&str, &str, &str)) -> Built {
    build(&swirl_src(set.0, set.1, set.2), &["shade"])
}

#[test]
fn the_pixel_lambda_lowers_verifies_and_emits_the_goldens() {
    let b = built(PARAM_SETS[0]);
    let e = Entry {
        func: b.lambda(),
        captures: 0,
    };
    let (module, glsl) = compile(&b.prog, e).expect("lowers");
    assert!(verify(&module).is_empty());
    golden("swirl.glsl", &glsl.source);
    golden("swirl.linemap", &glsl.show_line_map());
    assert_eq!(glsl.lines.len(), glsl.source.trim_end().split('\n').count());
}

#[test]
fn the_uniform_table_names_the_three_params() {
    let b = built(PARAM_SETS[0]);
    let m = b.module(Entry {
        func: b.lambda(),
        captures: 0,
    });
    let rows: Vec<(String, String, GType, u32, u32)> = m
        .uniforms
        .iter()
        .map(|u| (u.leaf.clone(), u.name.clone(), u.ty, u.count, u.offset))
        .collect();
    let want = |leaf: &str, offset| (leaf.to_string(), format!("u_{leaf}"), GType::F32, 1, offset);
    // Read order: the center first (cx, cy), then the angle.
    assert_eq!(rows, [want("cx", 0), want("cy", 1), want("angle", 2)]);
    assert_eq!(m.words(), 3);
    let sources: Vec<&str> = m
        .uniforms
        .iter()
        .map(|u| match u.source {
            UniformSource::Param(c) => b.prog.consts[c.index()].name.as_str(),
            UniformSource::Capture(_) => "capture",
        })
        .collect();
    assert_eq!(sources, ["cx", "cy", "angle"]);
}

#[test]
fn the_lowering_agrees_with_the_ir_interpreter_bit_for_bit_on_a_16_by_16_grid() {
    for set in PARAM_SETS {
        let b = built(set);
        let e = Entry {
            func: b.lambda(),
            captures: 0,
        };
        let m = b.module(e);
        for j in 0..16 {
            for i in 0..16 {
                let uv = V::Vec(vec![(i as f32 + 0.5) / 16.0, (j as f32 + 0.5) / 16.0]);
                agree(&b, &m, e, &[], &[uv], &format!("{set:?} at {i},{j}"));
            }
        }
    }
}

#[test]
fn the_swirl_actually_moves_pixels() {
    // The golden and parity runs would pass a lowering that returned a constant; this one cannot.
    let b = built(PARAM_SETS[0]);
    let e = Entry {
        func: b.lambda(),
        captures: 0,
    };
    let m = b.module(e);
    let lir = crate::lir_interp::LirInterp {
        module: &m,
        uniforms: b.uniform_values(&m, &[]),
    };
    let mut colors = std::collections::HashSet::new();
    for j in 0..16 {
        for i in 0..16 {
            let uv = V::Vec(vec![(i as f32 + 0.5) / 16.0, (j as f32 + 0.5) / 16.0]);
            if let V::Vec(c) = lir.run(m.funcs.len() - 1, vec![uv]) {
                colors.insert(c.iter().map(|x| x.to_bits()).collect::<Vec<_>>());
            }
        }
    }
    assert!(colors.len() >= 4, "{} colors", colors.len());
}
