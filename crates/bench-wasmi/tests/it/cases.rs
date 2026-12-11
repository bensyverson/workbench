//! The check cdylib's node cases (`crates/bench-wasm-check/tests/*.test.mjs`), run on wasmi: each case
//! compiles, runs on the budget and with each of steps, depth and cells cut one short, and must give
//! bench-eval's value or trap, place and counts. A case that must compile says `ok compiled`.

use crate::common::{ask, q, request, root};
use wb_base::{Value, parse};

fn compiled(src: &str, entry: &str, extra: &str) -> String {
    let got = ask(src, entry, extra);
    assert!(got.starts_with("ok compiled"), "{entry} {extra}: {got}");
    got
}

fn stats() -> (u64, u64, u64, u64) {
    let t = crate::case::stats_text();
    let n: Vec<u64> = t.split(' ').map(|x| x.parse().expect("a count")).collect();
    (n[0], n[1], n[2], n[3])
}

/// The optics port's own cases, the driver's workloads and the FM voice (`golden/cases.json`) agree
/// with bench-eval, and the workloads run compiled.
#[test]
fn the_optics_cases_and_the_three_workloads_agree_with_bench_eval() {
    let text = std::fs::read_to_string(root().join("crates/bench-wasm-check/tests/golden/cases.json")).unwrap();
    let cases = parse(&text).unwrap();
    let sources = cases.get("sources").unwrap();
    let mut seen = std::collections::BTreeMap::<String, u32>::new();
    for c in cases.get("cases").and_then(Value::as_array).unwrap() {
        let source = c.get("source").and_then(Value::as_str).unwrap();
        let Some(Value::Object(case)) = c.get("case") else {
            panic!("a case")
        };
        let mut entries = vec![("src".to_string(), sources.get(source).unwrap().clone())];
        entries.extend(case.iter().map(|(k, v)| (k.clone(), v.clone())));
        let got = crate::case::case(&Value::object(entries));
        let entry = case.get("entry").and_then(Value::as_str).unwrap();
        assert!(got.starts_with("ok"), "{entry}: {got}");
        if ["traceRay", "atPlane", "aimedRay", "spotWork", "rawWork", "voice"].contains(&entry) {
            assert!(got.starts_with("ok compiled"), "{entry} did not run compiled: {got}");
        }
        *seen.entry(entry.to_string()).or_default() += 1;
    }
    for e in ["traceRay", "atPlane", "aimedRay", "spotWork", "rawWork", "voice"] {
        assert!(seen.get(e).copied().unwrap_or(0) > 0, "no case of {e}");
    }
    let (hits, misses, ..) = stats();
    assert!(
        hits > misses,
        "the cache served the repeated calls ({hits} hits, {misses} misses)"
    );
}

fn simple(n: u32) -> String {
    format!("bench 1\nfn main() -> int {{ return {n} }}\n")
}

fn slot_of(answer: &str) -> i64 {
    answer
        .rsplit("slot ")
        .next()
        .and_then(|s| s.trim().parse().ok())
        .expect("a slot")
}

/// The cache keeps eight modules, releases an evicted module's table slots and reuses them.
#[test]
fn evicted_modules_release_their_slots_and_later_modules_reuse_them() {
    let a = compiled(&simple(1), "main", "\"fresh\": true");
    assert_eq!(
        slot_of(&compiled(&simple(1), "main", "")),
        slot_of(&a),
        "an unchanged program keeps its slots"
    );
    let mut slots = std::collections::BTreeSet::from([slot_of(&a)]);
    for n in 2..=12 {
        slots.insert(slot_of(&compiled(&simple(n), "main", "")));
    }
    let (_, misses, evicted, cached) = stats();
    assert_eq!(cached, 8, "the cache keeps eight modules");
    assert!(evicted >= 4 && misses >= 12, "{evicted} evicted, {misses} made");
    assert!(
        slots.len() < 12,
        "released slots are reused by later modules: {slots:?}"
    );
    compiled(&simple(1), "main", "");
}

/// A form the lowering refuses and a depth over the ceiling each run on the IR interpreter and say why.
#[test]
fn a_refused_form_and_an_over_ceiling_depth_run_on_the_ir_interpreter_and_say_why() {
    let src = "bench 1\nfn main() -> int { let m: [Set<int>: int] = [Set([1]): 2]\nreturn m.count }\n";
    let refused = ask(src, "main", "");
    assert!(refused.starts_with("ok interpreted: "), "{refused}");
    let deep = ask(&simple(42), "main", "\"ceiling\": 100, \"depth\": 372");
    assert!(
        deep.starts_with("ok interpreted: the depth budget 372 is over the compiled ceiling 100"),
        "{deep}"
    );
    compiled(&simple(42), "main", "\"ceiling\": 1000, \"depth\": 372");
}

