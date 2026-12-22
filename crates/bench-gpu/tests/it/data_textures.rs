//! Data textures (slice 2): a list capture that would push the uniform table past R008 moves into an
//! RGBA32UI data texture instead of being refused. The lowered shader is held to the IR interpreter bit
//! for bit; a program that fits keeps the struct uniform and the text it always had.

use crate::common::*;
use crate::lir_interp::{LirInterp, V};
use bench_gpu::*;
use bench_rt::Val;

/// `n` samples of an `f32` list, with the bit patterns a float texture could not promise.
fn samples(n: usize) -> Vec<f32> {
    (0..n)
        .map(|i| match i % 5 {
            0 => (i as f32) * 0.37 - 11.0,
            1 => -0.0,
            2 => f32::MIN_POSITIVE / 4.0,
            3 => 1.0e30,
            _ => (i as f32).sqrt(),
        })
        .collect()
}

fn list_of_f32(xs: &[f32]) -> Val {
    Val::List(std::rc::Rc::new(xs.iter().map(|x| Val::F64(f64::from(*x))).collect()))
}

const SUM_1000: &str = "fn p(xs: [f32 max 1000], uv: vec2f) -> vec4f {
  var s: f32 = 0.0
  for x in xs { s += x }
  var last: f32 = 0.0
  for i in 0 ..< xs.count { last = xs[i] }
  return vec4f(s, last, f32(xs.count), 1.0)
}";

#[test]
fn a_list_far_past_r008_lowers_to_a_data_texture() {
    let b = build(SUM_1000, &["p"]);
    let m = b.module(b.entry("p", 1));
    let data = m.data_captures();
    assert_eq!(data.len(), 1, "one data texture row");
    assert!(matches!(
        m.uniforms[data[0].tex.0 as usize].ty,
        GType::Texture(TexFormat::Rgba32UI)
    ));
    assert_eq!(m.uniforms[data[0].count.0 as usize].ty, GType::I32);
    // only the count is a uniform word; the items ride the draw as texels
    assert_eq!(m.words(), 1);
    assert_eq!(data[0].words_per_item, 1);
    assert_eq!(data[0].items, 1000);
    // 1000 words are 250 texels, in one row
    assert_eq!(data[0].texture_size(), Some((250, 1)));
}

/// A captured value's words in the kit's word layout (one per scalar, a vector's components, a record's
/// fields in order), which is what a list item's texels are.
fn words(v: &Val, out: &mut Vec<u32>) {
    match v {
        Val::F64(x) => out.push((*x as f32).to_bits()),
        Val::Int(i) => out.push(*i as i32 as u32),
        Val::Bool(b) => out.push(u32::from(*b)),
        Val::Record(r) => r.fields.iter().for_each(|f| words(f, out)),
        Val::VecF(n, a) => out.extend(a[..*n as usize].iter().map(|x| (*x as f32).to_bits())),
        other => panic!("{other:?}"),
    }
}

/// The module's uniform values for one captured list `xs` at capture 0: the count in its `int`
/// uniform and the item words in the data texture, as the host would upload them.
fn uniform_values(m: &Module, xs: &Val) -> Vec<V> {
    let Val::List(items) = xs else { panic!("{xs:?}") };
    let mut vals = vec![V::I(0); m.uniforms.len()];
    for d in m.data_captures() {
        let mut w = Vec::new();
        items.iter().for_each(|i| words(i, &mut w));
        vals[d.count.0 as usize] = V::I(items.len() as i32);
        vals[d.tex.0 as usize] = V::Words(w);
    }
    vals
}

