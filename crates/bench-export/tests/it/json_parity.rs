//! The C codec's `bj_write` over a state where it lies in the interpreter's memory equals the Rust
//! writer's text (`wb_base::json::canonical` over `bench_rt::json::val_to_json`). The state's memory is
//! handed to a small C driver, built with the generated table and `c/json.c`, which writes each state's
//! JSON; the driver's answer is diffed against the Rust writer's, line for line.

use crate::cc::{compile, compilers, json_c, scratch};
use crate::fixtures::Fixture;
use crate::hash_parity::record;
use crate::rt_common::Gen;
use bench_export::desc::describe;
use bench_export::json;
use bench_rt::json::val_to_json;
use std::path::PathBuf;
use std::process::Command;
use wb_base::json::canonical;
use wb_sweep::Sweep;

/// The C driver for one state type, built.
pub struct JsonDriver {
    bin: PathBuf,
    dir: PathBuf,
}

impl JsonDriver {
    pub fn build(exe: &str, desc: &bench_export::desc::Desc, flags: &[&str]) -> JsonDriver {
        let dir = scratch("json");
        let src = dir.join("drive.c");
        std::fs::write(&src, json::driver(desc, "st")).unwrap();
        let bin = dir.join("drive");
        compile(exe, &[&src, &json_c()], &bin, flags).unwrap_or_else(|e| panic!("{e}"));
        JsonDriver { bin, dir }
    }

    /// The JSON (one line per record, or `E<code>`) the driver answers for each record of `dump`.
    pub fn run(&self, dump: &[u8]) -> Vec<String> {
        let file = self.dir.join("dump.bin");
        std::fs::write(&file, dump).unwrap();
        let out = Command::new(&self.bin).arg(&file).output().expect("run");
        assert!(out.status.success(), "the driver failed: {:?}", out.status);
        String::from_utf8(out.stdout)
            .unwrap()
            .lines()
            .map(str::to_string)
            .collect()
    }
}

/// States generated for each fixture. A small default run; `WB_SEED` replays.
const STATES: usize = 250;

#[test]
fn the_c_write_equals_the_rust_writers_text_for_the_corpus_and_generated_states_of_every_kind() {
    let Some((_, exe)) = compilers().into_iter().next() else {
        eprintln!("skipping: no C compiler");
        return;
    };
    let sweep = Sweep::new();
    let corpus = Fixture::corpus();
    let per = sweep.count(STATES / corpus.len(), 6 * STATES / corpus.len());
    let mut total = 0;
    for (n, fix) in corpus.iter().enumerate() {
        let (mut sess, ir) = fix.open();
        let ty = fix.state_ty();
        let (_, ir_ty, _) = sess.memory();
        let desc = describe(fix.ck, ty, &ir.types, ir_ty).unwrap_or_else(|e| panic!("{}: {e}", fix.name));
        let drv = JsonDriver::build(&exe, &desc, &["-O1"]);
        let mut rng = sweep.rng(n as u32 + 1);
        let mut dump = Vec::new();
        let mut want = Vec::new();
        // the state `init` made, then generated ones
        let v = sess.state().expect("a state");
        record(&mut dump, &sess);
        want.push(canonical(
            &val_to_json(fix.ck, ty, &v).unwrap_or_else(|e| panic!("{}: {e}", fix.name)),
        ));
        for i in 0..per {
            let seed = if i < 8 { i as u32 } else { rng.next_u32() };
            let v = Gen::new(fix.ck, seed).value(ty, 0);
            assert!(sess.set_state(&v), "{} seed {seed}: the state is written", fix.name);
            let s = sess.state().expect("the state reads back");
            record(&mut dump, &sess);
            want.push(canonical(
                &val_to_json(fix.ck, ty, &s).unwrap_or_else(|e| panic!("{} seed {seed}: {e}", fix.name)),
            ));
        }
        let got = drv.run(&dump);
        assert_eq!(got.len(), want.len(), "{}: one answer per state", fix.name);
        for (i, (g, w)) in got.iter().zip(&want).enumerate() {
            assert_eq!(g, w, "{}: state {i} (WB_SEED replays)", fix.name);
        }
        total += want.len();
    }
    assert!(total >= STATES, "{total} states");
}

/// The C read driver: reads each text into memory from its allocator and hashes it with c/hash.c's
/// walk, so the read-back value's hash is compared with the hash the Rust side's session gives for
/// the value its own reader made of the same text.
pub struct ReadDriver {
    bin: PathBuf,
    dir: PathBuf,
}

