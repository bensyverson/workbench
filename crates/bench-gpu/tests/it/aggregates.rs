//! Records, tuples, enums, unions, optionals and bounded lists on the GPU path: each form lowers, verifies, emits and
//! agrees bit for bit with the IR interpreter through the test-only GPU-LIR interpreter, as a value and as a capture
//! (a uniform); the refusals earn their codes, and the uniform table flattens a capture to leaves.

use crate::common::*;
use crate::lir_interp::{LirInterp, V, zero};
use bench_gpu::*;
use bench_rt::Val;

/// A value the IR interpreter holds, as the LIR interpreter holds the type `ty` of module `m`.
fn to_v(m: &Module, v: &Val, ty: GType) -> V {
    match (ty, v) {
        (GType::I32, Val::Enum(_, i)) => V::I(*i as i32),
        (GType::Struct(s), _) => {
            let d = &m.structs[s.0 as usize];
            match (&d.kind, v) {
                (StructKind::Record, Val::Record(r)) => {
                    V::Agg(r.fields.iter().zip(&d.fields).map(|(x, f)| to_v(m, x, f.ty)).collect())
                }
                (StructKind::Tuple, Val::Tuple(items)) => {
                    V::Agg(items.iter().zip(&d.fields).map(|(x, f)| to_v(m, x, f.ty)).collect())
                }
                (StructKind::Optional, Val::None) => V::Agg(vec![V::B(false), zero(m, d.fields[1].ty)]),
                (StructKind::Optional, other) => V::Agg(vec![V::B(true), to_v(m, other, d.fields[1].ty)]),
                (StructKind::Union { cases }, Val::Case(r)) => {
                    let mut out: Vec<V> = d.fields.iter().map(|f| zero(m, f.ty)).collect();
                    out[0] = V::I(r.index as i32);
                    for (slot, x) in cases[r.index as usize].iter().zip(&r.fields) {
                        out[*slot] = to_v(m, x, d.fields[*slot].ty);
                    }
                    V::Agg(out)
                }
                (StructKind::List, Val::List(xs)) => {
                    let GType::Array(a) = d.fields[1].ty else { panic!() };
                    let (elem, len) = (m.arrays[a.0 as usize].elem, m.arrays[a.0 as usize].len as usize);
                    let mut items: Vec<V> = xs.iter().map(|x| to_v(m, x, elem)).collect();
                    items.resize(len, zero(m, elem));
                    V::Agg(vec![V::I(xs.len() as i32), V::Agg(items)])
                }
                other => panic!("{other:?}"),
            }
        }
        _ => from_val(v, ty),
    }
}

fn pixel(x: f32, y: f32) -> Val {
    Val::VecF(2, std::rc::Rc::new([x as f64, y as f64, 0.0, 0.0]))
}

const PIXELS: [(f32, f32); 6] = [(0.0, 0.0), (0.25, 0.75), (0.5, 0.5), (0.9, 0.1), (0.6, 0.4), (1.0, 1.0)];

/// Lowers entry `name` (its `captures` leading parameters are the values of the zero-argument functions `scenes`, run
/// on the IR interpreter), emits it, and holds the LIR interpreter to the IR interpreter on every pixel.
fn agree_with(b: &Built, name: &str, scenes: &[&str]) -> (Module, Glsl) {
    let e = b.entry(name, scenes.len());
    let (m, glsl) = match compile(&b.prog, e) {
        Ok(x) => x,
        Err(f) => panic!("{name} not lowered: {f:?}"),
    };
    let captured: Vec<Val> = scenes.iter().map(|s| b.ir_run(b.func(s), vec![])).collect();
    let uniforms: Vec<V> = m
        .uniforms
        .iter()
        .map(|u| match u.source {
            UniformSource::Capture(i) => to_v(&m, &captured[i], u.ty),
            UniformSource::Param(_) => panic!("these programs read no param"),
        })
        .collect();
    let lir = LirInterp { module: &m, uniforms };
    for (x, y) in PIXELS {
        let got = lir.run(m.funcs.len() - 1, vec![V::Vec(vec![x, y])]);
        let mut args = captured.clone();
        args.push(pixel(x, y));
        let want = from_val(&b.ir_run(e.func, args), m.entry().unwrap().ret);
        assert!(got.same(&want), "{name} at ({x}, {y}): LIR {got:?} vs IR {want:?}");
    }
    (m, glsl)
}

pub(crate) fn agree(src: &str, name: &str) -> (Built, Module, Glsl) {
    let b = build(src, &[name]);
    let (m, g) = agree_with(&b, name, &[]);
    (b, m, g)
}

