//! Edge probes of the JSON codec (c/json.c) against the Rust reader: the text shapes the parity
//! corpus never takes. Each case asks both readers the same text — the Rust one (`wb_base::json::parse`
//! over `bench_rt::json::json_to_val_names`) and the C one (`bj_read` through the read driver, which
//! hashes what it lays out) — and they must agree on the verdict: refuse, or read to the same value.
//! The codec's text is the person's store file, so C must read what Rust reads and refuse what Rust
//! refuses; and no text may crash it.
//!
//! The verdict probes run on their own program ([EDGES]), not on the fixtures of the corpus: kinds'
//! written state reads in neither reader (its `[Key<T>: T]` value is a name's, which C refuses by
//! design and the Rust reader cannot read back as a name), so a case there agrees with C's blanket
//! refusal and proves nothing. photo-filter has no float, range or enum past `Phase`, so the probes
//! bring their own: every type they touch, in one state, with no name.

use crate::cc::{compilers, json_c};
use crate::fixtures::Fixture;
use crate::hash_parity::hex;
use crate::json_parity::ReadDriver;
use bench_export::desc::describe;
use bench_export::json;
use bench_lir::LirSession;
use bench_rt::json::json_to_val_names;
use std::process::Command;
use wb_base::json::{Value, canonical, parse};

/// The probe's program: a float and an f32, a ranged int and float, an enum, the narrow ints' bounds,
/// a list and a map past their max, a Char, a bool and a String — every type the probes touch, and
/// no name, so the C reader reads its texts.
const EDGES: &str = r#"
enum Mode { off, low, high }
record State {
  xs: [int max 2] = [1, 2],
  m: [String: int max 1] = ["a": 1],
  n: int = 0,
  lv: f64 = 0.5,
  sf: f32 = 0.5,
  ranged: int in 0...9 = 0,
  rf: f64 in 0.0...1.0 = 0.5,
  mode: Mode = Mode.off,
  flag: bool = false,
  ch: Char = 'x',
  nm: String = "",
}
pub builder E { pad: int = 0 }
pub language E {
  fn init(p: E) -> State { return State() }
  fn step(st: inout State, p: E, t: Time) { st.n += 1 }
}
pub let e = E()
"#;

/// A fixture with its session and a read driver built over its table.
struct Env {
    sess: LirSession,
    drv: ReadDriver,
}

fn env(fix: &Fixture, exe: &str) -> Env {
    let (sess, ir) = fix.open();
    let (_, ir_ty, _) = sess.memory();
    let desc = describe(fix.ck, fix.state_ty(), &ir.types, ir_ty).unwrap_or_else(|e| panic!("{}: {e}", fix.name));
    Env {
        sess,
        drv: ReadDriver::build(exe, &desc, &["-O1"]),
    }
}

/// The Rust reader's verdict on `text`: Ok(hash) when it reads (the hash of the value it made),
/// Err(reason) when it refuses — a parse refusal or a typed one, as the reader words it.
fn rust_verdict(env: &mut Env, fix: &Fixture, text: &[u8]) -> Result<String, String> {
    let ty = fix.state_ty();
    let s = match std::str::from_utf8(text) {
        Ok(s) => s,
        Err(e) => return Err(format!("invalid UTF-8: {e}")),
    };
    let p = parse(s).map_err(|e| format!("parse: {}", e.message))?;
    let v = json_to_val_names(
        fix.ck,
        ty,
        &p,
        &mut |_, _| Err("no defaults in the probe".into()),
        &mut |_d, _s| true,
    )
    .map_err(|e| format!("read: {e}"))?;
    assert!(env.sess.set_state(&v), "the value Rust read is written back");
    Ok(hex(env.sess.hash(fix.ck, ty).expect("the hash")))
}

/// One divergence: the case's name, what Rust answered, what C answered.
type Bad = (String, String, String);

