//! Collections, tuples, vectors, records, enums, unions, `match` and optionals: LANGUAGE.md
//! "Absence", "Records, enums and unions", "Lists, maps and sets", "Vectors".

use crate::common;

use bench_check::*;
use common::*;

const P: &str = "record P { x: int, y: int = 0, z: int?, name: String = \"p\" }\nenum Color { red, green, blue }\nunion Shape { circle(r: f64), rect(w: f64, h: f64), dot }\n";

fn g(body: &str) -> String {
    format!(
        "{P}fn f(xs: [int], ys: [String], m: [String: int], s: Set<int>, p: P, col: Color, sh: Shape, o: int?, n: int, b: Bytes) {{\n{body}\n}}"
    )
}

// ---- [list.type], [decide.capacity] ----
ok!(
    list_type_ok,
    "list.type",
    &g("let a = [1, 2]\nlet d = [int]()\nlet e = xs + xs\nlet h: [int max 4] = [1, 2]\nlet k: [[int]] = [[1], []]")
);
ok!(
    list_max_constant_ok,
    "decide.capacity",
    "let CAP: int = 4\nfn f(xs: [int max CAP]) -> [int] { return xs }"
);
bad!(
    list_mixed_items_bad,
    "list.type",
    codes::MISMATCH,
    &g("let a = [1, \"a\"]")
);
bad!(
    list_join_mismatch_bad,
    "list.type",
    codes::MISMATCH,
    &g("let a = xs + ys")
);
bad!(
    list_max_variable_bad,
    "decide.capacity",
    codes::CAPACITY,
    &g("let k = 3\nlet e: [int max k] = []")
);
bad!(
    list_max_larger_into_smaller_bad,
    "decide.capacity",
    codes::MISMATCH,
    "fn f(xs: [int max 8]) -> [int max 4] { return xs }"
);
bad!(
    list_unbounded_into_max_bad,
    "decide.capacity",
    codes::MISMATCH,
    "fn f(xs: [int]) -> [int max 4] { return xs }"
);
ok!(
    list_max_smaller_into_larger_ok,
    "decide.capacity",
    "fn f(xs: [int max 4]) -> [int max 8] { return xs }\nfn g(xs: [int max 4]) -> [int] { return xs }"
);
ok!(
    list_max_join_keeps_left_ok,
    "decide.capacity",
    "fn f(xs: [int max 4], ys: [int]) -> [int max 4] { return xs + ys }"
);
bad!(
    list_max_join_unbounded_left_bad,
    "decide.capacity",
    codes::MISMATCH,
    "fn f(xs: [int], ys: [int max 4]) -> [int max 4] { return xs + ys }"
);
bad!(
    list_max_literal_too_long_bad,
    "decide.capacity",
    codes::CAPACITY,
    &g("let e: [int max 1] = [1, 2]")
);

// ---- [decide.capacity] on maps: a `max` is part of the type, as a list's is ----
ok!(
    map_max_literal_and_empty_ok,
    "decide.capacity",
    &g(
        "let a: [String: int max 2] = [\"a\": 1, \"b\": 2]\nvar c2: [String: int max 2] = []\nlet c = [String: int max 2]()"
    )
);
ok!(
    map_max_smaller_into_larger_ok,
    "decide.capacity",
    "fn f(m: [String: int max 4]) -> [String: int max 8] { return m }\nfn g(m: [String: int max 4]) -> [String: int] { return m }\nfn h(a: [String: int max 4], b: [String: int]) -> bool { return a == b && b == a }\nfn n(a: [[String: int max 4]], b: [String: [String: int max 1]]) -> [String: int max 1]? { return b[\"x\"] }"
);
bad!(
    map_max_larger_into_smaller_bad,
    "decide.capacity",
    codes::MISMATCH,
    "fn f(m: [String: int max 8]) -> [String: int max 4] { return m }"
);
bad!(
    map_unbounded_into_max_bad,
    "decide.capacity",
    codes::MISMATCH,
    "fn f(m: [String: int]) -> [String: int max 4] { return m }"
);
bad!(
    map_unbounded_constructor_into_max_bad,
    "decide.capacity",
    codes::MISMATCH,
    &g("var m: [String: int max 4] = [String: int]()")
);
bad!(
    map_max_literal_too_long_bad,
    "decide.capacity",
    codes::CAPACITY,
    &g("let e: [String: int max 1] = [\"a\": 1, \"b\": 2]")
);
bad!(
    map_max_variable_bad,
    "decide.capacity",
    codes::CAPACITY,
    &g("let k = 3\nlet e: [String: int max k] = []")
);

// ---- [inout.max]: the callee stores into the caller's place, so the `max` must be the same ----
ok!(
    inout_same_max_ok,
    "decide.capacity",
    "fn put(m: inout [int: int max 2], xs: inout [[int] max 2]) {}\nfn each<V>(m: inout [int: V]) {}\nfn any<T>(x: inout T) {}\nfn f() { var m: [int: int max 2] = []\nvar xs: [[int] max 2] = []\nput(&m, &xs)\nany(&m)\nvar u: [int: int] = []\neach(&u) }"
);
bad!(
    inout_map_max_into_unbounded_bad,
    "decide.capacity",
    codes::MISMATCH,
    "fn put(m: inout [int: int]) { m[2] = 2 }\nfn f() { var m: [int: int max 1] = [1: 1]\nput(&m) }"
);
bad!(
    inout_map_max_generic_bad,
    "decide.capacity",
    codes::MISMATCH,
    "fn put<V>(m: inout [int: V]) {}\nfn f() { var m: [int: int max 1] = [1: 1]\nput(&m) }"
);
bad!(
    inout_list_max_into_unbounded_bad,
    "decide.capacity",
    codes::MISMATCH,
    "fn put(xs: inout [int]) { xs.push(2) }\nfn f() { var xs: [int max 1] = [1]\nput(&xs) }"
);
bad!(
    inout_unbounded_into_max_bad,
    "decide.capacity",
    codes::MISMATCH,
    "fn put(m: inout [int: int max 1]) {}\nfn f() { var m: [int: int] = []\nput(&m) }"
);
bad!(
    inout_other_max_bad,
    "decide.capacity",
    codes::MISMATCH,
    "fn put(xs: inout [int max 4]) {}\nfn f() { var xs: [int max 8] = []\nput(&xs) }"
);
bad!(
    inout_nested_max_bad,
    "decide.capacity",
    codes::MISMATCH,
    "fn put(xs: inout [[int]]) {}\nfn f() { var xs: [[int max 1]] = []\nput(&xs) }"
);
bad!(
    inout_map_max_through_a_generic_bad,
    "decide.capacity",
    codes::MISMATCH,
    "fn put<W>(m: inout [int: W]) {}\nfn f<V>(m: inout [int: V max 1]) { put(&m) }"
);
bad!(
    inout_optional_place_max_bad,
    "decide.capacity",
    codes::MISMATCH,
    "fn put(xs: inout [int]) {}\nfn f(o: [int max 1]?) { var x = o\nif x != none { put(&x) } }"
);

