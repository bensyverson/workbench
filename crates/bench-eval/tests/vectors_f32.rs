//! `vec2f`, `vec3f` and `vec4f` (`[decide.vectors-f32]`), and `[decide.inout-copies]` at run time.

#[macro_use]
mod common;

rt!(
    vecf_basics,
    "decide.vectors-f32",
    "fn main() -> (String, String, String, bool) { let a = vec3f(1.0, 2.0, 3.0)\nlet b = a.with(y: 5.0)\nlet i: int = 2\nreturn (\"{a.x}\", \"{b.y}\", \"{a[i]}\", a == b) }",
    "(\"1\", \"5\", \"3\", false)"
);
rt!(
    vecf_index_out_of_range_traps,
    "decide.vectors-f32",
    "fn main() -> f32 { let a = vec2f(1.0, 2.0)\nlet i: int = 2\nreturn a[i] }",
    "trap:index"
);
rt!(
    vecf_operators,
    "decide.vectors-f32",
    "fn main() -> (vec2f, vec2f, vec2f, vec2f, vec2f, vec2f) { let a = vec2f(1.0, 2.0)\nlet b = vec2f(3.0, 5.0)\nlet two: f32 = 2.0\nreturn (a + b, b - a, a * two, b / two, 2.0 * a, -a) }",
    "(vec2f(4, 7), vec2f(2, 3), vec2f(2, 4), vec2f(1.5, 2.5), vec2f(2, 4), vec2f(-1, -2))"
);
rt!(
    vecf_add_rounds_to_f32,
    "settle.float-edges",
    "fn main() -> vec2f { return vec2f(16777216.0, 1.0) + vec2f(1.0, 1.0) }",
    "vec2f(16777216, 2)"
);
rt!(
    vecf_scale_rounds_to_f32,
    "settle.float-edges",
    "fn main() -> (vec2f, vec2f) { let v = vec2f(3.0, 0.0)\nreturn (v * 0.1, v / 3.0) }",
    "(vec2f(0.3, 0), vec2f(1, 0))"
);
rt!(
    vecf_print_is_the_shortest_f32,
    "settle.float-edges",
    "fn main() -> vec3f { return vec3f(0.1, 1e-7, 16777216.0) }",
    "vec3f(0.1, 1e-7, 16777216)"
);
rt!(
    vecf_component_assignment,
    "decide.vectors",
    "fn bump(v: inout vec3f) { v.z = 7.5 }\nfn main() -> vec3f { var v = vec3f(1.0, 2.0, 3.0)\nv.x = 0.1\nbump(&v)\nreturn v }",
    "vec3f(0.1, 2, 7.5)"
);
rt!(
    vecf_to_f32_rounds_once_to_nearest_even,
    "decide.vectors-f32",
    "fn main() -> (vec3f, vec3f) { return (vec3f(vec3(0.1, 16777217.0, 16777219.0)), vec3f(vec3(1e40, -1e40, 1e-50))) }",
    "(vec3f(0.1, 16777216, 16777220), vec3f(inf, -inf, 0))"
);
rt!(
    vecf_to_f64_is_exact,
    "decide.vectors-f32",
    "fn main() -> (vec2, vec4) { let w = vec2f(0.1, 16777216.0)\nreturn (vec2(w), vec4(vec4f(1.5, 2.0, 3.0, 4.0))) }",
    "(vec2(0.10000000149011612, 16777216), vec4(1.5, 2, 3, 4))"
);
rt!(
    vecf_dot_is_f32_and_adds_left_to_right,
    "vec.order",
    "fn main() -> (String, String) { let d = dot(vec3f(16777216.0, 1.0, -16777216.0), vec3f(1.0, 1.0, 1.0))\nlet e = dot(vec2f(0.1, 0.2), vec2f(3.0, 3.0))\nreturn (\"{d}\", \"{e}\") }",
    "(\"0\", \"0.90000004\")"
);
rt!(
    vecf_length_and_normalize,
    "decide.vectors-f32",
    "fn main() -> (String, String, vec2f) { let a = vec2f(3.0, 4.0)\nlet b = vec2f(1.0, 1.0)\nreturn (\"{length(a)}\", \"{length(b)}\", normalize(b)) }",
    "(\"5\", \"1.4142135\", vec2f(0.70710677, 0.70710677))"
);
rt!(
    vecf_normalize_of_zero_is_nan,
    "settle.vec-edges",
    "fn main() -> vec3f { return normalize(vec3f(0.0, 0.0, 0.0)) }",
    "vec3f(nan, nan, nan)"
);
rt!(
    vecf_mix_is_a_plus_b_minus_a_times_t,
    "vec.order",
    "fn main() -> vec2f { return mix(vec2f(1.0, 0.1), vec2f(3.0, 0.3), 0.25) }",
    "vec2f(1.5, 0.15)"
);
rt!(
    vecf_cross,
    "decide.vectors-f32",
    "fn main() -> vec3f { return cross(vec3f(1.0, 0.0, 0.0), vec3f(0.0, 1.0, 0.0)) }",
    "vec3f(0, 0, 1)"
);
rt!(
    inout_parameter_stored_or_returned_is_a_copy,
    "decide.inout-copies",
    "fn keep(p: inout [int]) -> [int] { let c = p\np.push(9)\nreturn c }\nfn give(p: inout [int]) -> [int] { return p }\nfn main() -> ([int], [int], [int], [int]) { var xs = [1]\nlet a = keep(&xs)\nvar ys = [1]\nvar d = give(&ys)\nd.push(5)\nreturn (a, xs, d, ys) }",
    "([1], [1, 9], [1, 5], [1])"
);
