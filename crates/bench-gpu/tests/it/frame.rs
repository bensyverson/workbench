//! The pixel's input in a surface's frame (VIEWS.md `[gpu.pixel]`, the plan's option c): another `main`
//! of the same module, never another LIR.

use crate::common::*;
use crate::swirl::{PARAM_SETS, swirl_src};
use bench_gpu::*;

fn module() -> Module {
    let set = PARAM_SETS[0];
    let b = build(&swirl_src(set.0, set.1, set.2), &["shade"]);
    b.module(Entry {
        func: b.lambda(),
        captures: 0,
    })
}

#[test]
fn a_framed_main_takes_the_pixel_from_the_frame_and_the_default_main_is_unchanged() {
    let m = module();
    let plain = emit(&m);
    assert!(plain.source.contains("  vec2 wb_uv = gl_FragCoord.xy / wb_resolution;"));
    assert!(!plain.source.contains("wb_frame"));
    let framed = emit_framed(&m);
    assert!(
        framed.source.contains("uniform vec2 wb_resolution;"),
        "{}",
        framed.source
    );
    assert!(framed.source.contains("uniform vec4 wb_frame;"), "{}", framed.source);
    assert!(
        framed
            .source
            .contains("  vec2 wb_uv = wb_frame.xy + gl_FragCoord.xy / wb_resolution * wb_frame.zw;"),
        "{}",
        framed.source
    );
    // one origin per line, as the line map needs
    assert_eq!(framed.lines.len(), framed.source.trim_end().split('\n').count());
    // the same functions and the same uniform table
    assert_eq!(framed.uniforms, plain.uniforms);
    assert_eq!(RESOLUTION, "wb_resolution");
    assert_eq!(FRAME, "wb_frame");
}