/// A wide frame's depth budget is over the stack the engine is calibrated for: the same fallback, with its own reason.
#[test]
fn a_depth_budget_over_the_calibrated_stack_runs_on_the_ir_interpreter() {
    let got = ask(&simple(43), "main", "\"stack\": 10, \"depth\": 372");
    assert!(
        got.starts_with("ok interpreted: the depth budget 372 of frames of"),
        "{got}"
    );
}

fn program(body: &str) -> String {
    format!("bench 1\n{body}\n")
}

#[test]
fn slice_2_forms_run_compiled_and_agree_with_bench_eval() {
    for (name, body) in [
        (
            "map",
            "fn main() -> int { var m: [int: int] = []\nfor i in 0 ..< 200 { m[i * 7] = i }\nfor i in 0 ..< 60 { if i % 3 == 0 { m.remove(i * 7) } }\nvar s = 0\nfor i in 0 ..< 200 { s += m[i * 7] ?? 0 }\nreturn s + m.count }",
        ),
        (
            "mapOfStrings",
            "fn main() -> ([String], int) { var m: [String: [int]] = []\nfor i in 0 ..< 30 { m[\"k{i % 11}\", default: []].push(i) }\nm.remove(\"k3\")\nreturn (m.keys, m[\"k4\"]?.count ?? -1) }",
        ),
        (
            "floatKeys",
            "fn main() -> (int, int?, int?) { var m: [f64: int] = []\nfor i in 0 ..< 30 { m[f64(i)] = i }\nm[nan] = 1\nm[nan] = 2\nm[-0.0] = 3\nm[0.0] = 4\nreturn (m.count, m[nan], m[0.0]) }",
        ),
        (
            "recordKeys",
            "record K { name: String, n: int }\nfn main() -> (int, int?) { var m: [K: int] = []\nfor i in 0 ..< 40 { m[K(name: \"n{i % 9}\", n: i % 4)] = i }\nreturn (m.count, m[K(name: \"n1\", n: 1)]) }",
        ),
        (
            "sets",
            "fn main() -> (int, bool, [int]) { var s = Set<int>()\nfor i in 0 ..< 100 { s.insert(i % 37) }\ns.remove(5)\nreturn (s.count, s.contains(6), Set([3, 1, 3, 2]).items) }",
        ),
        (
            "mapEquality",
            "fn main() -> (bool, bool) { let a: [String: [f64]] = [\"a\": [nan], \"b\": [1.0]]\nlet b: [String: [f64]] = [\"b\": [1.0], \"a\": [nan]]\nreturn (a == b, Set([1, 2]) == Set([2, 1])) }",
        ),
        (
            "recursive",
            "union L { nil, cons(h: int, t: L) }\nfn build(n: int) -> L { var l: L = .nil\nfor i in 0 ..< n { l = .cons(h: i, t: l) }\nreturn l }\nfn sum(l: L) -> int { var s = 0\nvar cur = l\nwhile true { match cur {\n.nil => { return s }\n.cons(h, t) => { s += h\ncur = t }\n} }\nreturn -1 }\nfn main() -> (int, bool) { return (sum(build(500)), build(50) == build(50)) }",
        ),
        (
            "recursiveRecord",
            "record N { v: int, next: N? }\nfn main() -> (N, N) { let a = N(v: 1, next: N(v: 2, next: none))\nvar b = a\nif b.next != none { b.next.v = 7 }\nreturn (a, b) }",
        ),
        (
            "equality",
            "fn main() -> (bool, bool, bool, bool) { return ([[1], [2, 3]] == [[1], [2, 3]], \"ab\" < \"abc\", \"é\" > \"z\", [\"a\", \"b\"].contains(\"b\")) }",
        ),
        (
            "find",
            "fn main() -> (bool, int?, int?) { let xs = [[nan], [0.0], [nan]]\nreturn (xs.contains([-0.0]), xs.indexOf([nan]), xs.lastIndexOf([nan])) }",
        ),
        (
            "bytes",
            "fn main() -> (int, u8, bool) { let b = Bytes([1, 2, 3]) + Bytes([4])\nvar s = 0\nfor x in b { s += int(x) }\nreturn (s, b[3], b == Bytes([1, 2, 3, 4])) }",
        ),
        (
            "listChanges",
            "fn main() -> ([String], String) { var xs = [\"a\", \"bb\", \"ccc\", \"dddd\"]\nlet f = xs.removeFirst()\nxs.swapAt(0, 2)\nxs.truncate(2)\nreturn (xs, f + xs.removeLast()) }",
        ),
        (
            "trapInMap",
            "fn main() -> int { var m: [int: [int]] = []\nm[1] = [1, 2]\nlet i = 5\nreturn m[1, default: []][i] }",
        ),
        (
            "matchOnString",
            "fn f(s: String) -> int { return match s {\n\"a\" => 1\n\"b\", \"c\" => 2\n_ => 3\n} }\nfn main() -> int { return f(\"a\") * 100 + f(\"c\") * 10 + f(\"zz\") }",
        ),
    ] {
        let got = ask(&program(body), "main", "");
        assert!(got.starts_with("ok compiled"), "{name}: {got}");
    }
}

