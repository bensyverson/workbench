//! Times the tree walker on fixed workloads, for profile-driven work on its speed
//! (project/2026-12-09-tree-walker-speed.md). Each workload prints its result and counts, so a
//! change that alters what the walker computes or charges shows beside its time.
//!
//! ```sh
//! cargo run --release -p bench-eval --example walker_speed [lens|fm|spot|peg|all] [--reps N] [--loop SECONDS]
//! ```
//!
//! `--loop` repeats the chosen workload for that long and prints nothing else: a process to point
//! `sample <pid>` at.
#![allow(dead_code)]

#[path = "../tests/ports_common/mod.rs"]
mod ports_common;

use bench_check::{Checked, MemorySources, check, check_source};
use bench_eval::{Budget, Outcome, Program, Val};
use std::time::{Duration, Instant};
use wb_base::Value;

const LENS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../examples/lens-bench/packages/lensbench"
);
const SPEED: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../scripts/interp-speed");

fn read(path: &str) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// One workload: a checked program and a closure that runs it once, giving a line that shows its
/// result and counts.
struct Work {
    name: &'static str,
    ck: Checked,
    run: fn(&Checked) -> String,
}

fn lens() -> Work {
    let manifest = read(&format!("{LENS}/wb-package.json"));
    let names: Vec<String> = wb_base::json::parse(&manifest)
        .expect("manifest")
        .get("modules")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|m| m.as_str().map(str::to_owned)).collect())
        .unwrap_or_default();
    let texts: Vec<(String, String)> = names
        .iter()
        .map(|n| (n.clone(), read(&format!("{LENS}/{n}"))))
        .collect();
    let files: Vec<(&str, &str)> = texts.iter().map(|(n, t)| (n.as_str(), t.as_str())).collect();
    let sources = MemorySources::new().with_package_files("lensbench", &files);
    let ck = check(
        "t.bench",
        &read(&format!("{LENS}/examples/double-gauss.bench")),
        &sources,
    );
    Work {
        name: "lens",
        ck,
        run: |ck| {
            let built = Program::build(ck, Budget::default()).unwrap_or_else(|_| panic!("builds"));
            let mut prog = built.program;
            let p = prog.program_value("doubleGauss").expect("the Program").clone();
            let run = prog.hook("init", vec![p]).expect("init runs");
            let c = prog.counts();
            let shown = match run.outcome {
                Outcome::Value(v) => v.show().len(),
                other => panic!("init gave {other:?}"),
            };
            format!(
                "state shown {shown} chars; steps {} depth {} cells {}",
                c.steps, c.depth, c.cells
            )
        },
    }
}

fn call(ck: &Checked, entry: &str, args: Vec<Val>) -> String {
    let mut p = Program::new(ck, Budget::default()).expect("program");
    let r = p.call(entry, args);
    let c = p.counts();
    match r {
        Ok(Outcome::Value(v)) => format!("{}; steps {} depth {} cells {}", v.show(), c.steps, c.depth, c.cells),
        other => panic!("{entry}: {other:?}"),
    }
}

fn fm() -> Work {
    Work {
        name: "fm",
        ck: check_source(&read(&format!("{SPEED}/fm.bench"))),
        run: |ck| call(ck, "voice", vec![Val::F64(220.0), Val::F64(1.0), Val::F64(44100.0)]),
    }
}

fn args_of(ck: &Checked, entry: &str, json: &[Value]) -> Vec<Val> {
    let p = Program::new(ck, Budget::default()).expect("program");
    let sig = p.signature(entry).expect("entry");
    ports_common::port_args(ck, &sig.params, json)
}

fn spot() -> Work {
    let text = ports_common::port_text("optics.bench") + "\n" + &read(&format!("{SPEED}/optics-driver.bench"));
    Work {
        name: "spot",
        ck: check_source(&text),
        run: |ck| {
            let g = ports_common::golden_json("ports-optics.json");
            let sys = g
                .get("systems")
                .and_then(|s| s.get("double-gauss@1000000"))
                .expect("system")
                .clone();
            let json = [
                sys,
                Value::Number(24.0),
                Value::Number(0.15),
                Value::Number(158.36869292339668),
            ];
            call(ck, "spotWork", args_of(ck, "spotWork", &json))
        },
    }
}

/// The calculator grammar over `n` statements, `let` and `fn` lines alternating (the retired time.mjs's text).
fn peg_text(n: usize) -> String {
    (0..n)
        .map(|i| {
            if i % 2 == 0 {
                format!("let a{i} = {i} + 2 * 3")
            } else {
                format!("fn f{i}(x, y) = x ^ 2 + y * {i}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn peg() -> Work {
    let text = ports_common::port_text("peg.bench") + "\n" + &read(&format!("{SPEED}/peg-driver.bench"));
    Work {
        name: "peg",
        ck: check_source(&text),
        run: |ck| {
            let g = ports_common::golden_json("ports-peg.json");
            let grammar = g
                .as_array()
                .and_then(|cs| {
                    cs.iter()
                        .find(|c| c.get("grammar").and_then(Value::as_str) == Some("calc"))
                })
                .and_then(|c| c.get("g"))
                .expect("the calc grammar")
                .clone();
            let n = 200;
            let json = [grammar, Value::string(peg_text(n)), Value::Number(n as f64)];
            call(ck, "pegWork", args_of(ck, "pegWork", &json))
        },
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let flag = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let reps: usize = flag("--reps").map_or(7, |s| s.parse().expect("--reps N"));
    let looping = flag("--loop").map(|s| Duration::from_secs_f64(s.parse().expect("--loop SECONDS")));
    let which = args
        .first()
        .filter(|a| !a.starts_with("--"))
        .map_or("all", String::as_str);
    let works: Vec<fn() -> Work> = match which {
        "lens" => vec![lens],
        "fm" => vec![fm],
        "spot" => vec![spot],
        "peg" => vec![peg],
        "all" => vec![lens, fm, spot, peg],
        other => panic!("unknown workload {other}"),
    };
    for make in works {
        let w = make();
        assert!(w.ck.ok(), "{}: {:?}", w.name, w.ck.diagnostics);
        if let Some(d) = looping {
            let start = Instant::now();
            while start.elapsed() < d {
                (w.run)(&w.ck);
            }
            continue;
        }
        let shown = (w.run)(&w.ck);
        let mut times: Vec<f64> = (0..reps)
            .map(|_| {
                let t = Instant::now();
                (w.run)(&w.ck);
                t.elapsed().as_secs_f64() * 1e3
            })
            .collect();
        times.sort_by(f64::total_cmp);
        let shown = if shown.len() > 160 {
            format!("{}...", &shown[..160])
        } else {
            shown
        };
        println!(
            "{:5} median {:8.2} ms  min {:8.2} ms  ({} reps)  {}",
            w.name,
            times[times.len() / 2],
            times[0],
            reps,
            shown
        );
    }
}
