//! What a step costs on a 1 MB state when it hashes the state every step, at checkpoints, and at the end (leaf
//! `RoO1sH`): `cargo run --release -p wb-run --example hash_cost [steps]` (default 200 steps of 0.01 s: two seconds
//! of play, so two checkpoints). The Program holds a list of 131,072 f64 (1 MiB) and each step bumps a counter, so
//! a step is nearly all hash. Each row is one engine and one `HashEvery`: the median of five runs, in ms per step.
//! `--read` also reads the outputs and the `text` after each step, as `wb bench play` does for each row (a compiled
//! engine reads its whole state out for that: the cost of looking, not of stepping or hashing).
//! The compiled engine (`wasm`) needs a host with a compiler: `node scripts/interp-speed/step-time.mjs steps
//! --hash-every checkpoints` times it in the wasm runner.

use bench_check::{MemorySources, check};
use std::time::Instant;
use wb_run::{EngineKind, HashEvery, Run, RunOptions, Seconds};

const SOURCE: &str = r#"bench 1
pub builder Holder { }
record State { out n: int = 0, data: [f64] = [f64]() }
pub language Holder {
  fn clock(p: Holder) -> Clock { return .tick(seconds: 0.01) }
  fn init(p: Holder) -> State {
    var d = [f64]()
    for i in 0..<131072 { d.push(0.5) }
    return State(n: 0, data: d)
  }
  fn step(st: inout State, p: Holder, t: Time) { st.n += 1 }
  fn text(st: State, p: Holder) -> String { return "n {st.n}" }
}
pub let holder = Holder()
"#;

fn main() {
    let read = std::env::args().any(|a| a == "--read");
    let steps: i64 = std::env::args().skip(1).find_map(|a| a.parse().ok()).unwrap_or(200);
    let ck = check("main.bench", SOURCE, &MemorySources::new());
    assert!(ck.ok(), "the program checks");
    let until = Seconds::new(steps - 1, 100).expect("seconds");
    println!(
        "1 MiB state, {steps} steps of 0.01 s{}; median of 5 runs, ms per step (1 checkpoint a second)",
        if read {
            ", outputs and text read after each step"
        } else {
            ""
        }
    );
    for engine in [EngineKind::Tree, EngineKind::Ir, EngineKind::Lir] {
        for hash_every in [HashEvery::Step, HashEvery::Checkpoints, HashEvery::End] {
            let mut times = Vec::new();
            let mut used = engine;
            for _ in 0..5 {
                let options = RunOptions {
                    engine,
                    hash_every,
                    ..RunOptions::default()
                };
                let mut run = Run::start(&ck, "holder", options).expect("starts");
                used = run.engine().used;
                let start = Instant::now();
                if read {
                    while run.next_instant().is_some_and(|t| t <= until) {
                        run.step().expect("steps");
                        let _ = (run.outputs(), run.text());
                    }
                } else {
                    run.run_until(until).expect("runs");
                }
                times.push(start.elapsed().as_secs_f64() * 1e3 / steps as f64);
            }
            times.sort_by(f64::total_cmp);
            println!(
                "{:>5} (ran on {:>5}) {:>11}: {:8.3} ms/step",
                engine.as_str(),
                used.as_str(),
                hash_every.as_str(),
                times[2]
            );
        }
    }
}