// ---- [list.empty-literal] ----
ok!(
    empty_literal_ok,
    "list.empty-literal",
    &(g("var a: [int] = []\nvar d: [String: int] = []\nlet e = P(x: 1)\nlet h = take([])")
        + "\nfn take(xs: [int]) -> int { return 1 }\nrecord R { xs: [int] = [] }\nfn k() -> R { return R() }")
);
bad!(
    empty_literal_no_type_bad,
    "list.empty-literal",
    codes::NEEDS_TYPE,
    &g("let a = []")
);

// ---- [list.index], [list.change] ----
ok!(
    list_index_ok,
    "list.index",
    &g(
        "let a: int = xs[0]\nlet d: int? = xs.get(1)\nlet e: int? = xs.first\nlet h: int? = xs.last\nlet k: int = xs.count"
    )
);
bad!(
    list_index_type_bad,
    "list.index",
    codes::MISMATCH,
    &g("let a = xs[\"a\"]")
);
bad!(
    list_get_not_plain_bad,
    "list.index",
    codes::MISMATCH,
    &g("let a: int = xs.get(1)")
);
bad!(
    list_count_called_bad,
    "settle.properties",
    codes::PROPERTY_CALLED,
    &g("let a = xs.count()"),
    "count"
);
bad!(
    list_no_member_bad,
    "settle.properties",
    codes::NO_MEMBER,
    &g("let a = xs.size")
);
ok!(
    list_change_ok,
    "list.change",
    &g(
        "var v = xs\nv.push(1)\nv.push(1, 2)\nv[0] = 3\nv.swapAt(0, 1)\nv.truncate(1)\nlet a = v.removeFirst() + v.removeLast()"
    )
);
ok!(
    list_change_deep_ok,
    "list.change",
    "record R { xs: [int] }\nfn f(r: inout R, m: inout [String: [int]]) {\nr.xs.push(1)\nm[\"a\", default: []].push(2)\n}"
);
bad!(
    list_change_let_bad,
    "list.change",
    codes::NOT_ASSIGNABLE,
    &g("xs.push(1)"),
    "var"
);
bad!(
    list_change_index_let_bad,
    "list.change",
    codes::NOT_ASSIGNABLE,
    &g("let v = xs\nv[0] = 1"),
    "var"
);
bad!(
    list_change_type_bad,
    "list.change",
    codes::MISMATCH,
    &g("var v = xs\nv.push(\"a\")")
);
bad!(
    list_change_call_result_bad,
    "list.change",
    codes::NOT_ASSIGNABLE,
    &g("xs.reversed().push(1)")
);

