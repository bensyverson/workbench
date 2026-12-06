//! Probes from the independent review of the lowering commit (rev49-lower). A passing probe
//! pins a property the review confirmed; a `red_probe_*` is an open finding.

use bench_check::check_source;
use bench_ir::*;

fn lowered(body: &str, entries: &[&str]) -> (Program, String) {
    let src = format!("bench 1\n{body}\n");
    let c = check_source(&src);
    assert!(c.ok(), "does not check: {:?}\n{src}", c.diagnostics);
    let p = match lower(&c, entries) {
        Ok(p) => p,
        Err(e) => panic!("{e}\n{src}"),
    };
    let text = print_program(&p);
    let found = verify(&p);
    assert!(
        found.is_empty(),
        "verifier: {:?}\n{text}",
        found.iter().map(|f| f.to_string()).collect::<Vec<_>>()
    );
    (p, text)
}

/// A constant's `match` binder is numbered in the constant's own body, not the function that
/// uses it: the binder must not take the place of the function's own local.
#[test]
fn a_constant_with_a_match_binder_leaves_the_function_locals_alone() {
    let (_, t) = lowered(
        "union S { c(r: int), d }\nlet K: int = match S.c(r: 5) {\n  .c(r) => r + 1\n  .d => 0\n}\nfn pre(a: int) -> int {\n  let x = K\n  return a * 100 + x\n}",
        &["pre"],
    );
    // `a` is still l0 after the constant; the binder is its own local.
    assert!(t.contains("int.mul.i32(l0, 100:i32)"), "{t}");
}

/// A parameter default's `match` binder, likewise.
#[test]
fn a_parameter_default_with_a_match_binder_leaves_the_caller_locals_alone() {
    let (_, t) = lowered(
        "union S { c(r: int), d }\nfn f(p: int, q: int = match S.c(r: 5) {\n  .c(r) => r\n  .d => 0\n}) -> int { return p + q }\nfn main(a: int) -> int {\n  let x = f(a)\n  return a * 100 + x\n}",
        &["main"],
    );
    assert!(t.contains("int.mul.i32(l0, 100:i32)"), "{t}");
}

/// A record field default's `match` binder, likewise.
#[test]
fn a_field_default_with_a_match_binder_leaves_the_caller_locals_alone() {
    let (_, t) = lowered(
        "union S { c(r: int), d }\nrecord R { n: int = match S.c(r: 5) {\n  .c(r) => r\n  .d => 0\n} }\nfn main(a: int) -> int {\n  let x = R()\n  return a * 100 + x.n\n}",
        &["main"],
    );
    assert!(t.contains("int.mul.i32(l0, 100:i32)"), "{t}");
}

/// `x += f(&x)`: the value runs before the old value is read (`[decide.assign-order]`), so the
/// old value cannot be an operand to the left of the call in the same tree.
#[test]
fn a_compound_assignment_reads_the_old_value_after_a_call_that_changes_it() {
    let (_, t) = lowered(
        "fn bump(n: inout int) -> int {\n  n += 10\n  return 1\n}\nfn main() -> int {\n  var x = 1\n  x += bump(&x)\n  return x\n}",
        &["main"],
    );
    let line = t.lines().find(|l| l.contains("call f1(")).expect("the call");
    assert!(
        !line.contains("int.add.i32(l0, call f1"),
        "the old value l0 is read before the call runs: {line}\n{t}"
    );
}

/// A plain compound assignment keeps its one-line shape when nothing can change the target.
#[test]
fn a_compound_assignment_of_a_pure_value_is_not_spilled() {
    let (_, t) = lowered(
        "fn main() -> int {\n  var x = 1\n  x += 2 * 3\n  return x\n}",
        &["main"],
    );
    assert!(t.contains("set l0 = int.add.i32(l0, int.mul.i32(2:i32, 3:i32))"), "{t}");
}

