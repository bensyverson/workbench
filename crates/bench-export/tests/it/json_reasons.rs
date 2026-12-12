//! The C reader against the Rust reader, text by text, on programs that carry what the table has to
//! know: ranges, `max`, sets, maps, unions, tuples, vectors, `Bytes`, wide integers, optionals and
//! defaults. Every text is asked of both readers (`bench_rt::json::json_to_val_names`, with the built
//! program's own defaults, and `bj_read` over a table made with the same defaults), and they must agree
//! on the verdict and, for a refusal, on the whole reason: the words and the path in front of them
//! (`$.field[3]: ...`, as N012 words one); for a read, on the hash of the value.
//!
//! The program ([`SHAPES`]) is not a game: a ledger of entries with a set, a map, a union, ranges, a
//! `max` and defaults.

use crate::cc::compilers;
use crate::fixtures::Fixture;
use crate::hash_parity::hex;
use crate::json_parity::ReadDriver;
use bench_export::desc::describe_with;
use bench_lir::LirSession;
use bench_rt::json::json_to_val_names;
use wb_base::json::{Value, canonical, parse};

/// What the writer's text of the `init` state is the base of; every field is spelled, so a case can
/// take one out.
pub const SHAPES: &str = r#"
enum Kind { debit, credit }
union Entry { note, amount(cents: i64, kind: Kind = Kind.debit), split(parts: [int max 3], memo: String = "") }
record Line { id: int, label: String = "x", weight: f32 in 0.0...1.0 = 0.5 }
record State {
  entry: Entry = .note,
  line: Line = Line(id: 1),
  pair: (int, String) = (1, "a"),
  v3: vec3 = vec3(0.0, 1.0, 2.0),
  vf: vec2f = vec2f(0.0, 1.0),
  ids: Set<int> = Set<int>(),
  lines: Set<Line> = Set<Line>(),
  book: [String: Line max 2] = [],
  nums: [f64: int] = [f64: int](),
  raw: Bytes = Bytes([1, 2, 3]),
  maybe: int? = 7,
  nothing: int? = none,
  wide: i64 = 0,
  uwide: u64 = 0,
  small: u8 = 0,
  neg: i16 = -1,
  ch: Char = 'x',
  tags: [String max 2] = [],
  grid: [[int max 2] max 2] = [],
  pct: [int in 0...100] = [int in 0...100](),
  total: int = 0,
}
pub builder L { pad: int = 0 }
pub language L {
  fn init(p: L) -> State { return State() }
  fn step(st: inout State, p: L, t: Time) { st.total += 1 }
}
pub let l = L()
"#;

/// One program, its session, its driver and its fixture.
struct Rig {
    fix: Fixture,
    sess: LirSession,
    drv: ReadDriver,
    base: Value,
}

fn rig(name: &str, src: &str, exe: &str) -> Rig {
    let mut fix = Fixture::source(name, src);
    let (sess, ir) = fix.open();
    let (_, ir_ty, _) = sess.memory();
    let ck = fix.ck;
    let ty = fix.state_ty();
    let eval = &mut fix.eval;
    let desc = describe_with(ck, ty, &ir.types, ir_ty, &mut |d, e| {
        eval.default_value(d, e).map_err(|e| format!("{e:?}"))
    })
    .unwrap_or_else(|e| panic!("{name}: {e}"));
    let drv = ReadDriver::build(exe, &desc, &["-O1"]);
    let v = sess.state().expect("a state");
    let base = bench_rt::json::val_to_json(fix.ck, fix.state_ty(), &v).expect("the state's json");
    Rig { fix, sess, drv, base }
}

impl Rig {
    /// The Rust reader's verdict: the hash of the value it read, or its reason.
    fn rust(&mut self, text: &str) -> Result<String, String> {
        let ty = self.fix.state_ty();
        let p = parse(text).map_err(|e| format!("parse: {}", e.message))?;
        let ck = self.fix.ck;
        let eval = &mut self.fix.eval;
        let v = json_to_val_names(
            ck,
            ty,
            &p,
            &mut |d, e| eval.default_value(d, e).map_err(|e| format!("{e:?}")),
            &mut |_, _| true,
        )
        .map_err(|e| e.to_string())?;
        assert!(self.sess.set_state(&v), "the value Rust read is written back");
        Ok(hex(self.sess.hash(ck, ty).expect("the hash")))
    }

