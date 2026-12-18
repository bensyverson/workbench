//! Textures (slice 1): a `host.Picture` capture becomes one texture uniform and two `int` uniforms
//! (its width and height), `shade.texel` lowers to `TexelFetch` by its declaration, `shade.sample`
//! is plain Bench over it, and past 16 texture units is R012. The lowered shader is held to the IR
//! interpreter (which runs the Bench bodies) bit for bit on a fixed picture.

use crate::common::*;
use crate::lir_interp::{LirInterp, V};
use bench_check::{MemorySources, check};
use bench_gpu::*;
use bench_ir::{lower as lower_ir, verify as verify_ir};
use bench_rt::Val;
use std::rc::Rc;

const SHADE: &str = include_str!("../../../../bench/packages/shade/shade.bench");
const HOST: &str = include_str!("../../../../bench/packages/host/host.bench");

/// A fixed 8x8 picture: each pixel is `(x * 7, y * 5, x + y, 255)`, the top row first.
fn picture() -> (u32, u32, Vec<u8>) {
    let (w, h) = (8, 8);
    let mut bytes = Vec::with_capacity(w as usize * h as usize * 4);
    for y in 0..h {
        for x in 0..w {
            bytes.extend([(x * 7) as u8, (y * 5) as u8, (x + y) as u8, 255]);
        }
    }
    (w, h, bytes)
}

/// An empty picture: no rows, no bytes.
fn empty() -> (u32, u32, Vec<u8>) {
    (0, 0, Vec::new())
}

/// `src` checked with the kit's `host` and `shade` packages, lowered to the IR; entry `p`.
pub(crate) fn rig(src: &str) -> Built {
    rig_with(src, MemorySources::new())
}

/// [`rig`] over `sources`, which may hold a user package beside the kit's.
fn rig_with(src: &str, sources: MemorySources) -> Built {
    let text = format!("bench 1\n{src}\n");
    let sources = sources
        .with_package_files("shade", &[("shade.bench", SHADE)])
        .with_package_files("host", &[("host.bench", HOST)]);
    let c = check("main.bench", &text, &sources);
    assert!(c.ok(), "does not check: {:?}\n{text}", c.diagnostics);
    let prog = lower_ir(&c, &["p"]).unwrap_or_else(|e| panic!("IR lowering: {e}"));
    let found = verify_ir(&prog);
    assert!(found.is_empty(), "IR verifier: {found:?}");
    Built { text, prog }
}

impl Built {
    /// The `Picture` record's declaration, from the entry's first parameter.
    fn picture_decl(&self) -> bench_check::DeclRef {
        let f = &self.prog.funcs[self.func("p").index()];
        let ty = f.local(f.params[0].local).expect("the capture").ty;
        match self.prog.types.get(ty) {
            Some(bench_ir::Ty::Record { decl, .. }) => *decl,
            other => panic!("the capture is not a record: {other:?}"),
        }
    }

    /// A `Picture` value: the record the host package declares, as the interpreter holds it.
    fn picture_val(&self, pic: (u32, u32, Vec<u8>)) -> Val {
        let (w, h, bytes) = pic;
        Val::Record(Rc::new(bench_rt::Rec {
            decl: self.picture_decl(),
            index: 0,
            fields: vec![Val::Int(w as i64), Val::Int(h as i64), Val::bytes(bytes)],
        }))
    }
}

/// The lowered module's uniform values for one captured picture: the texture's bytes in the
/// texture uniform, the size in the two `int` uniforms beside it.
fn uniform_values(m: &Module, pic: (u32, u32, Vec<u8>)) -> Vec<V> {
    let (w, h, bytes) = pic;
    let mut vals = vec![V::I(0); m.uniforms.len()];
    for p in m.picture_captures() {
        assert_eq!(p.capture, 0);
        vals[p.tex.0 as usize] = V::Tex {
            width: w as i32,
            height: h as i32,
            bytes: bytes.clone(),
        };
        vals[p.width.0 as usize] = V::I(w as i32);
        vals[p.height.0 as usize] = V::I(h as i32);
    }
    vals
}

/// The entry `p` (its one capture is the picture) lowered, verified, and the GLSL it emits.
pub(crate) fn lower_emit(b: &Built) -> (Module, Glsl) {
    let m = b.module(b.entry("p", 1));
    let found = verify(&m);
    assert!(found.is_empty(), "{found:?}");
    let g = emit(&m);
    (m, g)
}