#[test]
fn a_native_slice_agrees_on_every_call_of_a_cached_module_and_leaves_the_constants_alone() {
    let list: Vec<String> = (0..30).map(|i| (i * 7).to_string()).collect();
    let src = [
        "bench 1".to_string(),
        format!("let L: [int] = [{}]", list.join(", ")),
        "let S: [String] = [\"a\", \"bb\", \"ccc\", \"dddd\", \"eeeee\"]".to_string(),
        "fn mid(a: int, b: int) -> int { var t = 0\nfor x in L.slice(a, b) { t += x }\nreturn t }".to_string(),
        "fn words(a: int) -> int { var t = 0\nfor w in S.slice(a) { t += w.chars.count }\nreturn t }".to_string(),
        "fn keep(a: int) -> [String] { var xs = S.slice(a)\nxs.push(\"z\")\nxs.swapAt(0, 1)\nreturn xs + S }"
            .to_string(),
        "fn bytes(a: int) -> int { let b = Bytes([1, 2, 3, 4, 5])\nreturn b.slice(a).count }".to_string(),
        String::new(),
    ]
    .join("\n");
    let tail = "\"steps\": 1000000, \"depth\": 60, \"cells\": 1000000";
    for round in 0..3 {
        for (a, b) in [(0, 30), (3, 9), (-4, 5), (28, 99), (9, 3), (30, 30), (1, 1)] {
            let got = ask(&src, "mid", &format!("\"args\": [{a}, {b}], {tail}"));
            assert!(got.starts_with("ok compiled"), "round {round} mid({a}, {b}): {got}");
        }
        for a in [0, 1, 4, 5, 9, -1] {
            for entry in ["words", "keep", "bytes"] {
                let got = ask(&src, entry, &format!("\"args\": [{a}], {tail}"));
                assert!(got.starts_with("ok compiled"), "round {round} {entry}({a}): {got}");
            }
        }
    }
}

#[test]
fn strings_agree_on_every_call_of_a_cached_module() {
    let long = "x".repeat(5000);
    let src = [
        "bench 1",
        "fn const2(n: int) -> int { var c = 0\nvar i = 0\nwhile i < n { if \"_ab\".startsWith(\"_\") { c += 1 }\nif \"_ab\".startsWith(\"b\") { c += 100 }\ni += 1 }\nreturn c }",
        "fn dyn(s: String, p: String) -> bool { return s.startsWith(p) }",
        "fn mixed(s: String) -> String { return s.replace(\"a\", \"<a>\").replace(\"b\", s) }",
        "fn both(s: String, n: int) -> String { var out = \"\"\nvar i = 0\nwhile i < n { out = s.replace(\"l\", \"L\") + \"|\" + \"hello\".replace(\"l\", s)\ni += 1 }\nreturn out }",
        "fn count(s: String) -> int { return s.units.count + s.replace(\"x\", \"yy\").units.count }",
        "",
    ]
    .join("\n");
    let tail = "\"steps\": 10000000, \"depth\": 60, \"cells\": 10000000";
    let strings = ["", "a", "ab", "_ab", "hello", "héllo wörld", "aabbaabb", long.as_str()];
    for n in [0, 1, 5] {
        compiled(&src, "const2", &format!("\"args\": [{n}], {tail}"));
    }
    for s in strings {
        for p in ["", "_", "a", "hé", s] {
            compiled(&src, "dyn", &format!("\"args\": [{}, {}], {tail}", q(s), q(p)));
        }
        for entry in ["mixed", "count"] {
            compiled(&src, entry, &format!("\"args\": [{}], {tail}", q(s)));
        }
        compiled(&src, "both", &format!("\"args\": [{}, 3], {tail}", q(s)));
    }
}

