//! Lists, maps, sets, bytes and vectors.

#[macro_use]
mod common;

rt!(
    list_literal_concat_empty,
    "list.type",
    "fn main() -> ([int], [int]) { let a = [1, 2]\nlet b: [int] = [3]\nreturn (a + b, [int]()) }",
    "([1, 2, 3], [])"
);
rt!(
    empty_literal_is_map_where_a_map_is_wanted,
    "list.empty-literal",
    "fn main() -> int { var m: [String: int] = []\nm[\"a\"] = 1\nreturn m.count }",
    "1"
);
rt!(
    index_traps_out_of_range,
    "list.index",
    "fn main() -> int { let xs = [1, 2]\nlet i: int = 2\nreturn xs[i] }",
    "trap:index"
);
rt!(
    negative_index_traps,
    "list.index",
    "fn main() -> int { let xs = [1, 2]\nlet i: int = -1\nreturn xs[i] }",
    "trap:index"
);
rt!(
    get_first_last_are_optional,
    "list.index",
    "fn main() -> (int?, int?, int?, int?) { let xs = [1, 2]\nlet e: [int] = []\nreturn (xs.get(5), xs.first, xs.last, e.first) }",
    "(none, 1, 2, none)"
);
rt!(
    change_functions,
    "list.change",
    "fn main() -> ([int], int, int) { var xs = [1, 2, 3, 4]\nxs.push(5, 6)\nxs[0] = 9\nxs.swapAt(0, 1)\nlet a = xs.removeFirst()\nlet b = xs.removeLast()\nxs.truncate(3)\nreturn (xs, a, b) }",
    "([9, 3, 4], 2, 6)"
);
rt!(
    remove_from_empty_traps,
    "list.change",
    "fn main() -> int { var xs: [int] = []\nreturn xs.removeFirst() }",
    "trap:index"
);
rt!(
    swap_out_of_range_traps,
    "list.change",
    "fn main() -> int { var xs = [1]\nxs.swapAt(0, 3)\nreturn 0 }",
    "trap:index"
);
rt!(
    drain_a_queue,
    "list.change",
    "fn main() -> int { var q = [3]\nvar total = 0\nwhile q.count > 0 {\nlet x = q.removeFirst()\ntotal += x\nif x > 1 { q.push(x - 1) }\n}\nreturn total }",
    "6"
);
rt!(
    list_fn_count_map_filter_flatmap_reduce,
    "list.fn.map",
    "fn main() -> ([int], [int], [int], int) { let xs = [1, 2, 3]\nreturn (xs.map((x) => x * 2), xs.filter((x) => x > 1), xs.flatMap((x) => [x, x]), xs.reduce(10, (a, x) => a + x)) }",
    "([2, 4, 6], [2, 3], [1, 1, 2, 2, 3, 3], 16)"
);
rt!(
    list_fn_any_all_find_find_index,
    "list.fn.find",
    "fn main() -> (bool, bool, int?, int?, int?) { let xs = [1, 2, 3]\nreturn (xs.any((x) => x > 2), xs.all((x) => x > 2), xs.find((x) => x > 1), xs.findIndex((x) => x > 1), xs.find((x) => x > 5)) }",
    "(true, false, 2, 1, none)"
);
rt!(
    list_fn_contains_index_of,
    "list.fn.indexOf",
    "fn main() -> (bool, int?, int?, int?) { let xs = [1, 2, 1]\nreturn (xs.contains(2), xs.indexOf(1), xs.lastIndexOf(1), xs.indexOf(7)) }",
    "(true, 0, 2, none)"
);
rt!(
    list_fn_slice_held_to_bounds,
    "list.fn.slice",
    "fn main() -> ([int], [int], [int], [int]) { let xs = [1, 2, 3]\nlet n: int = -5\nreturn (xs.slice(1), xs.slice(n, 2), xs.slice(2, 1), xs.slice(1, 9)) }",
    "([2, 3], [1, 2], [], [2, 3])"
);
rt!(
    list_fn_starts_with,
    "list.fn.startsWith",
    "fn main() -> (bool, bool, bool) { let xs = [1, 2, 3]\nreturn (xs.startsWith([2, 3], 1), xs.startsWith([3], 5), xs.startsWith([1, 2])) }",
    "(true, false, true)"
);
rt!(
    list_fn_reversed_min_max_join_indexed,
    "list.fn.reversed",
    "fn main() -> ([int], int?, int?, String, [(int, String)]) { let xs = [3, 1, 2]\nlet e: [int] = []\nreturn (xs.reversed(), xs.min(), e.max(), [\"a\", \"b\"].join(\"-\"), [\"x\"].indexed()) }",
    "([2, 1, 3], 1, none, \"a-b\", [(0, \"x\")])"
);
rt!(
    list_fn_min_max_floats,
    "list.fn.min",
    "fn main() -> (f64?, f64?) { let xs: [f64] = [2.0, nan, 1.0]\nlet ys: [f64] = [0.0, -0.0]\nreturn (xs.min(), ys.min()) }",
    "(nan, 0)"
);
rt!(
    list_fn_list_constructor,
    "list.fn.List",
    "fn main() -> [int] { return List(4, (i) => i * i) }",
    "[0, 1, 4, 9]"
);
rt!(
    sort_is_stable_merge_sort,
    "decide.sort",
    "fn main() -> [(int, String)] { let xs = [(2, \"a\"), (1, \"b\"), (2, \"c\"), (1, \"d\")]\nreturn xs.sorted((p, q) => p.0 < q.0) }",
    "[(1, \"b\"), (1, \"d\"), (2, \"a\"), (2, \"c\")]"
);
rt!(
    sort_with_a_non_ordering_follows_the_algorithm,
    "decide.sort",
    "fn main() -> ([int], [int]) { let xs = [1, 2, 3]\nlet ys = [1, 2, 3, 4]\nreturn (xs.sorted((a, b) => true), ys.sorted((a, b) => false)) }",
    "([3, 2, 1], [1, 2, 3, 4])"
);
rt!(
    bytes_behave_as_u8_lists,
    "decide.core-builtins",
    "fn main() -> (int, u8, bool) { let b = Bytes([1, 2, 3])\nlet c = b.slice(1) + Bytes([9])\nreturn (c.count, c[2], b == Bytes([1, 2, 3])) }",
    "(3, 9, true)"
);
rt!(
    bytes_take_changing_list_functions,
    "decide.bytes-lists",
    "fn main() -> (bool, u8, u8) { var b = Bytes([1, 2, 3, 4])\nb.push(5)\nb.swapAt(0, 1)\nlet a = b.removeFirst()\nlet z = b.removeLast()\nb.truncate(2)\nreturn (b == Bytes([1, 3]), a, z) }",
    "(true, 2, 5)"
);
rt!(
    map_read_write_functions,
    "map.read-write",
    "fn main() -> (int?, int?, bool, [String], [int], int) { var m: [String: int] = [\"a\": 1]\nm[\"b\"] = 2\nm.remove(\"a\")\nreturn (m[\"a\"], m[\"b\"], m.contains(\"b\"), m.keys, m.values, m.count) }",
    "(none, 2, true, [\"b\"], [2], 1)"
);
rt!(
    map_default_places,
    "map.default",
    "record R { n: int }\nfn main() -> (int, int, int) { var m: [String: int] = []\nm[\"a\", default: 0] += 1\nm[\"a\", default: 0] += 1\nvar r: [String: R] = []\nr[\"x\", default: R(n: 0)].n += 5\nlet plain = m[\"zz\", default: 7]\nreturn (m[\"a\", default: 0], r[\"x\", default: R(n: 0)].n, plain) }",
    "(2, 5, 7)"
);
// `[decide.map-default-lazy]`: a trapping default does not trap when the key exists, and traps
// when it is missing; in a read, a place and a compound assignment.
rt!(
    map_default_read_lazy_present,
    "decide.map-default-lazy",
    "fn main() -> int { var m: [String: int] = [\"a\": 4]\nlet xs: [int] = []\nlet i: int = 3\nreturn m[\"a\", default: xs[i]] }",
    "4"
);
rt!(
    map_default_read_lazy_missing,
    "decide.map-default-lazy",
    "fn main() -> int { var m: [String: int] = [\"a\": 4]\nlet xs: [int] = []\nlet i: int = 3\nreturn m[\"b\", default: xs[i]] }",
    "trap:index"
);
rt!(
    map_default_place_lazy_present,
    "decide.map-default-lazy",
    "fn main() -> int { var m: [String: int] = [\"a\": 4]\nlet xs: [int] = []\nlet i: int = 3\nm[\"a\", default: xs[i]] += 1\nreturn m[\"a\", default: 0] }",
    "5"
);
rt!(
    map_default_place_lazy_missing,
    "decide.map-default-lazy",
    "fn main() -> int { var m: [String: int] = [\"a\": 4]\nlet xs: [int] = []\nlet i: int = 3\nm[\"b\", default: xs[i]] += 1\nreturn 0 }",
    "trap:index"
);
rt!(
    map_default_nested_place_lazy,
    "decide.map-default-lazy",
    "fn main() -> int { var m: [String: [String: int]] = [\"a\": [\"x\": 1]]\nlet xs: [int] = []\nlet i: int = 3\nm[\"a\", default: []][\"x\", default: xs[i]] += 1\nreturn m[\"a\", default: []][\"x\", default: 0] }",
    "2"
);
rt!(
    map_default_nested_missing_parent_runs_inner_default,
    "decide.map-default-lazy",
    "fn main() -> int { var m: [String: [String: int]] = []\nm[\"a\", default: []][\"x\", default: 5] += 1\nreturn m[\"a\", default: []][\"x\", default: 0] }",
    "6"
);