/// Every case of `cases` asked of both readers; the ones that do not agree, in order.
fn probe(env: &mut Env, fix: &Fixture, cases: &[(String, Vec<u8>)]) -> Vec<Bad> {
    let raws: Vec<Vec<u8>> = cases.iter().map(|(_, t)| t.clone()).collect();
    let answers = env.drv.run_raw(&raws);
    assert_eq!(answers.len(), cases.len(), "one answer per case");
    let mut bad = Vec::new();
    for ((name, text), answer) in cases.iter().zip(&answers) {
        let rust = rust_verdict(env, fix, text);
        if std::env::var_os("JSON_EDGES_DEBUG").is_some() {
            eprintln!("CASE {name}: rust = {:?}, C = {answer}", rust.as_ref().err());
        }
        let agree = match &rust {
            Ok(h) => answer == h,
            Err(_) => answer.starts_with('E'),
        };
        if !agree {
            bad.push((
                name.clone(),
                match &rust {
                    Ok(h) => format!("reads it, hash {h}"),
                    Err(e) => format!("refuses it: {e}"),
                },
                answer.clone(),
            ));
        }
    }
    bad
}

/// The state's text as the Rust writer writes it.
fn written(fix: &Fixture, env: &Env) -> String {
    let v = env.sess.state().expect("a state");
    canonical(&bench_rt::json::val_to_json(fix.ck, fix.state_ty(), &v).unwrap())
}

/// The state's written text, parsed; the root object's field at `key` set to `val`, then canonical.
fn changed(fix: &Fixture, env: &Env, key: &str, val: Value) -> Vec<u8> {
    let good = written(fix, env);
    let mut v = parse(&good).expect("the written text parses");
    if let Value::Object(o) = &mut v {
        match o.get_mut(key) {
            Some(slot) => *slot = val,
            None => panic!("the written state has no field {key}"),
        }
    } else {
        panic!("the written state is not an object");
    }
    canonical(&v).into_bytes()
}

/// The written text with the field `key`'s value replaced by the raw text `raw` (a number or array
/// the canonical writer would never spell): the old value runs to the next `,`, `}` or `]`.
fn raw_value(fix: &Fixture, env: &Env, key: &str, raw: &str) -> Vec<u8> {
    let good = written(fix, env);
    let at = good
        .find(&format!("\"{key}\":"))
        .unwrap_or_else(|| panic!("the written state has no field {key}"));
    let start = at + key.len() + 3;
    let b = good.as_bytes();
    // the value runs to the next `,` `}` or `]` at its own depth, past any string it holds
    let mut depth = 0;
    let mut end = start;
    while end < b.len() {
        let c = b[end];
        if c == b'"' {
            end += 1;
            while end < b.len() {
                if b[end] == b'\\' {
                    end += 2;
                    continue;
                }
                end += 1;
                if b[end - 1] == b'"' {
                    break;
                }
            }
            continue;
        }
        if c == b'[' || c == b'{' {
            depth += 1;
        } else if c == b']' || c == b'}' {
            if depth == 0 {
                break;
            }
            depth -= 1;
        } else if c == b',' && depth == 0 {
            break;
        }
        end += 1;
    }
    let mut out = String::with_capacity(good.len() + raw.len());
    out.push_str(&good[..start]);
    out.push_str(raw);
    out.push_str(&good[end..]);
    if std::env::var_os("JSON_EDGES_DEBUG").is_some() {
        eprintln!("SPLICE {key}: good = {good}");
        eprintln!("SPLICE {key}: out  = {out}");
    }
    out.into_bytes()
}

/// The probe's fixture, with its driver.
fn edges(exe: &str) -> (Fixture, Env) {
    let fix = Fixture::source("edges", EDGES);
    let env = env(&fix, exe);
    (fix, env)
}