fn refused(src: &str, name: &str, captures: usize) -> (Built, Vec<NotLowered>) {
    let b = build(src, &[name]);
    let r = b.refusals(b.entry(name, captures));
    (b, r)
}

// ---- records and tuples ----

#[test]
fn a_record_is_a_struct_made_read_and_stored_into() {
    let (_, m, glsl) = agree(
        "record Hit { t: f32, n: vec3f, id: int }
fn hit(x: f32) -> Hit { return Hit(t: x * 2.0, n: vec3f(x, 0.0, 1.0), id: 3) }
fn p(uv: vec2f) -> vec4f {
  var h = hit(uv.x)
  h.t = h.t + uv.y
  h.n.y = 0.5
  let g = hit(1.0)
  return vec4f(h.t, h.n.y, f32(h.id) + g.t, 1.0)
}",
        "p",
    );
    assert_eq!(m.structs.len(), 1);
    assert!(glsl.source.contains("struct Hit {"), "{}", glsl.source);
}

#[test]
fn a_tuple_is_a_struct_of_its_items() {
    agree(
        "fn pair(x: f32) -> (f32, int) { return (x, 2) }
fn p(uv: vec2f) -> vec4f {
  let t = pair(uv.x)
  return vec4f(t.0, f32(t.1), uv.y, 1.0)
}",
        "p",
    );
}

#[test]
fn a_record_holding_records_vectors_and_bools_nests_its_structs() {
    let (_, m, _) = agree(
        "record Inner { a: f32, on: bool }
record Outer { inner: Inner, v: vec2f, k: u32 }
fn make(x: f32) -> Outer { return Outer(inner: Inner(a: x, on: x > 0.5), v: vec2f(x, 1.0), k: 7) }
fn p(uv: vec2f) -> vec4f {
  let o = make(uv.x)
  var r: f32 = 0.0
  if o.inner.on { r = o.inner.a }
  return vec4f(r, o.v.x, f32(o.k), 1.0)
}",
        "p",
    );
    // A struct is listed after the struct its field holds.
    assert_eq!(
        m.structs.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(),
        ["Inner", "Outer"]
    );
}

// ---- enums, unions and match ----

#[test]
fn an_enum_is_an_int_and_match_covers_members_and_the_rest() {
    let (_, m, glsl) = agree(
        "enum Mode { off, dim, full }
fn level(m: Mode) -> f32 {
  match m {
    .off => { return 0.0 }
    .dim => { return 0.5 }
    _ => { return 1.0 }
  }
}
fn p(uv: vec2f) -> vec4f {
  var m = Mode.full
  if uv.x < 0.5 { m = Mode.dim }
  if m == Mode.dim { return vec4f(level(m), level(Mode.off), 0.25, 1.0) }
  return vec4f(level(m), level(Mode.dim), 0.75, 1.0)
}",
        "p",
    );
    assert!(m.structs.is_empty(), "an enum is an int, not a struct");
    assert!(!glsl.source.contains("struct"), "{}", glsl.source);
}

#[test]
fn match_on_an_int_and_with_several_patterns_in_one_arm() {
    agree(
        "enum Mode { a, b, c, d }
fn pick(n: int) -> f32 {
  var r: f32 = 0.0
  match n {
    1 => { r = 0.25 }
    2 => { r = 0.5 }
    _ => { r = 1.0 }
  }
  return r
}
fn grade(m: Mode) -> f32 {
  return match m {
    .a, .b => 0.1
    .c => 0.6
    .d => 0.9
  }
}
fn p(uv: vec2f) -> vec4f {
  return vec4f(pick(1), pick(2) + pick(5), grade(Mode.b) + grade(Mode.d), grade(Mode.c))
}",
        "p",
    );
}

#[test]
fn a_union_is_a_tagged_struct_and_match_binds_a_cases_fields() {
    let (_, m, glsl) = agree(
        "union Shape { circle(r: f32), box(w: f32, h: f32), dot }
fn area(s: Shape) -> f32 {
  return match s {
    .circle(r) => r * r
    .box(w, h) => w * h
    .dot => 0.0
  }
}
fn p(uv: vec2f) -> vec4f {
  let a = Shape.circle(r: uv.x)
  let b = Shape.box(w: 2.0, h: uv.y)
  var c = Shape.dot
  if uv.x > 0.5 { c = a }
  var d: f32 = 0.0
  if c is .circle { d = 1.0 }
  return vec4f(area(a), area(b), area(c), d)
}",
        "p",
    );
    let shape = m
        .structs
        .iter()
        .find(|s| s.source == "Shape")
        .expect("the union's struct");
    assert_eq!(
        shape.fields.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(),
        ["tag", "circle_r", "box_w", "box_h"]
    );
    assert!(glsl.source.contains("int tag;"), "{}", glsl.source);
}

