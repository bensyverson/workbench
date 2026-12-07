//! The kit's `surface` node (kit/bench/VIEWS.md "A GPU surface (draft)"): a case of `Node` that holds a
//! `gpu` function. `Node` is the one union that may hold a function, so a function may return it and a
//! view may build it, where any other holder of a function is refused (`A032`).

use crate::common::*;
use bench_check::*;

const HEAD: &str = "use \"view\" { Node, View, Extent, el, text, surface }\n\
record State { n: int }\n\
pub builder Pic { gain: Param<f64> }\n\
pub language Pic { fn init(p: Pic) -> State { return State(n: 0) } }\n\
frame box: unit\n";

fn ui(body: &str) -> String {
    format!("{HEAD}pub ui Pic {{\n{body}\n}}\n")
}

#[test]
fn a_view_returns_a_surface_holding_a_lambda() {
    let c = accepts(&ui(
        "  fn pic(st: State, p: Pic, v: View) -> Node {\n    let g = f32(p.gain.value)\n    return el(.svg, .(), [surface((uv) => vec4f(uv.x * g, uv.y, 0.0, 1.0), .(x: 0.0, y: 0.0, width: 1.0, height: 1.0))])\n  }",
    ));
    assert_eq!(c.files[0].gpu_sites.len(), 1, "the lambda is a site of the slot check");
}

#[test]
fn a_function_may_return_a_node_that_can_hold_a_surface() {
    accepts(&format!(
        "{HEAD}fn shaded(g: f32) -> Node {{ return surface((uv) => vec4f(uv.x * g, 0.0, 0.0, 1.0), .()) }}\n"
    ));
}

#[test]
fn any_other_union_with_a_function_case_is_still_refused_as_a_return() {
    refuses(
        "union Thing { shade(f: gpu (vec2f) -> vec4f), none }\nfn make() -> Thing { return .none }\n",
        codes::FN_VALUE,
    );
}

#[test]
fn a_plain_function_does_not_go_into_the_surface_node() {
    refuses(
        &format!("{HEAD}fn bad() -> Node {{ return surface((uv: vec2) => vec4f(0.0, 0.0, 0.0, 1.0), .()) }}\n"),
        codes::MISMATCH,
    );
}