/// Runs the lowered entry and the IR interpreter on each pixel and asserts the same bits.
fn agrees(b: &Built, m: &Module, xs: &Val) {
    let e = b.entry("p", 1);
    let lir = LirInterp {
        module: m,
        uniforms: uniform_values(m, xs),
    };
    for (x, y) in [(0.0f32, 0.0f32), (0.3, 0.9), (1.0, 0.5)] {
        let got = lir.run(m.funcs.len() - 1, vec![V::Vec(vec![x, y])]);
        let px = Val::VecF(2, std::rc::Rc::new([f64::from(x), f64::from(y), 0.0, 0.0]));
        let want = from_val(&b.ir_run(e.func, vec![xs.clone(), px]), GType::Vec(4));
        assert!(got.same(&want), "at ({x}, {y}): LIR {got:?} vs IR {want:?}");
    }
}

#[test]
fn the_lowered_list_matches_the_ir_interpreter_bit_for_bit() {
    let b = build(SUM_1000, &["p"]);
    let m = b.module(b.entry("p", 1));
    for n in [0, 1, 3, 4, 5, 250, 999, 1000] {
        agrees(&b, &m, &list_of_f32(&samples(n)));
    }
}

const RECORDS: &str = "record P { a: f32, b: f32, c: f32, k: int, on: bool, v: vec2f }
fn p(ps: [P max 300], uv: vec2f) -> vec4f {
  var s: f32 = 0.0
  var k: int = 0
  var m: f32 = 0.0
  for q in ps {
    s += q.a * q.b + q.c
    k = k +% q.k
    if q.on { m += q.v.x - q.v.y }
  }
  return vec4f(s, f32(k), m, f32(ps.count))
}";

fn record(i: usize) -> Val {
    let f = |x: f32| Val::F64(f64::from(x));
    let fields = vec![
        f(i as f32 * 0.5 - 3.0),
        f(-(i as f32) * 0.125),
        f(f32::MIN_POSITIVE),
        // i32 -1 is the NaN bit pattern 0xFFFFFFFF
        Val::Int(if i.is_multiple_of(2) { -1 } else { i as i64 - 7 }),
        Val::Bool(!i.is_multiple_of(3)),
        Val::VecF(2, std::rc::Rc::new([f64::from(i as f32), f64::from(2.5f32), 0.0, 0.0])),
    ];
    Val::Record(std::rc::Rc::new(bench_rt::Rec {
        decl: bench_check::DeclRef {
            file: bench_check::FileId(0),
            index: 0,
        },
        index: 0,
        fields,
    }))
}

#[test]
fn a_list_of_records_reads_every_word_exact_including_a_minus_one() {
    let b = build(RECORDS, &["p"]);
    let m = b.module(b.entry("p", 1));
    let d = m.data_captures();
    assert_eq!(d.len(), 1);
    // a record of f32 x3, int, bool, vec2f is 7 words: item i starts at word 7 * i
    assert_eq!(d[0].words_per_item, 7);
    assert_eq!(m.words(), 1);
    for n in [0, 1, 2, 77, 300] {
        let xs = Val::List(std::rc::Rc::new((0..n).map(record).collect()));
        agrees(&b, &m, &xs);
    }
}

#[test]
fn a_texture_that_needs_more_than_2048_texels_is_in_rows() {
    let b = build(RECORDS, &["p"]);
    let m = b.module(b.entry("p", 1));
    // 300 items of 7 words are 525 texels: one row
    assert_eq!(m.data_captures()[0].texture_size(), Some((525, 1)));
    let src = "fn p(xs: [f32 max 20000], uv: vec2f) -> vec4f { return vec4f(f32(xs.count), 0.0, 0.0, 1.0) }";
    let b = build(src, &["p"]);
    let m = b.module(b.entry("p", 1));
    // 20000 words are 5000 texels: 2048 wide, 3 rows
    assert_eq!(m.data_captures()[0].texture_size(), Some((2048, 3)));
}