/// C1: a float field given the bare `NaN`/`Infinity`/`-Infinity` literals. bench-rt's reader holds a
/// number for a float must be finite — `"nan"`, `"inf"`, `"-inf"` as strings are the way — so it
/// refuses; the C codec must refuse the same text.
#[test]
fn a_float_field_refuses_the_non_finite_number_literals() {
    let Some((_, exe)) = compilers().into_iter().next() else {
        eprintln!("skipping: no C compiler");
        return;
    };
    let (fix, mut env) = edges(&exe);
    let n = |x: f64| Value::Number(x);
    let cases = vec![
        (
            "Infinity for an f64 field".to_string(),
            changed(&fix, &env, "lv", n(f64::INFINITY)),
        ),
        (
            "-Infinity for an f64 field".to_string(),
            changed(&fix, &env, "lv", n(f64::NEG_INFINITY)),
        ),
        (
            "NaN for an f64 field".to_string(),
            changed(&fix, &env, "lv", n(f64::NAN)),
        ),
        (
            "Infinity for an f32 field".to_string(),
            changed(&fix, &env, "sf", n(f64::INFINITY)),
        ),
        // what must keep working: the string spellings and a plain number
        (
            "the string \"inf\" for an f64 field".to_string(),
            changed(&fix, &env, "lv", Value::String("inf".into())),
        ),
        (
            "a plain number for an f64 field".to_string(),
            changed(&fix, &env, "lv", n(1.5)),
        ),
    ];
    let bad = probe(&mut env, &fix, &cases);
    for (name, rust, c) in &bad {
        eprintln!("{name}: rust [{rust}], C [{c}]");
    }
    assert!(bad.is_empty(), "{} divergences", bad.len());
}

/// C2: a ranged field. The table carries no range (the IR lowers `int in 0...9` to its base type),
/// so the C codec cannot check one; bench-rt's reader does. It must not read what Rust refuses.
#[test]
fn a_range_field_refuses_what_the_rust_reader_refuses() {
    let Some((_, exe)) = compilers().into_iter().next() else {
        eprintln!("skipping: no C compiler");
        return;
    };
    let (fix, mut env) = edges(&exe);
    let cases = vec![
        (
            "an int past its range".to_string(),
            changed(&fix, &env, "ranged", Value::Number(50.0)),
        ),
        (
            "an int below its range".to_string(),
            changed(&fix, &env, "ranged", Value::Number(-1.0)),
        ),
        (
            "an f64 past its range".to_string(),
            changed(&fix, &env, "rf", Value::Number(5.0)),
        ),
        // what must keep working: in range
        (
            "an int in range".to_string(),
            changed(&fix, &env, "ranged", Value::Number(5.0)),
        ),
    ];
    let bad = probe(&mut env, &fix, &cases);
    for (name, rust, c) in &bad {
        eprintln!("{name}: rust [{rust}], C [{c}]");
    }
    assert!(bad.is_empty(), "{} divergences", bad.len());
}

/// C3: a NUL byte inside a name, spelled `\u0000`. bench-rt's reader compares a whole string; the C
/// codec compares with `strcmp`/`strlen`, which stop at the NUL, so it reads `"off\u0000"` as the
/// member `off` and a key `"nm\u0000"` as the field `nm`. It must refuse what Rust refuses.
#[test]
fn a_nul_byte_in_a_name_does_not_make_it_the_name() {
    let Some((_, exe)) = compilers().into_iter().next() else {
        eprintln!("skipping: no C compiler");
        return;
    };
    let (fix, mut env) = edges(&exe);
    // the key renamed with a trailing NUL: bench-rt's reader calls it an unknown field
    let good = written(&fix, &env);
    let mut v = parse(&good).expect("the written text parses");
    let moved = if let Value::Object(o) = &mut v {
        match o.remove("nm") {
            Some(val) => {
                o.insert("nm\u{0}".into(), val);
                true
            }
            None => false,
        }
    } else {
        false
    };
    assert!(moved, "the written state has an nm field");
    let renamed = canonical(&v).into_bytes();
    let cases = vec![
        (
            "an enum member with a trailing NUL".to_string(),
            changed(&fix, &env, "mode", Value::String("off\u{0}".into())),
        ),
        ("a field key with a trailing NUL".to_string(), renamed),
        // what must keep working
        (
            "the member as written".to_string(),
            changed(&fix, &env, "mode", Value::String("off".into())),
        ),
    ];
    let bad = probe(&mut env, &fix, &cases);
    for (name, rust, c) in &bad {
        eprintln!("{name}: rust [{rust}], C [{c}]");
    }
    assert!(bad.is_empty(), "{} divergences", bad.len());
}