impl ReadDriver {
    pub fn build(exe: &str, desc: &bench_export::desc::Desc, flags: &[&str]) -> ReadDriver {
        let dir = scratch("json-read");
        let src = dir.join("read.c");
        std::fs::write(&src, json::read_driver(desc, "st")).unwrap();
        let bin = dir.join("read");
        compile(exe, &[&src, &json_c(), &crate::cc::hash_c()], &bin, flags).unwrap_or_else(|e| panic!("{e}"));
        ReadDriver { bin, dir }
    }

    /// The hash (or the refusal code and reason) the driver answers for each text of texts.
    pub fn run(&self, texts: &[String]) -> Vec<String> {
        self.run_raw(&texts.iter().map(|t| t.as_bytes().to_vec()).collect::<Vec<_>>())
    }

    /// The same, for texts as raw bytes (a case the Rust side cannot express, like invalid UTF-8).
    pub fn run_raw(&self, texts: &[Vec<u8>]) -> Vec<String> {
        let mut dump = Vec::new();
        for t in texts {
            dump.extend((t.len() as u32).to_le_bytes());
            dump.extend(t);
        }
        let file = self.dir.join("texts.bin");
        std::fs::write(&file, &dump).unwrap();
        let out = Command::new(&self.bin).arg(&file).output().expect("run");
        assert!(out.status.success(), "the driver failed: {:?}", out.status);
        String::from_utf8(out.stdout)
            .unwrap()
            .lines()
            .map(str::to_string)
            .collect()
    }
}

/// One state's text and what the read-back must give: the hash of the memory the Rust reader's value
/// takes, or None when the Rust reader refuses the text (a name's value has no reading), in which
/// case the C reader must refuse it too.
fn read_want(
    fix: &Fixture,
    sess: &mut bench_lir::LirSession,
    v: &bench_rt::Val,
    texts: &mut Vec<String>,
    wants: &mut Vec<Option<String>>,
    hosts: &mut Vec<bool>,
) {
    let ty = fix.state_ty();
    let text = canonical(&val_to_json(fix.ck, ty, v).unwrap_or_else(|e| panic!("{}: {e}", fix.name)));
    let want = match wb_base::parse(&text) {
        Ok(p) => match bench_rt::json::json_to_val_names(
            fix.ck,
            ty,
            &p,
            &mut |_, _| Err("no defaults in the parity test".into()),
            &mut |_d, _s| true,
        ) {
            Ok(v2) => {
                assert!(sess.set_state(&v2), "{}: the read value is written back", fix.name);
                hosts.push(false);
                Some(crate::hash_parity::hex(sess.hash(fix.ck, ty).expect("the hash")))
            }
            Err(e) => {
                // A `name <N> from <file>` name is checked against the data file — knowledge the C
                // codec does not have (the table carries no catalog), so Rust refuses text the C
                // reader may legally read. There is no Rust value for such a text to serve as the
                // hash oracle — and a state's `out <port> = <path>` fields make the session's own
                // memory differ from its text — so C is only required to accept the text.
                let host = e.contains("is not a ")
                    && !e.contains("is not a member of")
                    && !e.contains("is not a case of")
                    && !e.contains("is not a field");
                hosts.push(host);
                None
            }
        },
        Err(e) => panic!("{}: the writer's text does not parse: {e:?}", fix.name),
    };
    texts.push(text);
    wants.push(want);
}

#[test]
fn the_read_of_the_written_text_gives_memory_the_hash_agrees_with() {
    let Some((_, exe)) = compilers().into_iter().next() else {
        eprintln!("skipping: no C compiler");
        return;
    };
    let sweep = Sweep::new();
    let corpus = Fixture::corpus();
    let per = sweep.count(STATES / corpus.len(), 6 * STATES / corpus.len());
    let mut read = 0;
    let mut accepted = 0;
    let mut refused = 0;
    for (n, fix) in corpus.iter().enumerate() {
        let (mut sess, ir) = fix.open();
        let ty = fix.state_ty();
        let (_, ir_ty, _) = sess.memory();
        let desc = describe(fix.ck, ty, &ir.types, ir_ty).unwrap_or_else(|e| panic!("{}: {e}", fix.name));
        let drv = ReadDriver::build(&exe, &desc, &["-O1"]);
        let mut rng = sweep.rng(n as u32 + 1);
        let mut texts = Vec::new();
        let mut wants: Vec<Option<String>> = Vec::new();
        let mut hosts: Vec<bool> = Vec::new();
        // the state init made, then the same generated ones the write test uses
        let v = sess.state().expect("a state");
        read_want(fix, &mut sess, &v, &mut texts, &mut wants, &mut hosts);
        for i in 0..per {
            let seed = if i < 8 { i as u32 } else { rng.next_u32() };
            let v = Gen::new(fix.ck, seed).value(ty, 0);
            assert!(sess.set_state(&v), "{} seed {seed}: the state is written", fix.name);
            let s = sess.state().expect("the state reads back");
            read_want(fix, &mut sess, &s, &mut texts, &mut wants, &mut hosts);
        }
        let got = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| drv.run(&texts)));
        let got = match got {
            Ok(got) => got,
            Err(_) => panic!("{}: the read driver crashed", fix.name),
        };
        assert_eq!(got.len(), wants.len(), "{}: one answer per text", fix.name);
        for (i, ((g, w), host)) in got.iter().zip(&wants).zip(&hosts).enumerate() {
            match w {
                Some(want) => {
                    assert_eq!(g, want, "{}: text {i} (WB_SEED replays)", fix.name);
                    read += 1;
                }
                None if *host => {
                    // only the data catalog refused it — the C codec has no catalog, so it reads
                    assert!(
                        !g.starts_with('E'),
                        "{}: text {i}: only the data catalog refused it, so C must read it, got {g}",
                        fix.name
                    );
                    accepted += 1;
                }
                None => {
                    assert!(
                        g.starts_with('E'),
                        "{}: text {i}: the Rust reader refused it, so C must too, got {g}",
                        fix.name
                    );
                    refused += 1;
                }
            }
        }
    }
    assert!(read > 0, "some texts read back");
    eprintln!("{read} read back, {accepted} read by C alone, {refused} refused by both readers");
}