    /// The base text with the value at `ptr` (`a/b/0`) replaced by `raw` (JSON text), or removed when
    /// `raw` is `-`.
    fn with(&self, ptr: &str, raw: &str) -> String {
        let mut v = self.base.clone();
        let mut at = &mut v;
        let steps: Vec<&str> = ptr.split('/').filter(|s| !s.is_empty()).collect();
        for (i, step) in steps.iter().enumerate() {
            let last = i + 1 == steps.len();
            match at {
                Value::Object(o) => {
                    if last {
                        if raw == "-" {
                            o.remove(*step);
                        } else {
                            let slot = o.get_mut(*step);
                            match slot {
                                Some(s) => *s = parse(raw).expect("the case's json"),
                                None => {
                                    o.insert((*step).to_string(), parse(raw).expect("the case's json"));
                                }
                            }
                        }
                        break;
                    }
                    at = o.get_mut(*step).unwrap_or_else(|| panic!("no {step} in {ptr}"));
                }
                Value::Array(a) => {
                    let k: usize = step.parse().expect("an index");
                    if last {
                        a[k] = parse(raw).expect("the case's json");
                        break;
                    }
                    at = &mut a[k];
                }
                _ => panic!("{ptr}: {step} is in no container"),
            }
        }
        canonical(&v)
    }
}

/// Asks both readers each text; the cases they do not agree on, with the two answers.
fn run(rig: &mut Rig, cases: &[(String, String)]) -> Vec<String> {
    let texts: Vec<Vec<u8>> = cases.iter().map(|(_, t)| t.as_bytes().to_vec()).collect();
    let answers = rig.drv.run_raw(&texts);
    assert_eq!(answers.len(), cases.len(), "one answer per case");
    let mut bad = Vec::new();
    for ((name, text), c) in cases.iter().zip(&answers) {
        let r = rig.rust(text);
        if std::env::var_os("JSON_REASONS_DEBUG").is_some() {
            eprintln!("CASE {name}: rust {r:?}, C {c}");
        }
        let ok = match &r {
            Ok(h) => c == h,
            Err(e) => c.strip_prefix("E1 ").is_some_and(|reason| e == reason),
        };
        if !ok {
            bad.push(format!("{name}\n    rust: {r:?}\n    C:    {c}"));
        }
    }
    bad
}

fn exe() -> Option<String> {
    let found = compilers().into_iter().next();
    if found.is_none() {
        eprintln!("skipping: no C compiler");
    }
    found.map(|(_, e)| e)
}

/// The cases of one program: a pointer into the base text and the raw JSON that replaces it.
fn cases_of(rig: &Rig, list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter()
        .map(|(ptr, raw)| (format!("{ptr} = {raw}"), rig.with(ptr, raw)))
        .collect()
}

