//! Values, evaluation order, `inout`, failure, `match`, loops and the rest of statement behavior.

#[macro_use]
mod common;

// ---- value semantics ----
rt!(
    copy_list,
    "values.copy",
    "fn main() -> (int, int) { var a = [1, 2]\nvar b = a\nb.push(3)\nreturn (a.count, b.count) }",
    "(2, 3)"
);
rt!(
    copy_record_string_map,
    "values.copy",
    "record R { n: int }\nfn main() -> (int, String, int) { var a = R(n: 1)\nvar b = a\nb.n = 2\nvar s = \"a\"\nvar t = s\nt += \"b\"\nvar m: [String: int] = [\"k\": 1]\nvar m2 = m\nm2[\"k\"] = 5\nreturn (a.n, s, m[\"k\"] ?? 0) }",
    "(1, \"a\", 1)"
);
rt!(
    copy_on_pass,
    "values.copy",
    "fn f(xs: [int]) -> int { var ys = xs\nys.push(1)\nreturn ys.count }\nfn main() -> (int, int) { let a = [1]\nlet n = f(a)\nreturn (a.count, n) }",
    "(1, 2)"
);
rt!(
    copy_nested_through_a_field,
    "values.copy",
    "record B { xs: [int] }\nfn main() -> (int, int) { var a = B(xs: [1])\nvar b = a\nb.xs.push(2)\nb.xs[0] = 9\nreturn (a.xs.count, a.xs[0]) }",
    "(1, 1)"
);
rt!(
    share_by_id_missing_key_is_none,
    "values.share-by-id",
    "record S { items: [String: int] }\nfn main() -> (int?, int?) { let s = S(items: [\"a\": 1])\nreturn (s.items[\"a\"], s.items[\"b\"]) }",
    "(1, none)"
);
rt!(
    recursive_record_and_union,
    "values.recursive-types",
    "record Node { v: int, kids: [Node] }\nunion Expr { lit(v: int), add(a: Expr, b: Expr) }\nfn sum(n: Node) -> int { var t = n.v\nfor k in n.kids { t += sum(k) }\nreturn t }\nfn ev(e: Expr) -> int { return match e {\n.lit(v) => v\n.add(a, b) => ev(a) + ev(b)\n} }\nfn main() -> (int, int) { let t = Node(v: 1, kids: [Node(v: 2, kids: []), Node(v: 3, kids: [])])\nreturn (sum(t), ev(.add(a: .lit(v: 1), b: .add(a: .lit(v: 2), b: .lit(v: 3))))) }",
    "(6, 6)"
);

// ---- evaluation order ----
rt!(
    args_and_items_run_left_to_right,
    "lines.eval-order",
    "fn tick(c: inout int) -> int { c += 1\nreturn c }\nfn sub(a: int, b: int) -> int { return a - b }\nfn main() -> ([int], int) { var c = 0\nlet xs = [tick(&c), tick(&c), tick(&c)]\nlet d = sub(tick(&c), tick(&c))\nreturn (xs, d) }",
    "([1, 2, 3], -1)"
);
rt!(
    place_then_value_then_store,
    "decide.assign-order",
    "fn tick(c: inout int) -> int { c += 1\nreturn c }\nfn main() -> [int] { var c = 0\nvar xs = [0, 0, 0, 0]\nxs[tick(&c)] = tick(&c)\nreturn xs }",
    "[0, 2, 0, 0]"
);
rt!(
    store_out_of_range_traps_after_the_value,
    "decide.assign-order",
    "fn main() -> int { var xs = [1]\nlet i: int = 4\nxs[i] = 2\nreturn 0 }",
    "trap:index"
);
rt!(
    short_circuit_skips_the_right_side,
    "settle.short-circuit",
    "fn boom() -> bool { let z: int = 0\nreturn 1 / z == 0 }\nfn main() -> (bool, bool) { let t = true\nlet f = false\nreturn (f && boom(), t || boom()) }",
    "(false, true)"
);
rt!(
    short_circuit_coalesce_if_and_match,
    "settle.short-circuit",
    "fn boom() -> int { let z: int = 0\nreturn 1 / z }\nfn main() -> (int, int, int) { let a: int? = 3\nlet c = true\nlet x = if c { 1 } else { boom() }\nlet k: int = 1\nlet y = match k {\n1 => 2\n_ => boom()\n}\nreturn (a ?? boom(), x, y) }",
    "(3, 1, 2)"
);