/// IeA: a text that does not read is refused by the C reader too, with a code and a reason. Each
/// case is the photo-filter fixture's written state, changed one way; the reader must answer E,
/// never a hash, and never crash. (kinds' `cur: Voice` is a Program-declared name, which the C
/// codec refuses by design, so photo-filter — an enum, records, Bytes, no names — is the base.)
#[test]
fn a_text_that_does_not_read_gets_the_error_path() {
    let Some((_, exe)) = compilers().into_iter().next() else {
        eprintln!("skipping: no C compiler");
        return;
    };
    let fix = Fixture::example("photo-filter", "photo.bench");
    let (sess, ir) = fix.open();
    let ty = fix.state_ty();
    let (_, ir_ty, _) = sess.memory();
    let desc = describe(fix.ck, ty, &ir.types, ir_ty).unwrap_or_else(|e| panic!("photo-filter: {e}"));
    let drv = ReadDriver::build(&exe, &desc, &["-O1"]);
    let v = sess.state().expect("a state");
    let good = canonical(&val_to_json(fix.ck, ty, &v).unwrap());
    let answers = drv.run(std::slice::from_ref(&good));
    assert_eq!(answers.len(), 1, "one answer");
    assert_eq!(answers[0].len(), 64, "the written text reads: {}", answers[0]);

    // a changed copy of the written state
    let changed = |f: &dyn Fn(&mut wb_base::json::Value)| -> Vec<u8> {
        let mut v2 = wb_base::parse(&good).expect("the written text parses");
        f(&mut v2);
        canonical(&v2).into_bytes()
    };
    let set = |key: &'static str, val: wb_base::json::Value| -> Box<dyn Fn(&mut wb_base::json::Value)> {
        Box::new(move |v: &mut wb_base::json::Value| {
            if let wb_base::json::Value::Object(o) = v {
                if let Some(slot) = o.get_mut(key) {
                    *slot = val.clone();
                } else {
                    panic!("the written state has no field {key}");
                }
            }
        })
    };
    let mut cases: Vec<(String, Vec<u8>)> = Vec::new();
    cases.push((
        "a string where a number reads".into(),
        changed(&set("width", wb_base::json::Value::String("x".into()))),
    ));
    cases.push((
        "a number past its type's range".into(),
        changed(&set("width", wb_base::json::Value::Number(1e30))),
    ));

    cases.push((
        "an unknown enum member".into(),
        changed(&set("phase", wb_base::json::Value::String("nosuch".into()))),
    ));
    cases.push((
        "an unknown field".into(),
        changed(
            &(Box::new(|v: &mut wb_base::json::Value| {
                if let wb_base::json::Value::Object(o) = v {
                    o.insert("nosuch".into(), wb_base::json::Value::Number(1.0));
                }
            }) as Box<dyn Fn(&mut wb_base::json::Value)>),
        ),
    ));
    // the rest are text-level changes the canonical writer would never make
    let dup_at = good
        .find("\"phase\":\"idle\"")
        .unwrap_or_else(|| panic!("the written state has phase idle"));
    let mut dup = good.clone().into_bytes();
    dup.splice(
        dup_at..dup_at + "\"phase\":\"idle\"".len(),
        "\"phase\":\"idle\",\"phase\":\"idle\"".bytes(),
    );
    cases.push(("a duplicate key".into(), dup));
    let mut junk = good.clone().into_bytes();
    junk.extend(b"x");
    cases.push(("trailing junk".into(), junk));
    let cut: Vec<u8> = good.clone().into_bytes()[..good.len() - 1].to_vec();
    cases.push(("truncated text".into(), cut));
    let name_at = good
        .find("\"name\":\"\"")
        .unwrap_or_else(|| panic!("the written state has an empty name"));
    let mut bad_utf8 = good.clone().into_bytes();
    bad_utf8.splice(
        name_at..name_at + "\"name\":\"\"".len(),
        b"\"name\":\"\xff\"".iter().copied(),
    );
    cases.push(("invalid UTF-8 in a string".into(), bad_utf8));
    let mut deep = Vec::new();
    deep.extend(std::iter::repeat_n(b'[', 300));
    deep.extend(std::iter::repeat_n(b']', 300));
    cases.push(("a nest past the bound".into(), deep));

    let texts: Vec<Vec<u8>> = cases.iter().map(|(_, t)| t.clone()).collect();
    let answers = drv.run_raw(&texts);
    assert_eq!(answers.len(), cases.len(), "one answer per case");
    for ((name, _), answer) in cases.iter().zip(&answers) {
        eprintln!("{name}: {answer}");
        assert!(
            answer.starts_with('E'),
            "{name}: the C reader answered a hash, not a refusal: {answer}"
        );
    }
    eprintln!("{} refusals, each with a code", cases.len());

    // A missing field with no default is a refusal: langplay's `source` has none (every
    // photo-filter field has a default, which the Rust reader would take, so a missing one is not
    // a refusal there; the C table carries no defaults, so it refuses — the README says so).
    let fix2 = Fixture::leg("langplay-sonnet");
    let (sess2, ir2) = fix2.open();
    let ty2 = fix2.state_ty();
    let (_, ir_ty2, _) = sess2.memory();
    let desc2 = describe(fix2.ck, ty2, &ir2.types, ir_ty2).unwrap_or_else(|e| panic!("langplay: {e}"));
    let drv2 = ReadDriver::build(&exe, &desc2, &["-O1"]);
    let v2 = sess2.state().expect("a state");
    let good2 = canonical(&val_to_json(fix2.ck, ty2, &v2).unwrap());
    let answers2 = drv2.run(std::slice::from_ref(&good2));
    assert_eq!(answers2[0].len(), 64, "langplay's written text reads: {}", answers2[0]);
    let mut cut2 = wb_base::parse(&good2).expect("langplay's text parses");
    if let wb_base::json::Value::Object(o) = &mut cut2 {
        assert!(o.remove("source").is_some(), "source is there");
    }
    let answers2 = drv2.run_raw(&[canonical(&cut2).into_bytes()]);
    eprintln!("a missing field: {}", answers2[0]);
    assert!(
        answers2[0].starts_with('E'),
        "a missing field: the C reader answered a hash: {}",
        answers2[0]
    );
}

