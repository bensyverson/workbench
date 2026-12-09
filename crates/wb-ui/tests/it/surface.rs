//! The `surface` node: read from a render, lowered to a marked canvas, and drawn through the GPU requests
//! (`GpuProgram` once, `GpuDraw` when the inputs change). The page is not here: the requests are read as data.

use crate::common;
use bench_check::Checked;
use std::collections::HashMap;
use wb_abi::schema::{VIEW_NODE_BASE, VIEW_NODE_SPAN};
use wb_abi::{GpuTable, Patch, Request};
use wb_ui::land::land;
use wb_ui::lower::Options;
use wb_ui::node::{Extent, Node};
use wb_ui::read::Reader;
use wb_ui::surface::Surfaces;
use wb_ui::view::View;

/// A Program with a gain param, a `gpu` lambda that captures it as an `f32` local and one that reads a top-level
/// param; `GAIN` and `SHADE` are the two things a test changes (a param's literal, a build's shader).
fn source(gain: &str, shade: &str) -> String {
    format!(
        r#"bench 1
use view {{ Node, el, surface }}

record Mark {{ n: int }}
pub builder Pic {{ gain: Param<f64> }}
pub language Pic {{
  fn init(p: Pic) -> Mark {{ return Mark(n: 0) }}
}}
pub let pic = Pic().gain(param({gain}, in: 0.0...4.0))

let spin = param(0.25, in: 0.0...1.0)

fn shade(uv: vec2f, k: f32) -> vec4f {{
  {shade}
}}

fn captured(p: Pic) -> Node {{
  let k = f32(p.gain.value)
  return el(.div, .(), [surface((uv) => shade(uv, k), .(x: 0.0, y: 0.0, width: 1.0, height: 1.0))])
}}

fn param_read() -> Node {{
  return el(.div, .(), [surface((uv) => shade(uv, f32(spin.value)), .())])
}}

fn framed_node(p: Pic) -> Node {{
  let k = f32(p.gain.value)
  return el(.svg, .(), [surface((uv) => shade(uv, k), .(x: 0.5, y: 0.25, width: 1.0, height: 0.5))])
}}

fn refused(p: Pic) -> Node {{
  let k = p.gain.value
  return el(.div, .(), [surface((uv) => vec4f(uv.x, uv.y, f32(k * 2.0), 1.0), .())])
}}
fn captured_pic() -> Node {{ return captured(pic) }}
fn framed_pic() -> Node {{ return framed_node(pic) }}
fn refused_pic() -> Node {{ return refused(pic) }}
"#
    )
}

const WAVE: &str = "return vec4f(uv.x * k, uv.y, 0.0, 1.0)";
const OTHER: &str = "return vec4f(uv.y * k, uv.x, 0.5, 1.0)";

struct Rig {
    ck: Checked,
}

impl Rig {
    fn new(gain: &str, shade: &str) -> Rig {
        Rig {
            ck: common::checked(&source(gain, shade)),
        }
    }
    fn node(&self, name: &str) -> Node {
        let v = common::run(&self.ck, name);
        Reader::new(&self.ck).node(&v).unwrap_or_else(|e| panic!("{e:?}"))
    }
}

fn view() -> View {
    View::new(1, VIEW_NODE_BASE, VIEW_NODE_SPAN)
}

fn sized(of: &[(u32, (u32, u32))]) -> impl Fn(u32) -> Option<(u32, u32)> + use<> {
    let m: HashMap<u32, (u32, u32)> = of.iter().copied().collect();
    move |id| m.get(&id).copied()
}

/// The canvas the view holds: its id.
fn canvas_id(v: &View) -> u32 {
    let c = v.canvases();
    assert_eq!(c.len(), 1, "one canvas");
    c[0].id
}