// ---- inout ----
rt!(
    inout_changes_the_callers_var,
    "inout.in-place",
    "fn bump(c: inout int, by: int) { c += by }\nrecord P { n: int }\nfn main() -> (int, int, [int], int) { var a = 1\nbump(&a, 2)\nvar p = P(n: 5)\nbump(&p.n, 1)\nvar xs = [1, 2]\nbump(&xs[1], 10)\nvar m: [String: int] = []\nbump(&m[\"k\", default: 0], 4)\nreturn (a, p.n, xs, m[\"k\"] ?? 0) }",
    "(3, 6, [1, 12], 4)"
);
rt!(
    inout_passes_on,
    "inout.pass-on",
    "fn inner(c: inout [int]) { c.push(1) }\nfn outer(c: inout [int]) { inner(&c)\ninner(&c) }\nfn main() -> int { var xs: [int] = []\nouter(&xs)\nreturn xs.count }",
    "2"
);
rt!(
    inout_changes_stay_after_a_failure,
    "inout.in-place",
    "fn f(c: inout int) -> int fails { c += 5\nfail(\"x\") }\nfn main() -> int { var c = 0\nmatch f(&c) {\n.ok(v) => { return -1 }\n.failed(e) => { return c }\n} }",
    "5"
);
rt!(
    a_failure_undoes_nothing,
    "fail.undoes-nothing",
    "record St { n: int }\nfn walk(s: inout St, k: int) -> int fails { s.n += 1\nif k == 0 { fail(\"done\") }\nreturn try walk(&s, k - 1) }\nfn main() -> (int, String) { var s = St(n: 0)\nlet r = match walk(&s, 3) {\n.ok(v) => \"ok\"\n.failed(e) => e\n}\nreturn (s.n, r) }",
    "(4, \"done\")"
);
rt!(
    inout_read_only_context_by_value,
    "inout.read-vs-change",
    "record Ctx { k: int }\nfn f(ctx: Ctx, st: inout int) { st += ctx.k }\nfn main() -> int { var st = 1\nf(Ctx(k: 4), &st)\nreturn st }",
    "5"
);

