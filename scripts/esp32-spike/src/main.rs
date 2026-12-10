//! A disposable spike (leaf q2apLE): writes a sample of bench-ir's corpus as bench-c units, each wrapped in
//! bench-c's own test host (`crates/bench-c/tests/it/harness.rs`, included below as it is), for an ESP-IDF
//! app and a native build; then reads their logs back against the LIR interpreter. README.md says how.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

// The included test modules read `env!("CARGO_MANIFEST_DIR")` (bench-ir's run_common joins
// `../bench-eval/tests`, bench-c's cc joins `c`) and `env!("CARGO_TARGET_TMPDIR")` (set for test targets
// only). This textual macro shadows the builtin for them, so they resolve as they do inside bench-c's tests.
macro_rules! env {
    ("CARGO_MANIFEST_DIR") => {
        concat!(std::env!("CARGO_MANIFEST_DIR"), "/../../crates/bench-c")
    };
    ("CARGO_TARGET_TMPDIR") => {
        concat!(std::env!("CARGO_MANIFEST_DIR"), "/target/tmp")
    };
}

#[allow(unused_macros, unused_imports)]
#[macro_use]
#[path = "../../../crates/bench-ir/tests/run_common/mod.rs"]
mod run_common;
#[allow(dead_code)]
#[path = "../../../crates/bench-c/tests/it/cc.rs"]
mod cc;
#[allow(dead_code)]
#[path = "../../../crates/bench-c/tests/it/harness.rs"]
mod harness;

use bench_c::{Options, emit};
use bench_check::FileId;
use bench_lir::lir::{self, ScalarTy};
use harness::{Case, End, Outcome};

struct Prog {
    name: String,
    src: String,
    lir: lir::Program,
    res: (u32, u32),
    budget: bench_rt::Budget,
}

fn has_main(c: &bench_check::Checked) -> bool {
    c.file(FileId(0))
        .parsed
        .file
        .decls
        .iter()
        .any(|d| matches!(d, bench_syntax::ast::Decl::Fn(f) if f.head.name == "main"))
}

/// The corpus programs that emit C, as bench-c's `tests/it/corpus.rs` `lowered_corpus` finds them.
fn emitting_corpus() -> Vec<Prog> {
    let mut out = Vec::new();
    for run_common::Case { name, src, budget } in run_common::corpus() {
        let full = format!("bench 1\n{src}\n");
        let c = bench_check::check_source(&full);
        if !c.ok() || !has_main(&c) {
            continue;
        }
        let Ok(ir) = run_common::lowered(&c, "main") else {
            continue;
        };
        let Ok(lir) = bench_lir::lower::lower(&ir, &["main"]) else {
            continue;
        };
        let fid = ir.entries.iter().find(|(n, _)| n == "main").unwrap().1;
        let abi = bench_lir::lower::entry_abi(&ir, fid).unwrap();
        let res_off = abi.args_size.next_multiple_of(16);
        if emit(&lir, &Options::default()).is_ok() {
            out.push(Prog {
                name,
                src,
                lir,
                res: (res_off, abi.result_size),
                budget,
            });
        }
    }
    out
}

fn entry_case(p: &Prog, limit: u32) -> Case {
    let mut case = Case::new("entry$main", &[], p.budget);
    case.entry = Some(p.res);
    case.limit = limit;
    case
}

/// The smallest memory limit under which the interpreter's run is the run it makes under 64 MB.
fn min_limit(p: &Prog, want: &Outcome) -> u32 {
    let (mut lo, mut hi) = (0u32, harness::LIMIT);
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        // the harness panics when the entry's own areas do not fit: a limit too small
        let run = std::panic::catch_unwind(|| harness::interpret(&p.lir, &entry_case(p, mid)));
        if run.as_ref().is_ok_and(|o| o == want) {
            hi = mid;
        } else {
            lo = mid + 1;
        }
    }
    lo
}

