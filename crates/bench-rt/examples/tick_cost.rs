use bench_rt::{Budget, Meter};
use std::hint::black_box;
use std::time::Instant;

fn main() {
    let mut best = f64::MAX;
    for _ in 0..7 {
        let t = Instant::now();
        let mut m = Meter::new(Budget {
            steps: u64::MAX,
            ..Budget::default()
        });
        for _ in 0..500_000_000u64 {
            black_box(&mut m).tick().unwrap();
        }
        best = best.min(t.elapsed().as_secs_f64());
    }
    println!("best of 7: {:.3} ns/tick", best / 500_000_000.0 * 1e9);
}