pub(crate) const TEXEL: &str = "use host { Picture }
use shade { texel }

fn p(pic: Picture, uv: vec2f) -> vec4f {
  return texel(pic, 3, 2)
}
";

#[test]
fn a_picture_capture_lowers_to_one_texture_and_two_ints() {
    let b = rig(TEXEL);
    let m = b.module(b.entry("p", 1));
    let pics = m.picture_captures();
    assert_eq!(pics.len(), 1, "one texture row per picture capture");
    assert!(matches!(
        m.uniforms[pics[0].tex.0 as usize].ty,
        GType::Texture(TexFormat::Rgba8)
    ));
    assert_eq!(m.uniforms[pics[0].width.0 as usize].ty, GType::I32);
    assert_eq!(m.uniforms[pics[0].height.0 as usize].ty, GType::I32);
    // the texture carries none of the uniform words; the two ints are one word each
    assert_eq!(m.words(), 2);
}

#[test]
fn the_texel_call_emits_a_sampler2d_and_a_texelfetch() {
    let b = rig(TEXEL);
    let (m, glsl) = lower_emit(&b);
    let pics = m.picture_captures();
    let name = &m.uniforms[pics[0].tex.0 as usize].name;
    assert!(
        glsl.source.contains(&format!("uniform sampler2D {name};")),
        "{}",
        glsl.source
    );
    assert!(glsl.source.contains("texelFetch("), "{}", glsl.source);
    assert!(glsl.source.contains("ivec2("), "{}", glsl.source);
}

#[test]
fn the_lowered_texel_matches_the_ir_interpreter_on_a_fixed_picture() {
    let b = rig(TEXEL);
    let pic = picture();
    let (m, _glsl) = lower_emit(&b);
    let e = b.entry("p", 1);
    // the IR interpreter runs the Bench body: texel(pic, 3, 2) of the fixed picture
    let want = from_val(
        &b.ir_run(
            e.func,
            vec![b.picture_val(pic.clone()), to_val(&V::Vec(vec![0.0, 0.0]))],
        ),
        GType::Vec(4),
    );
    let lir = LirInterp {
        module: &m,
        uniforms: uniform_values(&m, pic),
    };
    let got = lir.run(m.funcs.len() - 1, vec![V::Vec(vec![0.0, 0.0])]);
    assert!(got.same(&want), "LIR {got:?} vs IR {want:?}");
    // and the value is the pixel's bytes over 255: (3 * 7, 2 * 5, 3 + 2, 255) / 255
    let V::Vec(cs) = &got else { panic!("{got:?}") };
    assert_eq!(cs[0], 21.0 / 255.0);
    assert_eq!(cs[1], 10.0 / 255.0);
}

#[test]
fn an_out_of_range_texel_is_held_to_the_edge_like_the_body() {
    let src = "use host { Picture }
use shade { texel }

fn p(pic: Picture, uv: vec2f) -> vec4f {
  return texel(pic, 99, -5)
}
";
    let b = rig(src);
    let pic = picture();
    let (m, _glsl) = lower_emit(&b);
    let e = b.entry("p", 1);
    let want = from_val(
        &b.ir_run(
            e.func,
            vec![b.picture_val(pic.clone()), to_val(&V::Vec(vec![0.0, 0.0]))],
        ),
        GType::Vec(4),
    );
    let lir = LirInterp {
        module: &m,
        uniforms: uniform_values(&m, pic),
    };
    let got = lir.run(m.funcs.len() - 1, vec![V::Vec(vec![0.0, 0.0])]);
    assert!(got.same(&want), "LIR {got:?} vs IR {want:?}");
    // the edge pixel (7, 0) of the fixed picture: (7 * 7, 0, 7, 255) / 255
    let V::Vec(cs) = &got else { panic!("{got:?}") };
    assert_eq!(cs[0], 49.0 / 255.0);
}

#[test]
fn an_empty_picture_reads_zero() {
    let b = rig(TEXEL);
    let (m, _glsl) = lower_emit(&b);
    let e = b.entry("p", 1);
    let want = from_val(
        &b.ir_run(e.func, vec![b.picture_val(empty()), to_val(&V::Vec(vec![0.0, 0.0]))]),
        GType::Vec(4),
    );
    let lir = LirInterp {
        module: &m,
        uniforms: uniform_values(&m, empty()),
    };
    let got = lir.run(m.funcs.len() - 1, vec![V::Vec(vec![0.0, 0.0])]);
    assert!(got.same(&want));
    assert!(got.same(&V::Vec(vec![0.0, 0.0, 0.0, 0.0])));
}

