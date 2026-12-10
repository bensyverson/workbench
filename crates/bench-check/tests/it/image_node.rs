//! The kit's `image` node (bench/VIEWS.md `[image.node]`): a case of `Node` that holds a width, a height and the
//! pixels as `Bytes`. It holds no function, so it is an ordinary node: a view returns it, a function may build it,
//! and the checker types its three fields.

use bench_check::codes;

const HEAD: &str = "use view { Node, View, el, image }\n\
record State { px: Bytes, w: int }\n\
pub builder Pic { size: int = 4 }\n\
pub language Pic { fn init(p: Pic) -> State { return State(px: Bytes(count: 16), w: 2) } }\n";

fn ui(body: &str) -> String {
    format!("{HEAD}pub ui Pic {{\n{body}\n}}\n")
}

ok!(
    a_view_returns_an_image_of_its_states_bytes,
    "image.node",
    &ui("  fn pic(st: State, p: Pic, v: View) -> Node {\n    return image(st.w, 2, st.px)\n  }")
);

ok!(
    an_image_goes_among_an_elements_children,
    "image.node",
    &ui("  fn pic(st: State, p: Pic, v: View) -> Node {\n    return el(.div, .(), [image(2, 2, st.px)])\n  }")
);

ok!(
    a_function_builds_an_image_from_bytes_it_made,
    "image.node",
    &format!(
        "{HEAD}fn gray(w: int, h: int) -> Node {{\n  var b = Bytes(count: w * h * 4)\n  b.fill(128)\n  return image(w, h, b)\n}}\n"
    )
);

bad!(
    the_pixels_must_be_bytes_not_a_list_of_numbers,
    "image.node",
    codes::MISMATCH,
    &format!("{HEAD}fn bad() -> Node {{ return image(1, 1, [0, 0, 0, 255]) }}\n")
);

bad!(
    the_size_must_be_whole_numbers,
    "image.node",
    codes::LITERAL_RANGE,
    &format!("{HEAD}fn bad(st: State) -> Node {{ return image(1.5, 1, st.px) }}\n")
);

bad!(
    an_image_is_still_a_node_that_cannot_be_compared,
    "image.node",
    codes::BAD_OPERAND,
    &format!("{HEAD}fn same(a: Node, b: Node) -> bool {{ return a == b }}\n")
);