/// C6: a refusal's reason. The crate's account (README, the header of c/json.h) says the reason is the
/// Rust reader's. This probe holds C to that: each refusal's text must equal the Rust reader's reason,
/// path included (the probe first stripped the path, from when the C reader tracked none; it tracks one
/// now, `$.field[3]: ...` as N012 words it).
#[test]
fn a_refusals_reason_is_the_rust_readers_reason() {
    let Some((_, exe)) = compilers().into_iter().next() else {
        eprintln!("skipping: no C compiler");
        return;
    };
    let (fix, mut env) = edges(&exe);
    let cases = [
        (
            "a string where an f64 reads".to_string(),
            changed(&fix, &env, "lv", Value::String("x".into())),
        ),
        (
            "a bool where an f64 reads".to_string(),
            changed(&fix, &env, "lv", Value::Bool(true)),
        ),
        (
            "an unknown enum member".to_string(),
            changed(&fix, &env, "mode", Value::String("nosuch".into())),
        ),
    ];
    let raws: Vec<Vec<u8>> = cases.iter().map(|(_, t)| t.clone()).collect();
    let answers = env.drv.run_raw(&raws);
    let mut bad = Vec::new();
    for ((name, text), answer) in cases.iter().zip(&answers) {
        let rust = rust_verdict(&mut env, &fix, text);
        let rust_err = match rust {
            Err(e) => e,
            Ok(h) => panic!("{name}: the Rust reader reads it (hash {h}); the case must refuse"),
        };
        // the verdict's own prefix is the only thing stripped: the reason keeps the reader's path
        let want = rust_err
            .strip_prefix("read: ")
            .or_else(|| rust_err.strip_prefix("parse: "))
            .unwrap_or(&rust_err)
            .to_string();
        let got = answer.strip_prefix("E1 ").unwrap_or(answer.as_str()).to_string();
        if got != want {
            bad.push((name.clone(), want, got));
        }
    }
    for (name, want, got) in &bad {
        eprintln!("{name}: the account says [{want}], C says [{got}]");
    }
    assert!(bad.is_empty(), "{} reasons differ", bad.len());
}

/// C4: a number longer than the C parser's 64-char buffer. bench-rt's reader parses the whole token
/// as an `f64`, so for a float field a long number reads; the C codec refuses it as malformed.
#[test]
fn a_long_number_reads_where_rust_reads_it() {
    let Some((_, exe)) = compilers().into_iter().next() else {
        eprintln!("skipping: no C compiler");
        return;
    };
    let (fix, mut env) = edges(&exe);
    let long = format!("{}{}", "1".repeat(100), "0".repeat(50)); // 150 digits, whole
    let cases = vec![
        (
            "a 150-digit number for an f64 field".to_string(),
            raw_value(&fix, &env, "lv", &long),
        ),
        // what must keep working: a 17-digit number and the boundary length
        (
            "a 17-digit number for an f64 field".to_string(),
            raw_value(&fix, &env, "lv", "1234567890123456"),
        ),
        (
            "a 63-digit number for an f64 field".to_string(),
            raw_value(&fix, &env, "lv", &"9".repeat(63)),
        ),
    ];
    let bad = probe(&mut env, &fix, &cases);
    for (name, rust, c) in &bad {
        eprintln!("{name}: rust [{rust}], C [{c}]");
    }
    assert!(bad.is_empty(), "{} divergences", bad.len());
}

/// C5: a list or a map past its `max`. The Rust reader refuses it ("holds at most {m} items"); the C
/// codec reads it, because the table it walks carries no max.
#[test]
fn a_list_or_map_past_its_max_is_refused_by_both() {
    let Some((_, exe)) = compilers().into_iter().next() else {
        eprintln!("skipping: no C compiler");
        return;
    };
    let (fix, mut env) = edges(&exe);
    let cases = vec![
        (
            "a list past its max".to_string(),
            raw_value(&fix, &env, "xs", "[3, 4, 5]"),
        ),
        (
            "a map past its max".to_string(),
            raw_value(&fix, &env, "m", "[[\"b\", 2], [\"c\", 3]]"),
        ),
        // what must keep working: at the max
        ("a list at its max".to_string(), raw_value(&fix, &env, "xs", "[3, 4]")),
    ];
    let bad = probe(&mut env, &fix, &cases);
    for (name, rust, c) in &bad {
        eprintln!("{name}: rust [{rust}], C [{c}]");
    }
    assert!(bad.is_empty(), "{} divergences", bad.len());
}