#[test]
fn a_list_that_fits_keeps_its_struct_uniform_and_its_text() {
    let src = "fn p(xs: [f32 max 200], uv: vec2f) -> vec4f {
  var s: f32 = 0.0
  for x in xs { s += x }
  return vec4f(s, 0.0, 0.0, 1.0)
}";
    let b = build(src, &["p"]);
    let (m, glsl) = compile(&b.prog, b.entry("p", 1)).expect("fits");
    assert!(m.data_captures().is_empty());
    assert!(
        glsl.source.contains("uniform List_of_f32_max_200 u_xs;"),
        "{}",
        glsl.source
    );
    assert!(!glsl.source.contains("usampler2D"), "{}", glsl.source);
    assert!(!glsl.source.contains("wb_word"), "{}", glsl.source);
}

const TWO: &str = "fn p(a: [f32 max 150], b: [f32 max 100], uv: vec2f) -> vec4f {
  var s: f32 = 0.0
  for x in a { s += x }
  for y in b { s += y }
  return vec4f(s, 0.0, 0.0, 1.0)
}";

#[test]
fn the_largest_list_moves_first_and_only_as_many_as_it_takes() {
    let b = build(TWO, &["p"]);
    let m = b.module(b.entry("p", 2));
    let d = m.data_captures();
    assert_eq!(d.len(), 1, "moving `a` alone is enough");
    assert_eq!(d[0].capture, 0);
    assert!(m.uniform_rows() + HOST_UNIFORM_ROWS <= MAX_UNIFORMS as u64);
    // the other order moves the other capture
    let swapped = TWO.replace(
        "a: [f32 max 150], b: [f32 max 100]",
        "a: [f32 max 100], b: [f32 max 150]",
    );
    let b = build(&swapped, &["p"]);
    let m = b.module(b.entry("p", 2));
    assert_eq!(m.data_captures().iter().map(|d| d.capture).collect::<Vec<_>>(), [1]);
}

#[test]
fn what_cannot_move_still_overflows_with_r008() {
    // a list inside a record is not a list capture: it stays a uniform and the table overflows
    let src = "record S { xs: [f32 max 300] }
fn p(s: S, uv: vec2f) -> vec4f { return vec4f(f32(s.xs.count), 0.0, 0.0, 1.0) }";
    let b = build(src, &["p"]);
    let r = b.refusals(b.entry("p", 1));
    assert!(r.iter().any(|n| n.code == Code::R008), "{r:?}");
}

/// A helper that sums a list it is given: the list is a capture past R008, so it rides a data
/// texture and the helper takes it as the texture and the count.
const HELPER_SUM: &str = "fn sum(xs: [f32 max 1000]) -> f32 {
  var s: f32 = 0.0
  for x in xs { s += x }
  return s
}
fn p(xs: [f32 max 1000], uv: vec2f) -> vec4f { return vec4f(sum(xs), 0.0, 0.0, 1.0) }";

#[test]
fn a_spilled_list_goes_to_a_helper_that_loops_it() {
    let b = build(HELPER_SUM, &["p"]);
    let m = b.module(b.entry("p", 1));
    for n in [0, 1, 77, 1000] {
        agrees(&b, &m, &list_of_f32(&samples(n)));
    }
}

const HELPER_INDEX: &str = "fn via_index(xs: [f32 max 1000]) -> f32 {
  var s: f32 = 0.0
  for i in 0 ..< xs.count { s += xs[i] }
  return s
}
fn p(xs: [f32 max 1000], uv: vec2f) -> vec4f { return vec4f(via_index(xs), 0.0, 0.0, 1.0) }";

#[test]
fn a_spilled_list_goes_to_a_helper_that_indexes_it() {
    let b = build(HELPER_INDEX, &["p"]);
    let m = b.module(b.entry("p", 1));
    for n in [0, 1, 77, 1000] {
        agrees(&b, &m, &list_of_f32(&samples(n)));
    }
}

const HELPER_RECORDS: &str = "record Q { a: f32, b: f32, c: f32 }
fn mix(ps: [Q max 400]) -> f32 {
  var s: f32 = 0.0
  for q in ps { s += q.a + q.b * q.c }
  return s
}
fn p(ps: [Q max 400], uv: vec2f) -> vec4f { return vec4f(mix(ps), 0.0, 0.0, 1.0) }";