/// RED, to file. `[decide.assign-order]` and eval: the default (a key expression of the place)
/// runs before the bounds check of `l[5]`, so `1 / 0` traps `division-by-zero` in bench-eval
/// (`wb bench run`: "trap division-by-zero"). Lowering reads the parent map, bounds check
/// included, in the `get` ahead of the default, so the IR would trap `index` first.
#[test]
fn a_map_default_runs_before_the_parents_bounds_check() {
    let (_, t) = lowered(
        "record R { m: [String: int] }\nfn main() -> int {\n  var l: [R] = []\n  l[5].m[\"k\", default: 1 / 0] += 1\n  return 0\n}",
        &["main"],
    );
    let div = t.find("int.div.i32").expect("the default");
    let read = t.find("read l0[").expect("the parent read");
    assert!(div < read, "the bounds-checked read of l[5] comes first:\n{t}");
}

/// RED, to file. bench-eval counts a `while` pass after its test (`[decide.budgets]`); a `while`
/// whose test needs statements (`while try t(n)`) is lowered to a bare `Loop`, which charges a
/// step as each pass begins (design, "Budgets"): one extra step at the exit, and a `steps` trap
/// where bench-eval has none when the budget is exactly spent. No interpreter exists to run it,
/// so the probe states the shape: no counted `loop` for a `while`.
#[test]
fn a_while_with_a_hoisted_test_is_not_a_counted_loop() {
    let (_, t) = lowered(
        "fn t(x: int) -> bool fails { return x > 0 }\nfn main() -> int fails {\n  var n = 0\n  while try t(n) { n += 1 }\n  return n\n}",
        &["main"],
    );
    assert!(!t.contains("loop label"), "a counted Loop stands for the while:\n{t}");
}

/// The hoisted test is the `While`'s own test block; a plain test keeps the one-line form.
#[test]
fn a_while_prints_its_test_block_only_when_it_has_statements() {
    let (_, t) = lowered(
        "fn t(x: int) -> bool fails { return x > 0 }\nfn main() -> int fails {\n  var n = 0\n  while try t(n) { n += 1 }\n  while n < 5 { n += 1 }\n  return n\n}",
        &["main"],
    );
    assert!(t.contains("test {") && t.contains("} => "), "{t}");
    assert!(t.contains("while cmp.lt(l0, 5:i32) label"), "{t}");
}

/// A default under a parent map's own default: the inner test reads the path through the outer
/// entry (which takes its own default when missing), and the program still verifies.
#[test]
fn a_map_default_under_a_map_default_lowers_and_verifies() {
    let (_, t) = lowered(
        "fn main() -> int {\n  var m: [String: [String: int]] = []\n  m[\"a\", default: []][\"b\", default: 7] += 1\n  return 0\n}",
        &["main"],
    );
    assert_eq!(t.matches("missing ").count(), 3, "{t}");
}

/// A type with no placeholder value (a union whose every case holds itself) cannot be bound
/// ahead of an `if` or `match` result that needs statements; the result is declared, unset.
#[test]
fn an_if_result_of_a_type_with_no_placeholder_is_declared_not_bound() {
    let (_, t) = lowered(
        "union L { cons(h: int, t: L) }\nfn g(x: L) -> L fails { return x }\nfn f(x: L, c: bool) -> L fails {\n  return if c { try g(x) } else { x }\n}",
        &["f"],
    );
    assert!(t.contains("declare l"), "{t}");
}

#[test]
fn a_match_result_of_a_type_with_no_placeholder_is_declared_not_bound() {
    let (_, t) = lowered(
        "union L { cons(h: int, t: L) }\nunion S { a, b }\nfn g(x: L) -> L fails { return x }\nfn f(x: L, s: S) -> L fails {\n  return match s {\n    .a => try g(x)\n    .b => x\n  }\n}",
        &["f"],
    );
    assert!(t.contains("declare l"), "{t}");
}