/// A refused read takes nothing from the caller's allocator for the value's region. The text with a
/// bad `Bytes` item is refused in the measuring walk now, so it costs one allocation less than the
/// same text with a good item, which reads and takes the region (the check was once made only in the
/// filling walk, after the region was taken, and the caller's arena kept it).
#[test]
fn a_refused_read_does_not_take_the_region() {
    let Some((_, exe)) = compilers().into_iter().next() else {
        eprintln!("skipping: no C compiler");
        return;
    };
    let fix = Fixture::source(
        "bytes",
        r#"
record State { raw: Bytes = Bytes([1, 2]), n: int = 0 }
pub builder E { pad: int = 0 }
pub language E {
  fn init(p: E) -> State { return State() }
  fn step(st: inout State, p: E, t: Time) { st.n += 1 }
}
pub let e = E()
"#,
    );
    let (sess, ir) = fix.open();
    let (_, ir_ty, _) = sess.memory();
    let desc = describe(fix.ck, fix.state_ty(), &ir.types, ir_ty).unwrap();
    let src = format!(
        "{}\n{}\n{}",
        json::READ_DRIVER_HEAD,
        desc.to_c("st"),
        r#"
/* argv[1]: records of [len u32][text]. Answers, per text, the code and how many times the allocator ran. */
static unsigned calls;

static void *counting_alloc(void *ctx, size_t n) {
  (void)ctx;
  calls++;
  return malloc(n);
}

int main(int argc, char **argv) {
  FILE *f = fopen(argv[1], "rb");
  (void)argc;
  for (;;) {
    uint32_t len, err_off = 0, out_len = 0, root_at = 0;
    char *text, err[512];
    uint8_t *region = 0;
    int rc;
    if (fread(&len, 4, 1, f) != 1) break;
    text = (char *)malloc((size_t)len + 1u);
    if (fread(text, 1, len, f) != len) return 2;
    calls = 0;
    rc = bj_read(&st_desc, text, len, BJ_MAX_DEPTH, counting_alloc, 0, &region, &out_len, &root_at, err,
                 sizeof err, &err_off);
    printf("%d %u\n", rc, calls);
  }
  return 0;
}
"#
    );
    let dir = crate::cc::scratch("json-alloc");
    let cfile = dir.join("alloc.c");
    std::fs::write(&cfile, src).unwrap();
    let bin = dir.join("alloc");
    crate::cc::compile(&exe, &[&cfile, &json_c()], &bin, &["-O1"]).unwrap_or_else(|e| panic!("{e}"));
    let texts = [
        r#"{"raw":[1,3],"n":0}"#,   // reads: the region is taken
        r#"{"raw":[1,-5],"n":0}"#,  // refused at the second item
        r#"{"raw":[1,3],"n":"x"}"#, // refused before the region too, for want of a number
    ];
    let mut dump = Vec::new();
    for t in texts {
        dump.extend((t.len() as u32).to_le_bytes());
        dump.extend(t.as_bytes());
    }
    let file = dir.join("texts.bin");
    std::fs::write(&file, &dump).unwrap();
    let out = Command::new(&bin).arg(&file).output().expect("run");
    assert!(out.status.success(), "the driver failed: {:?}", out.status);
    let text = String::from_utf8(out.stdout).unwrap();
    let rows: Vec<(i32, u32)> = text
        .lines()
        .map(|l| {
            let mut it = l.split(' ').map(|x| x.parse::<i64>().unwrap());
            (it.next().unwrap() as i32, it.next().unwrap() as u32)
        })
        .collect();
    assert_eq!(rows.len(), 3, "{text}");
    assert_eq!(rows[0].0, 0, "the good text reads");
    assert_eq!(rows[1].0, 1, "the bad byte is refused");
    assert_eq!(
        rows[1].1 + 1,
        rows[0].1,
        "a refused read took the region: {} allocations for the bad text, {} for the good",
        rows[1].1,
        rows[0].1
    );
}

