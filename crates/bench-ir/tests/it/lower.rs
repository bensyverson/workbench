//! Lowering from the checked tree: each construct's printed IR is pinned, and the verifier runs
//! after every lowering.

use bench_check::check_source;
use bench_ir::*;
use std::path::Path;

/// Checks `body` as a Bench file, lowers `entries`, verifies, and prints.
fn lowered(body: &str, entries: &[&str]) -> (Program, String) {
    let src = format!("bench 1\n{body}\n");
    let c = check_source(&src);
    assert!(c.ok(), "does not check: {:?}\n{src}", c.diagnostics);
    let p = match lower(&c, entries) {
        Ok(p) => p,
        Err(e) => panic!("{e}\n{src}"),
    };
    let found = verify(&p);
    assert!(
        found.is_empty(),
        "verifier: {:?}\n{}",
        found.iter().map(|f| f.to_string()).collect::<Vec<_>>(),
        print_program(&p)
    );
    let text = print_program(&p);
    (p, text)
}

/// Every non-generic function of a checked file's entry file, lowered alone as an entry.
/// Returns (lowered and verified, unsupported messages); an internal error or a verifier
/// finding fails the test.
fn lower_each(c: &bench_check::Checked, label: &str) -> (usize, Vec<String>) {
    let f = c.file(bench_check::FileId(0));
    let (mut ok, mut unsupported) = (0, Vec::new());
    for d in &f.parsed.file.decls {
        let bench_syntax::ast::Decl::Fn(fd) = d else { continue };
        if !fd.type_params.is_empty() {
            continue;
        }
        let name = fd.head.name.as_str();
        match lower(c, &[name]) {
            Ok(p) => {
                let v = verify(&p);
                assert!(
                    v.is_empty(),
                    "{label}: {name}: {:?}",
                    v.iter().map(|f| format!("{f} {}", f.message)).collect::<Vec<_>>()
                );
                ok += 1;
            }
            Err(e) if e.internal => panic!("{label}: {name}: {e}"),
            Err(e) => unsupported.push(e.message),
        }
    }
    (ok, unsupported)
}

/// What a leg's own `use`d files are, so a multi-file leg checks.
fn check_leg(path: &std::path::Path) -> bench_check::Checked {
    let dir = path.parent().expect("dir");
    let mut m = bench_check::MemorySources::new();
    let mut names: Vec<std::path::PathBuf> = std::fs::read_dir(dir)
        .expect("dir")
        .map(|e| e.expect("entry").path())
        .collect();
    names.sort();
    for e in names {
        if e.extension().is_some_and(|x| x == "bench") {
            m = m.with_file(
                e.file_name().and_then(|n| n.to_str()).expect("name"),
                &std::fs::read_to_string(&e).expect("read"),
            );
        }
    }
    let name = path.file_name().and_then(|n| n.to_str()).expect("name");
    bench_check::check(name, &std::fs::read_to_string(path).expect("read"), &m)
}

fn find(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    let mut entries: Vec<std::path::PathBuf> = std::fs::read_dir(dir)
        .expect("dir")
        .map(|e| e.expect("entry").path())
        .collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            find(&p, out);
        } else if p.extension().is_some_and(|x| x == "bench") {
            out.push(p);
        }
    }
}

/// Every function of the three ports and of every corpus file that checks clean either lowers
/// and verifies, or is refused as a lambda or higher-order form (leaf Z2u2WW). Nothing is an
/// internal error, and no lowering fails the verifier.
#[test]
fn every_first_order_function_of_the_ports_and_the_corpus_lowers_and_verifies() {
    let mut lowered_fns = 0;
    let mut lambda_fns = 0;
    let mut other: Vec<String> = Vec::new();
    let ports = Path::new(env!("CARGO_MANIFEST_DIR")).join("../bench-eval/tests/ports");
    let legs = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/bench-lang-trial/legs");
    let mut files = Vec::new();
    find(&ports, &mut files);
    find(&legs, &mut files);
    let mut checked_files = 0;
    for p in &files {
        let c = check_leg(p);
        if !c.ok() {
            continue;
        }
        checked_files += 1;
        let (ok, unsupported) = lower_each(&c, &p.display().to_string());
        lowered_fns += ok;
        for m in unsupported {
            if m.contains("takes a function") || m.contains("splitBefore") {
                lambda_fns += 1;
            } else {
                other.push(format!("{}: {m}", p.display()));
            }
        }
    }
    println!(
        "files {checked_files}, lowered {lowered_fns}, lambda-bound {lambda_fns}, other {}",
        other.len()
    );
    for o in &other {
        println!("  OTHER {o}");
    }
    assert!(
        other.is_empty(),
        "forms lowering neither lowers nor reports as taking a function: {other:#?}"
    );
    assert!(lowered_fns >= 90, "{lowered_fns}");
}

/// One program that uses each construct the design's node tables name, first order: its
/// lowering is `tests/golden/lower_constructs.txt`, read by hand when it changes.
const CONSTRUCTS: &str = r#"
record Pt { x: f64, y: f64 }
enum Color { red, green }
union Shape { circle(r: f64), rect(w: f64, h: f64), dot }
record Tag { name: String, n: int = 7 }