// ---- [list.fn.*] each row ----
ok!(
    list_fn_count_ok,
    "list.fn.count",
    &g("let a = xs.count + ys.count + b.count")
);
bad!(
    list_fn_count_bad,
    "list.fn.count",
    codes::NO_MEMBER,
    &g("let a = n.count")
);
ok!(
    list_fn_map_ok,
    "list.fn.map",
    &(g("let a: [int] = xs.map((v) => v * 2)\nlet d: [String] = xs.map((v) => \"{v}\")\nlet e = xs.map(double)")
        + "\nfn double(x: int) -> int { return x * 2 }")
);
bad!(
    list_fn_map_arity_bad,
    "list.fn.map",
    codes::ARITY,
    &g("let a = xs.map((v, w) => v)")
);
ok!(
    list_fn_filter_ok,
    "list.fn.filter",
    &g("let a: [int] = xs.filter((v) => v > 1)")
);
bad!(
    list_fn_filter_bad,
    "list.fn.filter",
    codes::MISMATCH,
    &g("let a = xs.filter((v) => v)")
);
ok!(
    list_fn_flatmap_ok,
    "list.fn.flatMap",
    &g("let a: [int] = xs.flatMap((v) => [v, v])")
);
bad!(
    list_fn_flatmap_bad,
    "list.fn.flatMap",
    codes::MISMATCH,
    &g("let a = xs.flatMap((v) => v)")
);
ok!(
    list_fn_reduce_ok,
    "list.fn.reduce",
    &g("let a: int = xs.reduce(0, (acc, v) => acc + v)\nlet d: String = xs.reduce(\"\", (acc, v) => acc + \"{v}\")")
);
bad!(
    list_fn_reduce_bad,
    "list.fn.reduce",
    codes::BAD_OPERAND,
    &g("let a = xs.reduce(0, (acc, v) => acc + \"a\")")
);
ok!(
    list_fn_any_all_contains_ok,
    "list.fn.any",
    &g("let a = xs.any((v) => v > 1) && xs.all((v) => v > 1) && xs.contains(3)")
);
bad!(
    list_fn_any_bad,
    "list.fn.any",
    codes::MISMATCH,
    &g("let a = xs.any((v) => 1)")
);
ok!(list_fn_all_ok, "list.fn.all", &g("let a = all(xs, (v) => v > 0)"));
bad!(list_fn_all_bad, "list.fn.all", codes::MISMATCH, &g("let a = xs.all(1)"));
ok!(
    list_fn_contains_ok,
    "list.fn.contains",
    &g("let a = xs.contains(1)\nlet d = ys.contains(\"a\")\nlet e = m.contains(\"k\")\nlet h = s.contains(2)")
);
bad!(
    list_fn_contains_bad,
    "list.fn.contains",
    codes::MISMATCH,
    &g("let a = xs.contains(\"a\")")
);
ok!(
    list_fn_find_ok,
    "list.fn.find",
    &g("let a: int? = xs.find((v) => v > 1)")
);
bad!(
    list_fn_find_bad,
    "list.fn.find",
    codes::MISMATCH,
    &g("let a: int = xs.find((v) => v > 1)")
);
ok!(
    list_fn_findindex_ok,
    "list.fn.findIndex",
    &g("let a: int? = xs.findIndex((v) => v > 1)")
);
bad!(
    list_fn_findindex_bad,
    "list.fn.findIndex",
    codes::MISMATCH,
    &g("let a: int = xs.findIndex((v) => v > 1)")
);
ok!(list_fn_indexof_ok, "list.fn.indexOf", &g("let a: int? = xs.indexOf(3)"));
bad!(
    list_fn_indexof_bad,
    "list.fn.indexOf",
    codes::MISMATCH,
    &g("let a = xs.indexOf(\"a\")")
);
ok!(
    list_fn_slice_ok,
    "list.fn.slice",
    &g("let a: [int] = xs.slice(1) + xs.slice(1, 2)\nlet d: Bytes = b.slice(1)")
);
bad!(
    list_fn_slice_bad,
    "list.fn.slice",
    codes::MISMATCH,
    &g("let a = xs.slice(\"a\")")
);
ok!(
    list_fn_startswith_ok,
    "list.fn.startsWith",
    &g("let a: bool = xs.startsWith([1]) || xs.startsWith([1], 2)")
);
bad!(
    list_fn_startswith_bad,
    "list.fn.startsWith",
    codes::MISMATCH,
    &g("let a = xs.startsWith([\"a\"])")
);
ok!(
    list_fn_lastindexof_ok,
    "list.fn.lastIndexOf",
    &g("let a: int? = xs.lastIndexOf(2)")
);
bad!(
    list_fn_lastindexof_bad,
    "list.fn.lastIndexOf",
    codes::MISMATCH,
    &g("let a = xs.lastIndexOf(\"a\")")
);
ok!(
    list_fn_reversed_ok,
    "list.fn.reversed",
    &g("let a: [int] = xs.reversed()\nlet d: Bytes = b.reversed()")
);
bad!(
    list_fn_reversed_bad,
    "list.fn.reversed",
    codes::NO_FUNCTION,
    &g("let a = n.reversed()")
);
ok!(
    list_fn_minmax_ok,
    "list.fn.min",
    &g("let a: int? = xs.min() ?? xs.max()\nlet d: f64? = [1.5].max()")
);
bad!(
    list_fn_minmax_strings_bad,
    "list.fn.min",
    codes::NO_FUNCTION,
    &g("let a = ys.min()")
);
ok!(list_fn_max_ok, "list.fn.max", &g("let a: int? = max(xs)"));
bad!(
    list_fn_max_bad,
    "list.fn.max",
    codes::NO_FUNCTION,
    &g("let a = ys.max()")
);
ok!(
    list_fn_sorted_ok,
    "list.fn.sorted",
    &g("let a: [int] = xs.sorted((p, q) => p < q)\nlet d: Bytes = b.sorted((p, q) => p < q)")
);
bad!(
    list_fn_sorted_bad,
    "list.fn.sorted",
    codes::MISMATCH,
    &g("let a = xs.sorted((p, q) => p)")
);
ok!(list_fn_join_ok, "list.fn.join", &g("let a: String = ys.join(\",\")"));
bad!(
    list_fn_join_bad,
    "list.fn.join",
    codes::NO_FUNCTION,
    &g("let a = xs.join(\",\")")
);
ok!(
    list_fn_indexed_ok,
    "list.fn.indexed",
    &g("let a: [(int, String)] = ys.indexed()")
);
bad!(
    list_fn_indexed_bad,
    "list.fn.indexed",
    codes::MISMATCH,
    &g("let a: [(int, int)] = ys.indexed()")
);
ok!(
    list_fn_list_ok,
    "list.fn.List",
    &g("let a: [int] = List(3, (i) => i * 2)\nlet d = List(2, (i) => f64(i))")
);
bad!(list_fn_list_bad, "list.fn.List", codes::ARITY, &g("let a = List(3)"));
bad!(
    list_fn_list_lambda_bad,
    "list.fn.List",
    codes::MISMATCH,
    &g("let a: [int] = List(3, (i) => \"a\")")
);
bad!(
    list_no_such_fn_bad,
    "list.fn.map",
    codes::NO_FUNCTION,
    &g("let a = xs.sum()")
);

// ---- [decide.core-builtins], [decide.core-signatures] ----
ok!(
    core_overload_by_first_ok,
    "decide.core-builtins",
    &g("let a = s.count + m.count + xs.count + ys.count\nlet d = ys.contains(\"a\") && \"abc\".contains(\"a\")")
);
ok!(
    core_function_by_name_ok,
    "decide.core-builtins",
    &g("let a = xs.map(abs)\nlet d = List(2, (i) => f64(i)).map(abs)")
);
bad!(
    core_function_by_name_unfixed_bad,
    "decide.core-builtins",
    codes::FN_VALUE,
    &g("let a = abs")
);
ok!(
    core_bytes_ok,
    "decide.core-signatures",
    "fn f(b: Bytes, xs: [u8]) -> Bytes {\nlet c = Bytes(xs)\nlet n: u8 = b[0]\nlet d = b.get(1) ?? 0\nreturn b.slice(1) + b.reversed() + c.filter((v) => v > 1)\n}"
);
ok!(
    core_bytes_for_ok,
    "decide.core-signatures",
    "fn f(b: Bytes) -> int {\nvar t = 0\nfor v in b { t += int(v) }\nreturn t + b.count\n}"
);
bad!(
    core_bytes_arg_bad,
    "decide.core-signatures",
    codes::MISMATCH,
    "fn f(xs: [int]) -> Bytes { return Bytes(xs) }"
);
ok!(
    core_set_ok,
    "decide.core-signatures",
    &g("let a: Set<String> = Set(ys)\nlet d = Set([1, 2])")
);
bad!(
    core_set_type_bad,
    "decide.core-signatures",
    codes::MISMATCH,
    &g("let a: Set<String> = Set(xs)")
);
bad!(
    core_set_not_list_bad,
    "decide.core-signatures",
    codes::MISMATCH,
    &g("let a = Set(1)")
);