#[test]
fn a_closure_union_that_is_not_recursive_is_a_union() {
    // A function value chosen at run time becomes a closure union (defunctionalization): its cases hold the captures.
    let b = build(
        "fn p(uv: vec2f) -> vec4f {
  let k = uv.x
  let f = if k > 0.5 { (x: f32) => x + k } else { (x: f32) => x * 2.0 }
  return vec4f(f(uv.y), f(0.25), 0.0, 1.0)
}",
        &["p"],
    );
    match lower(&b.prog, b.entry("p", 0)) {
        Ok(m) => {
            let lir = LirInterp {
                module: &m,
                uniforms: vec![],
            };
            for (x, y) in PIXELS {
                let got = lir.run(m.funcs.len() - 1, vec![V::Vec(vec![x, y])]);
                let want = from_val(&b.ir_run(b.func("p"), vec![pixel(x, y)]), GType::Vec(4));
                assert!(got.same(&want), "({x}, {y}): {got:?} vs {want:?}");
            }
            assert!(
                m.structs
                    .iter()
                    .any(|s| matches!(s.kind, StructKind::Union { .. }) && s.source.starts_with("closures")),
                "{:?}",
                m.structs
            );
        }
        Err(f) => panic!("a closure union that is not recursive is GPU-able: {f:?}"),
    }
}

// ---- optionals ----

#[test]
fn an_optional_is_a_present_flag_and_a_payload() {
    let (_, m, _) = agree(
        "record Hit { t: f32 }
fn half(x: f32) -> f32? {
  if x > 0.5 { return x / 2.0 }
  return none
}
fn find(x: f32) -> Hit? {
  if x > 0.4 { return Hit(t: x) }
  return none
}
fn p(uv: vec2f) -> vec4f {
  let a = half(uv.x)
  let h = find(uv.y)
  var t: f32 = -1.0
  if h != none { t = h.t }
  return vec4f(a ?? -1.0, t, (half(0.9) ?? 0.0) + (half(0.1) ?? 0.5), 1.0)
}",
        "p",
    );
    assert!(m.structs.iter().any(|s| s.kind == StructKind::Optional));
}

// ---- bounded lists ----

pub(crate) const DISCS: &str = "record Disc { c: vec2f, r: f32, on: bool }
fn scene() -> [Disc max 16] {
  return [
    Disc(c: vec2f(0.2, 0.3), r: 0.2, on: true),
    Disc(c: vec2f(0.7, 0.6), r: 0.3, on: false),
    Disc(c: vec2f(0.5, 0.5), r: 0.25, on: true),
  ]
}
";

#[test]
fn a_list_literal_for_over_it_and_count_agree() {
    let src = format!(
        "{DISCS}
fn cover(ds: [Disc max 16], q: vec2f) -> f32 {{
  var acc: f32 = 0.0
  for d in ds {{
    if !d.on {{ continue }}
    if length(q - d.c) < d.r {{ acc += 1.0 }}
  }}
  return acc
}}
fn p(uv: vec2f) -> vec4f {{
  let ds = scene()
  return vec4f(cover(ds, uv), f32(ds.count), 0.0, 1.0)
}}"
    );
    let (_, m, glsl) = agree(&src, "p");
    assert!(glsl.source.contains("Disc items[16];"), "{}", glsl.source);
    assert!(m.arrays.iter().any(|a| a.len == 16));
}

#[test]
fn break_and_continue_leave_a_for_over_a_list() {
    let src = format!(
        "{DISCS}
fn p(uv: vec2f) -> vec4f {{
  let ds = scene()
  var first: f32 = -1.0
  var seen: f32 = 0.0
  for d in ds {{
    seen += 1.0
    if !d.on {{ continue }}
    first = d.r
    break
  }}
  return vec4f(first, seen, uv.x, 1.0)
}}"
    );
    agree(&src, "p");
}

#[test]
fn nested_for_loops_over_lists_agree() {
    let src = "fn scene() -> [f32 max 4] { return [0.5, 0.25, 2.0] }
fn p(uv: vec2f) -> vec4f {
  let xs = scene()
  var s: f32 = 0.0
  for a in xs {
    for b in xs {
      if a < b { s += a * b } else { s -= 0.125 }
    }
  }
  return vec4f(s, uv.x, uv.y, 1.0)
}";
    agree(src, "p");
}

