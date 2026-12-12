//! Times the FM workload (scripts/interp-speed/fm.bench's voice, one FM voice rendered per
//! sample) as a kept and a stripped C build: the compile (setup) timed apart from the run, the run
//! timed inside the compiled program around a loop of entry$voice calls, several process runs per
//! build with the min and the median printed. A figure for the crate README's stripped budgets.
//!
//! ```sh
//! cargo run --release -p bench-c --example strip_time
//! ```
//!
//! The timed span inside each program is REPS runs of bench_begin, the result-area chunk and
//! entry$voice (the budget writes included; the process start, the parse, the check, the lowering
//! and the compile are outside it). The example prints the load average beside the figures:
//! absolute times move with the machine's load, so compare the two builds within one run.

use bench_c::{Budgets, Options, emit};
use bench_check::check_source;
use bench_ir::lower;
use std::path::Path;
use std::process::Command;
use std::time::Instant;

/// Warm-up runs before the timed ones, inside one process run.
const WARM: usize = 2;
/// Timed runs of voice inside one process run.
const REPS: usize = 10;
/// Process runs per build; the min and the median of their per-run times are the figures.
const RUNS: usize = 5;
/// The memory limit both builds get: the workload's lists grow to a fraction of it.
const LIMIT: u32 = 64 << 20;
/// The workload's arguments: two seconds of one voice at 440 Hz, at 44.1 kHz.
const HZ: f64 = 440.0;
const SECONDS: f64 = 2.0;
const SR: f64 = 44_100.0;

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let src = std::fs::read_to_string(root.join("scripts/interp-speed/fm.bench")).expect("fm.bench");
    let checked = check_source(&src);
    assert!(checked.ok(), "fm.bench does not check: {:?}", checked.diagnostics);
    let ir = lower(&checked, &["voice"]).expect("voice lowers");
    let lir = bench_lir::lower::lower(&ir, &["voice"]).expect("voice lowers to LIR");
    let found = bench_lir::verify::verify(&lir);
    assert!(found.is_empty(), "verifier: {found:?}");
    let fid = ir.entries.iter().find(|(n, _)| n == "voice").expect("voice entry").1;
    let abi = bench_lir::lower::entry_abi(&ir, fid).expect("the entry ABI");
    assert_eq!(abi.params.len(), 3, "voice takes three parameters");
    let entry = lir.find_func("entry$voice").expect("the entry wrapper");

    let dir = std::env::temp_dir().join(format!("bench-c-strip-time-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut rows = Vec::new();
    let mut sums = Vec::new();
    for (tag, budgets) in [("keep", Budgets::Keep), ("strip", Budgets::Strip)] {
        let em = emit(
            &lir,
            &Options {
                budgets,
                ..Default::default()
            },
        )
        .expect("emits");
        let symbol = &em.functions[entry.0 as usize].symbol;
        let unit = dir.join(format!("{tag}.c"));
        std::fs::write(&unit, format!("{}{}", em.c, wrapper(symbol, &abi))).unwrap();
        let bin = dir.join(tag);
        let setup = Instant::now();
        let mut cc = Command::new("cc");
        cc.args([
            "-std=c11",
            "-O1",
            "-ffp-contract=off",
            "-Wall",
            "-Wextra",
            "-Werror",
            "-o",
        ])
        .arg(&bin)
        .arg(&unit);
        if !em.math.is_empty() {
            let math_c = dir.join(format!("{tag}-math.c"));
            std::fs::write(&math_c, bench_c::MATH_C).unwrap();
            std::fs::write(dir.join("bench_math.h"), bench_c::MATH_H).unwrap();
            cc.arg(&math_c);
        }
        cc.arg("-lm");
        let out = cc.output().expect("cc ran");
        assert!(
            out.status.success(),
            "{tag}: the compile failed:\n{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let setup = setup.elapsed().as_secs_f64() * 1e3;
        let mut times = Vec::new();
        let mut totals = Vec::new();
        for _ in 0..RUNS {
            let out = Command::new(&bin).output().expect("the binary ran");
            assert!(
                out.status.success(),
                "{tag}: the run failed: {}",
                String::from_utf8_lossy(&out.stdout)
            );
            let text = String::from_utf8_lossy(&out.stdout);
            let mut words = text.split_whitespace();
            let ms: f64 = words
                .next()
                .expect("the binary prints a number")
                .parse()
                .expect("a number");
            let total: u64 = words
                .next()
                .expect("the binary prints the total")
                .parse()
                .expect("a number");
            times.push(ms);
            totals.push(total);
        }
        // Every run of a build reaches the same value (the sum of the result bytes): a run the
        // optimizer could drop out, or a trap the budgets hide, shows as a different total.
        assert!(
            totals.windows(2).all(|w| w[0] == w[1]),
            "{tag}: the totals differ: {totals:?}"
        );
        sums.push(totals[0]);
        times.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let median = times[(times.len() - 1) / 2];
        rows.push((tag.to_string(), setup, times[0], median));
    }
    assert_eq!(sums[0], sums[1], "the two builds reach different values");
    let load = Command::new("sysctl")
        .args(["-n", "vm.loadavg"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_else(|_| "load average unknown".to_string());
    println!(
        "FM voice ({SECONDS} s at {HZ} Hz, {} kHz; {RUNS} process runs of {REPS} timed reps, {WARM} warm), load {load}",
        SR as u32 / 1000
    );
    println!("{:6}  setup (cc) ms    run min ms   run median ms", "build");
    for (tag, setup, min, median) in &rows {
        println!("{tag:6}  {setup:13.1}  {min:12.3}  {median:14.3}");
    }
}

/// The host around one emitted unit: warm-up runs, then REPS runs of the entry timed inside the
/// program (the process start and the compile are outside the span); the per-run milliseconds and
/// a sum of the result bytes print as one line (the sum must be the same for both builds and
/// non-zero: a run the optimizer could drop out would print zero, and main exits non-zero then).
fn wrapper(symbol: &str, abi: &bench_lir::lower::EntryAbi) -> String {
    let res_off = abi.args_size.next_multiple_of(16);
    let area = res_off + abi.result_size + 16;
    let mut s = String::from(
        "\n/* ---- the timing host ---- */\n#include <stdio.h>\n#include <stdlib.h>\n#include <time.h>\nstatic Cx x;\nint main(void) {\n",
    );
    s.push_str(&format!(
        "  x.mem = calloc(1, {LIMIT}u);\n  if (!x.mem) return 2;\n  x.mem_limit = {LIMIT}u;\n"
    ));
    // The entry's arguments go in the chunk's args area, by the ABI's offsets: voice(hz, seconds,
    // sr), all f64. (Writing them to fixed addresses would land in the run block.)
    let values = [HZ, SECONDS, SR];
    let args: Vec<String> = abi
        .params
        .iter()
        .zip(values)
        .map(|(off, value)| format!("  st_f64(&x, base + {}u, {value});\n", off.1))
        .collect();
    let run = |out: &mut String| {
        out.push_str("  if (setjmp(x.fail)) { printf(\"trap %u %u why %s\\n\", rb_get32(&x, RB_TRAP_KIND), rb_get32(&x, RB_TRAP_SITE), x.why); return 3; }\n");
        // A budget far above the workload's: a trap here is the timing's bug, not the answer.
        out.push_str("  bench_begin(&x, 1000000000ull, 1000000000ull, 1000u);\n");
        out.push_str(&format!("  u32 base = bench_chunk(&x, {area}u);\n"));
        out.push_str("  st_i32(&x, base, 0);\n");
        for a in &args {
            out.push_str(a);
        }
        out.push_str(&format!("  {symbol}(&x, base, base + {res_off}u);\n"));
    };
    s.push_str("  u64 total = 0;\n  struct timespec t0, t1;\n");
    // The warm-up runs, then the clock, then the timed ones.
    s.push_str(&format!("  for (int i = 0; i < {WARM}; i++) {{\n"));
    run(&mut s);
    s.push_str("  }\n");
    s.push_str("  clock_gettime(CLOCK_MONOTONIC, &t0);\n");
    s.push_str(&format!("  for (int i = 0; i < {REPS}; i++) {{\n"));
    run(&mut s);
    s.push_str(&format!(
        "    u64 v; memcpy(&v, x.mem + base + {res_off}u, 8); total += v;\n"
    ));
    s.push_str("  }\n");
    s.push_str("  clock_gettime(CLOCK_MONOTONIC, &t1);\n");
    s.push_str("  double ms = (t1.tv_sec - t0.tv_sec) * 1e3 + (t1.tv_nsec - t0.tv_nsec) / 1e6;\n");
    s.push_str(&format!(
        "  printf(\"%.4f %llu\\n\", ms / {REPS}.0, (unsigned long long)total);\n"
    ));
    s.push_str("  return total == 0 ? 4 : 0;\n");
    s.push_str("}\n");
    s
}