// ---- [map.*] ----
ok!(
    map_type_ok,
    "map.type",
    &g("let a = [\"a\": 1, \"b\": 2]\nlet d = [String: int]()\nlet e: [String: [int]] = [\"a\": []]")
);
bad!(
    map_mixed_keys_bad,
    "map.type",
    codes::MISMATCH,
    &g("let a = [\"a\": 1, 2: 2]")
);
ok!(
    map_read_write_ok,
    "map.read-write",
    &g("let a: int? = m[\"a\"]\nvar v = m\nv[\"a\"] = 1")
);
bad!(
    map_read_key_type_bad,
    "map.read-write",
    codes::MISMATCH,
    &g("let a = m[1]")
);
bad!(
    map_write_let_bad,
    "map.read-write",
    codes::NOT_ASSIGNABLE,
    &g("m[\"a\"] = 1"),
    "var"
);
bad!(
    map_write_type_bad,
    "map.read-write",
    codes::MISMATCH,
    &g("var v = m\nv[\"a\"] = \"x\"")
);
ok!(
    map_functions_ok,
    "map.functions",
    &g(
        "var v = m\nv.remove(\"a\")\nlet k: [String] = v.keys\nlet w: [int] = v.values\nlet c = v.count + 1\nlet h = v.contains(\"x\")"
    )
);
bad!(
    map_functions_remove_type_bad,
    "map.functions",
    codes::MISMATCH,
    &g("var v = m\nv.remove(1)")
);
ok!(
    map_default_ok,
    "map.default",
    &g("var v = m\nv[\"a\", default: 0] += 1\nlet r: int = v[\"a\", default: 0]\nlet q = v[\"b\", default: 0] + 1")
);
bad!(
    map_default_compound_bad,
    "map.default",
    codes::MAP_COMPOUND,
    &g("var v = m\nv[\"a\"] += 1"),
    "default:"
);
bad!(
    map_default_type_bad,
    "map.default",
    codes::MISMATCH,
    &g("let r = m[\"a\", default: \"x\"]")
);
ok!(
    map_default_record_ok,
    "map.default",
    "record R { n: int = 0 }\nfn f(m: inout [String: R]) { m[\"a\", default: R()].n += 1 }"
);
bad!(
    map_default_on_list_bad,
    "map.default",
    codes::BAD_OPERAND,
    &g("let a = xs[0, default: 1]")
);
ok!(
    set_type_ok,
    "set.type",
    &g(
        "let a = Set(xs)\nlet d = Set<int>()\nvar v = s\nv.insert(1)\nv.remove(2)\nlet e = v.contains(1)\nlet h: [int] = v.items\nlet k = v.count"
    )
);
bad!(
    set_insert_let_bad,
    "set.type",
    codes::NOT_ASSIGNABLE,
    &g("s.insert(1)"),
    "var"
);
bad!(
    set_insert_type_bad,
    "set.type",
    codes::MISMATCH,
    &g("var v = s\nv.insert(\"a\")")
);

// ---- [rec.tuple] ----
ok!(
    tuple_ok,
    "rec.tuple",
    &g("let t = (1, \"a\")\nlet a: int = t.0\nlet d: String = t.1\nlet (e, k) = t\nlet (h, _) = t")
);
bad!(
    tuple_index_bad,
    "rec.tuple",
    codes::NO_MEMBER,
    &g("let t = (1, \"a\")\nlet a = t.2")
);
bad!(
    tuple_arity_bad,
    "rec.tuple",
    codes::MISMATCH,
    &g("let t = (1, \"a\")\nlet (a, d, e) = t")
);
bad!(
    tuple_type_bad,
    "rec.tuple",
    codes::MISMATCH,
    &g("let t: (int, int) = (1, \"a\")")
);

// ---- [loop.forms], [loop.range], [decide.for-sources], [settle.for] ----
ok!(
    loop_forms_ok,
    "loop.forms",
    &g(
        "for v in xs { let a = v + 1 }\nfor _ in 0 ..< 3 { }\nfor i in 0 ..< xs.count + 1 { let a = i + 1 }\nfor (i, v) in xs.indexed() { let a = i + v }\nfor (k, v) in m { let a = k + \"a\"\nlet h = v + 1 }\nfor (a, d) in [(1, \"a\")] { let e = a + 1 }\nwhile xs.count > 0 { break }\nfor v in s.items { continue }\nfor c in \"ab\".chars { }"
    )
);
ok!(
    loop_range_ok,
    "loop.range",
    &(g("for i in 0 ..< one() { let a: int = i }") + "\nfn one() -> int { return 1 }")
);
bad!(
    loop_range_float_bad,
    "loop.range",
    codes::LITERAL_RANGE,
    &g("for i in 0 ..< 2.5 { }")
);
bad!(
    loop_range_string_bad,
    "loop.range",
    codes::MISMATCH,
    &g("for i in 0 ..< \"a\" { }")
);
bad!(
    for_source_set_bad,
    "decide.for-sources",
    codes::FOR_SOURCE,
    &g("for v in s { }"),
    ".items"
);
bad!(
    for_source_string_bad,
    "decide.for-sources",
    codes::FOR_SOURCE,
    &g("for c in \"ab\" { }"),
    ".chars"
);
bad!(
    for_source_int_bad,
    "decide.for-sources",
    codes::FOR_SOURCE,
    &g("for c in 5 { }")
);
bad!(
    for_tuple_on_plain_bad,
    "loop.forms",
    codes::MISMATCH,
    &g("for (a, d) in xs { }")
);
ok!(settle_for_ok, "settle.for", &g("for v in xs { var t = v\nt += 1 }"));

// ---- [vec.basics], [vec.order], [decide.vectors] ----
ok!(
    vec_basics_ok,
    "vec.basics",
    "fn f(v: vec2, w: vec3, q: vec4) {\nlet a = vec2(1, 2) + v - v\nlet b = w * 2.0 / 3.0\nlet c: f64 = v.x + w.y + w.z + q.w + v[1]\nlet d = v.with(x: 1.0)\nlet e: f64 = dot(v, v) + length(w) + dot(w, w)\nlet g = normalize(q)\nlet h = mix(v, v, 0.5)\nlet j = cross(w, w)\nlet i = vec4(1, 2, 3, 4)\n}"
);
ok!(
    vec_order_ok,
    "vec.order",
    "fn f(a: vec3, b: vec3) -> f64 { return dot(a, b) + length(a - b) }"
);
ok!(
    vec_extra_ok,
    "decide.vectors",
    "fn f(v: vec2, a: f64) -> vec2 {\nvar w = -v\nw.x = 1.0\nlet r = a * v\nlet z: f64 = mix(a, a, 0.5)\nreturn w + r\n}"
);
bad!(
    vec_size_mix_bad,
    "vec.basics",
    codes::BAD_OPERAND,
    "fn f(v: vec2, w: vec3) -> vec2 { return v + w }"
);
bad!(
    vec_component_bad,
    "vec.basics",
    codes::NO_MEMBER,
    "fn f(v: vec2) -> f64 { return v.z }"
);
bad!(
    vec_cross_bad,
    "vec.basics",
    codes::NO_FUNCTION,
    "fn f(v: vec2) -> vec2 { return v.cross(v) }"
);
bad!(
    vec_times_vec_bad,
    "vec.basics",
    codes::BAD_OPERAND,
    "fn f(v: vec2) -> vec2 { return v * v }"
);
bad!(
    vec_arity_bad,
    "vec.basics",
    codes::ARITY,
    "fn f() -> vec3 { return vec3(1, 2) }"
);
bad!(
    vec_int_scale_bad,
    "decide.vectors",
    codes::BAD_OPERAND,
    "fn f(v: vec2, n: int) -> vec2 { return v * n }"
);
bad!(
    vec_plus_float_bad,
    "decide.vectors",
    codes::BAD_OPERAND,
    "fn f(v: vec2) -> vec2 { return v + 1.0 }"
);