#[test]
fn a_list_index_is_allowed_in_a_loop_bounded_by_its_count() {
    let src = format!(
        "{DISCS}
fn p(uv: vec2f) -> vec4f {{
  let ds = scene()
  var s: f32 = 0.0
  for i in 0 ..< ds.count {{ s += ds[i].r * ds[i].c.x }}
  return vec4f(s, uv.x, 0.0, 1.0)
}}"
    );
    agree(&src, "p");
}

#[test]
fn a_list_index_that_a_loop_does_not_bound_is_r007() {
    let src = format!(
        "{DISCS}
fn p(uv: vec2f) -> vec4f {{
  let ds = scene()
  let i = 2
  return vec4f(ds[i].r, ds[1].r, 0.0, 1.0)
}}"
    );
    let (b, r) = refused(&src, "p", 0);
    for text in ["ds[i]", "ds[1]"] {
        assert!(
            r.iter().any(|n| n.code == Code::R007 && b.at(n.span) == text),
            "want R007 at `{text}`, got {:?}",
            r.iter().map(|n| (n.code, b.at(n.span))).collect::<Vec<_>>()
        );
    }
    // A loop over a different list, or one that starts below 0 or ends elsewhere, does not bound it either.
    let src = format!(
        "{DISCS}
fn p(uv: vec2f) -> vec4f {{
  let ds = scene()
  let es = scene()
  var s: f32 = 0.0
  for i in 0 ..< es.count {{ s += ds[i].r }}
  for j in -1 ..< ds.count {{ s += ds[j].r }}
  for k in 0 ..< 3 {{ s += ds[k].r }}
  return vec4f(s, 0.0, 0.0, 1.0)
}}"
    );
    let (b, r) = refused(&src, "p", 0);
    for text in ["ds[i]", "ds[j]", "ds[k]"] {
        assert!(
            r.iter().any(|n| n.code == Code::R007 && b.at(n.span) == text),
            "want R007 at `{text}`, got {:?}",
            r.iter().map(|n| (n.code, b.at(n.span))).collect::<Vec<_>>()
        );
    }
    // A counter that may reach the count (`..< count + 1`), and a list assigned inside or after the loop's bound.
    let src = format!(
        "{DISCS}
fn p(uv: vec2f) -> vec4f {{
  let ds = scene()
  var es = scene()
  var s: f32 = 0.0
  for a in 0 ..< ds.count + 1 {{ s += ds[a].r }}
  for b in 0 ..< es.count {{
    es = scene()
    s += es[b].r
  }}
  return vec4f(s, 0.0, 0.0, 1.0)
}}"
    );
    let (b, r) = refused(&src, "p", 0);
    for text in ["ds[a]", "es[b]"] {
        assert!(
            r.iter().any(|n| n.code == Code::R007 && b.at(n.span) == text),
            "want R007 at `{text}`, got {:?}",
            r.iter().map(|n| (n.code, b.at(n.span))).collect::<Vec<_>>()
        );
    }
}

#[test]
fn a_list_of_unions_of_optionals_and_a_list_widened_to_a_larger_max() {
    agree(
        "union Op { add(v: f32), mul(v: f32), skip }
fn ops() -> [Op max 4] { return [Op.add(v: 0.5), Op.skip, Op.mul(v: 3.0)] }
fn opt() -> [f32? max 3] { return [0.5, none, 2.0] }
fn run(xs: [Op max 8], x: f32) -> f32 {
  var acc = x
  for o in xs {
    acc = match o {
      .add(v) => acc + v
      .mul(v) => acc * v
      .skip => acc
    }
  }
  return acc
}
fn p(uv: vec2f) -> vec4f {
  let small = ops()
  let wide: [Op max 8] = small
  var s: f32 = 0.0
  for o in opt() { s += o ?? 10.0 }
  return vec4f(run(wide, uv.x), s, f32(small.count), 1.0)
}",
        "p",
    );
}

// ---- captures: uniforms ----