fn tags(p: &Prog) -> Vec<&'static str> {
    let mut t = Vec::new();
    let tys = |ty: ScalarTy| {
        p.lir
            .funcs
            .iter()
            .any(|f| f.locals.contains(&ty) || f.results.contains(&ty))
    };
    if emit(&p.lir, &Options::default()).is_ok_and(|em| !em.math.is_empty()) {
        t.push("math");
    }
    if tys(ScalarTy::F32) {
        t.push("f32");
    }
    if tys(ScalarTy::F64) {
        t.push("f64");
    }
    if p.src.contains('"') {
        t.push("str");
    }
    if p.src.contains('[') {
        t.push("list");
    }
    if p.src.contains("Map") || p.src.contains("map") {
        t.push("map");
    }
    t
}

/// The outcome as bench-c's harness prints it, so one parser reads both.
fn outcome_text(o: &Outcome) -> String {
    let mut s = String::new();
    let end = match o.end {
        End::Value => "value",
        End::Failed => "failed",
        End::Trap => "trap",
        End::Internal => "internal",
    };
    let _ = writeln!(s, "end {end}");
    if matches!(o.end, End::Value | End::Failed) {
        s.push_str("values");
        for v in &o.values {
            let _ = write!(s, " {v:x}");
        }
        s.push('\n');
    }
    if let Some((k, site)) = o.trap {
        let _ = writeln!(s, "trap {k} {site}");
    }
    let _ = writeln!(s, "counts {} {} {}", o.counts.0, o.counts.1, o.counts.2);
    let _ = writeln!(s, "heap {} {}", o.live, o.copies);
    let _ = writeln!(s, "mem {} {:x}", o.mem_len, o.hash);
    if !o.bytes.is_empty() {
        s.push_str("bytes");
        for b in &o.bytes {
            let _ = write!(s, " {b:02x}");
        }
        s.push('\n');
    }
    s
}

/// bench-c's test host around the unit, with three textual edits: `main` renamed `u<k>_main` (many units
/// share one image), the memory freed at its end, and the entry call bracketed by `spike_t0`/`spike_t1`.
fn unit_text(k: usize, p: &Prog, case: &Case) -> String {
    let em = emit(&p.lir, &Options::default()).expect("emits");
    let host = harness::harness(&p.lir, &em, std::slice::from_ref(case));
    let f = p.lir.find_func(&case.func).unwrap();
    let call = format!("{}(&x", em.functions[f.0 as usize].symbol);
    let mut bracketed = 0;
    let host: String = host
        .lines()
        .map(|l| {
            if l.contains(&call) {
                bracketed += 1;
                format!("  spike_t0(); {} spike_t1();\n", l.trim())
            } else if l == "int main(void) {" {
                format!("int u{k}_main(void) {{\n")
            } else if l == "  return 0;" {
                "  free(x.mem);\n  x.mem = 0;\n  return 0;\n".to_string()
            } else {
                format!("{l}\n")
            }
        })
        .collect();
    assert_eq!(bracketed, 1, "{}: the call line was not found once", p.name);
    format!(
        "/* {} : bench-ir corpus program, emitted by bench-c; host from bench-c's tests/it/harness.rs */\n#include \"spike_host.h\"\n{}{}",
        p.name, em.c, host
    )
}

/// Every emitting program: index, name, tags, and the interpreter's steps, cells, peak depth and end.
fn cmd_list() {
    for (i, p) in emitting_corpus().iter().enumerate() {
        let o = harness::interpret(&p.lir, &entry_case(p, harness::LIMIT));
        let (s, c, d) = o.counts;
        println!("{i}\t{}\t{}\t{s}\t{c}\t{d}\t{:?}", p.name, tags(p).join(","), o.end);
    }
}

/// Every `stride`th program, every one that calls bench-math, every fifth that holds an f32, and `extra`.
fn pick(progs: Vec<Prog>, stride: usize, extra: &[String]) -> Vec<Prog> {
    let mut f32s = 0;
    progs
        .into_iter()
        .enumerate()
        .filter(|(i, p)| {
            let t = tags(p);
            let f32_pick = t.contains(&"f32") && {
                f32s += 1;
                f32s % 5 == 1
            };
            i % stride == 0 || t.contains(&"math") || f32_pick || extra.contains(&p.name)
        })
        .map(|(_, p)| p)
        .collect()
}