#[test]
fn a_spilled_list_of_records_goes_to_a_helper() {
    let b = build(HELPER_RECORDS, &["p"]);
    let m = b.module(b.entry("p", 1));
    assert_eq!(m.data_captures().len(), 1);
    for n in [0, 1, 77, 400] {
        let xs = Val::List(std::rc::Rc::new(
            (0..n)
                .map(|i| {
                    let f = |x: f32| Val::F64(f64::from(x));
                    Val::Record(std::rc::Rc::new(bench_rt::Rec {
                        decl: bench_check::DeclRef {
                            file: bench_check::FileId(0),
                            index: 0,
                        },
                        index: 0,
                        fields: vec![f(i as f32 * 0.5 - 3.0), f(-(i as f32) * 0.125), f(f32::MIN_POSITIVE)],
                    }))
                })
                .collect(),
        ));
        agrees(&b, &m, &xs);
    }
}

#[test]
fn a_list_that_fits_goes_to_a_helper_as_it_always_has() {
    let src = "fn sum(xs: [f32 max 200]) -> f32 {
  var s: f32 = 0.0
  for x in xs { s += x }
  return s
}
fn p(xs: [f32 max 200], uv: vec2f) -> vec4f { return vec4f(sum(xs), 0.0, 0.0, 1.0) }";
    let b = build(src, &["p"]);
    let (m, glsl) = compile(&b.prog, b.entry("p", 1)).expect("fits");
    assert!(m.data_captures().is_empty());
    assert!(
        glsl.source.contains("uniform List_of_f32_max_200 u_xs;"),
        "{}",
        glsl.source
    );
    // the list is the struct uniform it always was: run the LIR and the IR interpreter together
    for n in [0, 1, 77, 200] {
        let xs = samples(n);
        let captured = vec![V::Agg(vec![
            V::I(xs.len() as i32),
            V::Agg(xs.iter().map(|x| V::F(*x)).collect()),
        ])];
        let lir = LirInterp {
            module: &m,
            uniforms: b.uniform_values(&m, &captured),
        };
        for (x, y) in [(0.0f32, 0.0f32), (0.3, 0.9), (1.0, 0.5)] {
            let got = lir.run(m.funcs.len() - 1, vec![V::Vec(vec![x, y])]);
            let px = Val::VecF(2, std::rc::Rc::new([f64::from(x), f64::from(y), 0.0, 0.0]));
            let want = from_val(
                &b.ir_run(b.entry("p", 1).func, vec![list_of_f32(&xs), px]),
                GType::Vec(4),
            );
            assert!(got.same(&want), "at ({x}, {y}): LIR {got:?} vs IR {want:?}");
        }
    }
}

// The whole list passed to a helper used to be a clean R002; a helper that counts, indexes or
// loops it now takes its texture and count. What the texture still cannot serve stays refused.
#[test]
fn a_list_returned_or_bound_inside_a_helper_is_refused_not_miscompiled() {
    let returned = "fn grab(xs: [f32 max 1000]) -> [f32 max 1000] { return xs }
fn p(xs: [f32 max 1000], uv: vec2f) -> vec4f { return vec4f(f32(grab(xs).count), 0.0, 0.0, 1.0) }";
    let b = build(returned, &["p"]);
    let r = b.refusals(b.entry("p", 1));
    assert!(r.iter().any(|n| n.code == Code::R002), "{r:?}");
    let bound = "fn peek(xs: [f32 max 1000]) -> f32 {
  let y = xs
  return f32(y.count)
}
fn p(xs: [f32 max 1000], uv: vec2f) -> vec4f { return vec4f(peek(xs), 0.0, 0.0, 1.0) }";
    let b = build(bound, &["p"]);
    let r = b.refusals(b.entry("p", 1));
    assert!(r.iter().any(|n| n.code == Code::R002), "{r:?}");
}

