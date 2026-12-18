//! An accumulating surface reaches the page as two programs and one draw (`GpuTable::accumulates`): the pass program and
//! the show program both list the accumulator, and the draw is the pass program's words, then the show's id, the passes and
//! the show's words. A changed capture is a new draw (the page restarts at pass 0), an unchanged one sends nothing.

use crate::common;
use std::collections::HashMap;
use wb_abi::schema::{VIEW_NODE_BASE, VIEW_NODE_SPAN, gpu_texture_format};
use wb_abi::{GPU_ACCUMULATOR, GpuTable, Request};
use wb_ui::lower::Options;
use wb_ui::read::Reader;
use wb_ui::surface::Surfaces;
use wb_ui::view::View;

fn source(gain: f64, passes: i64, show: bool) -> String {
    let node = if show {
        format!(
            "accumulateShown((uv, n) => vec4f(uv.x * k, f32(n), 0.5, 1.0), (m) => vec4f(m.x * g, m.y, m.z, 1.0), .(x: 0.0, y: 0.0, width: 1.0, height: 1.0, passes: {passes}))"
        )
    } else {
        format!(
            "accumulate((uv, n) => vec4f(uv.x * k, f32(n), 0.5, 1.0), .(x: 0.0, y: 0.0, width: 1.0, height: 1.0, passes: {passes}))"
        )
    };
    format!(
        r#"bench 1
use view {{ Node, el, accumulate, accumulateShown }}

record Mark {{ n: int }}
pub builder Acc {{ gain: Param<f64>, tone: Param<f64> }}
pub language Acc {{
  fn init(p: Acc) -> Mark {{ return Mark(n: 0) }}
}}
pub let cfg = Acc().gain(param({gain:?}, in: 0.0...8.0)).tone(param(3.0, in: 0.0...8.0))

fn lens(p: Acc) -> Node {{
  let k = f32(p.gain.value)
  let g = f32(p.tone.value)
  return el(.div, .(), [{node}])
}}
fn lens_pic() -> Node {{ return lens(cfg) }}
"#
    )
}

fn frame(gpu: &mut Surfaces, src: &str) -> wb_ui::surface::Update {
    let ck = common::checked(src);
    let node = Reader::new(&ck)
        .node(&common::run(&ck, "lens_pic"))
        .unwrap_or_else(|e| panic!("{e:?}"));
    let mut v = View::new(1, VIEW_NODE_BASE, VIEW_NODE_SPAN);
    v.render(&node, None, &Options::default()).expect("fits");
    let id = v.canvases()[0].id;
    let sizes: HashMap<u32, (u32, u32)> = [(id, (300, 200))].into();
    gpu.update(0, &ck, &v, &move |i| sizes.get(&i).copied())
}

fn programs(out: &wb_ui::surface::Update) -> Vec<(u32, String, GpuTable)> {
    out.requests
        .iter()
        .filter_map(|r| match r {
            Request::GpuProgram { id, glsl, table } => {
                Some((*id, glsl.clone(), GpuTable::decode(table).expect("a table")))
            }
            _ => None,
        })
        .collect()
}

fn draws(out: &wb_ui::surface::Update) -> Vec<(u32, Vec<u32>)> {
    out.requests
        .iter()
        .filter_map(|r| match r {
            Request::GpuDraw { program, words, .. } => Some((*program, words.clone())),
            _ => None,
        })
        .collect()
}