/// The write side holds a string or a map key by its length, so a NUL inside one (`\u0000`) is written
/// whole, as the Rust writer writes it: the writer once copied through C strings.
#[test]
fn a_nul_in_a_string_or_a_map_key_is_written_whole() {
    let Some((_, exe)) = compilers().into_iter().next() else {
        eprintln!("skipping: no C compiler");
        return;
    };
    let (fix, mut env) = edges(&exe);
    let (_, ir_ty, _) = env.sess.memory();
    let ir = fix.open().1;
    let desc = describe(fix.ck, fix.state_ty(), &ir.types, ir_ty).unwrap();
    let drv = crate::json_parity::JsonDriver::build(&exe, &desc, &["-O1"]);
    let good = written(&fix, &env);
    let mut v = parse(&good).expect("the written text parses");
    if let Value::Object(o) = &mut v {
        o.insert("m".into(), parse(r#"[["a\u0000b", 1]]"#).unwrap());
        o.insert("nm".into(), Value::String("x\u{0}y".into()));
    }
    let text = canonical(&v);
    rust_verdict(&mut env, &fix, text.as_bytes()).expect("the Rust reader reads it");
    let mut dump = Vec::new();
    crate::hash_parity::record(&mut dump, &env.sess);
    let want = written(&fix, &env);
    assert!(
        want.contains("\\u0000"),
        "the Rust writer's text holds the NULs: {want}"
    );
    let got = drv.run(&dump);
    assert_eq!(got, vec![want]);
}

/// The kinds fixture's texts: the written state cut at every length, bytes replaced, and the shapes
/// the parser meets (empty, trailing junk, a lone surrogate, invalid UTF-8, a 1 MB string, a nest far
/// past the bound). None may crash the reader; each answers `E<code> reason` or a hash. Built with
/// the sanitizers on, so a read past a buffer fails the run.
#[test]
fn no_text_crashes_the_reader() {
    let Some((_, exe)) = compilers().into_iter().next() else {
        eprintln!("skipping: no C compiler");
        return;
    };
    let fix = Fixture::kinds();
    let (sess, ir) = fix.open();
    let (_, ir_ty, _) = sess.memory();
    let desc = describe(fix.ck, fix.state_ty(), &ir.types, ir_ty).unwrap();
    let drv = ReadDriver::build(&exe, &desc, &["-O1", "-fsanitize=address,undefined"]);
    let good = {
        let v = sess.state().expect("a state");
        canonical(&bench_rt::json::val_to_json(fix.ck, fix.state_ty(), &v).unwrap())
    };
    let gb = good.as_bytes();
    let mut texts: Vec<Vec<u8>> = Vec::new();
    // every truncation, the empty text included
    for i in 0..=gb.len() {
        texts.push(gb[..i].to_vec());
    }
    // bytes replaced by 0x00 and by 0xff, every seventh byte (a bound on the run)
    for i in (0..gb.len()).step_by(7) {
        for flip in [0x00u8, 0xff] {
            let mut t = gb.to_vec();
            t[i] = flip;
            texts.push(t);
        }
    }
    texts.push(Vec::new());
    let mut junk = gb.to_vec();
    junk.extend(b"x");
    texts.push(junk);
    // a lone surrogate, at the top level and inside the written state
    texts.push(br#"{"mode":"\ud800"}"#.to_vec());
    texts.push(good.replace("\"off\"", "\"\\ud800\"").into_bytes());
    let mut bad_utf8 = gb.to_vec();
    bad_utf8.push(0xff);
    texts.push(bad_utf8);
    // a 1 MB string where a list of them reads
    let big = "x".repeat(1024 * 1024);
    let mut huge = good.replacen("\"names\":[]", &format!("\"names\":[\"{big}\"]"), 1);
    if huge == good {
        huge = good.replacen("\"pair\":[1,\"a\"]", &format!("\"pair\":[1,\"{big}\"]"), 1);
    }
    assert_ne!(
        huge, good,
        "the written state has neither an empty names nor the written pair"
    );
    texts.push(huge.into_bytes());
    // a nest far past the bound
    let mut deep = Vec::new();
    deep.extend(std::iter::repeat_n(b'[', 10_000));
    deep.extend(std::iter::repeat_n(b']', 10_000));
    texts.push(deep);
    let answers = drv.run_raw(&texts);
    assert_eq!(answers.len(), texts.len(), "one answer per text");
    for (i, (t, a)) in texts.iter().zip(&answers).enumerate() {
        assert!(
            a.starts_with('E') || (a.len() == 64 && a.bytes().all(|b| b.is_ascii_hexdigit())),
            "text {i} ({} bytes): the reader answered [{a}]",
            t.len()
        );
    }
    eprintln!("{} texts, none crashed", texts.len());
}

/// The write side over corrupted state memory: a driver of its own, over the same table, that flips
/// each byte of the one record's memory in place and writes the state after each flip, under the
/// sanitizers. Every read of the memory goes through the bounds-checked load, so no flip may read
/// past it; each answer is the text or a refusal code. (The hash's byte-flip control is the same
/// shape; this is the codec's.)
#[test]
fn no_flip_of_a_state_memory_makes_the_writer_read_past_it() {
    let Some((_, exe)) = compilers().into_iter().next() else {
        eprintln!("skipping: no C compiler");
        return;
    };
    let fix = Fixture::kinds();
    let (sess, ir) = fix.open();
    let (_, ir_ty, _) = sess.memory();
    let desc = describe(fix.ck, fix.state_ty(), &ir.types, ir_ty).unwrap();
    let src = format!(
        "{}\n{}\n{}",
        json::DRIVER_HEAD,
        desc.to_c("st"),
        r#"
/* argv[1]: the dump (one record: at, len, memory). Flips each byte, writing after each flip. */
typedef struct {
  char *buf;
  size_t len, cap;
  int overflow;
} bufsink;

static int buf_put(void *ctx, const char *text, size_t n) {
  bufsink *b = (bufsink *)ctx;
  if (b->len + n > b->cap) {
    size_t ncap = b->cap;
    while (b->len + n > ncap) ncap *= 2;
    char *next = realloc(b->buf, ncap);
    if (!next) {
      b->overflow = 1;
      return 1;
    }
    b->buf = next;
    b->cap = ncap;
  }
  memcpy(b->buf + b->len, text, n);
  b->len += n;
  return 0;
}

static void *malloc_alloc(void *ctx, size_t n) {
  (void)ctx;
  return malloc(n);
}

int main(int argc, char **argv) {
  FILE *f;
  uint32_t hdr[2];
  uint8_t *mem;
  uint32_t i;
  (void)argc;
  f = fopen(argv[1], "rb");
  if (!f || fread(hdr, 4, 2, f) != 2) return 2;
  mem = malloc(hdr[1]);
  if (fread(mem, 1, hdr[1], f) != hdr[1]) return 2;
  for (i = 0; i < hdr[1]; i++) {
    bufsink b;
    uint8_t saved = mem[i];
    char err[512];
    uint32_t err_off;
    int r;
    mem[i] ^= 0xff;
    b.cap = 1 << 16;
    b.buf = malloc(b.cap);
    b.len = 0;
    b.overflow = 0;
    err[0] = 0;
    r = bj_write(&st_desc, mem, hdr[1], hdr[0], BJ_MAX_DEPTH, malloc_alloc, 0, buf_put, &b, err,
                 sizeof err, &err_off);
    if (r == 0 && !b.overflow) printf("W %u text\n", i);
    else printf("W %u E%d %s\n", i, r, err);
    free(b.buf);
    mem[i] = saved;
  }
  free(mem);
  return 0;
}
"#
    );
    let dir = crate::cc::scratch("json-flip");
    let cfile = dir.join("flip.c");
    std::fs::write(&cfile, src).unwrap();
    let bin = dir.join("flip");
    crate::cc::compile(
        &exe,
        &[&cfile, &json_c()],
        &bin,
        &["-O1", "-fsanitize=address,undefined"],
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let (mem, _, at) = sess.memory();
    let mut dump = Vec::new();
    dump.extend(at.to_le_bytes());
    dump.extend((mem.len() as u32).to_le_bytes());
    dump.extend(mem);
    let file = dir.join("dump.bin");
    std::fs::write(&file, &dump).unwrap();
    let out = Command::new(&bin).arg(&file).output().expect("run");
    assert!(
        out.status.success(),
        "the writer crashed or a sanitizer fired: {:?}",
        out.status
    );
    let lines = String::from_utf8(out.stdout).unwrap().lines().count();
    assert_eq!(lines, mem.len(), "one answer per byte flipped");
    eprintln!("{} flips of a {}-byte memory, none read past it", mem.len(), mem.len());
}
