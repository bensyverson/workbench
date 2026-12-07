//! A `surface` whose shader captures a bounded list of records: the table names every leaf of the uniform struct
//! (`u_ds.items[1].r`) and the draw's words hold the list's count, its items and the zeros after them.

use crate::common;
use std::collections::HashMap;
use wb_abi::schema::{VIEW_NODE_BASE, VIEW_NODE_SPAN};
use wb_abi::{GpuTable, Request};
use wb_ui::lower::Options;
use wb_ui::read::Reader;
use wb_ui::surface::Surfaces;
use wb_ui::view::View;

const SOURCE: &str = r#"bench 1
use "view" { Node, el, surface }

record Mark { n: int }
pub builder Pic { gain: Param<f64> }
pub language Pic {
  fn init(p: Pic) -> Mark { return Mark(n: 0) }
}
pub let pic = Pic().gain(param(1.5, in: 0.0...4.0))

record Disc { c: vec2f, r: f32 }

fn scene(p: Pic) -> [Disc max 3] {
  return [Disc(c: vec2f(0.25, 0.5), r: 0.125), Disc(c: vec2f(0.75, 0.5), r: f32(p.gain.value))]
}

fn shade(uv: vec2f, ds: [Disc max 3]) -> vec4f {
  var a: f32 = 0.0
  for d in ds { if length(uv - d.c) < d.r { a += 1.0 } }
  return vec4f(a, uv.x, 0.0, 1.0)
}

fn lens(p: Pic) -> Node {
  let ds = scene(p)
  return el(.div, .(), [surface((uv) => shade(uv, ds), .(x: 0.0, y: 0.0, width: 1.0, height: 1.0))])
}
fn lens_pic() -> Node { return lens(pic) }
"#;

#[test]
fn a_captured_list_of_records_reaches_the_page_as_a_flat_table_and_its_words() {
    let ck = common::checked(SOURCE);
    let node = Reader::new(&ck)
        .node(&common::run(&ck, "lens_pic"))
        .unwrap_or_else(|e| panic!("{e:?}"));
    let mut v = View::new(1, VIEW_NODE_BASE, VIEW_NODE_SPAN);
    v.render(&node, None, &Options::default()).expect("fits");
    let id = v.canvases()[0].id;
    let sizes: HashMap<u32, (u32, u32)> = [(id, (300, 200))].into();
    let mut gpu = Surfaces::new();
    let out = gpu.update(0, &ck, &v, &move |i| sizes.get(&i).copied());
    let table = out
        .requests
        .iter()
        .find_map(|r| match r {
            Request::GpuProgram { table, glsl, .. } => {
                assert!(glsl.contains("uniform List_of_Disc_max_3 u_ds;"), "{glsl}");
                Some(GpuTable::decode(table).expect("a table"))
            }
            _ => None,
        })
        .expect("a program");
    let words = out
        .requests
        .iter()
        .find_map(|r| match r {
            Request::GpuDraw { words, .. } => Some(words.clone()),
            _ => None,
        })
        .expect("a draw");
    let names: Vec<&str> = table.uniforms.iter().map(|u| u.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "u_ds.count",
            "u_ds.items[0].c",
            "u_ds.items[0].r",
            "u_ds.items[1].c",
            "u_ds.items[1].r",
            "u_ds.items[2].c",
            "u_ds.items[2].r",
            "wb_resolution",
            "wb_frame"
        ]
    );
    assert_eq!(words.len(), table.words());
    let f = |i: usize| f32::from_bits(words[i]);
    assert_eq!(words[0], 2, "the count");
    assert_eq!((f(1), f(2), f(3)), (0.25, 0.5, 0.125));
    assert_eq!((f(4), f(5), f(6)), (0.75, 0.5, 1.5));
    assert_eq!(&words[7..10], &[0, 0, 0], "the unused third item is zeros");
    assert_eq!((f(10), f(11)), (300.0, 200.0));
}