/// Writes the sample's units (`units/u<k>.c`, `bench_math.[ch]`, `units.def`), the interpreter's run of each
/// (`want<k>.txt`) and `programs.tsv`. A unit runs under the smallest memory limit that gives its 64 MB run,
/// or `cap` bytes when that is more: then it is held to the interpreter's run under `cap`.
fn cmd_emit(dir: &Path, stride: usize, cap: u32, extra: &[String]) {
    let units = dir.join("units");
    std::fs::create_dir_all(&units).unwrap();
    let progs = pick(emitting_corpus(), stride, extra);
    std::panic::set_hook(Box::new(|_| {})); // min_limit's probes below the fit panic by design
    let mut tsv = String::from("k\tname\ttags\tsteps\tcells\tdepth\tmem_len_64mb\tmin_limit\tlimit\tend\n");
    let mut reg = String::from("/* generated by esp32-spike emit */\n");
    for (k, p) in progs.iter().enumerate() {
        let full = harness::interpret(&p.lir, &entry_case(p, harness::LIMIT));
        let need = min_limit(p, &full);
        let limit = need.min(cap);
        let want = harness::interpret(&p.lir, &entry_case(p, limit));
        assert!(
            limit < need || want == full,
            "{}: the minimal limit changes the run",
            p.name
        );
        std::fs::write(units.join(format!("u{k}.c")), unit_text(k, p, &entry_case(p, limit))).unwrap();
        std::fs::write(dir.join(format!("want{k}.txt")), outcome_text(&want)).unwrap();
        let _ = writeln!(
            tsv,
            "{k}\t{}\t{}\t{}\t{}\t{}\t{}\t{need}\t{limit}\t{:?}",
            p.name,
            Some(tags(p).join(",")).filter(|t| !t.is_empty()).unwrap_or("-".into()),
            want.counts.0,
            want.counts.1,
            want.counts.2,
            full.mem_len,
            want.end
        );
        let _ = writeln!(reg, "SPIKE_UNIT({k}, \"{}\")", p.name);
    }
    std::fs::write(units.join("bench_math.c"), bench_c::MATH_C).unwrap();
    std::fs::write(units.join("bench_math.h"), bench_c::MATH_H).unwrap();
    std::fs::write(units.join("units.def"), reg).unwrap();
    std::fs::write(dir.join("programs.tsv"), tsv).unwrap();
    println!("{} units in {}", progs.len(), units.display());
}

/// A log's units: `=== unit K begin` ... `=== unit K end key=value...`, as (body, measures).
fn read_log(path: &Path) -> BTreeMap<usize, (String, BTreeMap<String, String>)> {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut out = BTreeMap::new();
    let mut cur: Option<(usize, String)> = None;
    for line in text.lines() {
        let line = line.trim_end_matches('\r');
        if let Some(rest) = line.strip_prefix("=== unit ") {
            let w: Vec<&str> = rest.split(' ').collect();
            let k: usize = w[0].parse().unwrap();
            if w.get(1) == Some(&"begin") {
                cur = Some((k, String::new()));
            } else if w.get(1) == Some(&"end") {
                let kv = w[2..]
                    .iter()
                    .filter_map(|t| t.split_once('='))
                    .map(|(a, b)| (a.to_string(), b.to_string()))
                    .collect();
                let body = cur.take().map(|(_, b)| b).unwrap_or_default();
                out.insert(k, (body, kv));
            }
        } else if let Some((_, body)) = cur.as_mut() {
            body.push_str(line);
            body.push('\n');
        }
    }
    out
}