/// A default that costs steps is not counted when the key exists.
#[test]
fn a_map_default_is_not_counted_when_the_key_exists() {
    let _rule: &str = "decide.map-default-lazy";
    let src = |key: &str| {
        format!(
            "fn burn() -> int {{ var t = 0\nfor i in 0 ..< 500 {{ t += 1 }}\nreturn t }}\nfn main() -> int {{ var m: [String: int] = [\"a\": 1]\nm[\"{key}\", default: burn()] += 1\nreturn m[\"a\", default: burn()] }}"
        )
    };
    let b = bench_eval::Budget {
        steps: 300,
        ..bench_eval::Budget::default()
    };
    assert_eq!(common::show_with(&src("a"), b), "2");
    assert_eq!(common::show_with(&src("b"), b), "trap:steps");
}
rt!(
    map_default_push,
    "list.change",
    "fn main() -> [int] { var m: [String: [int]] = []\nm[\"k\", default: []].push(1)\nm[\"k\", default: []].push(2)\nreturn m[\"k\", default: []] }",
    "[1, 2]"
);
rt!(
    map_keeps_insertion_order,
    "settle.collections",
    "fn main() -> ([String], [String], [String]) { var m: [String: int] = [\"a\": 1, \"b\": 2, \"c\": 3]\nm[\"a\"] = 9\nlet k1 = m.keys\nm.remove(\"a\")\nm[\"a\"] = 1\nreturn (k1, m.keys, Set([3, 1, 2]).items.map((x) => \"{x}\")) }",
    "([\"a\", \"b\", \"c\"], [\"b\", \"c\", \"a\"], [\"3\", \"1\", \"2\"])"
);
rt!(
    map_set_equality_ignores_order,
    "settle.collections",
    "fn main() -> (bool, bool, bool) { let a: [String: int] = [\"a\": 1, \"b\": 2]\nlet b: [String: int] = [\"b\": 2, \"a\": 1]\nreturn (a == b, Set([1, 2]) == Set([2, 1]), [1, 2] == [2, 1]) }",
    "(true, true, false)"
);
rt!(
    set_functions,
    "set.type",
    "fn main() -> (int, bool, bool) { var s = Set([1, 2, 2])\ns.insert(3)\ns.remove(1)\nreturn (s.count, s.contains(2), s.contains(1)) }",
    "(2, true, false)"
);
rt!(
    set_and_map_of_composites,
    "rec.equality",
    "record P { x: int, y: int }\nfn main() -> (int, int) { var s: Set<(int, int)> = Set<(int, int)>()\ns.insert((1, 2))\ns.insert((1, 2))\nvar m: [P: int] = [P(x: 1, y: 2): 5]\nreturn (s.count, m[P(x: 1, y: 2)] ?? 0) }",
    "(1, 5)"
);
rt!(
    keys_compare_as_same_value_zero,
    "decide.equality-keys",
    "fn main() -> (int, bool, bool, bool, int) { let n: f64 = nan\nlet z: f64 = -0.0\nlet xs: [f64] = [n, 0.0]\nvar m: [f64: int] = []\nm[0.0] = 1\nm[z] = 2\nreturn (Set([n, n]).count, xs.contains(n), n == n, xs.contains(z), m.count) }",
    "(1, true, false, true, 1)"
);
rt!(
    keys_same_value_zero_inside_a_tuple,
    "decide.equality-keys",
    "fn main() -> int { let n: f64 = nan\nreturn Set([(n, 1), (n, 1)]).count }",
    "1"
);
rt!(
    capacity_traps_on_push_and_concat,
    "decide.capacity",
    "fn main() -> int { var xs: [int max 2] = [1, 2]\nxs.push(3)\nreturn xs.count }",
    "trap:capacity"
);
rt!(
    capacity_traps_on_concat,
    "decide.capacity",
    "fn main() -> int { let xs: [int max 2] = [1, 2]\nlet ys = xs + [3]\nreturn ys.count }",
    "trap:capacity"
);
rt!(
    vec_basics,
    "vec.basics",
    "fn main() -> (f64, f64, f64, bool) { let a = vec3(1.0, 2.0, 3.0)\nlet b = a.with(y: 5.0)\nlet i: int = 2\nreturn (a.x, b.y, a[i], a == b) }",
    "(1, 5, 3, false)"
);
rt!(
    vec_index_out_of_range_traps,
    "vec.basics",
    "fn main() -> f64 { let a = vec2(1.0, 2.0)\nlet i: int = 2\nreturn a[i] }",
    "trap:index"
);
rt!(
    vec_operators,
    "vec.basics",
    "fn main() -> (vec2, vec2, vec2, vec2) { let a = vec2(1.0, 2.0)\nlet b = vec2(3.0, 5.0)\nreturn (a + b, b - a, a * 2.0, b / 2.0) }",
    "(vec2(4, 7), vec2(2, 3), vec2(2, 4), vec2(1.5, 2.5))"
);
rt!(
    vec_functions,
    "vec.basics",
    "fn main() -> (f64, f64, vec3, vec2) { let a = vec2(3.0, 4.0)\nreturn (length(a), dot(a, a), cross(vec3(1.0, 0.0, 0.0), vec3(0.0, 1.0, 0.0)), mix(vec2(0.0, 0.0), vec2(2.0, 4.0), 0.5)) }",
    "(5, 25, vec3(0, 0, 1), vec2(1, 2))"
);
rt!(
    vec_dot_adds_left_to_right,
    "vec.order",
    "fn main() -> f64 { return dot(vec3(10000000000000000.0, 1.0, -10000000000000000.0), vec3(1.0, 1.0, 1.0)) }",
    "0"
);
rt!(
    vec_normalize_of_zero_is_nan,
    "settle.vec-edges",
    "fn main() -> vec3 { return normalize(vec3(0.0, 0.0, 0.0)) }",
    "vec3(nan, nan, nan)"
);
rt!(
    vec_mix_is_a_plus_b_minus_a_times_t,
    "vec.order",
    "fn main() -> (vec2, f64) { return (mix(vec2(1.0, 1.0), vec2(3.0, 5.0), 0.25), mix(1.0, 3.0, 0.5)) }",
    "(vec2(1.5, 2), 2)"
);
rt!(
    vec_component_assignment,
    "decide.vectors",
    "fn main() -> vec2 { var a = vec2(1.0, 2.0)\na.x = 7.0\nreturn -a }",
    "vec2(-7, -2)"
);