// ---- [decide.vectors-f32] ----
ok!(
    vecf_basics_ok,
    "decide.vectors-f32",
    "fn f(v: vec2f, w: vec3f, q: vec4f, a: f32) {\nlet p = vec2f(a, 1.0) + v - v\nlet b = w * a / a\nlet c: f32 = v.x + w.y + w.z + q.w + v[1]\nlet d = v.with(x: a)\nlet e: f32 = dot(v, v) + length(w) + dot(w, w)\nlet g = normalize(q)\nlet h = mix(v, v, a)\nlet j = cross(w, w)\nlet i = vec4f(a, a, a, a)\n}"
);
ok!(
    vecf_extras_ok,
    "decide.vectors-f32",
    "fn f(v: vec2f, a: f32) -> vec2f {\nvar w = -v\nw.x = a\nlet r = a * v\nreturn w + r\n}"
);
ok!(
    vecf_convert_ok,
    "decide.vectors-f32",
    "fn f(v: vec3, w: vec3f, a: vec2, b: vec4f, c: vec2f, d: vec4) {\nlet x: vec3f = vec3f(v)\nlet y: vec3 = vec3(w)\nlet p: vec2f = vec2f(a)\nlet q: vec4 = vec4(b)\nlet r: vec2 = vec2(c)\nlet s: vec4f = vec4f(d)\n}"
);
ok!(
    vecf_literals_ok,
    "decide.vectors-f32",
    "fn f(v: vec3f) -> vec3f {\nlet a = v * 2.0\nlet b = 0.5 * v\nlet c = v / 4\nlet d = vec3f(1, 2.5, 3)\nreturn a + b + c + d\n}"
);
bad!(
    vecf_convert_wrong_size_bad,
    "decide.vectors-f32",
    codes::ARITY,
    "fn f(v: vec2) -> vec3f { return vec3f(v) }"
);
bad!(
    vecf_convert_same_kind_bad,
    "decide.vectors-f32",
    codes::ARITY,
    "fn f(v: vec3f) -> vec3f { return vec3f(v) }"
);
bad!(
    vecf_literal_not_f32_bad,
    "decide.vectors-f32",
    codes::LITERAL_RANGE,
    "fn f(v: vec3f) -> vec3f { return v * 0.1 + vec3f(16777217, 0, 0) }"
);
bad!(
    vecf_mix_kinds_bad,
    "decide.vectors-f32",
    codes::BAD_OPERAND,
    "fn f(v: vec3f, w: vec3) -> vec3f { return v + w }"
);
bad!(
    vecf_assign_f64_vec_bad,
    "decide.vectors-f32",
    codes::MISMATCH,
    "fn f(v: vec3) -> vec3f { return v }"
);
bad!(
    vecf_scale_f64_bad,
    "decide.vectors-f32",
    codes::BAD_OPERAND,
    "fn f(v: vec3f, a: f64) -> vec3f { return v * a }"
);
bad!(
    vecf_f64_scaled_by_f32_bad,
    "decide.vectors-f32",
    codes::BAD_OPERAND,
    "fn f(v: vec3, a: f32) -> vec3 { return v * a }"
);
bad!(
    vecf_ctor_f64_arg_bad,
    "decide.vectors-f32",
    codes::MISMATCH,
    "fn f(a: f64) -> vec2f { return vec2f(a, 1.0) }"
);
bad!(
    vecf_ctor_arity_bad,
    "decide.vectors-f32",
    codes::ARITY,
    "fn f() -> vec3f { return vec3f(1.0, 2.0) }"
);
bad!(
    vecf_dot_mixed_bad,
    "decide.vectors-f32",
    codes::MISMATCH,
    "fn f(v: vec3f, w: vec3) -> f32 { return dot(v, w) }"
);
bad!(
    vecf_dot_is_f32_bad,
    "decide.vectors-f32",
    codes::MISMATCH,
    "fn f(v: vec3f) -> f64 { return dot(v, v) }"
);
bad!(
    vecf_component_bad,
    "decide.vectors-f32",
    codes::NO_MEMBER,
    "fn f(v: vec2f) -> f32 { return v.z }"
);
bad!(
    vecf_cross_size_bad,
    "decide.vectors-f32",
    codes::NO_FUNCTION,
    "fn f(v: vec2f) -> vec2f { return v.cross(v) }"
);
bad!(
    vecf_component_f64_bad,
    "decide.vectors-f32",
    codes::MISMATCH,
    "fn f(v: vec2f) -> f64 { return v.x }"
);