fn programs(rs: &[Request]) -> Vec<(u32, String, GpuTable)> {
    rs.iter()
        .filter_map(|r| match r {
            Request::GpuProgram { id, glsl, table } => {
                Some((*id, glsl.clone(), GpuTable::decode(table).expect("a table")))
            }
            _ => None,
        })
        .collect()
}

fn draws(rs: &[Request]) -> Vec<(u32, u32, u32, u32, Vec<u32>)> {
    rs.iter()
        .filter_map(|r| match r {
            Request::GpuDraw {
                program,
                node,
                width,
                height,
                words,
            } => Some((*program, *node, *width, *height, words.clone())),
            _ => None,
        })
        .collect()
}

fn f(bits: u32) -> f32 {
    f32::from_bits(bits)
}

#[test]
fn a_surface_is_read_with_its_shader_and_its_attributes() {
    let rig = Rig::new("1.5", WAVE);
    let Node::El(div) = rig.node("captured_pic") else {
        panic!("a div")
    };
    let Node::Surface(s) = &div.kids[0] else {
        panic!("a surface, got {:?}", div.kids[0])
    };
    assert!(matches!(s.shader, bench_rt::Val::Func(_)), "{:?}", s.shader);
    assert_eq!(s.attrs.get("width"), Some(&wb_ui::node::Value::Num(1.0)));
}

#[test]
fn a_surface_lowers_to_a_canvas_marked_for_its_size_and_draws_once_sized() {
    let rig = Rig::new("1.5", WAVE);
    let mut v = view();
    let rendered = v
        .render(&rig.node("captured_pic"), None, &Options::default())
        .expect("fits");
    let id = canvas_id(&v);
    assert!(
        rendered
            .patches
            .iter()
            .any(|p| matches!(p, Patch::Create { id: i, svg: false, tag, .. } if *i == id && tag == "canvas")),
        "{:?}",
        rendered.patches
    );
    assert!(
        rendered.patches.contains(&Patch::MarkBox { id }),
        "{:?}",
        rendered.patches
    );

    let mut gpu = Surfaces::new();
    // the page has not said how big the canvas is: nothing to draw yet, and no program is sent early
    let none = gpu.update(0, &rig.ck, &v, &sized(&[]));
    assert!(none.requests.is_empty(), "{:?}", none.requests);

    let first = gpu.update(0, &rig.ck, &v, &sized(&[(id, (300, 200))]));
    let ps = programs(&first.requests);
    let ds = draws(&first.requests);
    assert_eq!(ps.len(), 1, "{:?}", first.requests);
    assert_eq!(ds.len(), 1, "{:?}", first.requests);
    assert!(ps[0].1.starts_with("#version 300 es"), "{}", ps[0].1);
    assert!(
        ps[0].1.contains("uniform vec4 wb_frame;"),
        "the pixel is in the surface's frame"
    );
    // the program goes before its draw, in one frame
    let at = |pred: fn(&Request) -> bool| first.requests.iter().position(pred).expect("present");
    assert!(at(|r| matches!(r, Request::GpuProgram { .. })) < at(|r| matches!(r, Request::GpuDraw { .. })));
    let (program, node, w, h, words) = &ds[0];
    assert_eq!((*program, *node, *w, *h), (ps[0].0, id, 300, 200));
    // the table says what the words are: the captured gain, then the resolution and the frame
    let names: Vec<(&str, u32)> = ps[0]
        .2
        .uniforms
        .iter()
        .map(|u| (u.name.as_str(), u.size * u.len))
        .collect();
    assert_eq!(names, [("u_k", 1), ("wb_resolution", 2), ("wb_frame", 4)]);
    assert_eq!(words.len(), ps[0].2.words());
    assert_eq!(f(words[0]), 1.5);
    assert_eq!((f(words[1]), f(words[2])), (300.0, 200.0));
    // an unframed surface shows its own rectangle, y down as CSS does: from (0, 1) with a step of (1, -1)
    assert_eq!(
        [f(words[3]), f(words[4]), f(words[5]), f(words[6])],
        [0.0, 1.0, 1.0, -1.0]
    );
}