#[test]
fn a_budget_below_a_constants_initializer_traps_as_bench_eval_does() {
    let src = "bench 1\nlet K: int = 3 * 4\nlet TWICE: int = double(K)\nfn double(x: int) -> int { return x * 2 }\nfn main() -> int { return TWICE }\n";
    for steps in [1000, 50] {
        for _ in 0..2 {
            compiled(
                src,
                "main",
                &format!("\"args\": [], \"steps\": {steps}, \"depth\": 50, \"cells\": 1000"),
            );
        }
    }
}

#[test]
fn a_constant_maps_lookups_agree_on_every_call_of_a_cached_module() {
    let pairs: Vec<String> = (0..20).map(|i| format!("{}: {}", i * 3, i * 100)).collect();
    let src = format!(
        "bench 1\nlet M: [int: int] = [{}]\nfn pick(i: int) -> int {{ return M[i] ?? -1 }}\nfn count(i: int) -> int {{ var m = M\nm[i] = 7\nreturn m.count + (m[3] ?? -2) }}\n",
        pairs.join(", ")
    );
    let tail = "\"steps\": 1000000, \"depth\": 60, \"cells\": 1000000";
    for _ in 0..3 {
        for i in [0, 3, 9, 57, 58, 1, 30, 54, 6] {
            compiled(&src, "pick", &format!("\"args\": [{i}], {tail}"));
        }
        for i in [0, 3, 100] {
            compiled(&src, "count", &format!("\"args\": [{i}], {tail}"));
        }
    }
}

/// The module cache keys on a program's shape: a param's literal edited runs on the module the first text made.
#[test]
fn a_params_literal_edited_runs_on_the_module_made_before() {
    let fns = |b: u32| {
        format!(
            "bench 1\nlet boost = param({b}, in: 0...10000)\nrecord Cfg {{ speed: Param<int>, k: int = 1 }}\nlet cfgs: [Cfg] = [Cfg(speed: boost), Cfg(speed: boost, k: 2)]\nfn pick(i: int) -> int {{\n  let xs = [1, 2, 3]\n  return xs[i] + boost.value + cfgs[i % 2].speed.value\n}}\nfn get(i: int) -> Cfg {{ return cfgs[i] }}\n"
        )
    };
    let mut first = true;
    for b in [10, 1000, 10, 9999] {
        for (entry, arg) in [("pick", 1), ("pick", 7), ("get", 0), ("get", 1)] {
            let extra = format!("\"args\": [{arg}]{}", if first { ", \"fresh\": true" } else { "" });
            first = false;
            compiled(&fns(b), entry, &extra);
        }
    }
    let (_, misses, ..) = stats();
    assert_eq!(misses, 2, "one module per entry, for every text");
}

const PARAMS: &str = "bench 1
let boost = param(10, in: 0...100)
let gain = param(0.5, in: 0.0...1.0)
record Cfg { speed: Param<int>, k: int = 1 }
let cfg: Cfg = Cfg(speed: boost)
let start: int = boost.value + 1
fn top() -> int { return boost.value }
fn topf() -> f64 { return gain.value * 2.0 }
fn held() -> int { return cfg.speed.value }
fn local() -> int {
  let c = Cfg(speed: boost)
  return c.speed.value
}
fn hold() -> Cfg { return Cfg(speed: boost) }
fn read(c: Cfg) -> int { return c.speed.value }
fn built() -> int { return start }
fn listed() -> int {
  let xs = [boost, boost]
  return xs[1].value
}
fn mutated() -> int {
  let c = Cfg(speed: boost)
  var x = c.speed.value
  x += 1
  return x
}
";

#[test]
fn every_read_of_a_param_agrees_with_bench_eval_before_and_after_a_set() {
    for entry in ["top", "topf", "held", "local", "hold", "built", "listed", "mutated"] {
        for params in ["[]", "[[\"boost\", 20], [\"gain\", 0.75]]", "[[\"boost\", 70]]"] {
            compiled(PARAMS, entry, &format!("\"params\": {params}"));
        }
    }
    compiled(
        PARAMS,
        "read",
        "\"args\": [{\"speed\": {\"value\": 33}, \"k\": 2}], \"params\": [[\"boost\", 20], [\"gain\", 0.75]]",
    );
}

