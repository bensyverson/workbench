//! Review probes of the C JSON reader (82c8f0b3) against bench-rt's reader, written by an
//! independent review. Each asks both readers the same texts and compares the verdicts and, for a
//! refusal, the whole reason; the two defects they found (the quadratic object parse and the
//! parser's own wording) are fixed, so the probes run as regression tests.

use crate::cc::compilers;
use crate::fixtures::Fixture;
use crate::hash_parity::hex;
use crate::json_parity::ReadDriver;
use bench_export::desc::{describe, describe_with};
use bench_lir::LirSession;
use bench_rt::json::json_to_val_names;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use wb_base::json::parse;

/// One program, its session and its read driver, as json_reasons' Rig.
struct Rig {
    fix: Fixture,
    sess: LirSession,
    drv: ReadDriver,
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
    Rig { fix, sess, drv }
}

impl Rig {
    /// The Rust reader's verdict: the hash of the value it read, or its reason.
    fn rust(&mut self, text: &str) -> Result<String, String> {
        let ty = self.fix.state_ty();
        let p = parse(text).map_err(|e| format!("parse: {}", e.message))?;
        let eval = &mut self.fix.eval;
        let v = json_to_val_names(
            self.fix.ck,
            ty,
            &p,
            &mut |d, e| eval.default_value(d, e).map_err(|e| format!("{e:?}")),
            &mut |_, _| true,
        )
        .map_err(|e| e.to_string())?;
        assert!(self.sess.set_state(&v), "the value Rust read is written back");
        Ok(hex(self.sess.hash(self.fix.ck, ty).expect("the hash")))
    }