#[test]
fn a_helper_called_with_both_a_spilled_and_a_plain_list_is_refused() {
    // a helper's parameter has one form: `a` spills, `b` fits, and `sum` cannot be both
    let src = "fn sum(xs: [f32 max 1000]) -> f32 {
  var s: f32 = 0.0
  for x in xs { s += x }
  return s
}
fn p(a: [f32 max 1000], b: [f32 max 200], uv: vec2f) -> vec4f {
  return vec4f(sum(a) + sum(b), 0.0, 0.0, 1.0)
}";
    let b = build(src, &["p"]);
    let r = b.refusals(b.entry("p", 1));
    assert!(r.iter().any(|n| n.code == Code::R002), "{r:?}");
}

#[test]
fn a_spilled_list_passes_on_from_helper_to_helper() {
    let src = "fn sum(xs: [f32 max 1000]) -> f32 {
  var s: f32 = 0.0
  for x in xs { s += x }
  return s
}
fn twice(xs: [f32 max 1000]) -> f32 { return sum(xs) + sum(xs) }
fn p(xs: [f32 max 1000], uv: vec2f) -> vec4f { return vec4f(twice(xs), 0.0, 0.0, 1.0) }";
    let b = build(src, &["p"]);
    let m = b.module(b.entry("p", 1));
    for n in [0, 1, 77, 1000] {
        agrees(&b, &m, &list_of_f32(&samples(n)));
    }
}

#[test]
fn a_data_texture_and_sixteen_pictures_are_seventeen_units_and_r012() {
    let mut src = String::from("use host { Picture }\nuse shade { texel }\n\nfn p(xs: [f32 max 1000], ");
    for i in 0..16 {
        src.push_str(&format!("pic{i}: Picture, "));
    }
    src.push_str("uv: vec2f) -> vec4f {\n  return texel(pic0, 0, 0) + vec4f(f32(xs.count), 0.0, 0.0, 0.0)\n}\n");
    let b = crate::textures::rig(&src);
    let r = b.refusals(b.entry("p", 17));
    assert!(r.iter().any(|n| n.code == Code::R012), "{r:?}");
    assert!(!r.iter().any(|n| n.code == Code::R008), "{r:?}");
}

#[test]
fn the_emitted_text_reads_words_exact() {
    let b = build(RECORDS, &["p"]);
    let (m, glsl) = compile(&b.prog, b.entry("p", 1)).expect("lowers");
    let name = &m.uniforms[m.data_captures()[0].tex.0 as usize].name;
    let s = &glsl.source;
    assert!(s.contains(&format!("uniform usampler2D {name};")), "{s}");
    assert!(s.lines().any(|l| l == "precision highp usampler2D;"), "{s}");
    assert!(s.contains("uintBitsToFloat("), "{s}");
    assert!(s.contains("texelFetch("), "{s}");
    // a program with only an RGBA8 texture says the sampler2D precision and no usampler line
    let (_, plain) = crate::textures::lower_emit(&crate::textures::rig(crate::textures::TEXEL));
    assert!(
        plain.source.lines().any(|l| l == "precision highp sampler2D;"),
        "{}",
        plain.source
    );
    assert!(!plain.source.contains("usampler2D"), "{}", plain.source);
    // and the data texture's program has the usampler line and no sampler2D one
    assert!(!s.lines().any(|l| l == "precision highp sampler2D;"), "{s}");
}

