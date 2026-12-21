//! A `surface` whose shader captures a list past the uniform limit: the list moves into an RGBA32UI data
//! texture, the table carries its row after the picture's, the draw's words hold the count as the one
//! uniform word and the item words as texels, picture texels first.

use crate::common;
use std::collections::HashMap;
use wb_abi::schema::{VIEW_NODE_BASE, VIEW_NODE_SPAN, gpu_texture_format};
use wb_abi::{GpuTable, Request};
use wb_ui::lower::Options;
use wb_ui::read::Reader;
use wb_ui::surface::Surfaces;
use wb_ui::view::View;

const SOURCE: &str = r#"bench 1
use view { Node, el, surface }
use host { Picture }
use shade { texel }

record Mark { n: int }
pub builder Pic { gain: Param<f64> }
pub language Pic {
  fn init(p: Pic) -> Mark { return Mark(n: 0) }
}
pub let cfg = Pic().gain(param(1.5, in: 0.0...4.0))

fn scene(p: Pic) -> Picture {
  return Picture(width: 2, height: 1, rgba: Bytes([1, 2, 3, 4, 5, 6, 7, 8]))
}
record Pt { a: f32, k: int }
fn points(p: Pic) -> [Pt max 400] {
  return [Pt(a: 1.5, k: -1), Pt(a: -0.0, k: 7), Pt(a: 3.25, k: 2147483647)]
}

fn lens(p: Pic) -> Node {
  let image = scene(p)
  let pts = points(p)
  return el(.div, .(), [surface((uv) => {
    var s: f32 = 0.0
    for q in pts { s += q.a }
    return texel(image, 1, 0) + vec4f(s, f32(pts.count), 0.0, 0.0)
  }, .(x: 0.0, y: 0.0, width: 1.0, height: 1.0))])
}
fn lens_pic() -> Node { return lens(cfg) }
"#;

#[test]
fn a_list_past_the_limit_is_a_data_texture_after_the_pictures_texels() {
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
    assert!(out.refused.is_empty(), "{:?}", out.refused);
    let table = out
        .requests
        .iter()
        .find_map(|r| match r {
            Request::GpuProgram { table, glsl, .. } => {
                assert!(glsl.contains("uniform usampler2D "), "{glsl}");
                assert!(glsl.contains("wb_word("), "{glsl}");
                Some(GpuTable::decode(table).expect("a table"))
            }
            _ => None,
        })
        .expect("a program");
    // the picture's row, then the data texture's: 400 items of 2 words are 200 texels
    assert_eq!(table.textures.len(), 2);
    assert_eq!(table.textures[0].format, gpu_texture_format::RGBA8);
    assert_eq!(table.textures[1].format, gpu_texture_format::RGBA32UI);
    assert_eq!((table.textures[1].width, table.textures[1].height), (200, 1));
    assert_eq!(table.textures[1].name, "u_pts");
    let names: Vec<&str> = table.uniforms.iter().map(|u| u.name.as_str()).collect();
    assert!(names.contains(&"u_pts_count"), "{names:?}");
    assert!(!names.contains(&"u_pts"), "{names:?}");
    let words = out
        .requests
        .iter()
        .find_map(|r| match r {
            Request::GpuDraw { words, .. } => Some(words.clone()),
            _ => None,
        })
        .expect("a draw");
    let at = |name: &str| table.uniforms.iter().position(|u| u.name == name).expect(name);
    assert_eq!(words[at("u_pts_count")], 3);
    // the draw: the uniforms' words, the picture's two texels, then the data texture's rows and 200 texels of four words
    assert_eq!(table.draw_len(&words), Some(words.len()));
    assert_eq!(words.len(), table.words() + 2 + 1 + 200 * 4);
    let after = &words[table.words()..];
    assert_eq!(after[..2], [0x0403_0201, 0x0807_0605]);
    // each item is its fields' words in order: f32 bits, then i32 bits (-1 is every bit set)
    assert_eq!(after[2], 1, "one row");
    let data = &after[3..];
    assert_eq!(
        data[..6],
        [
            1.5f32.to_bits(),
            0xFFFF_FFFF,
            (-0.0f32).to_bits(),
            7,
            3.25f32.to_bits(),
            i32::MAX as u32
        ]
    );
    // the rest of the texture is zero
    assert!(data[6..].iter().all(|w| *w == 0));
}