/// 4Xs: json.c is warning-free under `-std=c11 -Wall -Wextra -Werror` (and `-pedantic`), makes no
/// allocator call of its own (the arena calls the caller's allocator, never malloc), and holds no
/// writable global.
#[test]
fn json_c_is_warning_free_and_has_no_allocation_or_writable_global() {
    let found = compilers();
    if found.is_empty() {
        eprintln!("skipping: no C compiler");
        return;
    }
    for (name, exe) in &found {
        for flags in [&["-O0"][..], &["-O2"], &["-O1", "-pedantic"]] {
            let dir = scratch("json-flags");
            let mut f = flags.to_vec();
            f.push("-c");
            compile(exe, &[&json_c()], &dir.join("json.o"), &f).unwrap_or_else(|e| panic!("{name} {flags:?}: {e}"));
        }
        // no allocator call, and no section a writable global would sit in
        let dir = scratch("json-asm");
        let asm = dir.join("json.s");
        compile(exe, &[&json_c()], &asm, &["-O1", "-S"]).unwrap_or_else(|e| panic!("{name}: {e}"));
        let text = std::fs::read_to_string(&asm).unwrap();
        for line in text.lines() {
            let l = line.trim();
            assert!(
                !(l.starts_with(".data") || l.starts_with(".bss") || l.starts_with(".comm") || l.contains("__DATA")),
                "{name}: a writable global in json.c: {l}"
            );
            for call in ["malloc", "calloc", "realloc", "free"] {
                assert!(
                    !(l.starts_with("call") || l.starts_with("bl")) || !l.contains(call),
                    "{name}: json.c calls the allocator: {l}"
                );
            }
        }
    }
}