// ---- [rec.record], [rec.change], [settle.construct], [rec.equality] ----
ok!(
    record_make_ok,
    "rec.record",
    &g(
        "let a = P(x: 1)\nlet d = P(name: \"q\", x: 1, z: 2)\nlet e: P = .(x: 1, y: 2)\nvar r = p\nr.x = 3\nr.y += 1\nlet h = p.with(x: 5, y: 6)\nlet k: int? = p.z"
    )
);
bad!(
    record_missing_field_bad,
    "rec.record",
    codes::LABEL,
    &g("let a = P()"),
    "x"
);
bad!(
    record_unknown_field_bad,
    "rec.record",
    codes::LABEL,
    &g("let a = P(x: 1, q: 2)")
);
bad!(
    record_field_type_bad,
    "rec.record",
    codes::MISMATCH,
    &g("let a = P(x: \"a\")")
);
bad!(
    record_anon_no_type_bad,
    "rec.record",
    codes::NEEDS_TYPE,
    &g("let a = .(x: 1)")
);
bad!(
    record_no_field_read_bad,
    "rec.record",
    codes::NO_MEMBER,
    &g("let a = p.q")
);
bad!(
    settle_construct_twice_bad,
    "settle.construct",
    codes::LABEL,
    &g("let a = P(x: 1, x: 2)")
);
bad!(
    settle_construct_positional_bad,
    "settle.construct",
    codes::LABEL,
    &g("let a = P(1)")
);
ok!(
    settle_construct_any_order_ok,
    "settle.construct",
    &g("let a = P(name: \"a\", y: 1, x: 2)\nlet d = Shape.rect(h: 1, w: 2)")
);
bad!(
    settle_function_label_bad,
    "settle.construct",
    codes::LABEL,
    "fn f(a: int) -> int { return a }\nfn g() -> int { return f(a: 1) }"
);
ok!(
    rec_change_nested_ok,
    "rec.change",
    &g("var v = [p]\nv[0].x = 1\nv[0].y += 2")
);
ok!(
    rec_change_map_in_field_ok,
    "rec.change",
    "record R { m: [String: int] }\nfn f(r: inout R) { r.m[\"a\"] = 1\nr.m[\"b\", default: 0] += 1 }"
);
bad!(
    rec_change_let_bad,
    "rec.change",
    codes::NOT_ASSIGNABLE,
    &g("p.x = 3"),
    "inout"
);
bad!(
    rec_change_type_bad,
    "rec.change",
    codes::MISMATCH,
    &g("var r = p\nr.x = \"a\"")
);
bad!(
    rec_with_unknown_bad,
    "rec.change",
    codes::LABEL,
    &g("let e = p.with(q: 5)")
);
bad!(
    rec_with_type_bad,
    "rec.change",
    codes::MISMATCH,
    &g("let e = p.with(x: \"a\")")
);
ok!(
    rec_equality_ok,
    "rec.equality",
    &g(
        "let a = p == p && xs == xs && m == m && (1, 2) != (1, 2)\nlet d: [[int]: String] = [[1]: \"a\"]\nlet e: Set<P> = Set([p])"
    )
);
bad!(
    rec_equality_functions_bad,
    "rec.equality",
    codes::BAD_OPERAND,
    "fn f(g: (int) -> int) -> bool { return g == g }"
);
bad!(
    rec_equality_types_bad,
    "rec.equality",
    codes::MISMATCH,
    &g("let a = p == xs")
);
ok!(
    rec_keywords_as_fields_ok,
    "lines.keyword-fields",
    "record R { type: int, in: int }\nfn f(r: R) -> int { return r.type + r.in }"
);

// ---- [rec.enum] ----
ok!(
    enum_ok,
    "rec.enum",
    &g("let a = Color.red\nlet d: Color = .green\nlet e = col == .blue\nlet h = col == Color.red")
);
bad!(
    enum_unknown_member_bad,
    "rec.enum",
    codes::NO_MEMBER,
    &g("let a = Color.purple")
);
bad!(enum_no_place_bad, "rec.enum", codes::NEEDS_TYPE, &g("let a = .red"));
bad!(
    enum_dot_unknown_bad,
    "rec.enum",
    codes::NO_MEMBER,
    &g("let a: Color = .purple")
);
ok!(
    enum_is_ok,
    "rec.match-ends-function",
    "enum Color { red }\nfn f(c: Color) -> bool { return c is .red }"
);