#[test]
fn a_captured_list_of_records_is_a_uniform_struct_and_its_leaves_are_flattened() {
    let src = format!(
        "{DISCS}
fn p(ds: [Disc max 16], uv: vec2f) -> vec4f {{
  var acc: f32 = 0.0
  for d in ds {{
    if d.on && length(uv - d.c) < d.r {{ acc += 1.0 }}
  }}
  return vec4f(acc, f32(ds.count), uv.x, 1.0)
}}"
    );
    let b = build(&src, &["p", "scene"]);
    let (m, glsl) = agree_with(&b, "p", &["scene"]);
    assert_eq!(m.uniforms.len(), 1);
    let u = &m.uniforms[0];
    assert_eq!(u.name, "u_ds");
    // count, then 16 items of (vec2f, f32, bool): 1 + 16 * 4 words.
    assert_eq!(m.words(), 1 + 16 * 4);
    assert!(
        glsl.source.contains("uniform List_of_Disc_max_16 u_ds;"),
        "{}",
        glsl.source
    );
    let leaves = m.leaves(u);
    assert_eq!(leaves.len(), 1 + 16 * 3);
    let show = |i: usize| (leaves[i].name.as_str(), leaves[i].ty, leaves[i].offset);
    assert_eq!(show(0), ("u_ds.count", GType::I32, 0));
    assert_eq!(show(1), ("u_ds.items[0].c", GType::Vec(2), 1));
    assert_eq!(show(2), ("u_ds.items[0].r", GType::F32, 3));
    assert_eq!(show(3), ("u_ds.items[0].on", GType::Bool, 4));
    assert_eq!(show(4), ("u_ds.items[1].c", GType::Vec(2), 5));
    assert_eq!(show(leaves.len() - 1), ("u_ds.items[15].on", GType::Bool, 64));
    // Every word is covered once, in order.
    let mut at = 0;
    for l in &leaves {
        assert_eq!(l.offset, at, "{}", l.name);
        at += if let GType::Vec(n) = l.ty { n as u32 } else { 1 };
    }
    assert_eq!(at, m.words());
}

#[test]
fn captured_records_tuples_enums_unions_and_optionals_agree() {
    let src = "record Cfg { gain: f32, mode: Mode, tint: vec3f, pair: (f32, int), bias: f32? }
enum Mode { flat, curved }
union Pick { one(v: f32), two(a: f32, b: f32), nothing }
fn cfg() -> Cfg { return Cfg(gain: 0.5, mode: Mode.curved, tint: vec3f(0.1, 0.2, 0.3), pair: (4.0, 3), bias: 0.75) }
fn cfg2() -> Cfg { return Cfg(gain: 2.0, mode: Mode.flat, tint: vec3f(1.0, 0.0, 0.5), pair: (1.0, 9), bias: none) }
fn pick() -> Pick { return Pick.two(a: 0.25, b: 8.0) }
fn p(c: Cfg, k: Pick, uv: vec2f) -> vec4f {
  var m: f32 = 0.0
  if c.mode == Mode.curved { m = 1.0 }
  let v = match k {
    .one(x) => x
    .two(a, b) => a * b
    .nothing => 0.0
  }
  return vec4f(c.gain * uv.x + m + c.tint.y, c.pair.0 + f32(c.pair.1), (c.bias ?? -1.0) + v, 1.0)
}";
    let b = build(src, &["p", "cfg", "cfg2", "pick"]);
    for scene in ["cfg", "cfg2"] {
        agree_with(&b, "p", &[scene, "pick"]);
    }
}

#[test]
fn a_captured_value_in_an_ordinary_helper_and_a_record_holding_a_list() {
    let src = "record Disc { c: vec2f, r: f32 }
record Scene { discs: [Disc max 4], gain: f32 }
fn scene() -> Scene { return Scene(discs: [Disc(c: vec2f(0.5, 0.5), r: 0.4), Disc(c: vec2f(0.1, 0.9), r: 0.2)], gain: 2.0) }
fn hits(s: Scene, q: vec2f) -> f32 {
  var n: f32 = 0.0
  for d in s.discs { if length(q - d.c) < d.r { n += s.gain } }
  return n
}
fn p(s: Scene, uv: vec2f) -> vec4f { return vec4f(hits(s, uv), f32(s.discs.count), 0.0, 1.0) }";
    let b = build(src, &["p", "scene"]);
    let (m, _) = agree_with(&b, "p", &["scene"]);
    // gain, then a list of 4 records of (vec2f, f32): the discs first, in declaration order.
    assert_eq!(m.words(), (1 + 4 * 3) + 1);
}

// ---- Lens Bench's per-pixel view: a captured [Surface max 16] and a loop over it ----