// ---- failure ----
rt!(
    fail_returns_to_the_caller_and_try_passes_up,
    "fail.try",
    "fn a(x: int) -> int fails { if x < 0 { fail(\"neg\") }\nreturn x }\nfn b(x: int) -> int fails { let v = try a(x)\nreturn v + 1 }\nfn main() -> (String, String) { let ok = match b(1) {\n.ok(v) => \"ok{v}\"\n.failed(e) => e\n}\nlet bad = match b(-1) {\n.ok(v) => \"ok{v}\"\n.failed(e) => e\n}\nreturn (ok, bad) }",
    "(\"ok2\", \"neg\")"
);
rt!(
    fail_is_an_expression,
    "fail.fail",
    "fn f(x: int?) -> int fails { let k = x ?? fail(\"none\")\nreturn k }\nfn main() -> int { return match f(none) {\n.ok(v) => v\n.failed(e) => 99\n} }",
    "99"
);
rt!(
    failure_carries_data,
    "fail.data",
    "record Stopped { message: String, partial: [int] }\nfn run() -> int fails Stopped { fail(Stopped(message: \"m\", partial: [1, 2])) }\nfn main() -> int { return match run() {\n.ok(v) => 0\n.failed(e) => e.partial.count\n} }",
    "2"
);
rt!(
    match_on_failure_cases,
    "fail.match",
    "enum Err { bad, worse }\nfn f(n: int) -> int fails Err { if n == 0 { fail(.bad) }\nif n == 1 { fail(.worse) }\nreturn n }\nfn main() -> [String] { var out: [String] = []\nfor n in 0 ..< 3 {\nmatch f(n) {\n.ok(v) => out.push(\"ok\")\n.failed(e) => match e {\n.bad => out.push(\"bad\")\n.worse => out.push(\"worse\")\n}\n}\n}\nreturn out }",
    "[\"bad\", \"worse\", \"ok\"]"
);
rt!(
    failing_lambdas_in_core_calls,
    "decide.failing-lambdas",
    "fn half(x: int) -> int fails { if x % 2 != 0 { fail(\"odd\") }\nreturn x / 2 }\nfn run(xs: [int]) -> [int] fails { return try xs.map((x) => try half(x)) }\nfn main() -> (int, String) { let a = match run([2, 4]) {\n.ok(v) => v.count\n.failed(e) => -1\n}\nlet b = match run([2, 3, 5]) {\n.ok(v) => \"ok\"\n.failed(e) => e\n}\nreturn (a, b) }",
    "(2, \"odd\")"
);
rt!(
    try_stops_at_the_first_failure,
    "fail.try",
    "fn f(c: inout int, k: int) -> int fails { c += 1\nif k > 1 { fail(\"x\") }\nreturn k }\nfn g(c: inout int) -> int fails { return try f(&c, 1) + (try f(&c, 2)) + (try f(&c, 3)) }\nfn main() -> int { var c = 0\nlet r = match g(&c) {\n.ok(v) => 0\n.failed(e) => 1\n}\nreturn c * 10 + r }",
    "21"
);
rt!(
    function_types_may_fail,
    "fail.function-types",
    "fn go(f: (int) -> int fails, x: int) -> int fails { return try f(x) }\nfn main() -> (int, String) { let a = match go((x) => x + 1, 1) {\n.ok(v) => v\n.failed(e) => 0\n}\nlet b = match go((x) => try bad(x), 1) {\n.ok(v) => \"ok\"\n.failed(e) => e\n}\nreturn (a, b) }\nfn bad(x: int) -> int fails { fail(\"no\") }",
    "(2, \"no\")"
);
rt!(
    a_function_value_is_called,
    "call.args",
    "fn dbl(x: int) -> int { return x * 2 }\nfn main() -> [int] { return [1, 2].map(dbl) }",
    "[2, 4]"
);

// ---- records, enums, unions, match ----
rt!(
    record_make_defaults_with,
    "rec.record",
    "record P { x: int, y: int = 7, z: int? }\nfn main() -> (int, int, int?, int) { let p = P(x: 1)\nlet q = p.with(x: 9, y: 2)\nreturn (p.y, q.x, p.z, q.y) }",
    "(7, 9, none, 2)"
);
rt!(
    defaults_run_at_each_construction,
    "decide.defaults",
    "record B { xs: [int] = [] }\nfn main() -> (int, int) { var a = B()\nvar b = B()\na.xs.push(1)\nreturn (a.xs.count, b.xs.count) }",
    "(1, 0)"
);
rt!(
    anon_record,
    "rec.record",
    "record P { x: int }\nfn f(p: P) -> int { return p.x }\nfn main() -> int { return f(.(x: 4)) }",
    "4"
);
rt!(
    enum_members_and_match,
    "rec.enum",
    "enum C { red, green, blue }\nfn name(c: C) -> int { return match c {\n.red => 1\n.green, .blue => 2\n} }\nfn main() -> (int, int, bool) { return (name(.red), name(C.blue), C.red == C.red) }",
    "(1, 2, true)"
);
rt!(
    union_binders_by_name,
    "rec.pattern-binding",
    "union U { a(x: int, y: int), b }\nfn main() -> (int, int) { let u = U.a(x: 1, y: 2)\nlet p = match u {\n.a(y, x) => x * 10 + y\n.b => 0\n}\nlet q = match u {\n.a(x: k) => k\n_ => 0\n}\nreturn (p, q) }",
    "(12, 1)"
);
rt!(
    match_ints_chars_strings,
    "rec.match-expression",
    "fn main() -> (int, int, int) { let n: int = 2\nlet c = 'b'\nlet s = \"hi\"\nlet a = match n {\n1 => 10\n2 => 20\n_ => 0\n}\nlet b = match c {\n'a' => 1\n'b' => 2\n_ => 0\n}\nlet d = match s {\n\"x\", \"hi\" => 5\n_ => 0\n}\nreturn (a, b, d) }",
    "(20, 2, 5)"
);
rt!(
    statement_match_arm_is_an_assignment,
    "rec.match-assign",
    "union U { a(k: String, v: int), b(v: int) }\nfn main() -> ([String: int], int) { var out: [String: int] = []\nvar t = 1\nfor u in [U.a(k: \"x\", v: 5), U.b(v: 2)] {\nmatch u {\n.a(k, v) => out[k] = v + t\n.b(v) => t += v\n}\n}\nreturn (out, t) }",
    "([\"x\": 6], 3)"
);
rt!(
    statement_match_return_ends_the_function,
    "rec.match-ends-function",
    "union U { a, b }\nfn f(u: U) -> int { match u {\n.a => { return 1 }\n.b => { return 2 }\n} }\nfn main() -> int { return f(.b) }",
    "2"
);
rt!(
    is_tests_the_case,
    "rec.match-ends-function",
    "union U { a(x: int), b }\nfn main() -> (bool, bool) { let u = U.a(x: 1)\nreturn (u is .a, u is .b) }",
    "(true, false)"
);
rt!(
    tuples,
    "rec.tuple",
    "fn main() -> (int, String, int) { let t = (1, \"a\")\nlet (a, _) = t\nlet (_, b) = t\nreturn (a, b, t.0 + 1) }",
    "(1, \"a\", 2)"
);
rt!(
    match_failing_patterns_order,
    "rec.match-cover",
    "enum E { a, b, c }\nfn main() -> int { let e = E.c\nreturn match e {\n.a => 1\n_ => 9\n} }",
    "9"
);

