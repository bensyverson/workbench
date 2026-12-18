//! Runs a LIR function twice, in bench-lir's interpreter and as emitted C compiled and run as a child
//! process, and reduces each run to one `Outcome` to compare: how it ended, its values, the trap record, the
//! counts, the live blocks, and a hash of the whole memory. The C side has a `main` the test writes around
//! the emitted unit (the host side a later stage owns).

use crate::cc::{self, Cc};
use bench_c::{Budgets, EmitError, Emitted, Options, emit};
use bench_lir::lir::*;
use bench_lir::{Imports, Machine, Returned, ops, region, run_block as rb};
use bench_rt::{Budget, TrapKind};
use std::fmt::Write;
use std::path::Path;
use std::process::Command;

pub const LIMIT: u32 = 64 << 20;

/// What to call and under what.
#[derive(Clone)]
pub struct Case {
    pub func: String,
    pub args: Vec<Const>,
    pub budget: Budget,
    /// A wrapper `entry$name(args, result)`: the harness makes the areas (a chunk of `res_off + res_size + 16`
    /// bytes, count 0 in the first word) and passes their addresses; `res_size` bytes are read back.
    pub entry: Option<(u32, u32)>,
    pub limit: u32,
    /// The hashes of the blobs the C host holds (put in bench-rt's store first, which the
    /// interpreter reads).
    pub blobs: Vec<String>,
    /// The C stack the case needs, when the default thread's is too small: the cases then run on a
    /// thread of the largest asked for.
    pub stack: Option<usize>,
}