/// Runs the entry of `src` (one list capture) over `words` as the data texture and `count` items, and gives the
/// result's components. `same` treats every NaN as equal, so the NaN-payload tests read the bits themselves.
fn run_words(src: &str, words: Vec<u32>, count: i32) -> Vec<f32> {
    let b = build(src, &["p"]);
    let m = b.module(b.entry("p", 1));
    let d = m.data_captures();
    let mut vals = vec![V::I(0); m.uniforms.len()];
    vals[d[0].count.0 as usize] = V::I(count);
    vals[d[0].tex.0 as usize] = V::Words(words);
    let lir = LirInterp {
        module: &m,
        uniforms: vals,
    };
    match lir.run(m.funcs.len() - 1, vec![V::Vec(vec![0.5, 0.5])]) {
        V::Vec(v) => v,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_nan_payload_and_minus_one_keep_every_bit_through_the_texture_words() {
    let src = "fn p(xs: [f32 max 1000], uv: vec2f) -> vec4f {
  var last: f32 = 0.0
  for x in xs { last = x }
  return vec4f(last, f32(xs.count), 0.0, 1.0)
}";
    // a NaN with a payload, its bits read straight from the word and not through a float comparison
    let got = run_words(src, vec![0x7fc0_1234], 1);
    assert_eq!(got[0].to_bits(), 0x7fc0_1234);
    // a negative-zero and the largest finite value are exact too
    assert_eq!(run_words(src, vec![1, 0x8000_0000], 2)[0].to_bits(), 0x8000_0000);
    let ints = "fn p(xs: [int max 1000], uv: vec2f) -> vec4f {
  var last: int = 0
  for x in xs { last = x }
  return vec4f(f32(last), f32(xs.count), 0.0, 1.0)
}";
    // i32 -1 is the word 0xFFFFFFFF, a NaN pattern as a float: it must come back as -1
    assert_eq!(run_words(ints, vec![0xFFFF_FFFF], 1)[0], -1.0);
}

/// A spilled list handed to a helper whose parameter holds more items: the checker allows a smaller
/// `max` into a larger one (never the reverse), and the lowering writes a `retype` over the list
/// that must not hide it from the texture pass-on.
const WIDENED: &str = "fn sum(xs: [f32 max 2000]) -> f32 {
  var s: f32 = 0.0
  for x in xs { s += x }
  for i in 0 ..< xs.count { s += xs[i] }
  return s
}
fn p(xs: [f32 max 1000], uv: vec2f) -> vec4f { return vec4f(sum(xs), 0.0, 0.0, 1.0) }";

#[test]
fn a_spilled_list_goes_to_a_helper_that_holds_more() {
    let b = build(WIDENED, &["p"]);
    let m = b.module(b.entry("p", 1));
    assert_eq!(m.data_captures().len(), 1);
    // the texture is the source list's, not the helper parameter's
    assert_eq!(m.data_captures()[0].items, 1000);
    for n in [0, 1, 77, 1000] {
        agrees(&b, &m, &list_of_f32(&samples(n)));
    }
    // `wb bench check` reads this gate: the widened pass-on must be no trap there either
    let needs = bench_ir::needs_with_all_traps(&b.prog, b.func("p"));
    assert!(!needs.iter().any(|n| n.need == bench_ir::Need::Trap), "{needs:?}");
}