// ---- [rec.union], [rec.pattern-binding], [rec.match-cover], [rec.match-expression] ----
ok!(
    union_make_ok,
    "rec.union",
    &g("let a: Shape = .circle(r: 1)\nlet d = Shape.rect(h: 1, w: 2)\nlet e: Shape = .dot\nlet h = Shape.dot")
);
bad!(
    union_unknown_label_bad,
    "rec.union",
    codes::LABEL,
    &g("let a: Shape = .circle(q: 1)")
);
bad!(
    union_missing_field_bad,
    "rec.union",
    codes::LABEL,
    &g("let a: Shape = .rect(w: 1)")
);
bad!(
    union_unknown_case_bad,
    "rec.union",
    codes::NO_MEMBER,
    &g("let a: Shape = .tri")
);
ok!(
    pattern_binding_ok,
    "rec.pattern-binding",
    &g(
        "let a: f64 = match sh {\n.circle(r) => r\n.rect(h, w) => w * h\n.dot => 0\n}\nlet d: f64 = match sh {\n.circle(r: radius) => radius\n.rect(w) => w\n.dot => 0\n}"
    )
);
bad!(
    pattern_binding_unknown_field_bad,
    "rec.pattern-binding",
    codes::BAD_PATTERN,
    &g("let a = match sh {\n.circle => 1\n.rect(q) => 2\n.dot => 3\n}")
);
ok!(
    match_cover_ok,
    "rec.match-cover",
    &g(
        "let a = match col {\n.red => 1\n.green, .blue => 2\n}\nlet d = match col {\n.red => 1\n_ => 2\n}\nlet e = match \"a\" {\n\"x\", \"y\" => 1\n_ => 2\n}\nlet h = match 'c' {\n'a' => 1\n_ => 0\n}\nlet k = match n {\n-1 => 1\n_ => 0\n}"
    )
);
bad!(
    match_cover_enum_bad,
    "rec.match-cover",
    codes::NOT_EXHAUSTIVE,
    &g("let a = match col {\n.red => 1\n.green => 2\n}"),
    ".blue"
);
bad!(
    match_cover_union_bad,
    "rec.match-cover",
    codes::NOT_EXHAUSTIVE,
    &g("let a = match sh {\n.circle => 1\n.dot => 2\n}"),
    ".rect"
);
bad!(
    match_cover_int_bad,
    "rec.match-cover",
    codes::NOT_EXHAUSTIVE,
    &g("match n {\n0 => { return }\n1 => { return }\n}"),
    "_"
);
bad!(
    match_cover_string_bad,
    "rec.match-cover",
    codes::NOT_EXHAUSTIVE,
    &g("let a = match \"a\" {\n\"x\", \"y\" => 1\n}")
);
bad!(
    match_duplicate_arm_bad,
    "decide.match-arms",
    codes::MATCH_ARMS,
    &g("let a = match col {\n.red => 1\n.red => 2\n_ => 3\n}")
);
bad!(
    match_arm_after_wildcard_bad,
    "decide.match-arms",
    codes::MATCH_ARMS,
    &g("let a = match col {\n_ => 1\n.red => 2\n}"),
    "after"
);
bad!(
    match_pattern_wrong_enum_bad,
    "settle.patterns",
    codes::BAD_PATTERN,
    &g("let a = match col {\n.circle => 1\n_ => 2\n}")
);
bad!(
    match_pattern_string_on_enum_bad,
    "settle.patterns",
    codes::BAD_PATTERN,
    &g("let a = match col {\n\"x\" => 1\n_ => 2\n}")
);
bad!(
    match_pattern_char_on_int_bad,
    "settle.patterns",
    codes::BAD_PATTERN,
    &g("let a = match n {\n'a' => 1\n_ => 2\n}")
);
bad!(
    match_pattern_ok_on_union_bad,
    "settle.patterns",
    codes::BAD_PATTERN,
    &g("let a = match sh {\n.circle(r) => 1\n.rect => 2\n.ok => 3\n.dot => 4\n}")
);
bad!(
    match_on_list_bad,
    "settle.patterns",
    codes::BAD_PATTERN,
    &g("let a = match xs {\n_ => 1\n}")
);
ok!(
    match_expression_ok,
    "rec.match-expression",
    &g(
        "let a: f64 = match sh {\n.circle(r) => r\n.rect(w, h) => w\n.dot => 1\n}\nmatch sh {\n.circle(r) => {\nlet q = r + 1.0\nreturn\n}\n_ => {\n}\n}"
    )
);
bad!(
    match_expression_arms_bad,
    "rec.match-expression",
    codes::MISMATCH,
    &g("let a = match col {\n.red => 1\n_ => \"x\"\n}")
);
bad!(
    match_expression_place_bad,
    "rec.match-expression",
    codes::LITERAL_RANGE,
    &g("let a: int = match col {\n.red => 1.5\n_ => 2\n}")
);
ok!(
    match_binders_scope_ok,
    "rec.pattern-binding",
    &g("let a = match sh {\n.circle(r) => r\n.rect(w, h) => w + h\n.dot => 0\n}\nlet r = 2\nlet w = 3")
);
bad!(
    match_binder_out_of_scope_bad,
    "rec.pattern-binding",
    codes::UNKNOWN_NAME,
    &g("let a = match sh {\n.circle(r) => r\n_ => 0\n}\nlet d = r")
);
ok!(
    match_statement_arms_ok,
    "rec.match-ends-function",
    "fn f(c: Color) -> int {\nmatch c {\n.red => { return 1 }\n.green, .blue => { return 2 }\n}\n}\nenum Color { red, green, blue }"
);
ok!(
    is_union_ok,
    "rec.union",
    &g("let q = col is .red\nlet w = sh is .circle")
);
bad!(
    is_non_union_bad,
    "rec.union",
    codes::BAD_PATTERN,
    &g("let q = n is .red")
);
bad!(
    is_binder_bad,
    "rec.union",
    codes::BAD_PATTERN,
    &g("let q = sh is .circle(r)")
);

// ---- [decide.inference]: values that unify through their typed members ----
ok!(
    inference_mixed_ok,
    "decide.inference",
    &g(
        "let a = match col {\n.red => 1\n_ => 2.5\n}\nlet d: f64 = a\nlet e = if n > 0 { 1 } else { 2.5 }\nlet h: f64 = e\nlet k = [1, 2.5]\nlet l: [f64] = k"
    )
);
ok!(
    inference_typed_sibling_ok,
    "decide.inference",
    "fn f(a: f64, n: int) -> f64 {\nlet x = if n > 0 { a } else { 1 }\nlet y = [a, 2]\nlet z = if n > 0 { 1 } else { 2 }\nlet w: int = z\nreturn x + y[0]\n}"
);
bad!(
    inference_two_types_bad,
    "decide.inference",
    codes::MISMATCH,
    &g("let d = if n > 0 { \"a\" } else { 2 }")
);
bad!(
    inference_none_alone_bad,
    "decide.inference",
    codes::NEEDS_TYPE,
    &g("let d = if n > 0 { none } else { none }")
);