    /// Asks both readers each text; the cases they do not agree on, with the two answers.
    fn run(&mut self, cases: &[(String, String)]) -> Vec<String> {
        let raws: Vec<Vec<u8>> = cases.iter().map(|(_, t)| t.as_bytes().to_vec()).collect();
        let answers = self.drv.run_raw(&raws);
        assert_eq!(answers.len(), cases.len(), "one answer per case");
        let mut bad = Vec::new();
        for ((name, text), c) in cases.iter().zip(&answers) {
            let r = self.rust(text);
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
}

fn exe() -> Option<String> {
    let found = compilers().into_iter().next();
    if found.is_none() {
        eprintln!("skipping: no C compiler");
    }
    found.map(|(_, e)| e)
}

/// Defaults of every kind Bench can express: a ranged f64 and f32, a clamped computed default,
/// -0.0, a string with escapes. Each is left out of the text in turn; the controls spell it.
const DEFAULTS: &str = r#"
record State {
  rr: f64 in 0...1 = 0.5,
  sf: f32 in 0.0...1.0 = 0.1,
  comp: f64 in 0...1 = (0.5 + 2.0).clamped(),
  z: f64 = -0.0,
  es: String = "q\"\nw",
  n: int = 0,
}
pub builder L { pad: int = 0 }
pub language L {
  fn init(p: L) -> State { return State() }
  fn step(st: inout State, p: L, t: Time) { st.n += 1 }
}
pub let l = L()
"#;

/// A field default reads from the table's JSON text as the Rust reader runs the expression: every
/// kind Bench can express. (A 64-bit int's default under a range cannot: [range.type] lets only
/// int, f64 and f32 carry a range.)
#[test]
fn defaults_of_every_expressible_kind_read_alike() {
    let Some(exe) = exe() else { return };
    let mut r = rig("defaults", DEFAULTS, &exe);
    let all = r#""rr": 0.5, "sf": 0.1, "comp": 1.0, "z": -0.0, "es": "q\"\nw", "n": 0"#;
    let cases = vec![
        ("every field left out but n".to_string(), r#"{"n": 0}"#.to_string()),
        ("everything spelled".to_string(), format!("{{{all}}}")),
        (
            "the ranged f64's default left out".to_string(),
            r#"{"sf": 0.1, "comp": 1.0, "z": -0.0, "es": "q\"\nw", "n": 0}"#.to_string(),
        ),
        (
            "the ranged f32's default left out".to_string(),
            r#"{"rr": 0.5, "comp": 1.0, "z": -0.0, "es": "q\"\nw", "n": 0}"#.to_string(),
        ),
        (
            "the -0.0 default left out".to_string(),
            r#"{"rr": 0.5, "sf": 0.1, "comp": 1.0, "es": "q\"\nw", "n": 0}"#.to_string(),
        ),
        (
            "the escaped string default left out".to_string(),
            r#"{"rr": 0.5, "sf": 0.1, "comp": 1.0, "z": -0.0, "n": 0}"#.to_string(),
        ),
    ];
    let bad = r.run(&cases);
    for b in &bad {
        eprintln!("{b}");
    }
    assert!(bad.is_empty(), "{} of {} cases differ", bad.len(), cases.len());
}

/// A JSON object of many distinct keys: the Rust parser's duplicate check is hash-indexed
/// (wb_base's OrderedMap), so it is linear. The C reader's p_object compared every new key against
/// every key before it and went quadratic (a red probe of the review); it now fills the same dedup
/// table the placer fills for set members and map keys. The text is the person's store file: a
/// megabyte of keys must not hang it. The C side is bounded by a deadline and by a ratio of the
/// Rust side's time; either over is the failure.
#[test]
fn an_object_of_many_keys_does_not_go_quadratic() {
    let Some(exe) = exe() else { return };
    let n = 150_000;
    let mut text = String::with_capacity(n * 10);
    text.push('{');
    for i in 0..n {
        if i > 0 {
            text.push(',');
        }
        text.push_str(&format!("\"k{i}\":0"));
    }
    text.push('}');
    assert!(text.len() > 1_000_000, "the text is over a megabyte: {}", text.len());

    let fix = Fixture::source("quadratic", QUADRATIC);
    let (sess, ir) = fix.open();
    let (_, ir_ty, _) = sess.memory();
    let desc = describe(fix.ck, fix.state_ty(), &ir.types, ir_ty).unwrap();

    // the Rust side in full: parse, then the typed read refuses the unknown field
    let t0 = Instant::now();
    let rust = (|| -> Result<(), String> {
        let p = parse(&text).map_err(|e| format!("parse: {}", e.message))?;
        json_to_val_names(
            fix.ck,
            fix.state_ty(),
            &p,
            &mut |_, _| Err("no defaults".into()),
            &mut |_, _| true,
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    })();
    let rust_time = t0.elapsed();
    let rust = match rust {
        Ok(()) => panic!("the Rust reader reads a {n}-key object"),
        Err(e) => e,
    };

    // the C side, bounded
    let dir = crate::cc::scratch("rev-quadratic");
    let cfile = dir.join("read.c");
    std::fs::write(&cfile, bench_export::json::read_driver(&desc, "st")).unwrap();
    let bin = dir.join("read");
    crate::cc::compile(
        &exe,
        &[&cfile, &crate::cc::json_c(), &crate::cc::hash_c()],
        &bin,
        &["-O1"],
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let file = dir.join("texts.bin");
    let mut dump = (text.len() as u32).to_le_bytes().to_vec();
    dump.extend(text.as_bytes());
    std::fs::write(&file, &dump).unwrap();
    let outfile = dir.join("answer.txt");
    let of = std::fs::File::create(&outfile).unwrap();
    let t1 = Instant::now();
    let mut child = Command::new(&bin).arg(&file).stdout(Stdio::from(of)).spawn().unwrap();
    let deadline = Duration::from_secs(30);
    let status = loop {
        if let Some(s) = child.try_wait().unwrap() {
            break s;
        }
        if t1.elapsed() > deadline {
            let _ = child.kill();
            panic!(
                "the C reader ran past the {:?} deadline on a {}-byte object with {n} keys (the Rust side took {rust_time:?})",
                deadline,
                text.len()
            );
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    assert!(status.success(), "the driver failed");
    let c_time = t1.elapsed();
    let answer = std::fs::read_to_string(&outfile).unwrap();
    let answer = answer.lines().next().unwrap_or("").to_string();
    eprintln!("rust {rust_time:?} -> {rust}; C {c_time:?} -> {answer}");
    assert!(
        answer.strip_prefix("E1 ").is_some_and(|reason| rust == reason),
        "the verdicts differ: rust {rust:?}, C {answer:?}"
    );
    assert!(
        c_time <= rust_time * 10,
        "the C reader took {c_time:?} against the Rust side's {rust_time:?} on {n} keys: quadratic"
    );
}

const QUADRATIC: &str = r#"
record State { n: int = 0 }
pub builder Q { pad: int = 0 }
pub language Q {
  fn init(p: Q) -> State { return State() }
  fn step(st: inout State, p: Q, t: Time) { st.n += 1 }
}
pub let q = Q()
"#;

/// Ranges at their bounds: an int range's edges and one past, i64 min as a string of digits, a
/// float range's exact bounds, -0.0 inside 0...1.0, a NaN string against a range.
#[test]
fn ranges_at_their_bounds_agree() {
    let Some(exe) = exe() else { return };
    let mut r = rig("ranges", RANGES, &exe);
    let text =
        |narrow: &str, rf: &str, wide: &str| format!(r#"{{"narrow": {narrow}, "rf": {rf}, "wide": {wide}, "n": 0}}"#);
    let cases = vec![
        ("the base text".to_string(), text("0", "0.5", r#""0""#)),
        (
            "an int at its range's low bound".to_string(),
            text("-5", "0.5", r#""0""#),
        ),
        (
            "an int at its range's high bound".to_string(),
            text("5", "0.5", r#""0""#),
        ),
        ("an int one below its range".to_string(), text("-6", "0.5", r#""0""#)),
        ("an int one above its range".to_string(), text("6", "0.5", r#""0""#)),
        ("a whole float for the int".to_string(), text("5.0", "0.5", r#""0""#)),
        (
            "i64 min as a string of digits".to_string(),
            text("0", "0.5", r#""-9223372036854775808""#),
        ),
        (
            "i64 min's neighbour as a string".to_string(),
            text("0", "0.5", r#""-9223372036854775809""#),
        ),
        (
            "a float at its range's low bound".to_string(),
            text("0", "0.0", r#""0""#),
        ),
        (
            "a float at its range's high bound".to_string(),
            text("0", "1.0", r#""0""#),
        ),
        ("-0.0 inside 0...1.0".to_string(), text("0", "-0.0", r#""0""#)),
        (
            "the float past its range".to_string(),
            text("0", "1.0000000000000002", r#""0""#),
        ),
        (
            "the nan string against a range".to_string(),
            text("0", r#""nan""#, r#""0""#),
        ),
    ];
    let bad = r.run(&cases);
    for b in &bad {
        eprintln!("{b}");
    }
    assert!(bad.is_empty(), "{} of {} cases differ", bad.len(), cases.len());
}

const RANGES: &str = r#"
record State {
  narrow: int in -5...5 = 0,
  rf: f64 in 0.0...1.0 = 0.5,
  wide: i64 = 0,
  n: int = 0,
}
pub builder L { pad: int = 0 }
pub language L {
  fn init(p: L) -> State { return State() }
  fn step(st: inout State, p: L, t: Time) { st.n += 1 }
}
pub let l = L()
"#;

/// max of 0 and of 1, a map at its max, a repeated key where the max would also bite, and a nested
/// max at both levels.
#[test]
fn max_of_zero_and_one_and_nested_agree() {
    let Some(exe) = exe() else { return };
    let mut r = rig("maxes", MAXES, &exe);
    let text = |zero: &str, one: &str, m1: &str, grid: &str| {
        format!(r#"{{"zero": {zero}, "one": {one}, "m1": {m1}, "grid": {grid}, "n": 0}}"#)
    };
    let cases = vec![
        ("the base text".to_string(), text("[]", "[]", "[]", "[]")),
        ("a zero-max list empty".to_string(), text("[]", "[]", "[]", "[]")),
        (
            "a zero-max list with one item".to_string(),
            text("[1]", "[]", "[]", "[]"),
        ),
        (
            "a one-max list with one item".to_string(),
            text("[]", "[1]", "[]", "[]"),
        ),
        (
            "a one-max list with two items".to_string(),
            text("[]", "[1, 2]", "[]", "[]"),
        ),
        (
            "a one-max list past its max with a bad item (the max words first)".to_string(),
            text("[]", r#"[1, "x", 3]"#, "[]", "[]"),
        ),
        (
            "a one-max map at its max".to_string(),
            text("[]", "[]", r#"[["a", 1]]"#, "[]"),
        ),
        (
            "a one-max map past its max".to_string(),
            text("[]", "[]", r#"[["a", 1], ["b", 2]]"#, "[]"),
        ),
        (
            "a one-max map with a repeated key (the repeat words first)".to_string(),
            text("[]", "[]", r#"[["a", 1], ["a", 2]]"#, "[]"),
        ),
        ("a nested max inside".to_string(), text("[]", "[]", "[]", "[[1]]")),
        (
            "the nested max outside".to_string(),
            text("[]", "[]", "[]", "[[1], [2]]"),
        ),
        (
            "the nested max inside the inner".to_string(),
            text("[]", "[]", "[]", "[[1, 2]]"),
        ),
    ];
    let bad = r.run(&cases);
    for b in &bad {
        eprintln!("{b}");
    }
    assert!(bad.is_empty(), "{} of {} cases differ", bad.len(), cases.len());
}

const MAXES: &str = r#"
record State {
  zero: [int max 0] = [],
  one: [int max 1] = [],
  m1: [String: int max 1] = [],
  grid: [[int max 1] max 1] = [],
  n: int = 0,
}
pub builder L { pad: int = 0 }
pub language L {
  fn init(p: L) -> State { return State() }
  fn step(st: inout State, p: L, t: Time) { st.n += 1 }
}
pub let l = L()
"#;

/// Set members told apart as SameValueZero: "nan" twice, -0 and 0, 1 and 1.0, two spellings of one
/// f64 that are distinct and two spellings that round to one f32.
#[test]
fn set_members_are_told_apart_as_same_value_zero() {
    let Some(exe) = exe() else { return };
    let mut r = rig("szero", SZERO, &exe);
    let text = |fs: &str, fsf: &str| format!(r#"{{"fs": {fs}, "fsf": {fsf}, "n": 0}}"#);
    let cases = vec![
        ("the base text".to_string(), text("[]", "[]")),
        ("nan twice in a set of f64".to_string(), text(r#"["nan", "nan"]"#, "[]")),
        ("zero and -0 in a set of f64".to_string(), text("[0, -0]", "[]")),
        ("-0 and zero the other way".to_string(), text("[-0, 0]", "[]")),
        ("1 and 1.0 in a set of f64".to_string(), text("[1, 1.0]", "[]")),
        (
            "two distinct f64s".to_string(),
            text("[0.1, 0.10000000000000002]", "[]"),
        ),
        ("nan and zero in a set of f64".to_string(), text(r#"["nan", 0]"#, "[]")),
        (
            "two spellings that round to one f32".to_string(),
            text("[]", r#"["0.1", "0.10000000149011612"]"#),
        ),
        (
            "nan and a number in a set of f32".to_string(),
            text("[]", r#"["nan", 0.1]"#),
        ),
    ];
    let bad = r.run(&cases);
    for b in &bad {
        eprintln!("{b}");
    }
    assert!(bad.is_empty(), "{} of {} cases differ", bad.len(), cases.len());
}

const SZERO: &str = r#"
record State {
  fs: Set<f64> = Set<f64>(),
  fsf: Set<f32> = Set<f32>(),
  n: int = 0,
}
pub builder L { pad: int = 0 }
pub language L {
  fn init(p: L) -> State { return State() }
  fn step(st: inout State, p: L, t: Time) { st.n += 1 }
}
pub let l = L()
"#;

/// The parser's own refusals carry wb_base's words (c/json.c's head says they are wb_base's
/// ported): a duplicate key with the key as Rust's Debug spells it, and the two backslash-u escapes
/// named as wb_base names them. The list is the audit: every distinct malformed shape the two
/// readers can meet, compared against wb_base's ParseError itself, not the typed reader's.
#[test]
fn the_parsers_own_refusals_are_worded_as_wb_base_words_them() {
    let Some(exe) = exe() else { return };
    let r = rig("wording", RANGES, &exe);
    let q = '"';
    let bs = char::from(0x5c_u8);
    let cases: Vec<(String, String)> = vec![
        (
            "a repeated key".to_string(),
            r#"{"narrow": 0, "rf": 0.5, "wide": "0", "n": 0, "n": 1}"#.to_string(),
        ),
        ("a short backslash-u escape".to_string(), format!("{}{}u12{}", q, bs, q)),
        ("a bad backslash-u escape".to_string(), format!("{}{}u12g4{}", q, bs, q)),
        ("trailing junk".to_string(), "5 x".to_string()),
        ("an unknown literal".to_string(), "tru".to_string()),
        // The audit: every other shape a malformed text takes. A number token the grammar holds is
        // always parseable as an f64 (overflow gives infinity), so wb_base's "malformed number"
        // cannot fire on any text; the number shapes below are the grammar's own refusals.
        ("empty text".to_string(), String::new()),
        ("a truncated string".to_string(), format!("{}abc", q)),
        ("a truncated escape".to_string(), format!("{}a{}", q, bs)),
        ("an unknown escape".to_string(), format!("{}{}q{}", q, bs, q)),
        ("a lone high surrogate".to_string(), format!("{}{}ud800{}", q, bs, q)),
        ("a lone low surrogate".to_string(), format!("{}{}udc00{}", q, bs, q)),
        (
            "a surrogate pair whose low escape is bad".to_string(),
            format!("{}{}ud800{}u12g4{}", q, bs, q, bs),
        ),
        (
            "a control character in a string".to_string(),
            format!("{}a{}b", q, char::from(1_u8)),
        ),
        ("a lone minus".to_string(), "-".to_string()),
        ("a dot with no digits".to_string(), "1.".to_string()),
        ("an exponent with no digits".to_string(), "1e".to_string()),
        ("a trailing comma in an array".to_string(), "[1,]".to_string()),
        ("a trailing comma in an object".to_string(), "{\"a\":1,}".to_string()),
        ("a missing colon".to_string(), "{\"a\" 1}".to_string()),
        ("an empty unclosed array".to_string(), "[".to_string()),
        ("an unclosed array after an item".to_string(), "[1".to_string()),
        ("an object whose value never comes".to_string(), "{\"a\":".to_string()),
        ("an unclosed object after a value".to_string(), "{\"a\":1".to_string()),
        (
            "a nest past the bound of 256".to_string(),
            "[".repeat(wb_base::json::MAX_DEPTH + 1),
        ),
        (
            "a repeated key holding a NUL and a quote".to_string(),
            r#"{"a\u0000\"b":1,"a\u0000\"b":2}"#.to_string(),
        ),
        (
            "a repeated key holding a backslash".to_string(),
            r#"{"a\\b":1,"a\\b":2}"#.to_string(),
        ),
        (
            "a repeated key holding a non-ASCII letter".to_string(),
            "{\"é\":1,\"é\":2}".to_string(),
        ),
        (
            "a repeated key holding a C1 control".to_string(),
            r#"{"\u009f":1,"\u009f":2}"#.to_string(),
        ),
    ];
    let raws: Vec<Vec<u8>> = cases.iter().map(|(_, t)| t.as_bytes().to_vec()).collect();
    let answers = r.drv.run_raw(&raws);
    assert_eq!(answers.len(), cases.len(), "one answer per case");
    let mut bad = Vec::new();
    for ((name, text), c) in cases.iter().zip(&answers) {
        let want = match wb_base::json::parse(text) {
            Ok(_) => {
                bad.push(format!("{name}: the Rust parser reads it, C answers {c}"));
                continue;
            }
            Err(e) => e.message,
        };
        let got = c.strip_prefix("E1 ").unwrap_or(c.as_str());
        if got != want {
            bad.push(format!("{name}: wb_base says [{want}], C says [{got}]"));
        }
    }
    for b in &bad {
        eprintln!("{b}");
    }
    assert!(bad.is_empty(), "{} of {} cases differ", bad.len(), cases.len());
}

/// The hash of a read value does not depend on the table's new fields: the same text read under a
/// table whose defaults the host ran (describe_with) and one where it did not (describe) gives the
/// same hash, and it is the Rust reader's hash of the same text. The tables differ in the defaults
/// pool, each record's `b`, and the names; the hash reads none of them, and this proves it on a
/// state with a set, a range and a default (BH_SET is a kind this commit added).
#[test]
fn the_hash_ignores_the_tables_ranges_limits_and_defaults() {
    let Some(exe) = exe() else { return };
    let mut r = rig("hash-table", HASHTABLE, &exe);
    let text = r#"{"rr": 0.5, "ids": [], "n": 0}"#.to_string();
    let want = r.rust(&text).expect("the Rust reader reads it");
    let h1 = r.drv.run(std::slice::from_ref(&text));
    assert_eq!(h1.len(), 1, "one answer");
    // the second table: describe, which runs no defaults (every defaulted field has DEF_NONE)
    let fix2 = Fixture::source("hash-table-2", HASHTABLE);
    let (_sess2, ir2) = fix2.open();
    let (_, ir_ty2, _) = _sess2.memory();
    let desc2 = describe(fix2.ck, fix2.state_ty(), &ir2.types, ir_ty2).unwrap();
    let drv2 = ReadDriver::build(&exe, &desc2, &["-O1"]);
    let h2 = drv2.run(std::slice::from_ref(&text));
    assert_eq!(h2.len(), 1, "one answer");
    assert_eq!(h1[0], h2[0], "the hash changed with the table's defaults");
    assert_eq!(h1[0], want, "the hash differs from the Rust reader's");
}

const HASHTABLE: &str = r#"
record State {
  rr: f64 in 0...1 = 0.5,
  ids: Set<int> = Set<int>(),
  n: int = 0,
}
pub builder L { pad: int = 0 }
pub language L {
  fn init(p: L) -> State { return State() }
  fn step(st: inout State, p: L, t: Time) { st.n += 1 }
}
pub let l = L()
"#;

/// A refusal's reason cut by the caller's err buffer: a path past it, and a list index of six
/// digits, each refused under the sanitizers with an 8-byte err. The reason is cut with the path in
/// front (the README says so); it may not run past the buffer, and the reader may not crash.
#[test]
fn a_path_past_the_err_buffer_is_cut_and_the_reader_survives() {
    let Some(exe) = exe() else { return };
    let fix = Fixture::source("cut", CUT);
    let (_sess, ir) = fix.open();
    let (_, ir_ty, _) = _sess.memory();
    let desc = describe(fix.ck, fix.state_ty(), &ir.types, ir_ty).unwrap();
    let dir = crate::cc::scratch("rev-cut");
    let cfile = dir.join("cut.c");
    let src = format!(
        "{}\n{}\n{}",
        bench_export::json::READ_DRIVER_HEAD,
        desc.to_c("st"),
        r#"
/* like READ_DRIVER_BODY, but the err buffer is 8 bytes and the answer is the code and the reason */
static void *malloc_alloc(void *ctx, size_t n) {
  (void)ctx;
  return malloc(n);
}

int main(int argc, char **argv) {
  FILE *f = fopen(argv[1], "rb");
  uint32_t max_depth = argc > 2 ? (uint32_t)atoi(argv[2]) : BJ_MAX_DEPTH;
  (void)max_depth;
  for (;;) {
    uint32_t len, err_off = 0, out_len = 0, root_at = 0;
    char *text, err[8];
    uint8_t *region = 0;
    int rc;
    err[0] = 0;
    if (fread(&len, 4, 1, f) != 1) break;
    text = (char *)malloc((size_t)len + 1u);
    if (fread(text, 1, len, f) != len) return 2;
    text[len] = 0;
    rc = bj_read(&st_desc, text, len, BJ_MAX_DEPTH, malloc_alloc, 0, &region, &out_len, &root_at, err,
                 sizeof err, &err_off);
    printf("E%d %s\n", rc, err);
    free(text);
    free(region);
  }
  return 0;
}
"#
    );
    std::fs::write(&cfile, &src).unwrap();
    let bin = dir.join("cut");
    crate::cc::compile(
        &exe,
        &[&cfile, &crate::cc::json_c(), &crate::cc::hash_c()],
        &bin,
        &["-O1", "-fsanitize=address,undefined"],
    )
    .unwrap_or_else(|e| panic!("{e}"));
    // a deep path (the nested record's field) and a list index of six digits
    let mut big = String::from(r#"{"d": {"v": 0}, "xs":["#);
    for i in 0..100_000 {
        if i > 0 {
            big.push(',');
        }
        if i == 99_999 {
            big.push_str("\"x\"");
        } else {
            big.push('0');
        }
    }
    big.push_str(r#"], "n": 0}"#);
    let texts = [r#"{"d": {"v": "x"}, "xs": [], "n": 0}"#.to_string(), big];
    let mut dump = Vec::new();
    for t in &texts {
        dump.extend((t.len() as u32).to_le_bytes());
        dump.extend(t.as_bytes());
    }
    let file = dir.join("texts.bin");
    std::fs::write(&file, &dump).unwrap();
    let out = Command::new(&bin).arg(&file).output().expect("run");
    assert!(
        out.status.success(),
        "the reader crashed or a sanitizer fired: {:?}",
        out.status
    );
    let stdout = String::from_utf8(out.stdout).unwrap();
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(lines.len(), texts.len(), "one answer per text");
    for (name, line) in texts.iter().zip(&lines) {
        assert!(line.starts_with("E1 "), "{name}: the reader answered [{line}]");
        // the reason is cut to the 8-byte buffer: 7 bytes plus the NUL
        let reason = &line[3..];
        assert!(reason.len() <= 7, "{name}: the reason ran past the buffer: [{line}]");
    }
    eprintln!("{} texts, the reason cut to the buffer, none crashed", texts.len());
}

const CUT: &str = r#"
record Inner { v: int = 0 }
record State { d: Inner, xs: [int] = [], n: int = 0 }
pub builder L { pad: int = 0 }
pub language L {
  fn init(p: L) -> State { return State(d: Inner(v: 0)) }
  fn step(st: inout State, p: L, t: Time) { st.n += 1 }
}
pub let l = L()
"#;