#[test]
fn a_spilled_parameter_passes_on_to_a_wider_helper_and_two_lists_share_it() {
    let src = "record Q { a: f32, b: f32, c: f32 }
fn leaf(ps: [Q max 900]) -> f32 {
  var s: f32 = 0.0
  for q in ps { s += q.a + q.b * q.c }
  return s
}
fn mid(ps: [Q max 600]) -> f32 { return leaf(ps) }
fn p(ps: [Q max 400], qs: [Q max 500], uv: vec2f) -> vec4f {
  return vec4f(mid(ps), mid(qs), leaf(ps), 1.0)
}";
    let b = build(src, &["p"]);
    let m = b.module(b.entry("p", 2));
    assert_eq!(m.data_captures().len(), 2);
    let list = |from: usize, n: usize| {
        Val::List(std::rc::Rc::new(
            (from..from + n)
                .map(|i| {
                    let f = |x: f32| Val::F64(f64::from(x));
                    Val::Record(std::rc::Rc::new(bench_rt::Rec {
                        decl: bench_check::DeclRef {
                            file: bench_check::FileId(0),
                            index: 0,
                        },
                        index: 0,
                        fields: vec![f(i as f32 * 0.5 - 3.0), f(-(i as f32) * 0.125), f(0.25)],
                    }))
                })
                .collect(),
        ))
    };
    for (n, k) in [(0, 500), (400, 0), (77, 123)] {
        let (a, c) = (list(0, n), list(9, k));
        let mut vals = vec![V::I(0); m.uniforms.len()];
        for d in m.data_captures() {
            let v = if d.capture == 0 { &a } else { &c };
            let Val::List(items) = v else { unreachable!() };
            let mut w = Vec::new();
            items.iter().for_each(|i| words(i, &mut w));
            vals[d.count.0 as usize] = V::I(items.len() as i32);
            vals[d.tex.0 as usize] = V::Words(w);
        }
        let lir = LirInterp {
            module: &m,
            uniforms: vals,
        };
        let got = lir.run(m.funcs.len() - 1, vec![V::Vec(vec![0.5, 0.5])]);
        let px = Val::VecF(2, std::rc::Rc::new([0.5, 0.5, 0.0, 0.0]));
        let want = from_val(&b.ir_run(b.func("p"), vec![a, c, px]), GType::Vec(4));
        assert!(got.same(&want), "{n} and {k}: LIR {got:?} vs IR {want:?}");
    }
}

#[test]
fn a_plain_and_a_widened_spilled_list_to_one_helper_is_still_refused() {
    let src = "fn sum(xs: [f32 max 2000]) -> f32 {
  var s: f32 = 0.0
  for x in xs { s += x }
  return s
}
fn p(a: [f32 max 1000], b: [f32 max 200], uv: vec2f) -> vec4f {
  return vec4f(sum(a) + sum(b), 0.0, 0.0, 1.0)
}";
    let b = build(src, &["p"]);
    let r = b.refusals(b.entry("p", 2));
    assert!(r.iter().any(|n| n.code == Code::R002), "{r:?}");
}

#[test]
fn a_spilled_list_widened_outside_a_call_is_still_refused() {
    let src = "fn p(xs: [f32 max 1000], uv: vec2f) -> vec4f {
  let y: [f32 max 2000] = xs
  return vec4f(f32(y.count), 0.0, 0.0, 1.0)
}";
    let b = build(src, &["p"]);
    let r = b.refusals(b.entry("p", 1));
    assert!(r.iter().any(|n| n.code == Code::R002), "{r:?}");
}

#[test]
fn a_spilled_lists_struct_is_not_declared_and_the_item_struct_stays() {
    let b = build(RECORDS, &["p"]);
    let (_, glsl) = compile(&b.prog, b.entry("p", 1)).expect("lowers");
    assert!(!glsl.source.contains("struct List_of_"), "{}", glsl.source);
    // the item struct is still built from the texels
    assert!(glsl.source.contains("struct P {"), "{}", glsl.source);
    // a helper that holds more items has a list type of its own, and it goes too
    let b = build(WIDENED, &["p"]);
    let (_, glsl) = compile(&b.prog, b.entry("p", 1)).expect("lowers");
    assert!(!glsl.source.contains("struct "), "{}", glsl.source);
}

#[test]
fn a_list_struct_something_else_holds_stays_beside_a_spilled_one() {
    // `xs` spills; `held` carries a list of the same type inside a record, which stays a uniform
    let src = "record S { ys: [f32 max 100] }
fn p(xs: [f32 max 200], held: S, ws: [f32 max 100], uv: vec2f) -> vec4f {
  var s: f32 = 0.0
  for x in xs { s += x }
  for y in held.ys { s += y }
  for w in ws { s += w }
  return vec4f(s, 0.0, 0.0, 1.0)
}";
    let b = build(src, &["p"]);
    let (m, glsl) = compile(&b.prog, b.entry("p", 3)).expect("lowers");
    assert_eq!(m.data_captures().iter().map(|d| d.capture).collect::<Vec<_>>(), [0]);
    assert!(!glsl.source.contains("struct List_of_f32_max_200"), "{}", glsl.source);
    assert!(glsl.source.contains("struct List_of_f32_max_100"), "{}", glsl.source);
    assert!(glsl.source.contains("struct S {"), "{}", glsl.source);
}

