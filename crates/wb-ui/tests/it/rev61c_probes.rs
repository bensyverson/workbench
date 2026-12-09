//! rev61c's probes of the surface node (5dcf4ef5): what the uniform words are against the uniform table, read by the
//! table's own names (the lambda's local names), not by the code's own offsets.

use crate::common;
use bench_check::Checked;
use std::collections::HashMap;
use wb_abi::schema::{VIEW_NODE_BASE, VIEW_NODE_SPAN};
use wb_abi::{GpuTable, Request};
use wb_ui::lower::Options;
use wb_ui::node::Node;
use wb_ui::read::Reader;
use wb_ui::surface::Surfaces;
use wb_ui::view::View;

const SRC: &str = r#"bench 1
use view { Node, el, text, surface }

record Mark { n: int }
pub builder Pic { gain: Param<f64> }
pub language Pic {
  fn init(p: Pic) -> Mark { return Mark(n: 0) }
}
pub let pic = Pic().gain(param(2.0, in: 0.0...40.0))

fn order(p: Pic) -> Node {
  let a = f32(p.gain.value) + 1.0
  let b = f32(p.gain.value) * 10.0
  return el(.div, .(), [surface((uv) => vec4f(b, a, uv.x, 1.0), .())])
}
fn order_pic() -> Node { return order(pic) }


fn mixed(p: Pic) -> Node {
  let v = vec2f(f32(p.gain.value), 7.0)
  let n = int(p.gain.value) + 100
  let t = p.gain.value > 1.0
  let w = f32(p.gain.value) * 0.5
  return el(.div, .(), [surface((uv) => vec4f(v.x + w, v.y, f32(n), if t { 1.0 } else { 0.0 }), .())])
}
fn mixed_pic() -> Node { return mixed(pic) }

fn shade(uv: vec2f, k: f32) -> vec4f { return vec4f(uv.x * k, uv.y, 0.0, 1.0) }
fn one(k: f32) -> Node { return surface((uv) => shade(uv, k), .()) }
fn two() -> Node { return el(.div, .(), [one(1.0), one(5.0)]) }

"#;

fn node(ck: &Checked, name: &str) -> Node {
    let v = common::run(ck, name);
    Reader::new(ck).node(&v).unwrap_or_else(|e| panic!("{e:?}"))
}

/// Programs (GLSL and table), draws (program, words as floats) and refusals of one update.
type Updated = (Vec<(String, GpuTable)>, Vec<(u32, Vec<f32>)>, Vec<String>);

/// The requests of one update of `name`, every canvas sized 20 by 10.
fn update(name: &str) -> Updated {
    update_in(SRC, name)
}

fn update_in(src: &str, name: &str) -> Updated {
    let ck = bench_check::check("views.bench", src, &bench_check::MemorySources::new());
    assert!(
        ck.ok(),
        "{:#?}",
        ck.diagnostics
            .iter()
            .map(|d| format!("{} {}", d.diagnostic.code, d.diagnostic.message))
            .collect::<Vec<_>>()
    );
    let mut v = View::new(1, VIEW_NODE_BASE, VIEW_NODE_SPAN);
    v.render(&node(&ck, name), None, &Options::default()).expect("fits");
    let sizes: HashMap<u32, (u32, u32)> = v.canvases().iter().map(|c| (c.id, (20, 10))).collect();
    let mut gpu = Surfaces::new();
    let out = gpu.update(0, &ck, &v, &|id| sizes.get(&id).copied());
    let mut programs = Vec::new();
    let mut draws = Vec::new();
    for r in out.requests {
        match r {
            Request::GpuProgram { glsl, table, .. } => programs.push((glsl, GpuTable::decode(&table).expect("table"))),
            Request::GpuDraw { program, words, .. } => {
                draws.push((program, words.iter().map(|w| f32::from_bits(*w)).collect()))
            }
            _ => {}
        }
    }
    (programs, draws, out.refused.into_iter().map(|r| r.message).collect())
}

/// The first word of the uniform named `name` in the draw's words, counting the table's own sizes.
fn word_of(t: &GpuTable, words: &[f32], name: &str) -> Vec<f32> {
    let mut at = 0usize;
    for u in &t.uniforms {
        let n = (u.size * u.len) as usize;
        if u.name == name {
            return words[at..at + n].to_vec();
        }
        at += n;
    }
    panic!(
        "no uniform {name} in {:?}",
        t.uniforms.iter().map(|u| &u.name).collect::<Vec<_>>()
    );
}

#[test]
fn each_capture_is_written_to_the_uniform_of_its_own_name() {
    let (ps, ds, refused) = update("order_pic");
    assert!(refused.is_empty(), "{refused:?}");
    let t = &ps[0].1;
    // gain 2.0: a = 3, b = 20 (the lambda reads b before a, and declares a first)
    assert_eq!(word_of(t, &ds[0].1, "u_a"), [3.0]);
    assert_eq!(word_of(t, &ds[0].1, "u_b"), [20.0]);
}

#[test]
fn captures_of_each_type_land_on_their_own_names() {
    let (ps, ds, refused) = update("mixed_pic");
    assert!(refused.is_empty(), "{refused:?}");
    let t = &ps[0].1;
    assert_eq!(word_of(t, &ds[0].1, "u_v"), [2.0, 7.0]);
    assert_eq!(word_of(t, &ds[0].1, "u_w"), [1.0]);
}