fn area(s: Shape) -> f64 {
  match s {
    .circle(r) => { return r * r * 3.0 }
    .rect(w, h) => { return w * h }
    .dot => { return 0.0 }
  }
}

fn first<T>(xs: [T]) -> T { return xs[0] }

fn risky(x: int) -> int fails {
  if x < 0 { fail("negative") }
  return x
}

fn bump(n: inout int, by: int = 1) { n += by }

fn tag(name: String, n: int = 7) -> Tag { return Tag(name: name, n: n) }

fn narrow(o: int?) -> int {
  if o != none { return o }
  return 0
}

fn main(a: int, b: f64, o: int?, name: String?) -> int fails {
  let sum = a + 2
  let neg = -a
  let prod = b * 1.5
  let v = vec3(b, 1.0, 2.0)
  let w = v + v
  let d = dot(v, w)
  let lt = a < 3
  let mixed = f64(a) < b
  let same = a == 1
  let both = lt && same || !same
  let pick = if both { sum } else { 0 }
  let wide = f64(a)
  let narrowed = u8(a)
  let rounded = f32(b)
  let p = Pt(x: 1.0, y: b)
  let moved = p.with(y: 3.0)
  let color = Color.green
  let area1 = area(.circle(r: 2.0))
  let t = (a, b)
  let xs = [1, 2, 3]
  var ys: [int] = []
  ys.push(4)
  ys[0] = 9
  var m: [String: int] = []
  m["k", default: 0] += 1
  let got = m["k"]
  let dflt = m["z", default: a]
  let coalesced = o ?? 5
  let chained = name?.chars.count
  let text = "a{a}b{b:.2}"
  var total = 0
  for i in 0 ..< a { total += i }
  for x in xs { total += x }
  for (k, n) in m { total += n }
  while total < 100 { total *= 2 }
  let tg = tag("x")
  var counter = 0
  bump(&counter)
  bump(&counter, 2)
  let r = try risky(a)
  match risky(a) {
    .ok(v) => { total += v }
    .failed(e) => { total += e.chars.count }
  }
  switch_on(a)
  return total + narrow(o) + sum + neg
}

fn switch_on(x: int) {
  var out = 0
  match x {
    1 => { out = 1 }
    2 => { out = 2 }
    _ => { out = 3 }
  }
}
"#;

#[test]
fn the_constructs_program_lowers_to_the_golden() {
    let (_, text) = lowered(CONSTRUCTS, &["main"]);
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/lower_constructs.txt");
    if std::env::var("BLESS_GOLDEN").is_ok() {
        std::fs::write(path, &text).unwrap();
    }
    let want = std::fs::read_to_string(path).expect("golden file (BLESS_GOLDEN=1 writes it)");
    assert_eq!(text, want, "lowering differs from {path}");
}

fn pos(text: &str, needle: &str) -> usize {
    text.find(needle).unwrap_or_else(|| panic!("no `{needle}` in:\n{text}"))
}

fn line_with<'a>(text: &'a str, needle: &str) -> &'a str {
    text.lines()
        .find(|l| l.contains(needle))
        .unwrap_or_else(|| panic!("no line with `{needle}` in:\n{text}"))
}

/// `[decide.map-default-lazy]`: the default of a read is an arm of a `select`, so it runs only
/// when the key is missing.
#[test]
fn a_map_read_default_is_a_lazy_select_arm() {
    let (_, t) = lowered(
        "fn f(m: [String: int], xs: [int], i: int) -> int { return m[\"a\", default: xs[i]] }",
        &["f"],
    );
    let l = line_with(&t, "select(isnone(");
    assert!(l.contains("index(") && l.contains("unwrap("), "{l}");
    // The default is not evaluated on a line of its own, ahead of the select.
    assert_eq!(t.matches("index(").count(), 1, "{t}");
}

/// A default that needs statements (a failing call) goes inside an `If`, not ahead of it.
#[test]
fn a_map_place_default_with_a_failing_call_runs_in_an_if() {
    let (_, t) = lowered(
        "fn risky(x: int) -> int fails { return x }\nfn f(m: inout [String: int]) -> int fails { m[\"k\", default: try risky(1)] += 1\nreturn 0 }",
        &["f"],
    );
    // A compound store reads the default in a `select` and adds the key at the store, after the
    // arithmetic (parity finding 2, 2026-12-05), so the default is read, not stored first.
    let (test, tryc, read) = (pos(&t, "= missing "), pos(&t, "try call"), pos(&t, "unwrap(l5)"));
    assert!(
        test < tryc,
        "the failing call runs only after the key is found missing:\n{t}"
    );
    assert!(tryc < read, "the default is read once it is known:\n{t}");
}

/// Operands run in the order written: an earlier call is spilled before a later `try` runs.
#[test]
fn an_earlier_operand_runs_before_a_later_try() {
    let (_, t) = lowered(
        "fn h() -> int { return 1 }\nfn g() -> int fails { return 2 }\nfn f() -> int fails { return h() + (try g()) }",
        &["f"],
    );
    let (h, g) = (pos(&t, "= call f1"), pos(&t, "try call f2"));
    assert!(h < g, "{t}");
}