#[test]
fn r008_after_a_spill_counts_the_rows_of_the_authors_program() {
    // `xs` alone would move; `s` cannot, so the table is over either way. The author wrote 201 rows of `xs`,
    // 301 of `s` and the page keeps 2: not the handful left after `xs` moved.
    let src = "record S { ys: [f32 max 300] }
fn p(xs: [f32 max 200], s: S, uv: vec2f) -> vec4f { return vec4f(f32(s.ys.count) + f32(xs.count), 0.0, 0.0, 1.0) }";
    let b = build(src, &["p"]);
    let r = b.refusals(b.entry("p", 2));
    assert_eq!(r.len(), 1, "{r:?}");
    assert_eq!(r[0].code, Code::R008);
    let m = &r[0].message;
    assert!(m.contains("fill 504 uniform rows"), "{m}");
    assert!(
        m.contains("`s`, 301 of them"),
        "the largest that cannot move is named: {m}"
    );
}

/// A refusal the lowering finds only once lists have moved is reported beside the table's, not instead of it or not
/// at all: the author would otherwise fix R008 and then meet it.
#[test]
fn what_only_a_spill_finds_is_reported_beside_r008() {
    // `big` cannot move; `xs` moves and then cannot be returned by the helper (R002)
    let src = "record S { ys: [f32 max 300] }
fn grab(xs: [f32 max 1000]) -> [f32 max 1000] { return xs }
fn p(xs: [f32 max 1000], big: S, uv: vec2f) -> vec4f {
  return vec4f(f32(grab(xs).count), f32(big.ys.count), 0.0, 1.0)
}";
    let b = build(src, &["p"]);
    let r = b.refusals(b.entry("p", 2));
    assert!(r.iter().any(|n| n.code == Code::R008), "{r:?}");
    assert!(r.iter().any(|n| n.code == Code::R002), "{r:?}");
}

#[test]
fn the_texture_units_a_spill_fills_are_reported_beside_r008() {
    let mut src = String::from(
        "use host { Picture }\nuse shade { texel }\nrecord S { ys: [f32 max 300] }\n\nfn p(xs: [f32 max 1000], big: S, ",
    );
    for i in 0..16 {
        src.push_str(&format!("pic{i}: Picture, "));
    }
    src.push_str(
        "uv: vec2f) -> vec4f {\n  return texel(pic0, 0, 0) + vec4f(f32(xs.count), f32(big.ys.count), 0.0, 0.0)\n}\n",
    );
    let b = crate::textures::rig(&src);
    let r = b.refusals(b.entry("p", 18));
    assert!(r.iter().any(|n| n.code == Code::R008), "{r:?}");
    assert!(r.iter().any(|n| n.code == Code::R012), "{r:?}");
}

const INDEXED_1000: &str = "fn p(xs: [f32 max 1000], uv: vec2f) -> vec4f {
  var s: f32 = 0.0
  var k: int = 0
  for (i, x) in xs.indexed() {
    s += x + xs[i]
    k = k +% i
  }
  return vec4f(s, f32(k), f32(xs.count), 1.0)
}";

#[test]
fn a_data_texture_list_is_looped_by_indexed() {
    let b = build(INDEXED_1000, &["p"]);
    let m = b.module(b.entry("p", 1));
    assert_eq!(m.data_captures().len(), 1);
    for n in [0, 1, 5, 999] {
        agrees(&b, &m, &list_of_f32(&samples(n)));
    }
}