#[test]
fn a_changed_param_draws_again_with_new_words_and_no_new_program() {
    let a = Rig::new("1.5", WAVE);
    let mut v = view();
    v.render(&a.node("captured_pic"), None, &Options::default())
        .expect("fits");
    let id = canvas_id(&v);
    let mut gpu = Surfaces::new();
    let size = sized(&[(id, (300, 200))]);
    let first = gpu.update(0, &a.ck, &v, &size);
    let program = programs(&first.requests)[0].0;

    // a slider moved: the text's literal changed, the shader did not
    let b = Rig::new("2.5", WAVE);
    let patches = v
        .render(&b.node("captured_pic"), None, &Options::default())
        .expect("fits")
        .patches;
    assert!(patches.is_empty(), "the canvas is kept as it is: {patches:?}");
    assert_eq!(canvas_id(&v), id);
    let second = gpu.update(0, &b.ck, &v, &size);
    assert!(programs(&second.requests).is_empty(), "{:?}", second.requests);
    let ds = draws(&second.requests);
    assert_eq!(ds.len(), 1, "{:?}", second.requests);
    assert_eq!((ds[0].0, ds[0].1, ds[0].2, ds[0].3), (program, id, 300, 200));
    assert_eq!(f(ds[0].4[0]), 2.5);

    // nothing changed: nothing is asked of the page
    let third = gpu.update(0, &b.ck, &v, &size);
    assert!(third.requests.is_empty(), "{:?}", third.requests);
}

#[test]
fn a_new_size_draws_again_and_a_new_build_makes_a_new_program() {
    let a = Rig::new("1.5", WAVE);
    let mut v = view();
    v.render(&a.node("captured_pic"), None, &Options::default())
        .expect("fits");
    let id = canvas_id(&v);
    let mut gpu = Surfaces::new();
    let first = gpu.update(0, &a.ck, &v, &sized(&[(id, (300, 200))]));
    let program = programs(&first.requests)[0].0;

    let resized = gpu.update(0, &a.ck, &v, &sized(&[(id, (400, 100))]));
    assert!(programs(&resized.requests).is_empty());
    let ds = draws(&resized.requests);
    assert_eq!((ds[0].2, ds[0].3), (400, 100));
    assert_eq!(f(ds[0].4[1]), 400.0);

    // another build of the shader: its own program, drawn
    let b = Rig::new("1.5", OTHER);
    v.render(&b.node("captured_pic"), None, &Options::default())
        .expect("fits");
    let rebuilt = gpu.update(0, &b.ck, &v, &sized(&[(id, (400, 100))]));
    let ps = programs(&rebuilt.requests);
    assert_eq!(ps.len(), 1, "{:?}", rebuilt.requests);
    assert_ne!(ps[0].0, program);
    assert_eq!(draws(&rebuilt.requests)[0].0, ps[0].0);
}

#[test]
fn a_shader_reading_a_top_level_param_takes_its_value_as_a_uniform() {
    let rig = Rig::new("1.0", WAVE);
    let mut v = view();
    v.render(&rig.node("param_read"), None, &Options::default())
        .expect("fits");
    let id = canvas_id(&v);
    let mut gpu = Surfaces::new();
    let out = gpu.update(0, &rig.ck, &v, &sized(&[(id, (10, 10))]));
    let ps = programs(&out.requests);
    assert_eq!(ps[0].2.uniforms[0].name, "u_spin");
    assert_eq!(f(draws(&out.requests)[0].4[0]), 0.25);
}

