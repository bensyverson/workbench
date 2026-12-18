//! A `surface` whose shader captures a `host.Picture`: the table carries one texture row beside the
//! uniform rows, the picture's size stays two `int` uniform rows, and the draw's words hold them.
//! The texture's texels ride the draws as words after the uniforms'.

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
  return Picture(width: 2, height: 2, rgba: Bytes(count: 16))
}

fn lens(p: Pic) -> Node {
  let image = scene(p)
  return el(.div, .(), [surface((uv) => texel(image, 1, 1), .(x: 0.0, y: 0.0, width: 1.0, height: 1.0))])
}
fn lens_pic() -> Node { return lens(cfg) }
"#;

#[test]
fn a_picture_capture_reaches_the_page_as_a_texture_row_beside_the_uniforms() {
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
                assert!(glsl.contains("uniform sampler2D "), "{glsl}");
                assert!(glsl.contains("texelFetch("), "{glsl}");
                Some(GpuTable::decode(table).expect("a table"))
            }
            _ => None,
        })
        .expect("a program");
    // one texture row, the picture's name, format and size
    assert_eq!(table.textures.len(), 1, "one texture row per picture capture");
    let t = &table.textures[0];
    assert_eq!(t.format, gpu_texture_format::RGBA8);
    assert_eq!((t.width, t.height), (2, 2));
    assert_eq!(t.name, "u_image", "the texture keeps the capture's name");
    // the size stays two `int` uniform rows; the texture itself is no uniform row
    let names: Vec<&str> = table.uniforms.iter().map(|u| u.name.as_str()).collect();
    assert!(names.contains(&"u_image_width"), "{names:?}");
    assert!(names.contains(&"u_image_height"), "{names:?}");
    assert!(!names.contains(&"u_image"), "{names:?}");
    // the draw's words hold the size, in the table's order
    let words = out
        .requests
        .iter()
        .find_map(|r| match r {
            Request::GpuDraw { words, .. } => Some(words.clone()),
            _ => None,
        })
        .expect("a draw");
    let at = |name: &str| table.uniforms.iter().position(|u| u.name == name).expect(name);
    assert_eq!(words[at("u_image_width")], 2);
    assert_eq!(words[at("u_image_height")], 2);
    // the picture's texels follow the uniforms' words: 2 by 2 RGBA8 texels are four words, all zero
    assert_eq!(words.len(), table.words() + table.texture_words());
    assert_eq!(table.texture_words(), 4);
    assert_eq!(words[table.words()..], [0, 0, 0, 0]);
}

/// The picture's width, height and byte count are three params, so a new value is a new frame of
/// the same build: the shader's text is unchanged and its compile is kept.
fn sized(w: i64, h: i64, bytes: i64) -> String {
    format!(
        r#"bench 1
use view {{ Node, el, surface }}
use host {{ Picture }}
use shade {{ texel }}

record Mark {{ n: int }}
pub builder Pic {{ w: Param<f64>, h: Param<f64>, c: Param<f64> }}
pub language Pic {{
  fn init(p: Pic) -> Mark {{ return Mark(n: 0) }}
}}
pub let cfg = Pic().w(param({w}.0, in: -10.0...100000.0)).h(param({h}.0, in: -10.0...100000.0)).c(param({bytes}.0, in: 0.0...100000000.0))

fn scene(p: Pic) -> Picture {{
  return Picture(width: int(p.w.value), height: int(p.h.value), rgba: Bytes(count: int(p.c.value)))
}}

fn lens(p: Pic) -> Node {{
  let image = scene(p)
  return el(.div, .(), [surface((uv) => texel(image, 1, 1), .(x: 0.0, y: 0.0, width: 1.0, height: 1.0))])
}}
fn lens_pic() -> Node {{ return lens(cfg) }}
"#
    )
}

/// One update of `gpu` over the build `src`: the update, and the table of the program it sent (or
/// of the program the page already holds, found by its draw's program id).
fn frame(gpu: &mut Surfaces, src: &str) -> (wb_ui::surface::Update, Option<GpuTable>) {
    let ck = common::checked(src);
    let node = Reader::new(&ck)
        .node(&common::run(&ck, "lens_pic"))
        .unwrap_or_else(|e| panic!("{e:?}"));
    let mut v = View::new(1, VIEW_NODE_BASE, VIEW_NODE_SPAN);
    v.render(&node, None, &Options::default()).expect("fits");
    let id = v.canvases()[0].id;
    let sizes: HashMap<u32, (u32, u32)> = [(id, (300, 200))].into();
    let out = gpu.update(0, &ck, &v, &move |i| sizes.get(&i).copied());
    let table = out.requests.iter().find_map(|r| match r {
        Request::GpuProgram { table, .. } => Some(GpuTable::decode(table).expect("a table")),
        _ => None,
    });
    (out, table)
}

