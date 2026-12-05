//! rev51b-mod: probes of commit e55c2684 (derived `out <port> = <path>` fields kept filled).

mod build_common;

use build_common::outcome;

const TYPES: &str = "record Osc { level: f64, xs: [int] }
record St { osc: Osc, n: int, out gain = osc.level, out items = osc.xs }
pub builder B { t: [int] }
pub language B {
  fn init(p: B) -> St { return mk() }
  fn step(st: inout St, p: B) { st.n += 1 }
}
record Pool { m: [String: St], l: [St] }
fn mk() -> St { return St(osc: Osc(level: 0.5, xs: []), n: 0) }
fn setLevel(o: inout Osc) { o.level = 9.0 }
fn setLevelSt(s: inout St) { s.osc.level = 7.0 }
";

fn run(body: &str) -> String {
    outcome(
        &format!("{TYPES}\npub let p = B().t(1)\nfn main() -> [St] {{\n{body}\n}}"),
        &[],
    )
}

#[test]
fn inout_field_write_in_callee() {
    let r = run("var s = mk()\nsetLevel(&s.osc)\nreturn [s]");
    assert_eq!(r, "[{{9, []}, 0, 9, []}]", "{r}");
}

#[test]
fn inout_whole_state_write_in_callee() {
    let r = run("var s = mk()\nsetLevelSt(&s)\nreturn [s]");
    assert_eq!(r, "[{{7, []}, 0, 7, []}]", "{r}");
}

#[test]
fn push_into_list_field_on_path() {
    let r = run("var s = mk()\ns.osc.xs.push(4)\nreturn [s]");
    assert_eq!(r, "[{{0.5, [4]}, 0, 0.5, [4]}]", "{r}");
}

#[test]
fn swap_in_list_of_states() {
    let r = run("var b = mk()\nb.osc.level = 2.0\nvar l = [mk(), b]\nl.swapAt(0, 1)\nreturn l");
    assert_eq!(r, "[{{2, []}, 0, 2, []}, {{0.5, []}, 0, 0.5, []}]", "{r}");
}

#[test]
fn record_in_map_value() {
    let r = run(
        "var p = Pool(m: [\"a\": mk()], l: [mk()])\np.m[\"a\", default: mk()].osc.level = 4.0\np.l[0].osc.level = 5.0\nreturn [p.m[\"a\", default: mk()], p.l[0]]",
    );
    assert_eq!(r, "[{{4, []}, 0, 4, []}, {{5, []}, 0, 5, []}]", "{r}");
}

#[test]
fn map_default_write() {
    let r = run(
        "var p = Pool(m: [\"a\": mk()], l: [])\np.m[\"b\", default: mk()].osc.level += 1.0\nreturn [p.m[\"b\", default: mk()]]",
    );
    assert_eq!(r, "[{{1.5, []}, 0, 1.5, []}]", "{r}");
}

#[test]
fn with_then_equality() {
    let r = run(
        "var b = mk()\nb.osc.level = 6.0\nlet c = mk().with(osc: b.osc)\nlet d = St(osc: Osc(level: 6.0, xs: []), n: 0)\nreturn [c, d, if c == d { mk() } else { c }]",
    );
    assert_eq!(
        r, "[{{6, []}, 0, 6, []}, {{6, []}, 0, 6, []}, {{0.5, []}, 0, 0.5, []}]",
        "{r}"
    );
}

#[test]
fn list_element_write_in_loop() {
    let r = run("var l = [mk(), mk()]\nfor i in 0..<2 {\n l[i].osc.level = 8.0\n}\nreturn l");
    assert_eq!(r, "[{{8, []}, 0, 8, []}, {{8, []}, 0, 8, []}]", "{r}");
}

#[test]
fn compound_assign_and_replace() {
    let r = run("var s = mk()\ns.osc = Osc(level: 4.0, xs: [1])\nvar t = s\nt.osc.level -= 1.0\nreturn [s, t]");
    assert_eq!(r, "[{{4, [1]}, 0, 4, [1]}, {{3, [1]}, 0, 3, [1]}]", "{r}");
}

fn push_time(derived: bool, n: usize) -> std::time::Duration {
    let out = if derived { ", out items = osc.xs" } else { "" };
    let src = format!(
        "record Osc {{ level: f64, xs: [int] }}
record St {{ osc: Osc, n: int{out} }}
pub builder B {{ t: [int] }}
pub language B {{
  fn init(p: B) -> St {{ return St(osc: Osc(level: 0.5, xs: []), n: 0) }}
  fn step(st: inout St, p: B) {{ st.n += 1 }}
}}
pub let p = B().t(1)
fn main() -> int {{
  var s = St(osc: Osc(level: 0.5, xs: []), n: 0)
  for i in 0..<{n} {{
    s.osc.xs.push(i)
  }}
  return s.osc.xs.count
}}"
    );
    let ck = bench_check::check_source(&format!("bench 1\n{src}\n"));
    assert!(ck.ok(), "{:?}", ck.codes());
    let ck = Box::leak(Box::new(ck));
    let built = bench_eval::Program::build(ck, bench_eval::Budget::default()).expect("builds");
    let mut program = built.program;
    let t = std::time::Instant::now();
    let r = program.call("main", Vec::new());
    assert!(matches!(r, Ok(bench_eval::Outcome::Value(_))), "run failed");
    t.elapsed()
}