/// `xs[i] += g()`: the value runs before the old element is read and the index checked.
#[test]
fn a_compound_assignment_runs_its_value_first() {
    let (_, t) = lowered(
        "fn g() -> int { return 1 }\nfn f(xs: inout [int], i: int) { xs[i] += g() }",
        &["f"],
    );
    let (call, set) = (pos(&t, "= call f1"), pos(&t, "set l0["));
    assert!(call < set, "{t}");
}

/// A generic function is one copy per type arguments.
#[test]
fn a_generic_function_is_copied_per_type_arguments() {
    let (p, t) = lowered(
        "fn first<T>(xs: [T]) -> T { return xs[0] }\nfn f() -> (int, String) { return (first([1]), first([\"a\"])) }",
        &["f"],
    );
    assert_eq!(p.funcs.len(), 3, "{t}");
    assert!(
        t.contains("fn f1 first<i32>") && t.contains("fn f2 first<string>"),
        "{t}"
    );
}

/// A lambda lowers (leaf Z2u2WW); an unknown entry is reported.
#[test]
fn a_lambda_lowers_and_an_unknown_entry_is_reported() {
    let src = "bench 1\nfn f(xs: [int]) -> [int] { return xs.map((x) => x + 1) }\n";
    let c = check_source(src);
    assert!(c.ok());
    let p = lower(&c, &["f"]).expect("lowers");
    assert!(verify(&p).is_empty());
    let e = lower(&c, &["nope"]).expect_err("no such entry");
    assert!(e.message.contains("no function named nope"), "{e}");
}

/// An arm with two patterns is two switch arms, each with its own locals.
#[test]
fn an_arm_with_two_patterns_is_two_arms() {
    let (_, t) = lowered(
        "union U { a, b, c }\nfn f(u: U) -> int {\n var t = 0\n match u {\n  .a, .b => { t = 1 }\n  .c => { t = 0 }\n }\n return t\n}",
        &["f"],
    );
    assert_eq!(t.matches("case tag").count(), 3, "{t}");
}

/// `[decide.bytes-lists]`: the changing list functions lower on a `Bytes` as on a list, with
/// u8 items.
#[test]
fn bytes_take_the_changing_list_functions() {
    let (_, t) = lowered(
        "fn f(b: Bytes) -> u8 {\n var c = b\n c.push(1)\n c.swapAt(0, 1)\n c.truncate(3)\n let a = c.removeFirst()\n let z = c.removeLast()\n return a + z\n}\nfn g(b: inout Bytes) { b.push(7) }",
        &["f", "g"],
    );
    assert!(
        t.contains("push") && t.contains("swapAt") && t.contains("truncate"),
        "{t}"
    );
    assert!(t.contains("removeFirst") && t.contains("removeLast"), "{t}");
}

/// `x ?? fail(...)` fails on the missing side, with no value standing in for the failure.
#[test]
fn a_coalesce_with_a_fail_is_an_if() {
    let (_, t) = lowered("fn f(o: int?) -> int fails { return o ?? fail(\"none\") }", &["f"]);
    assert!(t.contains("if isnone(") && t.contains("fail \"none\""), "{t}");
}

/// `Unit(<x>)`, an alias of a ranged type (`[decide.range-conversion]`): the conversion lowers
/// to a range conversion node, keeping the bounds and the operand's type.
#[test]
fn a_range_conversion_lowers() {
    let (_, t) = lowered(
        "type Unit = f64 in 0...1\nfn f(x: f64) -> f64 { let u: Unit = Unit(x)\nreturn u }",
        &["f"],
    );
    assert!(t.contains("range-convert 0 ..= 1"), "{t}");
    let (_, t) = lowered(
        "type Pct = int in 0...100\nfn f(x: int) -> int { return Pct(x) }",
        &["f"],
    );
    assert!(t.contains("range-convert 0 ..= 100"), "{t}");
}

/// Recursive records and unions get one entry each, named after the declaration.
#[test]
fn recursive_types_are_one_entry() {
    let (p, t) = lowered(
        "union Tree { leaf, node(l: Tree?, r: Tree?, v: int) }\nfn f(t: Tree) -> int { match t {\n .leaf => { return 0 }\n .node(l, r, v) => { return v }\n }\n}",
        &["f"],
    );
    let trees = p
        .types
        .iter()
        .filter(|(_, ty)| matches!(ty, Ty::Union { name, .. } if name == "Tree"))
        .count();
    assert_eq!(trees, 1, "{t}");
}

/// A `let` with no value is a `Declare` (no placeholder), assigned on every path.
#[test]
fn a_late_initialized_let_is_declared() {
    let (_, t) = lowered(
        "fn f(c: bool) -> int {\n let x: int\n if c { x = 1 } else { x = 2 }\n return x\n}",
        &["f"],
    );
    assert!(t.contains("declare l1") && !t.contains("let l1"), "{t}");
}