impl Case {
    pub fn new(func: &str, args: &[Const], budget: Budget) -> Case {
        Case {
            func: func.to_string(),
            args: args.to_vec(),
            budget,
            entry: None,
            limit: LIMIT,
            blobs: Vec::new(),
            stack: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum End {
    Value,
    Failed,
    Trap,
    Internal,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Outcome {
    pub end: End,
    /// The result bits, in order (a status function's status is not among them).
    pub values: Vec<u64>,
    pub trap: Option<(u32, u32)>,
    /// steps, cells, peak depth
    pub counts: (u64, u64, u32),
    pub live: u32,
    pub copies: u32,
    pub mem_len: u32,
    pub hash: u64,
    /// The state hash: the memory hash with the run block's budget counters left out (the steps and
    /// cells left, and the held), which a stripped build never touches.
    pub state: u64,
    pub bytes: Vec<u8>,
}

fn fnv(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for b in bytes {
        h = (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3);
    }
    h
}

/// The same hash over the run block's budget counters left out: `bytes` starts at `region::NULL_GUARD`,
/// which is the run block's address, so a byte at run-block offset `o` is `bytes[o]`. The counters are
/// the steps and cells left (a run's `Tick` and `Charge` count them down) and the held: a stripped
/// build leaves all three where `bench_begin` wrote them, and nothing else may differ.
fn fnv_state(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for (k, b) in bytes.iter().enumerate() {
        let o = k as u32;
        if o < rb::CELLS_LEFT + 8 || (rb::HELD..rb::HELD + 4).contains(&o) {
            continue;
        }
        h = (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3);
    }
    h
}

/// The interpreter's imports: bench-math's Rust, the meaning the C library must reproduce.
pub struct MathHost;

impl Imports for MathHost {
    fn call(&mut self, import: &Import, args: &[Const]) -> Result<Vec<Const>, String> {
        use bench_math as m;
        let a: Vec<f64> = args
            .iter()
            .map(|c| if let Const::F64(v) = c { *v } else { f64::NAN })
            .collect();
        let v = match (import.name.as_str(), a.as_slice()) {
            ("fmod", [x, y]) => x % y,
            ("exp", [x]) => m::exp(*x),
            ("log", [x]) => m::log(*x),
            ("sin", [x]) => m::sin(*x),
            ("cos", [x]) => m::cos(*x),
            ("tan", [x]) => m::tan(*x),
            ("asin", [x]) => m::asin(*x),
            ("acos", [x]) => m::acos(*x),
            ("cbrt", [x]) => m::cbrt(*x),
            ("sign", [x]) => m::sign(*x),
            ("roundHalfUp", [x]) => m::round_half_up(*x),
            ("roundHalfAway", [x]) => m::round_half_away(*x),
            ("roundHalfEven", [x]) => m::round_half_even(*x),
            ("atan2", [x, y]) => m::atan2(*x, *y),
            ("pow", [x, y]) => m::pow(*x, *y),
            ("hypot", [x, y]) => m::hypot(*x, *y),
            ("hypot3", [x, y, z]) => m::hypot3(*x, *y, *z),
            _ => return Err(import.name.clone()),
        };
        Ok(vec![Const::F64(v)])
    }
}

/// The interpreter's run.
pub fn interpret(lir: &Program, case: &Case) -> Outcome {
    let f = lir.find_func(&case.func).expect("function");
    let func = lir.func(f).unwrap();
    let mut m = Machine::new(lir).with_memory_limit(case.limit);
    m.begin(case.budget);
    let mut args = case.args.clone();
    let mut res_at = 0;
    if let Some((res_off, res_size)) = case.entry {
        let base = m.region_mut().chunk(res_off + res_size + 16).expect("chunk");
        m.region_mut().write_u32(base, 0);
        res_at = base + res_off;
        args = vec![Const::I32(base as i32), Const::I32(res_at as i32)];
    }
    let r = m.call(f, &args, &mut MathHost);
    let region = m.region();
    let counts = region.counts();
    let (end, values) = match &r {
        Ok(Returned::Value(v)) => (End::Value, v.iter().map(|c| ops::to_bits(*c)).collect()),
        Ok(Returned::Failed(v)) => (End::Failed, v.iter().map(|c| ops::to_bits(*c)).collect()),
        Err(bench_lir::LirError::Trap(_)) => (End::Trap, Vec::new()),
        Err(bench_lir::LirError::Internal(_)) => (End::Internal, Vec::new()),
    };
    let _ = func;
    let data_end = (region::DATA_BASE + lir.data.len() as u32)
        .next_multiple_of(16)
        .max(region::DATA_BASE);
    let mem_len = region.chunks().last().map_or(data_end, |(a, l)| a + l);
    let hash = region
        .bytes(region::NULL_GUARD, mem_len - region::NULL_GUARD)
        .map_or(0, fnv);
    let state = region
        .bytes(region::NULL_GUARD, mem_len - region::NULL_GUARD)
        .map_or(0, fnv_state);
    Outcome {
        end: end.clone(),
        values,
        trap: (end == End::Trap).then(|| region.trap().map(|(k, s)| (rb::trap_code(k), s.0)).unwrap()),
        counts: (counts.steps, counts.cells, counts.depth),
        live: region.live_blocks(),
        copies: region.copies(),
        mem_len,
        hash,
        state,
        bytes: case
            .entry
            .filter(|_| matches!(end, End::Value | End::Failed))
            .and_then(|(_, n)| region.bytes(res_at, n))
            .map(<[u8]>::to_vec)
            .unwrap_or_default(),
    }
}

fn c_const(c: Const) -> String {
    match c {
        Const::I32(v) => format!("{}u", v as u32),
        Const::I64(v) => format!("UINT64_C({})", v as u64),
        Const::F32(v) => format!("f32_of_bits(0x{:08x}u)", v.to_bits()),
        Const::F64(v) => format!("f64_of_bits(0x{:016x}ull)", v.to_bits()),
    }
}

fn c_print_bits(ty: ScalarTy, e: &str) -> String {
    let v = match ty {
        ScalarTy::I32 => format!("(unsigned long long){e}"),
        ScalarTy::I64 => format!("(unsigned long long){e}"),
        ScalarTy::F32 => format!("(unsigned long long)bits_of_f32({e})"),
        ScalarTy::F64 => format!("(unsigned long long)bits_of_f64({e})"),
    };
    format!("printf(\" %llx\", {v});")
}

/// The platform functions over the blobs the cases name, as bench-rt's store holds them.
fn blob_store(cases: &[Case]) -> String {
    let mut s = String::new();
    let mut hashes: Vec<&String> = cases.iter().flat_map(|c| &c.blobs).collect();
    hashes.sort();
    hashes.dedup();
    for (i, hash) in hashes.iter().enumerate() {
        let bytes = bench_rt::blob::get(hash).expect("a blob put in the store");
        let list: String = bytes.iter().map(|b| format!("{b},")).collect();
        let _ = writeln!(s, "static const uint8_t blob_{i}[] = {{{list}0}};");
    }
    s.push_str("static int blob_at(const uint8_t *hash, u32 len, const uint8_t **bytes) {\n");
    for (i, hash) in hashes.iter().enumerate() {
        let size = bench_rt::blob::size(hash).unwrap_or(0);
        let _ = writeln!(
            s,
            "  if (len == {}u && !memcmp(hash, \"{hash}\", len)) {{ *bytes = blob_{i}; return {size}; }}",
            hash.len()
        );
    }
    s.push_str("  return -1;\n}\n");
    s.push_str(
        "i32 bench_blob_size(const uint8_t *hash, u32 len) { const uint8_t *b; return blob_at(hash, len, &b); }\n",
    );
    s.push_str("void bench_blob_copy(const uint8_t *hash, u32 len, u32 from, uint8_t *dst, u32 n) {\n  const uint8_t *b; if (blob_at(hash, len, &b) >= 0) memcpy(dst, b + from, n);\n}\n");
    s
}

/// The harness: a `case_K` function per case (arm the context, begin, call, print), and a `main` that runs
/// them in order, each introduced by a `case K` line.
pub fn harness(lir: &Program, em: &Emitted, cases: &[Case]) -> String {
    let mut s =
        String::from("\n/* ---- the test's host ---- */\n#include <stdio.h>\n#include <stdlib.h>\nstatic Cx x;\n");
    if !em.platform.is_empty() {
        s.push_str(&blob_store(cases));
    }
    for (k, case) in cases.iter().enumerate() {
        let f = lir.find_func(&case.func).expect("function");
        let func = lir.func(f).unwrap();
        let info = &em.functions[f.0 as usize];
        let _ = writeln!(s, "static void case_{k}(void) {{");
        let _ = writeln!(s, "  x.mem_limit = {}u;", case.limit);
        s.push_str("  static const char *ended; ended = \"value\";\n");
        // A halt (the allocator's refusal) jumps here too: its record names the trap, else it is internal.
        s.push_str("  if (setjmp(x.fail)) { ended = x.mem_len >= RB_AT + RB_TRAP_SITE + 4 && rb_get32(&x, RB_TRAP_KIND) ? \"trap\" : \"internal\"; goto done; }\n");
        let _ = writeln!(
            s,
            "  bench_begin(&x, {}ull, {}ull, {}u);",
            case.budget.steps, case.budget.cells, case.budget.depth
        );
        let call_args = if let Some((res_off, res_size)) = case.entry {
            let _ = writeln!(
                s,
                "  static u32 base; base = bench_chunk(&x, {}u);",
                res_off + res_size + 16
            );
            s.push_str("  st_i32(&x, base, 0);\n");
            let _ = writeln!(s, "  static u32 res_at; res_at = base + {res_off}u;");
            ", base, res_at".to_string()
        } else {
            case.args
                .iter()
                .map(|a| format!(", {}", c_const(*a)))
                .collect::<String>()
        };
        let call = format!("{}(&x{call_args})", info.symbol);
        let mut vals = String::new();
        match &info.result {
            None => {
                let _ = writeln!(s, "  {call};");
            }
            Some(rt) => {
                let _ = writeln!(s, "  static {rt} r; r = {call};");
                if func.status {
                    s.push_str("  if (r.s == 2) ended = \"trap\"; else if (r.s == 1) ended = \"failed\";\n");
                }
                for (i, t) in func.results.iter().enumerate() {
                    vals.push_str(&c_print_bits(*t, &format!("r.r{i}")));
                }
            }
        }
        s.push_str("done:\n");
        let _ = writeln!(s, "  printf(\"case {k}\\nend %s\\n\", ended);");
        s.push_str("  if (ended[0] == 'v' || ended[0] == 'f') {\n    printf(\"values\"); ");
        s.push_str(&vals);
        s.push_str(" printf(\"\\n\");\n  }\n");
        s.push_str("  if (ended[0] == 't') printf(\"trap %u %u\\n\", rb_get32(&x, RB_TRAP_KIND), rb_get32(&x, RB_TRAP_SITE));\n");
        s.push_str("  if (ended[0] == 'i') printf(\"why %s\\n\", x.why);\n");
        s.push_str("  { u64 left = rb_get64(&x, RB_STEPS_LEFT), cl = rb_get64(&x, RB_CELLS_LEFT);\n");
        let _ = writeln!(
            s,
            "    printf(\"counts %llu %llu %u\\n\", (unsigned long long)({}ull - left), (unsigned long long)({}ull - cl), rb_get32(&x, RB_PEAK)); }}",
            case.budget.steps, case.budget.cells
        );
        s.push_str("  printf(\"heap %u %u\\n\", rb_get32(&x, RB_LIVE), rb_get32(&x, RB_COPIES));\n");
        s.push_str("  { u64 h = 0xcbf29ce484222325ull; for (u32 i = BENCH_GUARD; i < x.mem_len; i++) h = (h ^ x.mem[i]) * 0x100000001b3ull;\n");
        s.push_str("    printf(\"mem %u %llx\\n\", x.mem_len, (unsigned long long)h); }\n");
        s.push_str(
            "  { u64 s = 0xcbf29ce484222325ull; for (u32 i = BENCH_GUARD; i < x.mem_len; i++) { u32 o = i - RB_AT;\n",
        );
        s.push_str("    if (o < RB_CELLS_LEFT + 8u || (o >= RB_HELD && o < RB_HELD + 4u)) continue;\n");
        s.push_str("    s = (s ^ x.mem[i]) * 0x100000001b3ull; }\n");
        s.push_str("    printf(\"state %llx\\n\", (unsigned long long)s); }\n");
        if let Some((_, res_size)) = case.entry {
            let _ = writeln!(
                s,
                "  if (ended[0] == 'v' || ended[0] == 'f') {{ printf(\"bytes\"); for (u32 i = 0; i < {res_size}u; i++) printf(\" %02x\", x.mem[res_at + i]); printf(\"\\n\"); }}"
            );
        }
        s.push_str("}\n");
    }
    let most = cases.iter().map(|c| c.limit).max().unwrap_or(LIMIT);
    s.push_str("static void cases(void) {\n");
    for k in 0..cases.len() {
        let _ = writeln!(s, "  case_{k}();");
    }
    s.push_str("}\n");
    match cases.iter().filter_map(|c| c.stack).max() {
        None => {
            let _ = writeln!(
                s,
                "int main(void) {{\n  x.mem = calloc(1, {most}u);\n  cases();\n  return 0;\n}}"
            );
        }
        Some(stack) => {
            s.push_str("#include <pthread.h>\nstatic void *on_thread(void *p) { cases(); return p; }\n");
            let _ = writeln!(
                s,
                "int main(void) {{\n  x.mem = calloc(1, {most}u);\n  pthread_attr_t a; pthread_t t;\n  if (pthread_attr_init(&a) || pthread_attr_setstacksize(&a, {stack}ull) || pthread_create(&t, &a, on_thread, 0)) return 2;\n  return pthread_join(t, 0) ? 3 : 0;\n}}"
            );
        }
    }
    s
}

fn parse_one(out: &str) -> Outcome {
    let mut o = Outcome {
        end: End::Value,
        values: Vec::new(),
        trap: None,
        counts: (0, 0, 0),
        live: 0,
        copies: 0,
        mem_len: 0,
        hash: 0,
        state: 0,
        bytes: Vec::new(),
    };
    for line in out.lines() {
        let w: Vec<&str> = line.split(' ').collect();
        let hex = |t: &str| u64::from_str_radix(t, 16).unwrap();
        match w[0] {
            "end" => {
                o.end = match w[1] {
                    "value" => End::Value,
                    "failed" => End::Failed,
                    "trap" => End::Trap,
                    _ => End::Internal,
                }
            }
            "values" => o.values = w[1..].iter().filter(|t| !t.is_empty()).map(|t| hex(t)).collect(),
            "trap" => o.trap = Some((w[1].parse().unwrap(), w[2].parse().unwrap())),
            "counts" => o.counts = (w[1].parse().unwrap(), w[2].parse().unwrap(), w[3].parse().unwrap()),
            "heap" => {
                o.live = w[1].parse().unwrap();
                o.copies = w[2].parse().unwrap();
            }
            "mem" => {
                o.mem_len = w[1].parse().unwrap();
                o.hash = hex(w[2]);
            }
            "state" => o.state = hex(w[1]),
            "bytes" => o.bytes = w[1..].iter().map(|t| u8::from_str_radix(t, 16).unwrap()).collect(),
            _ => {}
        }
    }
    o
}

fn parse(out: &str) -> Vec<Outcome> {
    out.split("case ")
        .skip(1)
        .map(|chunk| parse_one(chunk.split_once('\n').map_or("", |(_, rest)| rest)))
        .collect()
}

/// Emits C for `lir`, wraps it in the test's host, compiles it with `flags` (warnings are errors), runs it.
pub fn run_c(lir: &Program, cases: &[Case], cc: &Cc, flags: &[&str]) -> Result<Vec<Outcome>, String> {
    run_c_with(lir, cases, cc, flags, &Options::default())
}

/// [`run_c`] with the emitter's [`Options`], so a stripped build goes through the same host.
pub fn run_c_with(
    lir: &Program,
    cases: &[Case],
    cc: &Cc,
    flags: &[&str],
    opts: &Options<'_>,
) -> Result<Vec<Outcome>, String> {
    let em = emit(lir, opts).map_err(|e| e.to_string())?;
    let dir = cc::scratch("run");
    let src = dir.join("unit.c");
    std::fs::write(&src, format!("{}{}", em.c, harness(lir, &em, cases))).unwrap();
    let math = dir.join("bench_math.c");
    std::fs::write(&math, bench_c::MATH_C).unwrap();
    let exe = dir.join("unit");
    let mut sources: Vec<&Path> = vec![&src];
    if !em.math.is_empty() {
        sources.push(&math);
    }
    let built = cc::compile(cc, &sources, &exe, flags);
    let result = built.and_then(|()| {
        let out = cc::run_limited(&mut Command::new(&exe), None, cc::run_limit())?;
        if !out.status.success() {
            return Err(format!("the program failed: {:?}", out.status));
        }
        Ok(parse(&String::from_utf8_lossy(&out.stdout)))
    });
    if result.is_ok() {
        let _ = std::fs::remove_dir_all(&dir);
    } else {
        eprintln!("kept {}", dir.display());
    }
    result
}

/// Whether a run stayed in budget: it did not trap the step, cell or depth budget. A stripped build
/// never traps those, so it is held to the kept run's end only where the kept run did not.
pub fn stays_in_budget(o: &Outcome) -> bool {
    let budget = [
        rb::trap_code(TrapKind::Steps),
        rb::trap_code(TrapKind::Cells),
        rb::trap_code(TrapKind::Depth),
    ];
    o.trap.is_none_or(|(kind, _)| !budget.contains(&kind))
}

/// Whether a stripped build of a program whose kept run was `o` may not stop: its kept run trapped
/// `steps` or `depth`, and with the budget gone a loop never ends and a recursion runs to the frame
/// ceiling, which a stack of the test process's size cannot hold. A `cells` trap is not among them:
/// the allocator's limit still stops it, so that program runs stripped (and ends in the out-of-memory
/// trap, not compared with the kept run).
pub fn unbounded_stripped(o: &Outcome) -> bool {
    o.trap
        .is_some_and(|(kind, _)| kind == rb::trap_code(TrapKind::Steps) || kind == rb::trap_code(TrapKind::Depth))
}

/// The emitter's [`Options`] of a stripped build.
pub fn strip_options() -> Options<'static> {
    Options {
        budgets: Budgets::Strip,
        ..Default::default()
    }
}

/// The cases as a stripped build runs them: one list of outcomes per compiler found, under `flags`.
pub fn stripped_runs(lir: &Program, cases: &[Case], flags: &[&str]) -> Vec<(String, Vec<Outcome>)> {
    let opts = strip_options();
    cc::compilers()
        .into_iter()
        .map(|c| {
            let gots = run_c_with(lir, cases, &c, flags, &opts).unwrap_or_else(|e| panic!("{} {flags:?}: {e}", c.name));
            assert_eq!(gots.len(), cases.len(), "{} {flags:?}: a case printed nothing", c.name);
            (c.name.to_string(), gots)
        })
        .collect()
}

/// A stripped build against the interpreter's runs: for every case that stayed in budget, the stripped
/// C agrees on how it ended, its values, the trap record, the peak depth, the live blocks and copies,
/// the memory in use, its result bytes and the state hash — the memory hash with the budget counters
/// left out, which the stripped build leaves where `bench_begin` wrote them. A case that trapped a
/// budget at Keep is passed over, and one that trapped steps or depth is not run stripped at all (see [`unbounded_stripped`]); the interpreter's runs of all the cases are returned.
pub fn parity_stripped(lir: &Program, cases: &[Case], flags: &[&str]) -> Vec<Outcome> {
    assert!(bench_lir::verify::verify(lir).is_empty(), "the LIR does not verify");
    assert!(!cc::compilers().is_empty(), "no C compiler on PATH");
    let wants: Vec<Outcome> = cases.iter().map(|c| interpret(lir, c)).collect();
    let (run_cases, run_wants): (Vec<Case>, Vec<&Outcome>) = cases
        .iter()
        .zip(&wants)
        .filter(|(_, w)| !unbounded_stripped(w))
        .map(|(c, w)| (c.clone(), w))
        .unzip();
    if run_cases.is_empty() {
        return wants;
    }
    for (name, gots) in stripped_runs(lir, &run_cases, flags) {
        for ((case, want), got) in run_cases.iter().zip(run_wants.iter().copied()).zip(&gots) {
            if !stays_in_budget(want) {
                continue;
            }
            let f = lir.func(lir.find_func(&case.func).unwrap()).unwrap();
            let ctx = format!("{} {flags:?} {} {:?} {:?}", name, case.func, case.args, case.budget);
            assert_eq!(got.end, want.end, "{ctx}: how it ended");
            assert_eq!(got.trap, want.trap, "{ctx}: the trap record");
            assert_eq!(got.counts.2, want.counts.2, "{ctx}: the peak depth");
            assert_eq!(
                (got.live, got.copies),
                (want.live, want.copies),
                "{ctx}: live blocks, copies"
            );
            if want.end == End::Value || want.end == End::Failed {
                let a: Vec<u64> = got.values.iter().zip(&f.results).map(|(b, t)| canon(*b, *t)).collect();
                let b: Vec<u64> = want.values.iter().zip(&f.results).map(|(b, t)| canon(*b, *t)).collect();
                assert_eq!(a, b, "{ctx}: values");
            }
            assert_eq!(got.mem_len, want.mem_len, "{ctx}: memory in use");
            assert_eq!(got.state, want.state, "{ctx}: state hash");
            assert_eq!(got.bytes, want.bytes, "{ctx}: result bytes");
        }
    }
    wants
}

/// Canonical form for comparing at an optimization level that may pick another NaN: every NaN of a
/// result is one NaN.
pub fn canon(bits: u64, ty: ScalarTy) -> u64 {
    match ty {
        ScalarTy::F64 if f64::from_bits(bits).is_nan() => 0x7ff8_0000_0000_0000,
        ScalarTy::F32 if f32::from_bits(bits as u32).is_nan() => 0x7fc0_0000,
        _ => bits,
    }
}

/// Runs each case in the interpreter and as C under each compiler with `flags`, and asserts they agree.
/// `exact` also compares memory (the hash, the entry's result bytes) and value bits: they differ only in the
/// sign of a NaN when the optimizer reorders operands, so exact runs are `-O0`. Returns the interpreter's runs.
pub fn parity(lir: &Program, cases: &[Case], flags: &[&str], exact: bool) -> Vec<Outcome> {
    assert!(bench_lir::verify::verify(lir).is_empty(), "the LIR does not verify");
    let ccs = cc::compilers();
    assert!(!ccs.is_empty(), "no C compiler on PATH");
    let wants: Vec<Outcome> = cases.iter().map(|c| interpret(lir, c)).collect();
    for c in &ccs {
        let gots = run_c(lir, cases, c, flags).unwrap_or_else(|e| panic!("{} {flags:?}: {e}", c.name));
        assert_eq!(gots.len(), cases.len(), "{} {flags:?}: a case printed nothing", c.name);
        for ((case, want), got) in cases.iter().zip(&wants).zip(&gots) {
            let f = lir.func(lir.find_func(&case.func).unwrap()).unwrap();
            let ctx = format!("{} {flags:?} {} {:?} {:?}", c.name, case.func, case.args, case.budget);
            assert_eq!(got.end, want.end, "{ctx}: how it ended");
            assert_eq!(got.trap, want.trap, "{ctx}: the trap record");
            assert_eq!(got.counts, want.counts, "{ctx}: steps, cells, peak depth");
            assert_eq!(
                (got.live, got.copies),
                (want.live, want.copies),
                "{ctx}: live blocks, copies"
            );
            if want.end == End::Value || want.end == End::Failed {
                let a: Vec<u64> = got.values.iter().zip(&f.results).map(|(b, t)| canon(*b, *t)).collect();
                let b: Vec<u64> = want.values.iter().zip(&f.results).map(|(b, t)| canon(*b, *t)).collect();
                assert_eq!(a, b, "{ctx}: values");
            }
            if exact {
                assert_eq!(got.values, want.values, "{ctx}: value bits");
                if want.end != End::Internal {
                    assert_eq!(got.mem_len, want.mem_len, "{ctx}: memory in use");
                    assert_eq!(got.hash, want.hash, "{ctx}: memory hash");
                    assert_eq!(got.bytes, want.bytes, "{ctx}: result bytes");
                }
            }
        }
    }
    wants
}

/// The emit error for a program, or a panic if it emits.
pub fn refused(lir: &Program) -> EmitError {
    emit(lir, &Options::default()).expect_err("should be refused")
}
