//! The share of a run's memory that checkpoints hold (leaf `kYkKWX`): a `.tick(seconds: 1)` Program
//! with a 16,000,000-byte `Bytes` in its state, one byte changed each step, run for 30 s of play.
//! `cargo run --release -p wb-run --example checkpoint_memory [on|off] [seconds]`, under
//! `/usr/bin/time -l` to read max RSS: `on` (the default) checkpoints every second, `off` sets the
//! interval past any play, so the run keeps just the start's checkpoint and the one the first
//! instant takes. The two rows differ by what the checkpoints hold.

use bench_check::{MemorySources, check};
use wb_run::{Run, RunOptions, Seconds};

const SOURCE: &str = r#"bench 1
pub builder Holder { }
record State { out n: int = 0, data: Bytes = Bytes(count: 0) }
pub language Holder {
  fn clock(p: Holder) -> Clock { return .tick(seconds: 1) }
  fn init(p: Holder) -> State {
    return State(n: 0, data: Bytes(List(16000000, (i) => u8(i % 251))))
  }
  fn step(st: inout State, p: Holder, t: Time) {
    st.n += 1
    st.data[0] = u8(st.n % 251)
  }
  fn text(st: State, p: Holder) -> String { return "n {st.n}" }
}
pub let holder = Holder()
"#;

fn main() {
    let off = std::env::args().any(|a| a == "off");
    let seconds: i64 = std::env::args().skip(1).find_map(|a| a.parse().ok()).unwrap_or(30);
    let ck = check("main.bench", SOURCE, &MemorySources::new());
    assert!(ck.ok(), "the program checks: {:?}", ck.diagnostics);
    let options = RunOptions {
        // the list and its Bytes each charge 16 M cells and steps, and every step's write copies
        // the Bytes
        budget: bench_eval::Budget {
            steps: 200_000_000,
            cells: 200_000_000,
            ..Default::default()
        },
        checkpoint_every: if off {
            Seconds::new(1_000_000, 1).expect("seconds")
        } else {
            Seconds::new(1, 1).expect("seconds")
        },
        ..RunOptions::default()
    };
    let mut run = Run::start(&ck, "holder", options).expect("starts");
    let until = Seconds::new(seconds - 1, 1).expect("seconds");
    run.run_until(until).expect("runs");
    println!("checkpoints kept: {}", run.checkpoints().len());
    println!(
        "16,000,000-byte state, {seconds} s of play, checkpoints {}",
        if off { "off" } else { "every second" }
    );
}
