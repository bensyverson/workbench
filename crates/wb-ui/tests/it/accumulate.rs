//! An accumulating surface (`accumulate`, `[gpu.accumulate]`) as a node: what reads it, the render check's findings on
//! `passes` (W020, and W007 on a `surface`), and the checker's hold on the shader's shape.

use crate::common;
use bench_check::{MemorySources, check};
use wb_ui::findings::misplaced;
use wb_ui::read::Reader;

fn source(node: &str) -> String {
    format!(
        r#"bench 1
use view {{ Node, el, surface, accumulate, accumulateShown }}

record Mark {{ n: int }}
pub builder Acc {{ gain: Param<f64> }}
pub language Acc {{
  fn init(p: Acc) -> Mark {{ return Mark(n: 0) }}
}}
pub let cfg = Acc().gain(param(1.5, in: 0.0...4.0))

fn made(p: Acc) -> Node {{
  let k = f32(p.gain.value)
  return el(.div, .(), [{node}])
}}
fn made_pic() -> Node {{ return made(cfg) }}
"#
    )
}

const SHADER: &str = "(uv, n) => vec4f(uv.x, uv.y * f32(n) * k, 0.5, 1.0)";
const RECT: &str = "x: 0.0, y: 0.0, width: 1.0, height: 1.0";

/// The render check's findings of the node a source makes.
fn findings(node: &str) -> Vec<(&'static str, String)> {
    let ck = common::checked(&source(node));
    let n = Reader::new(&ck)
        .node(&common::run(&ck, "made_pic"))
        .unwrap_or_else(|e| panic!("{e:?}"));
    misplaced(&n).into_iter().map(|f| (f.code, f.message)).collect()
}

#[test]
fn an_accumulating_surface_with_passes_is_a_clean_node_and_a_canvas_that_knows_them() {
    let node = format!("accumulate({SHADER}, .({RECT}, passes: 8))");
    assert_eq!(findings(&node), []);
    let ck = common::checked(&source(&node));
    let n = Reader::new(&ck).node(&common::run(&ck, "made_pic")).expect("a node");
    let wb_ui::node::Node::El(div) = n else { panic!("{n:?}") };
    let wb_ui::node::Node::Surface(s) = &div.kids[0] else {
        panic!("{:?}", div.kids[0])
    };
    assert!(s.accumulate.as_ref().is_some_and(|a| a.show.is_none()));
    let shown = format!("accumulateShown({SHADER}, (m) => m, .({RECT}, passes: 8))");
    let ck = common::checked(&source(&shown));
    let n = Reader::new(&ck).node(&common::run(&ck, "made_pic")).expect("a node");
    let wb_ui::node::Node::El(div) = n else { panic!("{n:?}") };
    let wb_ui::node::Node::Surface(s) = &div.kids[0] else {
        panic!("{:?}", div.kids[0])
    };
    assert!(s.accumulate.as_ref().is_some_and(|a| a.show.is_some()));
}

#[test]
fn passes_must_be_given_and_from_1_to_the_cap() {
    let none = findings(&format!("accumulate({SHADER}, .({RECT}))"));
    assert_eq!(none.iter().map(|f| f.0).collect::<Vec<_>>(), ["W020"], "{none:?}");
    assert!(none[0].1.contains("passes"), "{none:?}");
    for bad in ["0", "-3", "1000001"] {
        let f = findings(&format!("accumulate({SHADER}, .({RECT}, passes: {bad}))"));
        assert_eq!(f.iter().map(|f| f.0).collect::<Vec<_>>(), ["W020"], "{bad}: {f:?}");
        assert!(f[0].1.contains(bad), "{f:?}");
    }
    for fine in ["1", "1000000"] {
        assert_eq!(
            findings(&format!("accumulate({SHADER}, .({RECT}, passes: {fine}))")),
            []
        );
    }
}

#[test]
fn passes_on_a_surface_or_an_element_is_w007_and_names_accumulate() {
    let f = findings(&format!(
        "surface((uv) => vec4f(uv.x, uv.y, 0.5, 1.0), .({RECT}, passes: 4))"
    ));
    assert_eq!(f.iter().map(|f| f.0).collect::<Vec<_>>(), ["W007"], "{f:?}");
    assert!(f[0].1.contains("accumulate"), "{f:?}");
    let f = findings("el(.rect, .(passes: 4), [])");
    assert_eq!(f.iter().map(|f| f.0).collect::<Vec<_>>(), ["W007"], "{f:?}");
}

#[test]
fn a_shader_of_the_wrong_shape_for_the_node_does_not_check() {
    // a shader with no pass index in `accumulate`, and one with a pass index in `surface`
    for node in [
        format!("accumulate((uv) => vec4f(uv.x, uv.y, 0.5, 1.0), .({RECT}, passes: 4))"),
        format!("surface((uv, n) => vec4f(uv.x, uv.y, 0.5, 1.0), .({RECT}))"),
        format!("accumulateShown({SHADER}, (m, n) => m, .({RECT}, passes: 4))"),
    ] {
        let ck = check("views.bench", &source(&node), &MemorySources::new());
        assert!(!ck.ok(), "{node} checked");
    }
}