#[test]
fn the_lens_view_captures_a_list_of_surfaces_and_loops_over_it() {
    let src = "record Optic { power: f32, gap: f32, n: f32 }
fn optics() -> [Optic max 16] {
  return [Optic(power: 0.02, gap: 5.0, n: 1.5), Optic(power: -0.015, gap: 2.0, n: 1.0), Optic(power: 0.01, gap: 3.0, n: 1.6)]
}
fn seen(optics: [Optic max 16], a: vec2f, pt: vec2f, bfl: f32) -> vec2f {
  var ra: f32 = 1.0
  var rb: f32 = 0.0
  var rc: f32 = 0.0
  var rd: f32 = 1.0
  var last: f32 = 1.0
  for o in optics {
    let c2 = rc - o.power * ra
    let d2 = rd - o.power * rb
    let g = o.gap / o.n
    ra = ra + g * c2
    rb = rb + g * d2
    rc = c2
    rd = d2
    last = o.n
  }
  let g = bfl / last
  ra = ra + g * rc
  rb = rb + g * rd
  let slope = (pt - a * ra) / rb
  return a - slope * 1000.0
}
fn view(optics: [Optic max 16], pt: vec2f) -> vec4f {
  let c = seen(optics, vec2f(3.0, 0.0), pt, 40.0)
  return vec4f(c.x * 0.001, c.y * 0.001, 0.5, 1.0)
}";
    let b = build(src, &["view", "optics"]);
    let (m, glsl) = agree_with(&b, "view", &["optics"]);
    assert_eq!(m.uniforms.len(), 1);
    assert_eq!(m.uniforms[0].leaf, "optics");
    assert!(glsl.source.contains("Optic o = optics.items[i];"), "{}", glsl.source);
}

// ---- goldens ----

#[test]
fn the_aggregate_shader_is_emitted_to_its_golden() {
    let src = "record Disc { c: vec2f, r: f32, on: bool }
union Mark { ring(w: f32), fill, blank }
enum Mode { soft, hard }
fn mark(d: Disc, m: Mode) -> Mark {
  if m == Mode.hard { return Mark.fill }
  if d.r > 0.2 { return Mark.ring(w: d.r * 0.5) }
  return Mark.blank
}
fn weight(k: Mark) -> f32 {
  return match k {
    .ring(w) => w
    .fill => 1.0
    .blank => 0.0
  }
}
fn view(ds: [Disc max 4], gain: f32?, uv: vec2f) -> vec4f {
  var acc: f32 = 0.0
  for d in ds {
    if !d.on { continue }
    if length(uv - d.c) < d.r { acc += weight(mark(d, Mode.soft)) }
  }
  for i in 0 ..< ds.count { acc += ds[i].r * 0.0625 }
  return vec4f(acc * (gain ?? 1.0), f32(ds.count), 0.0, 1.0)
}";
    let b = build(src, &["view"]);
    let (_, glsl) = compile(&b.prog, b.entry("view", 2)).expect("lowers");
    golden("aggregates.glsl", &glsl.source);
    golden("aggregates.linemap", &glsl.show_line_map());
}

// ---- refusals ----

#[test]
fn a_recursive_type_never_reaches_the_gpu() {
    let (b, r) = refused(
        "union Tree { leaf(v: f32), node(kids: [Tree max 2]) }
fn depth(t: Tree) -> f32 {
  return match t {
    .leaf(v) => v
    .node(k) => 1.0
  }
}
fn p(uv: vec2f) -> vec4f { return vec4f(depth(Tree.leaf(v: uv.x)), 0.0, 0.0, 1.0) }",
        "p",
        0,
    );
    assert!(
        r.iter()
            .any(|n| n.code == Code::R002 && n.message.contains("recursive")),
        "{:?}",
        r.iter().map(|n| (n.code, &n.message, b.at(n.span))).collect::<Vec<_>>()
    );
}

#[test]
fn a_record_with_an_f64_field_is_r001_and_an_unbounded_list_is_r002() {
    let (_, r) = refused(
        "record R { x: f64, y: f32 }
fn p(r: R, uv: vec2f) -> vec4f { return vec4f(r.y, 0.0, 0.0, 1.0) }",
        "p",
        1,
    );
    assert!(r.iter().any(|n| n.code == Code::R001), "{r:?}");
    let (_, r) = refused(
        "fn p(xs: [f32], uv: vec2f) -> vec4f { return vec4f(f32(xs.count), 0.0, 0.0, 1.0) }",
        "p",
        1,
    );
    assert!(
        r.iter().any(|n| n.code == Code::R002 && n.message.contains("max")),
        "{r:?}"
    );
}

#[test]
fn comparing_two_records_or_optionals_is_refused() {
    let (b, r) = refused(
        "record P { a: f32 }
fn p(uv: vec2f) -> vec4f {
  let a = P(a: uv.x)
  let b = P(a: 1.0)
  var s: f32 = 0.0
  if a == b { s = 1.0 }
  return vec4f(s, 0.0, 0.0, 1.0)
}",
        "p",
        0,
    );
    assert!(
        r.iter()
            .any(|n| n.code == Code::R002 && b.at(n.span).contains("a == b")),
        "{:?}",
        r.iter().map(|n| (n.code, b.at(n.span))).collect::<Vec<_>>()
    );
}

