//! The two programs of an accumulating surface (VIEWS.md `[gpu.accumulate]`): the pass shader takes the point and the pass
//! index, the show function the mean. Each lowers as its own role and is held bit for bit to the IR interpreter, and each
//! role refuses an entry of another shape.

use crate::common::*;
use crate::lir_interp::{LirInterp, V};
use bench_gpu::*;

const SRC: &str = "
fn jitter(uv: vec2f, k: int) -> vec4f {
  let a = f32((k *% 3) & 7) / 8.0
  let b = f32((k *% 5) & 7) / 8.0
  return vec4f(uv.x + a * 0.015625, uv.y + b * 0.015625, sin(uv.x * 7.0 + f32(k)), 1.0)
}
fn rgb(uv: vec2f, k: int) -> vec3f {
  return vec3f(uv.x, uv.y, f32(k))
}
fn tone(m: vec4f) -> vec4f {
  return vec4f(m.x * m.x, sqrt(m.y), m.z, 1.0)
}
fn plain(uv: vec2f) -> vec4f {
  return vec4f(uv.x, uv.y, 0.0, 1.0)
}
";

fn built() -> Built {
    build(SRC, &["jitter", "rgb", "tone", "plain"])
}

fn role(b: &Built, name: &str, role: Role) -> Result<Module, Failure> {
    lower_role(&b.prog, b.entry(name, 0), role)
}

fn vec2(x: f32, y: f32) -> V {
    V::Vec(vec![x, y])
}

#[test]
fn the_pass_shader_is_held_to_the_ir_interpreter_over_points_and_passes() {
    let b = built();
    let m = role(&b, "jitter", Role::Pass).expect("lowers as a pass shader");
    let e = b.entry("jitter", 0);
    for (x, y) in [(0.0, 0.0), (0.25, 0.75), (1.0, 0.5), (0.123, 0.456)] {
        for k in [0, 1, 2, 7, 8, 63] {
            agree(&b, &m, e, &[], &[vec2(x, y), V::I(k)], &format!("({x}, {y}) pass {k}"));
        }
    }
}

#[test]
fn the_show_function_is_held_to_the_ir_interpreter_on_a_mean() {
    let b = built();
    let m = role(&b, "tone", Role::Show).expect("lowers as a show function");
    let e = b.entry("tone", 0);
    for mean in [[0.0, 0.0, 0.0, 1.0], [0.5, 0.25, 2.0, 1.0], [1.0, 1.0, -1.0, 1.0]] {
        agree(&b, &m, e, &[], &[V::Vec(mean.to_vec())], &format!("{mean:?}"));
    }
    // the interpreter in the test module is the module's own last function
    let lir = LirInterp {
        module: &m,
        uniforms: Vec::new(),
    };
    assert!(
        lir.run(m.funcs.len() - 1, vec![V::Vec(vec![0.25, 0.25, 0.0, 1.0])])
            .same(&V::Vec(vec![0.0625, 0.5, 0.0, 1.0]))
    );
}

#[test]
fn the_pass_program_adds_its_color_to_the_sum_the_page_holds() {
    let b = built();
    let m = role(&b, "jitter", Role::Pass).expect("lowers");
    let g = emit_role(&m, Role::Pass);
    let s = &g.source;
    assert!(s.contains("uniform sampler2D wb_acc;"), "{s}");
    assert!(s.contains("uniform int wb_pass;"), "{s}");
    assert!(s.contains("uniform vec2 wb_resolution;"), "{s}");
    assert!(s.contains("uniform vec4 wb_frame;"), "{s}");
    assert!(s.contains("precision highp sampler2D;"), "{s}");
    assert!(
        s.contains("  wb_color = texelFetch(wb_acc, ivec2(gl_FragCoord.xy), 0) + jitter(wb_uv, wb_pass);"),
        "{s}"
    );
    // the page's own names are not in the table
    assert!(g.uniforms.is_empty(), "{:?}", g.uniforms);
    assert_eq!(g.lines.len(), s.trim_end().split('\n').count());
    // a vec3f color is written with alpha 1 before it is summed
    let m3 = role(&b, "rgb", Role::Pass).expect("lowers");
    let s3 = emit_role(&m3, Role::Pass).source;
    assert!(s3.contains("+ vec4(rgb(wb_uv, wb_pass), 1.0);"), "{s3}");
}

#[test]
fn the_show_program_divides_the_sum_once_and_has_no_pixel_of_its_own() {
    let b = built();
    let m = role(&b, "tone", Role::Show).expect("lowers");
    let g = emit_role(&m, Role::Show);
    let s = &g.source;
    assert!(s.contains("uniform sampler2D wb_acc;"), "{s}");
    assert!(s.contains("uniform float wb_passes;"), "{s}");
    assert!(
        s.contains("  wb_color = tone(texelFetch(wb_acc, ivec2(gl_FragCoord.xy), 0) / wb_passes);"),
        "{s}"
    );
    assert!(!s.contains("wb_resolution") && !s.contains("wb_frame"), "{s}");
    assert_eq!(g.lines.len(), s.trim_end().split('\n').count());
}

#[test]
fn a_surface_with_no_show_draws_the_mean_as_it_is() {
    let g = emit_mean();
    assert!(
        g.source
            .contains("  wb_color = texelFetch(wb_acc, ivec2(gl_FragCoord.xy), 0) / wb_passes;"),
        "{}",
        g.source
    );
    assert!(g.uniforms.is_empty());
    assert_eq!(g.lines.len(), g.source.trim_end().split('\n').count());
}

#[test]
fn each_role_refuses_an_entry_of_another_shape_and_says_which_it_wants() {
    let b = built();
    let said = |r: Result<Module, Failure>| match r {
        Err(Failure::Refused(rs)) => {
            assert_eq!(rs.len(), 1, "{rs:?}");
            assert_eq!(rs[0].code, Code::R002);
            rs[0].message.clone()
        }
        other => panic!("expected a refusal, got {other:?}"),
    };
    // a pixel shader is not a pass shader, nor a show function
    assert!(said(role(&b, "plain", Role::Pass)).contains("a vec2f and an int"));
    assert!(said(role(&b, "plain", Role::Show)).contains("one vec4f"));
    // a pass shader is not a pixel shader (`lower` is the pixel role)
    assert!(said(lower(&b.prog, b.entry("jitter", 0))).contains("exactly one vec2f"));
    // a show function is not a pass shader
    assert!(said(role(&b, "tone", Role::Pass)).contains("a vec2f and an int"));
    // and what each role still takes
    assert!(role(&b, "plain", Role::Pixel).is_ok());
}