#[test]
fn a_framed_surface_is_placed_by_the_frame_and_gets_its_points_in_frame_units() {
    let rig = Rig::new("1.0", WAVE);
    let extent = Extent {
        min: [0.0, 0.0],
        max: [2.0, 1.0],
        y_up: true,
        fit: Default::default(),
    };
    let landed = land(&rig.node("framed_pic"), Some(&extent), &Options::default());
    assert!(landed.findings.is_empty(), "{:?}", landed.findings);
    let mut v = view();
    v.show(landed.dom).expect("fits");
    let id = canvas_id(&v);
    let mut gpu = Surfaces::new();
    let out = gpu.update(0, &rig.ck, &v, &sized(&[(id, (100, 50))]));
    let w = &draws(&out.requests)[0].4;
    // y runs up in this frame: the bottom row is the surface's least y, and a pixel steps by the rectangle's size
    assert_eq!([f(w[3]), f(w[4]), f(w[5]), f(w[6])], [0.5, 0.25, 1.0, 0.5]);
    // the canvas sits in a foreignObject the frame places by percentages of the box (the rectangle, from its top left)
    let markup = v.dom().expect("shown").markup();
    assert!(markup.contains("<foreignObject"), "{markup}");
    assert!(markup.contains("<canvas"), "{markup}");
    assert!(
        markup.contains("width=\"50%\"") && markup.contains("height=\"50%\""),
        "{markup}"
    );
}

#[test]
fn a_surface_the_gpu_refuses_draws_nothing_and_says_why() {
    let rig = Rig::new("1.0", WAVE);
    let mut v = view();
    v.render(&rig.node("refused_pic"), None, &Options::default())
        .expect("fits");
    let id = canvas_id(&v);
    let mut gpu = Surfaces::new();
    let out = gpu.update(0, &rig.ck, &v, &sized(&[(id, (10, 10))]));
    assert!(out.requests.is_empty(), "{:?}", out.requests);
    assert_eq!(out.refused.len(), 1);
    assert_eq!(out.refused[0].node, id);
    assert!(out.refused[0].message.contains("R001"), "{}", out.refused[0].message);
}

#[test]
fn a_canvas_made_again_is_drawn_again_and_one_that_went_is_forgotten() {
    let rig = Rig::new("1.5", WAVE);
    let mut v = view();
    v.render(&rig.node("captured_pic"), None, &Options::default())
        .expect("fits");
    let id = canvas_id(&v);
    let mut gpu = Surfaces::new();
    let size = sized(&[(id, (30, 20))]);
    assert_eq!(draws(&gpu.update(0, &rig.ck, &v, &size).requests).len(), 1);
    // the host is emptied: the page's canvas is gone, and the next one is a new element
    v.reset();
    v.render(&rig.node("captured_pic"), None, &Options::default())
        .expect("fits");
    assert_eq!(
        draws(&gpu.update(0, &rig.ck, &v, &size).requests).len(),
        1,
        "drawn into the new canvas"
    );
}

/// A param's literal that changes length, the text before the lambda moves, and nothing the page compiled changes.
#[test]
fn a_param_literal_that_changes_length_sends_no_new_program_and_does_not_lower_the_file_again() {
    let wide = |gain: &str| Rig {
        ck: common::checked(&source(gain, WAVE).replace("in: 0.0...4.0", "in: 0.0...40.0")),
    };
    let a = wide("2.4");
    let mut v = view();
    v.render(&a.node("captured_pic"), None, &Options::default())
        .expect("fits");
    let id = canvas_id(&v);
    let mut gpu = Surfaces::new();
    let size = sized(&[(id, (300, 200))]);
    let first = gpu.update(0, &a.ck, &v, &size);
    assert_eq!(programs(&first.requests).len(), 1);
    assert_eq!(gpu.lowerings(), 1);

    let b = wide("10.5");
    v.render(&b.node("captured_pic"), None, &Options::default())
        .expect("fits");
    let second = gpu.update(0, &b.ck, &v, &size);
    assert!(programs(&second.requests).is_empty(), "{:?}", second.requests);
    assert_eq!(f(draws(&second.requests)[0].4[0]), 10.5);
    assert_eq!(
        gpu.lowerings(),
        1,
        "a param's value is no reason to lower the file again"
    );
}

