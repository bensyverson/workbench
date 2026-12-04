// Native timing: native <job.bin> [runs] [out.bin] [hypot-mode]. Prints cold and median-warm milliseconds for one batch.
use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let bytes = std::fs::read(&args[1]).expect("job file");
    let job: Vec<f64> = bytes.chunks_exact(8).map(|c| f64::from_le_bytes(c.try_into().unwrap())).collect();
    let runs: usize = args.get(2).map_or(21, |s| s.parse().unwrap());
    if let Some(m) = args.get(4) {
        optics::set_hypot_mode(m.parse().unwrap());
    }
    let nrays = job[3] as usize;
    let mut out = vec![0.0f64; nrays * optics::OUT_WORDS];
    let mut times = Vec::new();
    for _ in 0..runs {
        let t = Instant::now();
        optics::batch(&job, &mut out);
        times.push(t.elapsed().as_secs_f64() * 1000.0);
    }
    let cold = times[0];
    times.sort_by(|a, b| a.partial_cmp(b).unwrap());
    println!("native rays={} cold_ms={:.3} warm_median_ms={:.3} warm_min_ms={:.3}", nrays, cold, times[times.len() / 2], times[0]);
    if let Some(p) = args.get(3) {
        let b: Vec<u8> = out.iter().flat_map(|v| v.to_le_bytes()).collect();
        std::fs::write(p, b).unwrap();
    }
}