// ---- [absent.*] ----
ok!(
    optional_ok,
    "absent.optional",
    &g(
        "let a: int? = 3\nlet d: int? = none\nlet e = o == 3\nlet h = o == none\nlet k = o != none && n > 1\nlet l: [int?] = [1, none]\nlet q: P = P(x: 1, z: none)"
    )
);
bad!(
    optional_plain_from_optional_bad,
    "absent.optional",
    codes::MISMATCH,
    &g("let a: int = xs.get(0)"),
    "none"
);
bad!(
    optional_mix_arith_bad,
    "absent.optional",
    codes::BAD_OPERAND,
    &g("let a = xs.get(0) + 1")
);
ok!(chain_fallback_ok, "absent.chain-fallback", "record R { name: String, n: int? }\nfn f(r: R?, s: R) -> String {\nlet a = r?.name\nlet d: String = r?.name ?? \"x\"\nlet e = s.n ?? 0\nreturn d + (e + 1)\n}".replace("(e + 1)", "\"{e}\"").as_str());
bad!(
    chain_on_plain_bad,
    "absent.chain-fallback",
    codes::NOT_OPTIONAL,
    "record R { name: String }\nfn f(r: R) -> String? { return r?.name }"
);
bad!(
    coalesce_on_plain_bad,
    "absent.chain-fallback",
    codes::NOT_OPTIONAL,
    &g("let a = n ?? 1")
);
bad!(
    coalesce_type_bad,
    "absent.chain-fallback",
    codes::MISMATCH,
    &g("let a = o ?? \"x\"")
);
ok!(optional_chain_ok, "decide.optional-chain", "record R { name: String, kids: [R] }\nfn f(r: R?) {\nlet a: int? = r?.kids.count\nlet d: String? = r?.name.trim()\nlet e: R? = r?.kids.first\n}".replace("let e: R? = r?.kids.first", "let e: [R]? = r?.kids").as_str());
bad!(
    optional_chain_nested_bad,
    "decide.optional-chain",
    codes::NESTED_OPTIONAL,
    "record R { n: int? }\nfn f(r: R?) { let a = r?.n }"
);
bad!(
    optional_chain_push_bad,
    "decide.optional-chain-change",
    codes::NOT_ASSIGNABLE,
    "fn f(o: [int]?) { var v = o\nv?.push(1) }",
    "lost"
);
bad!(
    optional_chain_remove_last_bad,
    "decide.optional-chain-change",
    codes::NOT_ASSIGNABLE,
    "fn f() { var o: [int]? = [1]\nlet a = o?.removeLast() }",
    "!= none"
);
bad!(
    optional_chain_field_push_bad,
    "decide.optional-chain-change",
    codes::NOT_ASSIGNABLE,
    "record R { xs: [int] }\nfn f() { var o: R? = none\no?.xs.push(1) }",
    "lost"
);
bad!(
    optional_chain_map_insert_bad,
    "decide.optional-chain-change",
    codes::NOT_ASSIGNABLE,
    "fn f() { var o: Set<int>? = none\no?.insert(1) }",
    "lost"
);
ok!(
    optional_chain_opened_change_ok,
    "decide.optional-chain-change",
    "record R { xs: [int] }\nfn f() {\nvar o: [int]? = [1]\nif o != none { o.push(1) }\nvar r: R? = none\nif r != none { r.xs.push(1) }\nlet n = o?.count\nlet c = o?.reversed()\n}"
);
bad!(
    nested_optional_type_bad,
    "decide.no-nested-optional",
    codes::NESTED_OPTIONAL,
    "fn f(a: int??) {}"
);
bad!(
    nested_optional_first_bad,
    "decide.no-nested-optional",
    codes::NESTED_OPTIONAL,
    "fn f(xs: [int?]) { let a = xs.first }"
);
bad!(
    nested_optional_map_bad,
    "decide.no-nested-optional",
    codes::NESTED_OPTIONAL,
    "fn f(m: [String: int?]) { let a = m[\"k\"] }"
);
ok!(
    nested_optional_default_ok,
    "decide.no-nested-optional",
    "fn f(m: [String: int?], xs: [int?]) { let a: int? = m[\"k\", default: none]\nlet d: [int?] = xs }"
);
bad!(
    nested_optional_find_bad,
    "decide.no-nested-optional",
    codes::NESTED_OPTIONAL,
    "fn f(xs: [int?]) { let a = xs.find((v) => true) }"
);
ok!(
    unwrap_ok,
    "absent.unwrap",
    "fn f(a: int?, b: int?) {\nlet x: int? = unwrap(a, (v) => v + 1)\nlet y: int? = unwrap(a, b, (p, q) => p + q)\nlet z: int = unwrap(a, (v) => v * 2, else: 0)\n}"
);
bad!(
    unwrap_not_optional_bad,
    "absent.unwrap",
    codes::NOT_OPTIONAL,
    "fn f(a: int) { let x = unwrap(a, (v) => v) }"
);
bad!(
    unwrap_shape_bad,
    "absent.unwrap",
    codes::ARITY,
    "fn f(a: int?) { let x = unwrap(a) }"
);
bad!(
    unwrap_optional_result_bad,
    "decide.no-nested-optional",
    codes::NESTED_OPTIONAL,
    "fn f(a: int?, b: [int]) { let x = unwrap(a, (v) => b.first) }"
);
bad!(
    none_compare_plain_bad,
    "decide.none-compare",
    codes::NONE_COMPARE,
    &g("let a = n == none"),
    ""
);
bad!(
    none_compare_list_bad,
    "decide.none-compare",
    codes::NONE_COMPARE,
    &g("let a = xs != none")
);
ok!(
    none_compare_optional_ok,
    "decide.none-compare",
    &g("let a = o == none\nlet d = none != o\nlet e = xs.first != none")
);
ok!(
    bool_conditions_ok,
    "absent.bool-conditions",
    &g("if n > 0 && o != none { }\nwhile n < 3 { break }\nlet a = if n == 1 { 1 } else { 2 }")
);
bad!(
    bool_conditions_int_bad,
    "absent.bool-conditions",
    codes::NOT_BOOL,
    &g("if n { }")
);
bad!(
    bool_conditions_optional_bad,
    "absent.bool-conditions",
    codes::NOT_BOOL,
    &g("while xs.first { }")
);
bad!(bool_logic_bad, "var.logic", codes::NOT_BOOL, &g("let a = n && true"));
ok!(bool_logic_ok, "var.logic", &g("let a = !(n > 1) || n < 0 && true"));
ok!(
    narrowing_uses_recorded_ok,
    "absent.narrowing",
    "record R { f: int }\nfn f(r: R?) -> int {\nif r != none { return r.f }\nreturn 0\n}"
);
#[test]
fn narrowing_hook_lists_the_uses() {
    let c = accepts("record R { f: int }\nfn f(r: R?) -> int {\nif r != none { return r.f }\nreturn 0\n}");
    assert_eq!(
        c.file(FileId(0)).narrow_uses.len(),
        1,
        "one `T?` used as a `T`: the flow pass must prove it narrowed"
    );
}
bad!(
    narrowing_call_result_bad,
    "absent.narrowing-places",
    codes::MISMATCH,
    "record R { f: int }\nfn g() -> R? { return none }\nfn f() -> int { return g().f }",
    "let"
);
ok!(
    narrowing_map_read_ok,
    "absent.narrowing-places",
    "fn f(m: [String: int]) -> int {\nif m[\"a\"] != none { return m[\"a\"] + 1 }\nreturn 0\n}"
);
ok!(
    narrowing_path_ok,
    "absent.narrowing-places",
    "record R { o: int? }\nfn f(r: R) -> int {\nif r.o != none { return r.o + 1 }\nreturn 0\n}"
);

// ---- the other half of rules that had one side ----
bad!(
    match_ends_function_is_bad,
    "rec.match-ends-function",
    codes::BAD_PATTERN,
    &g("let q = n is .red")
);
ok!(
    patterns_ok,
    "settle.patterns",
    &g(
        "let a = match sh {\n.circle(r) => 1\n.rect, .dot => 2\n}\nlet d = match col {\n.red => 1\n_ => 2\n}\nlet e = match n {\n0, 1 => 1\n-1 => 2\n_ => 3\n}"
    )
);
ok!(
    match_arms_ok,
    "decide.match-arms",
    &g("let a = match col {\n.red => 1\n.green => 2\n_ => 3\n}")
);
ok!(
    for_sources_ok,
    "decide.for-sources",
    &g("for v in s.items { }\nfor c in \"ab\".chars { }\nfor v in xs { }\nfor (k, w) in m { }\nfor v in b { }")
);