#[test]
fn a_capture_past_the_uniform_limit_moves_into_a_data_texture() {
    // A Disc (a vec2f, an f32, a bool) packs into one row; a list is its count (one row, padded) then a row an item.
    // 75 Discs are 76 rows, though counted a slot per leaf they were 226 (over the promised 224).
    // A list capture past the limit used to be R008; it moves into a data texture (`data_textures.rs`), and only
    // what cannot move still overflows.
    let body = "record Disc { c: vec2f, r: f32, on: bool }
fn p(ds: [Disc max MAX], uv: vec2f) -> vec4f { return vec4f(f32(ds.count), uv.x, 0.0, 1.0) }";
    let ok = build(&body.replace("MAX", "75"), &["p"]);
    let m = ok.module(ok.entry("p", 1));
    assert_eq!(m.uniform_rows(), 1 + 75);
    // The real limit is 224 rows less the host's two: 221 Discs and the count fill 222, still a uniform; 222 Discs
    // are one past, so the list is held in a data texture and only its count is a uniform.
    let edge = build(&body.replace("MAX", "221"), &["p"]);
    let m = edge.module(edge.entry("p", 1));
    assert_eq!(m.uniform_rows(), 222);
    assert!(m.data_captures().is_empty());
    let over = build(&body.replace("MAX", "222"), &["p"]);
    let m = over.module(over.entry("p", 1));
    assert_eq!(m.data_captures().len(), 1);
    assert_eq!(m.uniform_rows(), 1);
    // what cannot move (a list in a record) is still R008, naming the largest
    let held = "record Disc { c: vec2f, r: f32, on: bool }
record Scene { ds: [Disc max 222] }
fn p(s: Scene, uv: vec2f) -> vec4f { return vec4f(f32(s.ds.count), uv.x, 0.0, 1.0) }";
    let (_, r) = refused(held, "p", 1);
    let found = r.iter().find(|n| n.code == Code::R008).expect("R008");
    assert!(found.message.contains("225"), "{}", found.message);
    assert!(found.message.contains("`s`"), "{}", found.message);
    assert_eq!(r.len(), 1, "{r:?}");
}

// ---- the verifier's new invariants ----

fn tiny(structs: Vec<StructDef>, arrays: Vec<ArrayDef>, ret: GType, value: Expr) -> Module {
    let span = bench_ir::SrcSpan::new(0, 0, 1);
    Module {
        uniforms: vec![],
        structs,
        arrays,
        funcs: vec![Func {
            name: "f".into(),
            source: "f".into(),
            span,
            vars: vec![Var {
                name: "uv".into(),
                ty: GType::Vec(2),
            }],
            params: 1,
            ret,
            body: vec![Stmt {
                span,
                kind: StmtKind::Return(value),
            }],
        }],
    }
}

fn node(ty: GType, kind: ExprKind) -> Expr {
    Expr {
        ty,
        span: bench_ir::SrcSpan::new(0, 0, 1),
        kind,
    }
}

fn pair_def(name: &str, a: GType, b: GType) -> StructDef {
    StructDef {
        name: name.into(),
        source: name.into(),
        kind: StructKind::Record,
        fields: vec![
            StructField {
                name: "a".into(),
                ty: a,
            },
            StructField {
                name: "b".into(),
                ty: b,
            },
        ],
    }
}