const SAMPLE: &str = "use host { Picture }
use shade { sample }

fn p(pic: Picture, uv: vec2f) -> vec4f {
  return sample(pic, uv)
}
";

#[test]
fn sample_is_plain_bench_and_matches_the_ir_interpreter() {
    let b = rig(SAMPLE);
    let pic = picture();
    let (m, glsl) = lower_emit(&b);
    // sample is plain Bench: its texels lower to fetches, and nothing else is special
    assert!(glsl.source.contains("texelFetch("), "{}", glsl.source);
    let e = b.entry("p", 1);
    let lir = LirInterp {
        module: &m,
        uniforms: uniform_values(&m, pic),
    };
    // a sweep of uv, the corners and the middle, held to the IR interpreter bit for bit
    for u in [0.0f32, 0.07, 0.25, 0.5, 0.618, 0.99, 1.0] {
        for v in [0.0f32, 0.3, 0.5, 0.77, 1.0] {
            let pixel = V::Vec(vec![u, v]);
            let got = lir.run(m.funcs.len() - 1, vec![pixel.clone()]);
            let want = from_val(
                &b.ir_run(e.func, vec![b.picture_val(picture()), to_val(&pixel)]),
                GType::Vec(4),
            );
            assert!(got.same(&want), "sample({u}, {v}): LIR {got:?} vs IR {want:?}");
        }
    }
}

#[test]
fn a_direct_read_of_the_bytes_stays_refused() {
    let src = "use host { Picture }

fn p(pic: Picture, uv: vec2f) -> vec4f {
  return vec4f(f32(pic.rgba[0]), 0.0, 0.0, 1.0)
}
";
    let b = rig(src);
    let refusals = b.refusals(b.entry("p", 1));
    assert!(refusals.iter().any(|n| n.code == Code::R002), "{refusals:?}");
}

#[test]
fn past_sixteen_texture_units_is_r012() {
    // 17 picture captures: one more texture than a fragment shader is promised
    let mut src = String::from(
        "use host { Picture }
use shade { texel }

fn p(",
    );
    for i in 0..17 {
        src.push_str(&format!("pic{i}: Picture, "));
    }
    src.push_str(
        "uv: vec2f) -> vec4f {
  return texel(pic0, 0, 0)
}
",
    );
    let b = rig(&src);
    let refusals = b.refusals(b.entry("p", 17));
    assert!(refusals.iter().any(|n| n.code == Code::R012), "{refusals:?}");
}

/// A user function with `shade.texel`'s name and signature but its own body.
const USER_TEXEL_FN: &str = "fn texel(pic: Picture, i: int, j: int) -> vec4f {
  return vec4f(0.25, 0.5, 0.75, 1.0)
}
";

/// The user's `texel` lowers as ordinary Bench: the GLSL has its body, no fetch, and the lowered
/// shader agrees with the IR interpreter.
fn assert_user_texel_is_ordinary(b: &Built) {
    let (m, glsl) = lower_emit(b);
    assert!(!glsl.source.contains("texelFetch("), "{}", glsl.source);
    assert!(glsl.source.contains("0.75"), "the body is missing:\n{}", glsl.source);
    let pic = picture();
    let e = b.entry("p", 1);
    let want = from_val(
        &b.ir_run(
            e.func,
            vec![b.picture_val(pic.clone()), to_val(&V::Vec(vec![0.0, 0.0]))],
        ),
        GType::Vec(4),
    );
    let lir = LirInterp {
        module: &m,
        uniforms: uniform_values(&m, pic),
    };
    let got = lir.run(m.funcs.len() - 1, vec![V::Vec(vec![0.0, 0.0])]);
    assert!(got.same(&want), "LIR {got:?} vs IR {want:?}");
    assert!(got.same(&V::Vec(vec![0.25, 0.5, 0.75, 1.0])), "{got:?}");
}

#[test]
fn a_user_function_named_texel_in_the_program_lowers_as_ordinary_bench() {
    let src = format!(
        "use host {{ Picture }}\n\n{USER_TEXEL_FN}\nfn p(pic: Picture, uv: vec2f) -> vec4f {{\n  return texel(pic, 3, 2)\n}}\n"
    );
    assert_user_texel_is_ordinary(&rig(&src));
}