#[test]
fn two_canvases_of_one_lambda_share_a_program_and_each_has_its_own_words() {
    let (ps, ds, refused) = update("two");
    assert!(refused.is_empty(), "{refused:?}");
    assert_eq!(ps.len(), 1);
    assert_eq!(ds.len(), 2);
    let t = &ps[0].1;
    assert_eq!(word_of(t, &ds[0].1, "u_k"), [1.0]);
    assert_eq!(word_of(t, &ds[1].1, "u_k"), [5.0]);
}

/// A file with one lambda that captures a local function (the checker accepts it; the IR lowering says "internal: a
/// lambda shape with fewer function captures than the lambda has") beside one that is plain. The lowering is of the
/// whole file, so the plain surface is refused too.
const WITH_BAD_NEIGHBOR: &str = r#"bench 1
use view { Node, el, text, surface }

record Mark { n: int }
pub builder Pic { gain: Param<f64> }
pub language Pic {
  fn init(p: Pic) -> Mark { return Mark(n: 0) }
}
pub let pic = Pic().gain(param(2.0, in: 0.0...40.0))

fn plain(p: Pic) -> Node {
  let a = f32(p.gain.value) + 1.0
  return el(.div, .(), [surface((uv) => vec4f(a, uv.y, uv.x, 1.0), .())])
}
fn plain_pic() -> Node { return plain(pic) }

fn middle(p: Pic) -> Node {
  let a = f32(p.gain.value) + 1.0
  let twice = (x: f32) => x * 2.0
  return el(.div, .(), [surface((uv) => vec4f(twice(a), uv.y, uv.x, 1.0), .())])
}
fn middle_pic() -> Node { return middle(pic) }
"#;

#[test]
fn red_probe_one_unlowerable_lambda_does_not_refuse_the_plain_surfaces_of_the_file() {
    let (ps, ds, refused) = update_in(WITH_BAD_NEIGHBOR, "plain_pic");
    assert!(refused.is_empty(), "{refused:?}");
    assert_eq!((ps.len(), ds.len()), (1, 1));
}

#[test]
fn the_lambda_that_captures_a_function_is_refused_by_name_and_only_it() {
    let (ps, ds, refused) = update_in(WITH_BAD_NEIGHBOR, "middle_pic");
    assert!(
        refused.iter().any(|m| m.contains("captures a function `twice`")),
        "{refused:?}"
    );
    assert_eq!((ps.len(), ds.len()), (0, 0));
}

const WHOLE: &str = r#"bench 1
use view { Node, el, surface }
fn shade(uv: vec2f) -> vec4f { return vec4f(uv.x, uv.y, 0.0, 1.0) }
fn whole() -> Node { return el(.svg, .(), [surface((uv) => shade(uv), .())]) }
"#;

#[test]
fn red_probe_a_surface_with_no_rectangle_in_a_frame_shows_the_frames_own_units() {
    // DESIGN QUESTION, not a defect of the code as documented (wb-ui README: none given is the unit square): [gpu.pixel] says
    // the input is in the surface's own units, and a surface with no rectangle fills the whole frame (x from -1 to 1 here),
    // yet the shader gets the unit square, so the picture is squeezed to the frame while its units are not the frame's
    let ck = common::checked(WHOLE);
    let extent = wb_ui::node::Extent {
        min: [-1.0, 0.0],
        max: [1.0, 1.0],
        y_up: true,
        fit: Default::default(),
    };
    let landed = wb_ui::land::land(&node(&ck, "whole"), Some(&extent), &Options::default());
    let mut v = View::new(1, VIEW_NODE_BASE, VIEW_NODE_SPAN);
    v.show(landed.dom).expect("fits");
    let id = v.canvases()[0].id;
    let mut gpu = Surfaces::new();
    let out = gpu.update(0, &ck, &v, &|i| (i == id).then_some((20, 10)));
    let w = out
        .requests
        .iter()
        .find_map(|r| match r {
            Request::GpuDraw { words, .. } => Some(words.iter().map(|w| f32::from_bits(*w)).collect::<Vec<_>>()),
            _ => None,
        })
        .expect("a draw");
    assert_eq!(w[w.len() - 4..], [-1.0, 0.0, 2.0, 1.0], "the frame words");
}

#[test]
fn equality_on_a_node_holding_a_surface_is_false_even_with_itself() {
    // [gpu.surface-value]: `==` on a Node is refused by the checker (leaf LTzeRe), the one type that may hold a surface,
    // because the run answers false for a function with itself; the doc of `Surface`'s `PartialEq` ("the same lambda
    // with equal captures") holds nothing
    let ck = common::checked(SRC);
    for body in [
        "let s = one(1.0)\n  return s == s",
        "let s = text(\"x\")\n  return s == s",
    ] {
        let refused = bench_check::check(
            "views.bench",
            &format!("{SRC}fn same() -> bool {{\n  {body}\n}}\n"),
            &bench_check::MemorySources::new(),
        );
        assert!(
            refused.diagnostics.iter().any(|d| d.diagnostic.code == "A036"),
            "a Node is compared: {body}"
        );
    }
    let n = node(&ck, "two");
    assert!(n != n.clone(), "a surface node is not equal to its own clone");
}