/// `record R0 { x: int = 0 }`, then `record Ri { a: R(i-1) = R(i-1)() }` up to `n`, and a `main`
/// that makes an `Rn`. The parser caps one expression's nesting at 150, but lowering a record
/// inlines each field default, so the depth of lowering is the length of this chain.
fn default_chain(n: usize) -> String {
    let mut s = String::from("bench 1\nrecord R0 { x: int = 0 }\n");
    for i in 1..=n {
        s.push_str(&format!("record R{i} {{ a: R{} = R{}() }}\n", i - 1, i - 1));
    }
    s.push_str(&format!("fn main() -> int {{\n  let r = R{n}()\n  return 0\n}}\n"));
    s
}

/// Lowering recurses on the host stack, one level per nested expression, and a default or
/// constant is lowered inside the expression that uses it, and a record's type holds the next
/// record's. A chain past `STACK_BUDGET` ends in a `LowerError` that is not internal, never a
/// stack overflow (without the guard this test aborts the test binary). (200,000 deep, as the verifier's
/// test goes, cannot be reached from source: the parser caps one tree at 150 and the checker
/// takes seconds for a few thousand declarations.)
#[test]
fn a_chain_of_defaults_past_the_depth_limit_is_refused_not_overflowed() {
    let src = default_chain(3_000);
    let c = check_source(&src);
    assert!(c.ok(), "{:?}", c.diagnostics.first());
    let e = lower(&c, &["main"]).expect_err("past the depth limit");
    assert!(!e.internal && e.message.contains("deeply"), "{e}");
}

/// A short chain, well inside the budget, lowers.
#[test]
fn a_short_chain_of_defaults_lowers() {
    let (_, t) = lowered(&default_chain(20)[7..], &["main"]);
    assert!(t.contains("make R20("), "{t}");
}

/// A constant is one IR const holding the value bench-eval computes once, before the run, so a
/// use is a `Const` read that charges nothing: no call, no cells, no trap at the use.
#[test]
fn a_constant_that_calls_a_function_is_one_ir_const() {
    let (p, t) = lowered(
        "fn five() -> int { return 5 }\nlet K: int = five()\nfn main() -> int { return K + K }",
        &["main"],
    );
    assert_eq!(p.consts.len(), 1, "{t}");
    assert_eq!(p.consts[0].name, "K");
    assert_eq!(p.consts[0].value, Some(Value::Int(5)));
    assert_eq!(t.matches("int.add.i32(c0, c0)").count(), 1, "{t}");
    // Only the constant's own initializer calls `five`; a use of it does not.
    assert_eq!(t.matches("call f").count(), 1, "a use must not call: {t}");
}

/// Each kind of value a constant can hold, from bench-eval's values to the IR's.
#[test]
fn constants_of_every_value_kind_become_ir_values() {
    let (p, _) = lowered(
        concat!(
            "record P { x: int, name: String }\n",
            "union S { a(n: int), b }\n",
            "enum E { u, v }\n",
            "let L: [int] = [1, 2]\n",
            "let T: (int, String) = (1, \"s\")\n",
            "let M: [String: int] = [\"k\": 1]\n",
            "let R: P = P(x: 3, name: \"n\")\n",
            "let U: S = S.a(n: 4)\n",
            "let N: S = S.b\n",
            "let G: E = E.v\n",
            "let O: int? = 5\n",
            "let Z: int? = none\n",
            "let F: f32 = 1.5\n",
            "let V: vec3 = vec3(1.0, 2.0, 3.0)\n",
            "let C: Char = 'c'\n",
            "fn main() -> int { return L.count + T.0 + M.count + R.x + (O ?? 0) + (Z ?? 0) }",
        ),
        &["main"],
    );
    let want = [
        ("L", Value::List(vec![Value::Int(1), Value::Int(2)])),
        ("T", Value::Tuple(vec![Value::Int(1), Value::Str("s".into())])),
        ("M", Value::Map(vec![(Value::Str("k".into()), Value::Int(1))])),
        ("R", Value::Record(vec![Value::Int(3), Value::Str("n".into())])),
        ("O", Value::Some(Box::new(Value::Int(5)))),
        ("Z", Value::None),
    ];
    for (name, v) in want {
        let c = p
            .consts
            .iter()
            .find(|c| c.name == name)
            .unwrap_or_else(|| panic!("no const {name}"));
        assert_eq!(c.value, Some(v), "{name}");
    }
}