/// A list of `n` `f32`s held in a `max` of 100000: `n` is a param, so a new value is a new frame of the same build.
fn long(n: usize) -> String {
    format!(
        r#"bench 1
use view {{ Node, el, surface }}

record Mark {{ n: int }}
pub builder Pic {{ n: Param<f64> }}
pub language Pic {{
  fn init(p: Pic) -> Mark {{ return Mark(n: 0) }}
}}
pub let cfg = Pic().n(param({n}.0, in: 0.0...100000.0))

fn ramp(n: int) -> [f32 max 100000] {{
  var out: [f32 max 100000] = []
  for k in 0 ..< n {{ out.push(f32(k) + 0.5) }}
  return out
}}

fn lens(p: Pic) -> Node {{
  let xs = ramp(int(p.n.value))
  return el(.div, .(), [surface((uv) => {{
    var s: f32 = 0.0
    for x in xs {{ s += x }}
    return vec4f(s, 0.0, 0.0, 1.0)
  }}, .(x: 0.0, y: 0.0, width: 1.0, height: 1.0))])
}}
fn lens_pic() -> Node {{ return lens(cfg) }}
"#
    )
}

/// One update over the build `src`: the program it sent (none when the page has it) and the draw's words.
fn step_over(gpu: &mut Surfaces, src: &str) -> (Option<GpuTable>, Vec<u32>) {
    let ck = common::checked(src);
    let node = Reader::new(&ck)
        .node(&common::run(&ck, "lens_pic"))
        .unwrap_or_else(|e| panic!("{e:?}"));
    let mut v = View::new(1, VIEW_NODE_BASE, VIEW_NODE_SPAN);
    v.render(&node, None, &Options::default()).expect("fits");
    let id = v.canvases()[0].id;
    let sizes: HashMap<u32, (u32, u32)> = [(id, (300, 200))].into();
    let out = gpu.update(0, &ck, &v, &move |i| sizes.get(&i).copied());
    assert!(out.refused.is_empty(), "{:?}", out.refused);
    let table = out.requests.iter().find_map(|r| match r {
        Request::GpuProgram { table, .. } => Some(GpuTable::decode(table).expect("a table")),
        _ => None,
    });
    let words = out
        .requests
        .iter()
        .find_map(|r| match r {
            Request::GpuDraw { words, .. } => Some(words.clone()),
            _ => None,
        })
        .unwrap_or_default();
    (table, words)
}

#[test]
fn a_draw_carries_as_many_rows_as_its_count_needs_in_powers_of_two_and_no_more_than_its_max() {
    let mut gpu = Surfaces::new();
    let mut table = None;
    // 2048 texels a row, 4 floats a texel: a row is 8192 items, and the max of 100000 is 13 rows
    for (n, rows) in [
        (0, 1),
        (10, 1),
        (8192, 1),
        (8193, 2),
        (16385, 4),
        (40000, 8),
        (70000, 13),
        (100_000, 13),
        (10, 1),
    ] {
        let (sent, words) = step_over(&mut gpu, &long(n));
        if let Some(t) = sent {
            assert!(table.is_none(), "one program for every count, at {n} items");
            table = Some(t);
        }
        let table = table.as_ref().expect("a program");
        let t = &table.textures[0];
        assert_eq!((t.width, t.height), (2048, 13), "the row says the most");
        assert_eq!(words[table.words()], rows, "{n} items");
        assert_eq!(words.len(), table.words() + 1 + 2048 * rows as usize * 4, "{n} items");
        assert_eq!(table.draw_len(&words), Some(words.len()));
        // every item's word is where the shader reads it, and what follows the count is zero
        let texels = &words[table.words() + 1..];
        let want: Vec<u32> = (0..n).map(|k| (k as f32 + 0.5).to_bits()).collect();
        assert_eq!(texels[..n], want[..], "{n} items");
        assert!(texels[n..].iter().all(|w| *w == 0), "{n} items");
    }
}

#[test]
fn a_list_growing_beside_a_static_one_keeps_one_program() {
    let grows = |n: usize| {
        long(n)
            .replace(
                "let xs = ramp(int(p.n.value))",
                "let xs = ramp(int(p.n.value))\n  let still = ramp(20000)",
            )
            .replace(
                "for x in xs { s += x }",
                "for x in xs { s += x }\n    for y in still { s += y }",
            )
    };
    let mut gpu = Surfaces::new();
    let mut programs = 0;
    for n in [10, 9000, 20000, 70000, 10] {
        let (sent, words) = step_over(&mut gpu, &grows(n));
        programs += usize::from(sent.is_some());
        assert!(!words.is_empty(), "{n}");
    }
    assert_eq!(programs, 1, "a height is a property of a draw, not of a program");
}