/// The lines `harness.rs` prints for one case (its own `parse_one` is private to the test module).
fn parse_outcome(text: &str) -> Outcome {
    let mut o = Outcome {
        end: End::Value,
        values: Vec::new(),
        trap: None,
        counts: (0, 0, 0),
        live: 0,
        copies: 0,
        mem_len: 0,
        hash: 0,
        bytes: Vec::new(),
    };
    let hex = |t: &str| u64::from_str_radix(t, 16).unwrap();
    for line in text.lines() {
        let w: Vec<&str> = line.split(' ').filter(|t| !t.is_empty()).collect();
        match w.first().copied() {
            Some("end") => {
                o.end = match w[1] {
                    "value" => End::Value,
                    "failed" => End::Failed,
                    "trap" => End::Trap,
                    _ => End::Internal,
                }
            }
            Some("values") => o.values = w[1..].iter().map(|t| hex(t)).collect(),
            Some("trap") => o.trap = Some((w[1].parse().unwrap(), w[2].parse().unwrap())),
            Some("counts") => o.counts = (w[1].parse().unwrap(), w[2].parse().unwrap(), w[3].parse().unwrap()),
            Some("heap") => (o.live, o.copies) = (w[1].parse().unwrap(), w[2].parse().unwrap()),
            Some("mem") => (o.mem_len, o.hash) = (w[1].parse().unwrap(), hex(w[2])),
            Some("bytes") => o.bytes = w[1..].iter().map(|t| u8::from_str_radix(t, 16).unwrap()).collect(),
            _ => {}
        }
    }
    o
}

fn canon_all(o: &Outcome, results: &[ScalarTy]) -> Vec<u64> {
    o.values
        .iter()
        .zip(results)
        .map(|(b, t)| harness::canon(*b, *t))
        .collect()
}

/// Compares each unit of `log` with the interpreter's run; prints one line per unit and a summary.
fn cmd_compare(dir: &Path, log: &Path) -> bool {
    let tsv = std::fs::read_to_string(dir.join("programs.tsv")).unwrap();
    let names: Vec<String> = tsv
        .lines()
        .skip(1)
        .map(|l| l.split('\t').nth(1).unwrap().to_string())
        .collect();
    let progs: BTreeMap<String, Prog> = emitting_corpus().into_iter().map(|p| (p.name.clone(), p)).collect();
    let got = read_log(log);
    let (mut agree, mut exact) = (0, 0);
    for (k, name) in names.iter().enumerate() {
        let want = parse_outcome(&std::fs::read_to_string(dir.join(format!("want{k}.txt"))).unwrap());
        let Some((body, kv)) = got.get(&k) else {
            println!("{k}\t{name}\tMISSING");
            continue;
        };
        let g = parse_outcome(body);
        let p = &progs[name];
        let results = &p.lir.func(p.lir.find_func("entry$main").unwrap()).unwrap().results;
        let mut diffs = Vec::new();
        if g.end != want.end {
            diffs.push(format!("end {:?}/{:?}", g.end, want.end));
        }
        if g.trap != want.trap {
            diffs.push(format!("trap {:?}/{:?}", g.trap, want.trap));
        }
        if g.counts != want.counts {
            diffs.push(format!("counts {:?}/{:?}", g.counts, want.counts));
        }
        if (g.live, g.copies) != (want.live, want.copies) {
            diffs.push("heap".into());
        }
        if canon_all(&g, results) != canon_all(&want, results) {
            diffs.push("values".into());
        }
        let same_mem =
            g.values == want.values && g.mem_len == want.mem_len && g.hash == want.hash && g.bytes == want.bytes;
        if diffs.is_empty() {
            agree += 1;
        }
        if same_mem && diffs.is_empty() {
            exact += 1;
        }
        let m: Vec<String> = kv.iter().map(|(a, b)| format!("{a}={b}")).collect();
        println!(
            "{k}\t{name}\t{}\t{}\t{}",
            if diffs.is_empty() { "agree" } else { "DIFFER" },
            if same_mem { "mem-exact" } else { "mem-differs" },
            if diffs.is_empty() {
                m.join(" ")
            } else {
                diffs.join("; ")
            }
        );
    }
    println!(
        "{agree}/{} agree with the interpreter; {exact} also bit-exact in memory",
        names.len()
    );
    agree == names.len()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    match a.as_slice() {
        ["list"] => cmd_list(),
        ["emit", dir, stride, cap, extra @ ..] => cmd_emit(
            &PathBuf::from(dir),
            stride.parse().expect("stride"),
            cap.parse().expect("cap in bytes"),
            &extra.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
        ),
        ["compare", dir, log] => {
            if !cmd_compare(&PathBuf::from(dir), &PathBuf::from(log)) {
                std::process::exit(1);
            }
        }
        _ => {
            eprintln!("usage: esp32-spike list | emit <dir> <stride> <cap-bytes> [name...] | compare <dir> <log>");
            std::process::exit(2);
        }
    }
}