#[test]
fn a_sign_comes_and_goes_with_the_literal_it_belongs_to() {
    let wide = |gain: &str| Rig {
        ck: common::checked(&source(gain, WAVE).replace("in: 0.0...4.0", "in: -4.0...4.0")),
    };
    let a = wide("2.4");
    let mut v = view();
    v.render(&a.node("captured_pic"), None, &Options::default())
        .expect("fits");
    let id = canvas_id(&v);
    let mut gpu = Surfaces::new();
    let size = sized(&[(id, (300, 200))]);
    gpu.update(0, &a.ck, &v, &size);
    let c = wide("-1.0");
    v.render(&c.node("captured_pic"), None, &Options::default())
        .expect("fits");
    let out = gpu.update(0, &c.ck, &v, &size);
    assert!(programs(&out.requests).is_empty(), "{:?}", out.requests);
    assert_eq!(f(draws(&out.requests)[0].4[0]), -1.0);
    assert_eq!(gpu.lowerings(), 1);
}

#[test]
fn a_top_level_param_a_shader_reads_is_new_after_its_literal_changes() {
    let a = Rig::new("1.0", WAVE);
    let mut v = view();
    v.render(&a.node("param_read"), None, &Options::default())
        .expect("fits");
    let id = canvas_id(&v);
    let mut gpu = Surfaces::new();
    let size = sized(&[(id, (10, 10))]);
    gpu.update(0, &a.ck, &v, &size);
    let text = source("1.0", WAVE).replace("param(0.25,", "param(0.625,");
    let ck = common::checked(&text);
    let out = gpu.update(0, &ck, &v, &size);
    assert_eq!(f(draws(&out.requests)[0].4[0]), 0.625);
}

#[test]
fn an_edit_that_is_no_param_literal_lowers_the_file_again() {
    let a = Rig::new("1.5", WAVE);
    let mut v = view();
    v.render(&a.node("captured_pic"), None, &Options::default())
        .expect("fits");
    let id = canvas_id(&v);
    let mut gpu = Surfaces::new();
    let size = sized(&[(id, (300, 200))]);
    gpu.update(0, &a.ck, &v, &size);
    // a bound, a number in the shader, a different shader: each is a new build
    for text in [
        source("1.5", WAVE).replace("in: 0.0...4.0", "in: 0.0...5.0"),
        source("1.5", &WAVE.replace("0.0, 1.0", "0.5, 1.0")),
        source("1.5", OTHER),
    ] {
        let before = gpu.lowerings();
        let ck = common::checked(&text);
        gpu.update(0, &ck, &v, &size);
        assert_eq!(gpu.lowerings(), before + 1, "{text}");
    }
}

#[test]
fn a_constant_computed_from_a_param_is_made_again_when_the_param_changes() {
    let with = |spin: &str| {
        let text = source("1.0", WAVE).replace("param(0.25,", &format!("param({spin},"))
            + "\nlet doubled: f64 = spin.value * 2.0\nfn derived() -> Node { return el(.div, .(), [surface((uv) => shade(uv, f32(doubled)), .())]) }\n";
        Rig {
            ck: common::checked(&text),
        }
    };
    let a = with("0.25");
    let mut v = view();
    v.render(&a.node("derived"), None, &Options::default()).expect("fits");
    let id = canvas_id(&v);
    let mut gpu = Surfaces::new();
    let size = sized(&[(id, (10, 10))]);
    let first = gpu.update(0, &a.ck, &v, &size);
    assert_eq!(programs(&first.requests).len(), 1, "{:?}", first.requests);
    let b = with("0.5");
    v.render(&b.node("derived"), None, &Options::default()).expect("fits");
    gpu.update(0, &b.ck, &v, &size);
    assert_eq!(gpu.lowerings(), 2, "the constant was baked from the old value");
}
