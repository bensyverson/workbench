//! Review rev61c of 5dcf4ef5: what the A032 relaxation for the view package's `Node` newly admits. VIEWS.md
//! `[gpu.surface-value]`: a view may build, return, `let` and `var` a Node; the state, a port and a top-level `let` may not
//! hold one, and `==` on one is refused.

use crate::common::*;
use bench_check::*;

const HEAD: &str = "use \"view\" { Node, View, Extent, el, text, surface }\n\
record State { n: int }\n\
pub builder Pic { gain: Param<f64> }\n\
pub language Pic { fn init(p: Pic) -> State { return State(n: 0) } }\n\
frame box: unit\n";

fn with(body: &str) -> String {
    format!("{HEAD}{body}\n")
}

#[test]
#[ignore = "prerelease"]
fn red_probe_a_node_in_a_value_input_port_is_refused() {
    // [gpu.surface-value] says a port may not hold a Node; the checker admits it (an event output of a union is A072)
    let c = check_source(
        "bench 1\nuse \"view\" { Node, text }\nrecord State { n: int }\npub builder Pic { gain: Param<f64> }\n\
         pub language Pic {\n fn init(p: Pic) -> State { return State(n: 0) }\n fn step(st: inout State, p: Pic, n: Node = text(\"x\")) { st.n += 1 }\n}\n",
    );
    assert!(!c.ok(), "a Node port is admitted");
}

#[test]
fn a_node_in_a_top_level_let_is_refused() {
    refuses(&with("let top: Node = text(\"x\")\n"), "A083");
}

#[test]
fn a_node_in_a_state_field_is_refused() {
    let c = check_source(
        "bench 1\nuse \"view\" { Node, text }\nrecord Held { n: Node }\npub builder Pic { gain: Param<f64> }\n\
         pub language Pic {\n fn init(p: Pic) -> Held { return Held(n: text(\"x\")) }\n}\n",
    );
    assert!(!c.ok(), "a Node state is admitted");
}

#[test]
#[ignore = "prerelease"]
fn red_probe_a_node_compared_with_equals_is_refused() {
    // [gpu.surface-value]: `==` on a Node that holds a function is refused ([settle.builder-equality]); the build admits it,
    // and bench-rt's `==` on two functions is false even for a function with itself (a surface never equals itself)
    refuses(
        &with("fn same(a: Node, b: Node) -> bool { return a == b }\n"),
        codes::BAD_OPERAND,
    );
}

#[test]
fn a_node_in_a_var_and_a_recursive_helper_returning_node_are_accepted() {
    accepts(&with(
        "fn f() -> Node { var n = text(\"x\")\n n = text(\"y\")\n return n }\n",
    ));
    accepts(&with(
        "fn tree(d: int) -> Node { if d == 0 { return text(\"x\") }\n return el(.div, .(), [tree(d - 1)]) }\n",
    ));
}