#[test]
fn the_base_texts_read_alike() {
    let Some(exe) = exe() else { return };
    let mut r = rig("shapes", SHAPES, &exe);
    let base = canonical(&r.base);
    let cases = vec![("the init state".to_string(), base)];
    let bad = run(&mut r, &cases);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// A refusal's reason, word for word and path for path, on the shapes program.
#[test]
fn every_refusal_has_the_rust_readers_words_and_path() {
    let Some(exe) = exe() else { return };
    let mut r = rig("shapes", SHAPES, &exe);
    let list: &[(&str, &str)] = &[
        // scalars
        ("wide", "true"),
        ("wide", "1.5"),
        ("wide", "\"12x\""),
        ("wide", "\"-\""),
        ("wide", "\"\""),
        ("wide", "\"+5\""),
        ("wide", "\"9223372036854775808\""),
        ("wide", "\"-9223372036854775808\""),
        ("wide", "\"-9223372036854775809\""),
        ("wide", "9007199254740993"),
        ("wide", "1e300"),
        ("wide", "Infinity"),
        ("wide", "NaN"),
        ("uwide", "\"-1\""),
        ("uwide", "\"-0\""),
        ("uwide", "-1"),
        ("uwide", "\"18446744073709551615\""),
        ("uwide", "\"18446744073709551616\""),
        ("small", "256"),
        ("small", "-1"),
        ("small", "\"5\""),
        ("small", "2.5"),
        ("small", "255"),
        ("neg", "-32768"),
        ("neg", "32768"),
        ("ch", "\"\""),
        ("ch", "\"ab\""),
        ("ch", "\"\\u0000\""),
        ("ch", "5"),
        ("raw", "[1, 256]"),
        ("raw", "[1, -1]"),
        ("raw", "[1.5]"),
        ("raw", "[\"a\"]"),
        ("raw", "\"abc\""),
        ("raw", "[]"),
        // optionals and defaults
        ("maybe", "null"),
        ("maybe", "-"),
        ("maybe", "\"x\""),
        ("nothing", "-"),
        ("nothing", "4"),
        ("total", "-"),
        ("line", "-"),
        ("line/label", "-"),
        ("line/weight", "-"),
        ("line/weight", "2.5"),
        ("line/weight", "-0.5"),
        ("line/weight", "3e38"),
        ("line/id", "-"),
        ("line/id", "\"x\""),
        ("line/nope", "1"),
        ("line", "5"),
        ("line", "[1]"),
        // vectors and tuples
        ("pair", "[1]"),
        ("pair", "[1, \"a\", 3]"),
        ("pair", "[\"a\", \"a\"]"),
        ("pair", "[1, 2]"),
        ("pair", "{}"),
        ("v3", "[0, 1]"),
        ("v3", "[0, 1, \"x\"]"),
        ("v3", "[0, 1, NaN]"),
        ("v3", "[0, 1, \"nan\"]"),
        ("vf", "[0, 1e39]"),
        ("vf", "[0, 3.5e38]"),
        // lists, sets, maps: shapes, max, duplicates
        ("tags", "[\"a\", \"b\", \"c\"]"),
        ("tags", "[\"a\", 1]"),
        ("tags", "\"a\""),
        ("grid", "[[1], [2], [3]]"),
        ("grid", "[[1, 2, 3]]"),
        ("grid", "[[1, 2], [3, \"x\"]]"),
        ("pct", "[1, 200]"),
        ("pct", "[1, 100]"),
        ("pct", "[-1]"),
        ("ids", "[1, 2, 3]"),
        ("ids", "[1, 2, 1]"),
        ("ids", "[1, 1.0]"),
        ("ids", "[1, \"1\"]"),
        ("ids", "{}"),
        ("lines", "[{\"id\": 1}, {\"id\": 1}]"),
        ("lines", "[{\"id\": 1}, {\"id\": 2, \"label\": \"y\"}]"),
        ("lines", "[{\"id\": 1, \"label\": \"x\", \"weight\": 0.5}, {\"id\": 1}]"),
        ("lines", "[{\"id\": 1}, {\"id\": 2}, {\"id\": 1}]"),
        ("book", "[[\"a\", {\"id\": 1}]]"),
        ("book", "[[\"a\", {\"id\": 1}], [\"a\", {\"id\": 2}]]"),
        (
            "book",
            "[[\"a\", {\"id\": 1}], [\"b\", {\"id\": 2}], [\"c\", {\"id\": 3}]]",
        ),
        ("book", "[[\"a\", {\"id\": 1}], [\"b\", {\"id\": \"x\"}]]"),
        ("book", "[[\"a\"]]"),
        ("book", "[1]"),
        ("book", "[[1, {\"id\": 1}]]"),
        ("book", "[[\"a\", 1, 2]]"),
        ("nums", "[[1, 2], [1.0, 3]]"),
        ("nums", "[[\"nan\", 2], [\"nan\", 3]]"),
        ("nums", "[[0, 2], [-0, 3]]"),
        ("nums", "[[Infinity, 2]]"),
        // unions
        ("entry", "\"nosuch\""),
        ("entry", "\"amount\""),
        ("entry", "\"split\""),
        ("entry", "\"note\""),
        ("entry", "{\"note\": {}}"),
        ("entry", "{\"note\": 1}"),
        ("entry", "{\"note\": {\"x\": 1}}"),
        ("entry", "{\"amount\": {\"cents\": 5}}"),
        ("entry", "{\"amount\": {\"cents\": \"5\", \"kind\": \"credit\"}}"),
        ("entry", "{\"amount\": {\"cents\": \"5\", \"kind\": \"nosuch\"}}"),
        ("entry", "{\"amount\": {\"kind\": \"credit\"}}"),
        ("entry", "{\"amount\": {\"cents\": \"5\", \"extra\": 1}}"),
        ("entry", "{\"amount\": 5}"),
        ("entry", "{\"amount\": {\"cents\": 5}, \"note\": {}}"),
        ("entry", "{}"),
        ("entry", "5"),
        ("entry", "[1]"),
        ("entry", "{\"split\": {\"parts\": [1, 2, 3, 4]}}"),
        ("entry", "{\"split\": {\"parts\": [1, 2, 3]}}"),
        ("entry", "{\"split\": {}}"),
        ("entry", "{\"nosuch\": {}}"),
    ];
    let cases = cases_of(&r, list);
    let bad = run(&mut r, &cases);
    for b in &bad {
        eprintln!("{b}");
    }
    assert!(bad.is_empty(), "{} of {} cases differ", bad.len(), cases.len());
}

/// The text's own shapes at the root: no object, a field the record lacks, and a field left out whose
/// default the table carries.
#[test]
fn a_missing_field_reads_its_default_as_the_rust_reader_does() {
    let Some(exe) = exe() else { return };
    let mut r = rig("shapes", SHAPES, &exe);
    let list: &[(&str, &str)] = &[
        ("total", "-"),
        ("entry", "-"),
        ("pair", "-"),
        ("v3", "-"),
        ("ids", "-"),
        ("book", "-"),
        ("raw", "-"),
        ("maybe", "-"),
        ("nothing", "-"),
        ("wide", "-"),
        ("ch", "-"),
        ("tags", "-"),
        ("line/label", "-"),
        ("line/weight", "-"),
        ("entry", "{\"amount\": {\"cents\": \"5\"}}"),
        ("entry", "{\"split\": {\"parts\": []}}"),
    ];
    let cases = cases_of(&r, list);
    let bad = run(&mut r, &cases);
    for b in &bad {
        eprintln!("{b}");
    }
    assert!(bad.is_empty(), "{} of {} cases differ", bad.len(), cases.len());
    // the text with nothing but what has no default
    let mut empty = Rig {
        base: parse("{}").unwrap(),
        ..rig("shapes", SHAPES, &exe)
    };
    let c = vec![("an empty object".to_string(), "{}".to_string())];
    let bad = run(&mut empty, &c);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// A big set reads in one pass of hashes, not a pair-by-pair comparison: 40,000 members, then the same
/// with the last one repeated.
#[test]
fn a_big_set_is_checked_for_a_repeat_without_comparing_every_pair() {
    let Some(exe) = exe() else { return };
    let mut r = rig("shapes", SHAPES, &exe);
    let members: Vec<String> = (0..40_000).map(|i| i.to_string()).collect();
    let good = format!("[{}]", members.join(","));
    let repeated = format!("[{},5]", members.join(","));
    let cases = vec![
        ("40,000 distinct members".to_string(), r.with("ids", &good)),
        ("the last repeated".to_string(), r.with("ids", &repeated)),
    ];
    let bad = run(&mut r, &cases);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn the_root_of_a_text_that_is_no_object_is_refused_alike() {
    let Some(exe) = exe() else { return };
    let mut r = rig("shapes", SHAPES, &exe);
    let cases: Vec<(String, String)> = [
        "null",
        "5",
        "\"x\"",
        "[]",
        "[1]",
        "true",
        "{\"nope\": 1}",
        "{\"nope\": 1, \"x\": 2}",
    ]
    .iter()
    .map(|t| (t.to_string(), t.to_string()))
    .collect();
    let bad = run(&mut r, &cases);
    for b in &bad {
        eprintln!("{b}");
    }
    assert!(bad.is_empty(), "{} of {} cases differ", bad.len(), cases.len());
}