#[test]
fn the_verifier_holds_the_new_nodes_to_their_types() {
    let s0 = GType::Struct(StructId(0));
    let f = |x: f32| node(GType::F32, ExprKind::F32(x));
    let good = node(
        s0,
        ExprKind::MakeStruct(vec![f(1.0), node(GType::I32, ExprKind::I32(2))]),
    );
    let defs = || vec![pair_def("Pair", GType::F32, GType::I32)];
    let rules = |m: &Module| verify(m).iter().map(|x| x.rule).collect::<Vec<_>>();

    assert_eq!(rules(&tiny(defs(), vec![], s0, good.clone())), vec![]);
    // A field past the struct (Y003); a field of a non-struct (Y001); the field of the wrong type (Y001).
    let past = node(GType::F32, ExprKind::Field(Box::new(good.clone()), 2));
    assert!(rules(&tiny(defs(), vec![], GType::F32, past)).contains(&Rule::Y003));
    let of_scalar = node(GType::F32, ExprKind::Field(Box::new(f(1.0)), 0));
    assert!(rules(&tiny(defs(), vec![], GType::F32, of_scalar)).contains(&Rule::Y001));
    let wrong = node(GType::F32, ExprKind::Field(Box::new(good.clone()), 1));
    assert!(rules(&tiny(defs(), vec![], GType::F32, wrong)).contains(&Rule::Y001));
    // A struct built from the wrong field types or too few (Y001).
    let bad = node(s0, ExprKind::MakeStruct(vec![f(1.0), f(2.0)]));
    assert!(rules(&tiny(defs(), vec![], s0, bad)).contains(&Rule::Y001));
    let short = node(s0, ExprKind::MakeStruct(vec![f(1.0)]));
    assert!(rules(&tiny(defs(), vec![], s0, short)).contains(&Rule::Y001));
    // An index of a non-array, by a non-int, and an array built with the wrong length (Y001).
    let a0 = GType::Array(ArrayId(0));
    let arrays = || {
        vec![ArrayDef {
            elem: GType::F32,
            len: 2,
        }]
    };
    let arr = node(a0, ExprKind::MakeArray(vec![f(1.0), f(2.0)]));
    let ix = node(
        GType::F32,
        ExprKind::Index(Box::new(arr.clone()), Box::new(node(GType::I32, ExprKind::I32(1)))),
    );
    // (a bare array is only a field, so wrap the read in a struct-free function: the array is built and indexed in place)
    assert!(!rules(&tiny(defs(), arrays(), GType::F32, ix)).contains(&Rule::Y001));
    let by_float = node(GType::F32, ExprKind::Index(Box::new(arr.clone()), Box::new(f(1.0))));
    assert!(rules(&tiny(defs(), arrays(), GType::F32, by_float)).contains(&Rule::Y001));
    let short_arr = node(a0, ExprKind::MakeArray(vec![f(1.0)]));
    let from_short = node(
        GType::F32,
        ExprKind::Index(Box::new(short_arr), Box::new(node(GType::I32, ExprKind::I32(0)))),
    );
    assert!(rules(&tiny(defs(), arrays(), GType::F32, from_short)).contains(&Rule::Y001));
    let of_scalar_index = node(
        GType::F32,
        ExprKind::Index(Box::new(f(1.0)), Box::new(node(GType::I32, ExprKind::I32(0)))),
    );
    assert!(rules(&tiny(defs(), arrays(), GType::F32, of_scalar_index)).contains(&Rule::Y001));
}

#[test]
fn the_verifier_holds_struct_definitions_to_theirs() {
    let s = |i: u32| GType::Struct(StructId(i));
    let zero_of = |ty| node(ty, ExprKind::Zero);
    let rules = |m: &Module| verify(m).iter().map(|x| x.rule).collect::<Vec<_>>();
    // A struct that holds one listed after it, or itself (Y006).
    let later = vec![pair_def("A", s(1), GType::F32), pair_def("B", GType::F32, GType::F32)];
    assert!(rules(&tiny(later, vec![], s(1), zero_of(s(1)))).contains(&Rule::Y006));
    let itself = vec![pair_def("A", s(0), GType::F32)];
    assert!(rules(&tiny(itself, vec![], s(0), zero_of(s(0)))).contains(&Rule::Y006));
    // A field of a type that does not exist (Y003); an illegal or repeated field or struct name (Y007).
    let missing = vec![pair_def("A", s(5), GType::F32)];
    assert!(rules(&tiny(missing, vec![], GType::F32, node(GType::F32, ExprKind::F32(0.0)))).contains(&Rule::Y003));
    let mut dup = pair_def("A", GType::F32, GType::F32);
    dup.fields[1].name = "a".into();
    assert!(
        rules(&tiny(
            vec![dup],
            vec![],
            GType::F32,
            node(GType::F32, ExprKind::F32(0.0))
        ))
        .contains(&Rule::Y007)
    );
    let mut keyword = pair_def("A", GType::F32, GType::F32);
    keyword.fields[0].name = "float".into();
    assert!(
        rules(&tiny(
            vec![keyword],
            vec![],
            GType::F32,
            node(GType::F32, ExprKind::F32(0.0))
        ))
        .contains(&Rule::Y007)
    );
    let named = vec![pair_def("vec3", GType::F32, GType::F32)];
    assert!(rules(&tiny(named, vec![], GType::F32, node(GType::F32, ExprKind::F32(0.0)))).contains(&Rule::Y007));
    // Two structs may not compare with `==`, so a lowering that wrote one is caught (Y001).
    let eq = node(
        GType::Bool,
        ExprKind::Binary(BinOp::Eq, Box::new(zero_of(s(0))), Box::new(zero_of(s(0)))),
    );
    let defs = vec![pair_def("A", GType::F32, GType::F32)];
    assert!(rules(&tiny(defs, vec![], GType::Bool, eq)).contains(&Rule::Y001));
}