#[test]
fn a_user_package_function_named_texel_lowers_as_ordinary_bench() {
    let package = format!("bench 1\nuse host {{ Picture }}\n\nexport {USER_TEXEL_FN}");
    let sources = MemorySources::new().with_package_files("mytex", &[("mytex.bench", &package)]);
    let src = "use host { Picture }\nuse mytex { texel }\n\nfn p(pic: Picture, uv: vec2f) -> vec4f {\n  return texel(pic, 3, 2)\n}\n";
    assert_user_texel_is_ordinary(&rig_with(src, sources));
}

/// A user record with the host's `Picture` name and shape is the user's own record: a capture of
/// one is an ordinary record capture, and its `Bytes` field is refused R002 as any Bytes has no
/// form on the GPU (the record is recognized by its declaration in the kit's `host` package, as
/// `shade.texel` is by its declaration in `shade`).
#[test]
fn a_user_record_named_picture_is_not_the_hosts_picture() {
    let src = "record Picture { width: int, height: int, rgba: Bytes }\n\nfn p(pic: Picture, uv: vec2f) -> vec4f {\n  return vec4f(uv.x, uv.y, 0.0, 1.0)\n}\n";
    let b = rig(src);
    let refusals = b.refusals(b.entry("p", 1));
    assert!(
        refusals
            .iter()
            .any(|n| n.code == Code::R002 && n.message.contains("bytes")),
        "{refusals:?}"
    );
}

#[test]
fn a_texture_program_says_its_sampler_precision_and_a_plain_one_does_not() {
    // a fragment shader's `sampler2D` defaults to `lowp`: said, not left to the default
    let (_m, glsl) = lower_emit(&rig(TEXEL));
    assert!(
        glsl.source.lines().any(|l| l == "precision highp sampler2D;"),
        "{}",
        glsl.source
    );
    // a program with no texture is byte-for-byte what it was
    let plain = rig("fn p(uv: vec2f) -> vec4f {\n  return vec4f(uv.x, uv.y, 0.0, 1.0)\n}\n");
    let m = plain.module(plain.entry("p", 0));
    assert!(!emit(&m).source.contains("sampler2D"), "{}", emit(&m).source);
}

/// A shader of `n` picture captures that reads the first.
fn pictures(n: usize) -> String {
    let mut src = String::from("use host { Picture }\nuse shade { texel }\n\nfn p(");
    for i in 0..n {
        src.push_str(&format!("pic{i}: Picture, "));
    }
    src.push_str("uv: vec2f) -> vec4f {\n  return texel(pic0, 0, 0)\n}\n");
    src
}

#[test]
fn exactly_sixteen_textures_lower_and_seventeen_do_not() {
    let b = rig(&pictures(16));
    let m = b.module(b.entry("p", 16));
    assert_eq!(m.picture_captures().len(), 16);
    let b = rig(&pictures(17));
    let refusals = b.refusals(b.entry("p", 17));
    assert!(refusals.iter().any(|n| n.code == Code::R012), "{refusals:?}");
}

#[test]
fn a_picture_costs_its_two_int_rows_and_its_texture_none() {
    // the limit is 224 rows less the host's two: a list of Discs (a row each, and its count's) beside
    // a picture (its two `int`s pack into one row, the texture takes none) fills 222 at 220 Discs, and
    // 221 is one past
    let body = "use host { Picture }
use shade { texel }
record Disc { c: vec2f, r: f32, on: bool }
fn p(pic: Picture, ds: [Disc max MAX], uv: vec2f) -> vec4f { return texel(pic, ds.count, 0) }";
    let edge = rig(&body.replace("MAX", "220"));
    assert_eq!(edge.module(edge.entry("p", 2)).uniform_rows(), 1 + 220 + 1);
    // one past, the list moves into a data texture (two texture units, no refusal); a list inside a record cannot
    // move, so it is still R008, and is not R012
    let over = rig(&body.replace("MAX", "221"));
    let m = over.module(over.entry("p", 2));
    assert_eq!(m.data_captures().len(), 1);
    let held = body
        .replace("ds: [Disc max MAX]", "ds: Scene")
        .replace("ds.count", "ds.xs.count")
        .replace("fn p(", "record Scene { xs: [Disc max 221] }\nfn p(");
    let over = rig(&held);
    let r = over.refusals(over.entry("p", 2));
    assert!(r.iter().any(|n| n.code == Code::R008), "{r:?}");
    assert!(!r.iter().any(|n| n.code == Code::R012), "{r:?}");
}