// ---- absence ----
rt!(
    optional_chain_short_circuits,
    "decide.optional-chain",
    "record In { n: int }\nrecord Out { i: In }\nfn main() -> (int?, int?) { let a: Out? = none\nlet b: Out? = Out(i: In(n: 3))\nreturn (a?.i.n, b?.i.n) }",
    "(none, 3)"
);
rt!(
    optional_chain_on_calls_and_properties,
    "decide.optional-chain",
    "fn main() -> (int?, int?, String?) { let xs: [int]? = [1, 2]\nlet ys: [int]? = none\nlet s: String? = \"ab\"\nreturn (xs?.count, ys?.count, s?.slice(1)) }",
    "(2, none, \"b\")"
);
rt!(
    coalesce_and_optional_compare,
    "absent.chain-fallback",
    "fn main() -> (int, bool, bool) { let a: int? = none\nlet b: int? = 3\nreturn (a ?? 7, b == 3, a == none) }",
    "(7, true, true)"
);
rt!(
    unwrap_opens_optionals,
    "absent.unwrap",
    "fn main() -> (int?, int?, int, int) { let a: int? = 1\nlet b: int? = 2\nlet n: int? = none\nreturn (unwrap(a, b, (x, y) => x + y), unwrap(a, n, (x, y) => x + y), unwrap(n, (x) => x + 1, else: 9), unwrap(a, (x) => x + 1, else: 9)) }",
    "(3, none, 9, 2)"
);
rt!(
    narrowed_optional_in_use,
    "absent.narrowing",
    "fn f(x: int?) -> int { if x == none { return 0 }\nreturn x + 1 }\nfn main() -> int { return f(4) + f(none) }",
    "5"
);