#[test]
fn the_texture_size_follows_the_current_frames_picture() {
    let mut gpu = Surfaces::new();
    let (out, table) = frame(&mut gpu, &sized(2, 2, 16));
    assert!(out.refused.is_empty(), "{:?}", out.refused);
    let t = &table.expect("a program").textures[0];
    assert_eq!((t.width, t.height), (2, 2));
    // the next frame's picture is 4 by 4: a new table (a new program for the page), not the first one
    let (out, table) = frame(&mut gpu, &sized(4, 4, 64));
    assert!(out.refused.is_empty(), "{:?}", out.refused);
    let t = &table.expect("a size change is a new table key").textures[0];
    assert_eq!((t.width, t.height), (4, 4));
    assert!(out.requests.iter().any(|r| matches!(r, Request::GpuDraw { .. })));
}

#[test]
fn an_empty_picture_is_a_one_texel_texture_with_size_uniforms_of_zero() {
    let mut gpu = Surfaces::new();
    let (out, table) = frame(&mut gpu, &sized(0, 0, 0));
    assert!(
        out.refused.is_empty(),
        "an empty picture reads zero, it is no finding: {:?}",
        out.refused
    );
    let table = table.expect("a program");
    let t = &table.textures[0];
    assert_eq!((t.width, t.height), (1, 1));
    let words = out
        .requests
        .iter()
        .find_map(|r| match r {
            Request::GpuDraw { words, .. } => Some(words.clone()),
            _ => None,
        })
        .expect("a draw");
    let at = |name: &str| table.uniforms.iter().position(|u| u.name == name).expect(name);
    assert_eq!(words[at("u_image_width")], 0);
    assert_eq!(words[at("u_image_height")], 0);
    // the one-texel texture is one zero word after the uniforms'
    assert_eq!(words.len(), table.words() + 1);
    assert_eq!(words[table.words()..], [0]);
}

fn assert_finding(out: &wb_ui::surface::Update, what: &str) {
    assert_eq!(out.refused.len(), 1, "{:?}", out.refused);
    assert!(out.refused[0].message.contains(what), "{:?}", out.refused);
    assert!(
        !out.requests
            .iter()
            .any(|r| matches!(r, Request::GpuProgram { .. } | Request::GpuDraw { .. })),
        "a finding draws nothing: {:?}",
        out.requests
    );
}

#[test]
fn a_picture_the_table_cannot_hold_is_a_finding_not_a_draw() {
    let mut gpu = Surfaces::new();
    let (out, _) = frame(&mut gpu, &sized(2, 2, 16));
    assert!(out.refused.is_empty());
    // wider than a texture side may be: the finding names the limit
    let (out, _) = frame(&mut gpu, &sized(3000, 1, 12000));
    assert_finding(&out, "2048");
    // an rgba that is not width * height * 4 long
    let (out, _) = frame(&mut gpu, &sized(2, 2, 8));
    assert_finding(&out, "16");
    // a negative size
    let (out, _) = frame(&mut gpu, &sized(-1, 2, 0));
    assert_finding(&out, "negative");
    // and a good one after the findings draws again
    let (out, table) = frame(&mut gpu, &sized(3, 1, 12));
    assert!(out.refused.is_empty(), "{:?}", out.refused);
    assert_eq!(table.map(|t| (t.textures[0].width, t.textures[0].height)), Some((3, 1)));
}

#[test]
fn the_draws_texels_are_the_pictures_bytes_as_little_endian_words() {
    // a picture of distinct nonzero bytes: an all-zero one could not show a byte-order error
    let src = SOURCE.replace(
        "Bytes(count: 16)",
        "Bytes([1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 255])",
    );
    let mut gpu = Surfaces::new();
    let (out, table) = frame(&mut gpu, &src);
    assert!(out.refused.is_empty(), "{:?}", out.refused);
    let table = table.expect("a program");
    let words = out
        .requests
        .iter()
        .find_map(|r| match r {
            Request::GpuDraw { words, .. } => Some(words.clone()),
            _ => None,
        })
        .expect("a draw");
    assert_eq!(
        words[table.words()..],
        [0x0403_0201, 0x0807_0605, 0x0c0b_0a09, 0xff0f_0e0d]
    );
}