#[test]
fn a_param_set_after_a_call_with_another_set_reaches_the_same_cached_module() {
    compiled(
        PARAMS,
        "top",
        "\"params\": [[\"boost\", 20], [\"gain\", 0.75]], \"fresh\": true",
    );
    compiled(PARAMS, "top", "");
    let (_, misses, ..) = stats();
    assert_eq!(misses, 1, "one module served both calls");
}

#[test]
fn string_primitives_run_compiled_and_agree_at_every_cut_budget() {
    for (body, args) in [
        ("fn f(s: String) -> [String] { return s.split(\",\") }", "[\"a,b,,c\"]"),
        (
            "fn f(s: String) -> String { return s.split(\" \").join(\"-\") }",
            "[\"x y z\"]",
        ),
        ("fn f(s: String) -> String { return s.trim().repeat(2) }", "[\"  hi \"]"),
        (
            "fn f(s: String) -> String { return s.slice(1, 3) + s.replace(\"l\", \"L\") }",
            "[\"héllo\"]",
        ),
        (
            "fn f(x: f64) -> String { return \"x = {x} and {x:.2}\" }",
            "[0.6666666666666666]",
        ),
        ("fn f(n: int) -> String { return \"{n:,} items\" }", "[1234567]"),
        ("fn f(s: String) -> int? { return s.toInt() }", "[\"42\"]"),
        ("fn f(s: String) -> [Char] { return s.chars }", "[\"abc\"]"),
        (
            "fn f(s: String) -> String? { let xs = s.words()\nreturn xs.first }",
            "[\" one two \"]",
        ),
    ] {
        let r = ask(&program(body), "f", &format!("\"args\": {args}"));
        assert!(r.starts_with("ok compiled"), "{body}: {r}");
    }
}

#[test]
fn a_cells_trap_inside_split_and_repeat_reports_bench_eval_s_kind_and_place() {
    let src = "bench 1\nfn f(s: String) -> int { let xs = s.split(\",\")\nreturn xs.count }\n";
    for cells in [2, 3, 5, 100] {
        compiled(src, "f", &format!("\"args\": [\"a,b,c,d,e,f\"], \"cells\": {cells}"));
    }
    let g = "bench 1\nfn f(n: int) -> int { return \"abc\".repeat(n).chars.count }\n";
    compiled(g, "f", "\"args\": [1000], \"cells\": 100");
}

/// `.clamped()` runs compiled through the wasm engine and agrees with bench-eval (the check
/// runner compares the value, the trap and the counts at the budget and with each cut one short):
/// every operand type the checker lets one take, at the edges — `nan` (which is `<lo>`), both
/// infinities, `-0.0` and the bounds themselves.
#[test]
fn a_clamped_value_runs_compiled_and_agrees_with_bench_eval() {
    for body in [
        "fn main() -> int in -10...10 { let a: int = -11\nreturn a.clamped() }",
        "fn main() -> int in -10...10 { let a: int = 2147483647\nreturn a.clamped() }",
        "fn main() -> f64 in 0.0...1.0 { return (nan).clamped() }",
        "fn main() -> f64 in 0.0...1.0 { return (inf).clamped() }",
        "fn main() -> f64 in 0.0...1.0 { return (-0.0).clamped() }",
        "fn main() -> f64 in -2.5...2.5 { let a: f64 = 100.0\nreturn a.clamped() }",
        "fn main() -> f32 in -2.5...2.5 { return (f32(-inf)).clamped() }",
        "fn main() -> f32 in 0.0...1.0 { return (f32(nan)).clamped() }",
        "fn main() -> f64 in 0.0...100.0 { var s = 0.0\nvar k = 1.0\nfor i in 0 ..< 5 { k = k * 3.0 - 2.5\ns = s + f64(i) }\nreturn (k + s).clamped() }",
    ] {
        compiled(&program(body), "main", "");
    }
}

/// A request is built by `request`, so a malformed extra is the test's own mistake, not the engine's.
#[test]
fn the_request_helper_builds_json() {
    let r = request("bench 1\n", "main", "\"depth\": 3");
    assert_eq!(r.get("depth").and_then(Value::as_f64), Some(3.0));
}