// ---- loops ----
rt!(
    for_range_bounds_evaluated_once,
    "settle.for",
    "fn main() -> int { var n = 3\nvar total = 0\nfor i in 0 ..< n {\nn += 5\ntotal += 1\n}\nreturn total }",
    "3"
);
rt!(
    for_loops_over_a_copy,
    "settle.for",
    "fn main() -> int { var xs = [1, 2, 3]\nvar seen = 0\nfor x in xs {\nxs.push(x)\nseen += 1\n}\nreturn seen * 10 + xs.count }",
    "36"
);
rt!(
    for_range_start_at_or_past_end_runs_zero_times,
    "settle.for",
    "fn main() -> int { var t = 0\nfor i in 5 ..< 5 { t += 1 }\nfor i in 5 ..< 2 { t += 1 }\nreturn t }",
    "0"
);
rt!(
    for_forms,
    "loop.forms",
    "fn main() -> (int, String, int) { var a = 0\nfor _ in 0 ..< 3 { a += 1 }\nvar s = \"\"\nfor (i, x) in [\"a\", \"b\"].indexed() { s += \"{i}{x}\" }\nvar t = 0\nlet m: [String: int] = [\"a\": 1, \"b\": 2]\nfor (k, v) in m { t += v }\nvar u = 0\nfor (p, q) in [(1, 2), (3, 4)] { u += p * q }\nreturn (a, s, t + u) }",
    "(3, \"0a1b\", 17)"
);
rt!(
    for_range_with_arithmetic_bound,
    "loop.range",
    "fn main() -> int { let n = 3\nvar t = 0\nfor i in 0 ..< n + 1 { t += 1 }\nreturn t }",
    "4"
);
rt!(
    while_break_continue,
    "loop.forms",
    "fn main() -> int { var i = 0\nvar t = 0\nwhile true {\ni += 1\nif i > 6 { break }\nif i % 2 == 0 { continue }\nt += i\n}\nreturn t }",
    "9"
);
rt!(
    if_expression_and_else_if,
    "fn.if",
    "fn f(n: int) -> int { if n < 0 { return -1 } else if n == 0 { return 0 } else { return 1 } }\nfn main() -> (int, int, int, int) { let n = 5\nreturn (f(-3), f(0), f(9), if n > 2 { 10 } else { 20 }) }",
    "(-1, 0, 1, 10)"
);
rt!(
    let_assigned_later,
    "var.let-var",
    "fn main() -> int { let x: int\nif true { x = 1 } else { x = 2 }\nreturn x }",
    "1"
);
rt!(
    parameter_default,
    "call.args",
    "fn f(a: int, b: int = 10) -> int { return a + b }\nfn main() -> (int, int) { return (f(1), f(1, 2)) }",
    "(11, 3)"
);
rt!(
    top_level_constants_are_computed_once,
    "lines.constants",
    "let K: int = 3 * 4\nlet NAMES: Set<String> = Set([\"a\", \"b\"])\nlet TWICE: int = double(K)\nfn double(x: int) -> int { return x * 2 }\nfn main() -> (int, int, bool) { return (K, TWICE, NAMES.contains(\"a\")) }",
    "(12, 24, true)"
);
rt!(
    function_call_on_a_value,
    "call.ufcs",
    "fn add(a: int, b: int) -> int { return a + b }\nfn main() -> int { return 1.add(2).add(3) }",
    "6"
);
rt!(
    generic_functions_run_at_each_type,
    "gen.monomorphic",
    "fn firstOr<T>(xs: [T], d: T) -> T { return xs.first ?? d }\nfn main() -> (int, String, Char) { return (firstOr([5], 0), firstOr([], \"z\"), firstOr(['a'], 'b')) }",
    "(5, \"z\", 'a')"
);
rt!(
    lambdas_capture_copies_at_creation,
    "decide.capture",
    "fn main() -> (int, int) { var n = 1\nlet f = () -> int => n\nn = 2\nlet g = (k: int) -> int => k + n\nreturn (f(), g(1)) }",
    "(1, 3)"
);
rt!(
    nested_lambdas_capture_outer_locals,
    "decide.capture",
    "fn main() -> [int] { let base = 10\nreturn [1, 2].map((x) => [x].map((y) => y + base).first ?? 0) }",
    "[11, 12]"
);
rt!(
    recursion_is_allowed,
    "fn.recursion",
    "fn fib(n: int) -> int { if n < 2 { return n }\nreturn fib(n - 1) + fib(n - 2) }\nfn main() -> int { return fib(15) }",
    "610"
);
rt!(
    mutual_recursion_in_any_order,
    "lines.decl-order",
    "fn even(n: int) -> bool { if n == 0 { return true }\nreturn odd(n - 1) }\nfn odd(n: int) -> bool { if n == 0 { return false }\nreturn even(n - 1) }\nfn main() -> bool { return even(10) }",
    "true"
);
