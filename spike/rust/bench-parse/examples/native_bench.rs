// Native timing for the same parse: `cargo run --release --example native_bench -- <file> [iters]`.
// Reports parse alone and parse plus JSON serialization, median of `iters` runs.

use bench_parse::{parse_json, parse_only_count};
use std::time::Instant;

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let text = std::fs::read_to_string(&args[1]).unwrap();
    let iters: usize = args.get(2).map_or(200, |s| s.parse().unwrap());
    let src: Vec<u16> = text.encode_utf16().collect();

    let t = Instant::now();
    let n = parse_only_count(&src, 1);
    let cold = t.elapsed().as_secs_f64() * 1e3;
    let mut parse = Vec::new();
    let mut full = Vec::new();
    let mut sink = n as usize;
    for _ in 0..iters {
        let t = Instant::now();
        sink += parse_only_count(&src, 1) as usize;
        parse.push(t.elapsed().as_secs_f64() * 1e3);
        let t = Instant::now();
        sink += parse_json(&src).len();
        full.push(t.elapsed().as_secs_f64() * 1e3);
    }
    println!(
        "{} bytes: first call {:.3} ms; parse only median {:.3} ms; parse+JSON median {:.3} ms (sink {})",
        text.len(),
        cold,
        median(parse),
        median(full),
        sink
    );
}