#[test]
fn the_page_is_sent_a_show_program_a_pass_program_and_one_draw_of_both() {
    let mut gpu = Surfaces::new();
    let out = frame(&mut gpu, &source(1.5, 4, true));
    assert!(out.refused.is_empty(), "{:?}", out.refused);
    let progs = programs(&out);
    assert_eq!(progs.len(), 2, "a show and a pass program");
    // the show first, so the pass program's draw finds it
    let (show_id, show_glsl, show_table) = &progs[0];
    let (pass_id, pass_glsl, pass_table) = &progs[1];
    assert!(show_glsl.contains("uniform float wb_passes;"), "{show_glsl}");
    assert!(pass_glsl.contains("uniform int wb_pass;"), "{pass_glsl}");
    for t in [show_table, pass_table] {
        assert!(t.accumulates());
        let acc = t.textures.last().expect("the accumulator row is last");
        assert_eq!(
            (acc.name.as_str(), acc.format),
            (GPU_ACCUMULATOR, gpu_texture_format::RGBA32F)
        );
    }
    // the page's own `wb_pass`, `wb_passes` and `wb_acc` are in no table's uniforms
    for t in [show_table, pass_table] {
        assert!(
            t.uniforms
                .iter()
                .all(|u| !u.name.starts_with("wb_pass") && u.name != "wb_acc")
        );
    }
    // the show program has no pixel: no resolution and no frame
    assert!(
        show_table
            .uniforms
            .iter()
            .all(|u| u.name != "wb_resolution" && u.name != "wb_frame")
    );
    let d = draws(&out);
    assert_eq!(d.len(), 1);
    let (program, words) = &d[0];
    assert_eq!(program, pass_id);
    let own = pass_table.words() + pass_table.texture_words();
    assert_eq!(words[own], *show_id, "after its own words: the show's id");
    assert_eq!(words[own + 1], 4, "the passes");
    assert_eq!(words.len(), own + 2 + show_table.words() + show_table.texture_words());
    // the show's own uniform is the gain `g` = 3, as an f32's bits
    assert!(words[own + 2..].contains(&3.0f32.to_bits()), "{words:?}");
}

#[test]
fn with_no_show_the_mean_is_drawn_as_it_is_by_a_program_of_no_uniforms() {
    let mut gpu = Surfaces::new();
    let out = frame(&mut gpu, &source(1.5, 2, false));
    assert!(out.refused.is_empty(), "{:?}", out.refused);
    let progs = programs(&out);
    assert_eq!(progs.len(), 2);
    let (_, glsl, table) = &progs[0];
    assert!(glsl.contains("/ wb_passes;"), "{glsl}");
    assert!(table.uniforms.is_empty(), "{table:?}");
    assert!(table.accumulates());
    let (_, words) = &draws(&out)[0];
    let own = progs[1].2.words() + progs[1].2.texture_words();
    assert_eq!(words.len(), own + 2, "the show's id and the passes, and no more");
}

#[test]
fn a_changed_capture_is_a_new_draw_and_an_unchanged_update_sends_nothing() {
    let mut gpu = Surfaces::new();
    let first = frame(&mut gpu, &source(1.5, 4, true));
    assert_eq!(draws(&first).len(), 1);
    let same = frame(&mut gpu, &source(1.5, 4, true));
    assert!(same.requests.is_empty(), "{:?}", same.requests);
    // a param's new value: the programs stay, the draw is new (the page restarts at pass 0)
    let moved = frame(&mut gpu, &source(2.5, 4, true));
    assert!(programs(&moved).is_empty());
    assert_eq!(draws(&moved).len(), 1);
    assert_ne!(draws(&moved)[0].1, draws(&first)[0].1);
    // so is the number of passes
    let more = frame(&mut gpu, &source(2.5, 8, true));
    assert_eq!(draws(&more).len(), 1);
    assert_eq!(draws(&more)[0].1.iter().filter(|w| **w == 8).count(), 1);
}

#[test]
fn a_surface_that_cannot_accumulate_is_refused_with_why() {
    // passes of 0: the render check says W020; the page is not asked to draw it
    let mut gpu = Surfaces::new();
    let out = frame(&mut gpu, &source(1.5, 0, true));
    assert!(
        out.requests.iter().all(|r| !matches!(r, Request::GpuDraw { .. })),
        "{:?}",
        out.requests
    );
    assert_eq!(out.refused.len(), 1, "{:?}", out.refused);
    assert!(out.refused[0].message.contains("passes"), "{:?}", out.refused);
}