fn counter_time(derived: bool, n: usize) -> std::time::Duration {
    let out = if derived { ", out gain = osc.level" } else { "" };
    let src = format!(
        "record Osc {{ level: f64, big: [int] }}
record St {{ osc: Osc, n: int, m: [String: int]{out} }}
pub builder B {{ t: [int] }}
pub language B {{
  fn init(p: B) -> St {{ return St(osc: Osc(level: 0.5, big: []), n: 0, m: []) }}
  fn step(st: inout St, p: B) {{ st.n += 1 }}
}}
pub let p = B().t(1)
fn main() -> int {{
  var s = St(osc: Osc(level: 0.5, big: []), n: 0, m: [])
  for i in 0..<{n} {{
    s.n += 1
    s.osc.level += 1.0
    s.m[\"k\", default: 0] += 1
  }}
  return s.n
}}"
    );
    let ck = bench_check::check_source(&format!("bench 1\n{src}\n"));
    assert!(ck.ok(), "{:?}", ck.codes());
    let ck = Box::leak(Box::new(ck));
    let built = bench_eval::Program::build(ck, bench_eval::Budget::default()).expect("builds");
    let mut program = built.program;
    let t = std::time::Instant::now();
    let r = program.call("main", Vec::new());
    assert!(
        matches!(r, Ok(bench_eval::Outcome::Value(_))),
        "run failed: {:?}",
        r.err()
    );
    t.elapsed()
}

/// A hot loop of place writes in a program with a derived field costs a bounded multiple of the same loop without one.
#[test]
fn hot_loop_cost_with_derived_field_is_bounded() {
    let plain = counter_time(false, 200_000);
    let derived = counter_time(true, 200_000);
    eprintln!("hot loop plain {plain:?} derived {derived:?}");
    assert!(
        derived < plain * 4 + std::time::Duration::from_millis(100),
        "plain {plain:?} derived {derived:?}"
    );
}

/// A derived field that ends at a list shares its buffer; `push` to it must not go quadratic (it does not:
/// measured 24 ms vs 30 ms for 200k pushes).
#[test]
fn derived_list_push_stays_linear() {
    let plain = push_time(false, 200_000);
    let derived = push_time(true, 200_000);
    eprintln!("plain {plain:?} derived {derived:?}");
    assert!(
        derived < plain * 10 + std::time::Duration::from_millis(50),
        "plain {plain:?} derived {derived:?}"
    );
}

/// A binary state whose derived bytes disagree with its path decodes to a stale derived field
/// (the JSON reader refreshes; `bench_rt::binary::decode` does not).
#[test]
#[ignore = "red probe: 0VskFB"]
fn red_probe_binary_decode_does_not_refresh() {
    let src = format!(
        "{TYPES}\npub let p = B().t(1)\nfn a() -> St {{ var s = mk()\ns.osc.level = 1.0\nreturn s }}\nfn b() -> St {{ var s = mk()\ns.osc.level = 2.0\nreturn s }}\n"
    );
    let ck = bench_check::check_source(&format!("bench 1\n{src}\n"));
    assert!(ck.ok(), "{:?}", ck.codes());
    let ck = Box::leak(Box::new(ck));
    let built = bench_eval::Program::build(ck, bench_eval::Budget::default()).expect("builds");
    let mut program = built.program;
    let ty = program.signature("a").expect("a").ret;
    let Ok(bench_eval::Outcome::Value(a)) = program.call("a", Vec::new()) else {
        panic!()
    };
    let Ok(bench_eval::Outcome::Value(b)) = program.call("b", Vec::new()) else {
        panic!()
    };
    let ea = bench_rt::binary::encode(ck, ty, &a).expect("enc");
    let eb = bench_rt::binary::encode(ck, ty, &b).expect("enc");
    assert_eq!(ea.len(), eb.len());
    let diff: Vec<usize> = (0..ea.len()).filter(|&i| ea[i] != eb[i]).collect();
    let mut forged = ea.clone();
    for &i in &diff[diff.len() / 2..] {
        forged[i] = eb[i];
    }
    let v = bench_rt::binary::decode(ck, ty, &forged).expect("decodes");
    // level 1, so the path says gain is 1; a stale 2 is the bug.
    assert_eq!(v.show(), "{{1, []}, 0, 1, []}");
}