/// A constant that traps stops the program before it runs (bench-eval): lowering gives the const
/// no value and keeps its initializer, which traps at run (`review50_ho_probes.rs` compares the
/// run with bench-eval's). This was a lowering error until leaf HNH82j.
#[test]
fn a_constant_that_traps_lowers_with_no_value() {
    let src = "bench 1\nfn zero() -> int { return 0 }\nlet K: int = 1 / zero()\nfn main() -> int { return K }\n";
    let c = check_source(src);
    assert!(c.ok(), "{:?}", c.diagnostics);
    let p = lower(&c, &["main"]).expect("lowers");
    assert_eq!(p.consts[0].value, None);
    assert_eq!(p.inits.len(), 1);
    assert!(verify(&p).is_empty());
}

/// The core's three constants are literals, not consts; `nan` is one of them.
#[test]
fn the_cores_constants_are_literals() {
    let (p, t) = lowered("fn main() -> f64 { return pi + inf + nan }", &["main"]);
    assert!(p.consts.is_empty(), "{t}");
    assert!(t.contains("3.14159") && t.contains("inf") && t.contains("NaN"), "{t}");
}

// ---- first-order gaps (RCBpE1) ----

/// A call inside a `?.` chain runs only when every link before it opened: `none` otherwise.
#[test]
fn a_core_call_in_an_optional_chain_runs_only_on_a_present_receiver() {
    let (_, t) = lowered("fn f(o: String?) -> String? { return o?.trim() }", &["f"]);
    assert!(t.contains("isnone(") && t.contains("prim trim(unwrap("), "{t}");
}

#[test]
fn a_user_call_in_an_optional_chain_runs_only_on_a_present_receiver() {
    let (_, t) = lowered(
        "fn double(x: int) -> int { return x * 2 }\nfn f(o: int?) -> int? { return o?.double() }",
        &["f"],
    );
    assert!(t.contains("isnone(") && t.contains("call f1(unwrap("), "{t}");
}

#[test]
fn a_call_after_a_link_of_an_optional_chain_lowers() {
    let (_, t) = lowered(
        "record R { name: String }\nfn f(o: R?) -> String? { return o?.name.trim() }",
        &["f"],
    );
    // One test for the `?.` link, one for the call after it.
    assert_eq!(t.matches("isnone(").count(), 2, "{t}");
    assert!(t.contains("prim trim("), "{t}");
}

/// The checker takes `vec3(<three numbers>)` or a conversion from `vec3f`, so a vector made from
/// a vector (`vec3(v2, z)`) never reaches lowering: it has nothing to lower.
#[test]
fn the_checker_refuses_a_vector_made_from_a_vector() {
    let c = check_source("bench 1\nfn f(a: vec2) -> vec3 { return vec3(a, 1.0) }\n");
    assert!(!c.ok());
}

/// `**` on floats is bench-math's `pow`, as the core function of that name is.
#[test]
fn a_float_power_is_the_pow_primitive() {
    let (_, t) = lowered(
        "fn f(a: f64, b: f64) -> f64 { return a ** b }\nfn g(a: f64, b: f64) -> f64 { return pow(a, b) }",
        &["f", "g"],
    );
    assert_eq!(t.matches("prim pow(").count(), 2, "{t}");
}

#[test]
fn an_f32_power_gives_an_f32() {
    let (_, t) = lowered("fn f(a: f32, b: f32) -> f32 { return a ** b }", &["f"]);
    assert!(t.contains("prim pow(") && t.contains(":f32"), "{t}");
}

/// A place through an optional flow proved present: `o.n = 1` stores into the payload.
#[test]
fn a_store_through_a_narrowed_optional_steps_into_its_payload() {
    let (_, t) = lowered(
        "record R { n: int }\nfn f(o: R?) -> int {\n  var p = o\n  if p != none {\n    p.n = 5\n    p.n += 1\n  }\n  return 0\n}",
        &["f"],
    );
    assert!(t.contains("set l1.!.f0 = ") || t.contains(".!"), "{t}");
}
