//! Native timings: apply-edit + reparse + spans + frame, on the two files.
//! Run: cargo run --release --example bench --manifest-path spike/editor/core/Cargo.toml -- <optics.bench> <large.bench>

use editor_core::Core;
use editor_core::model::Policy;
use std::time::Instant;

fn u16s(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    for path in &args[1..] {
        let src = std::fs::read_to_string(path).unwrap();
        let units = u16s(&src);
        for (label, win) in [("whole frame", (0, 0)), ("window of 80 lines", (4000, 4080))] {
            let mut c = Core::new();
            c.win = win;
            let t = Instant::now();
            c.set_text(&units, 0.0);
            let load = t.elapsed().as_secs_f64() * 1e3;
            let lines = src.matches('\n').count();
            println!(
                "{path}: {} bytes, {lines} lines; load {load:.2} ms; {label}; {} spans, {} diags; frame {} bytes",
                src.len(),
                c.model.spans.len(),
                c.model.diags.len(),
                c.out.len()
            );
            {
                let t = Instant::now();
                for _ in 0..50 {
                    std::hint::black_box(bench_syntax::parse(&src));
                }
                let parse = t.elapsed().as_secs_f64() * 1e3 / 50.0;
                let t = Instant::now();
                for _ in 0..50 {
                    std::hint::black_box(bench_syntax::lexer::lex(&src, 0, src.len()));
                }
                let lexed = t.elapsed().as_secs_f64() * 1e3 / 50.0;
                let t = Instant::now();
                for _ in 0..50 {
                    std::hint::black_box(wb_base::OffsetMap::new(&src));
                }
                let map = t.elapsed().as_secs_f64() * 1e3 / 50.0;
                println!("  parts: parse() {parse:.3} ms (includes one lex), lex() alone {lexed:.3} ms, OffsetMap::new {map:.3} ms");
            }
            for (name, at) in [("insert at middle", units.len() / 2), ("insert at end", units.len())] {
                // Land on a character boundary and not inside an astral pair.
                let mut times = Vec::new();
                let mut now = 1000.0;
                let mut off = at;
                for i in 0..200 {
                    now += 400.0; // each keystroke its own history group, as a pause would make it
                    let t = Instant::now();
                    c.edit(off, off, &u16s("x"), now);
                    times.push(t.elapsed().as_secs_f64() * 1e3);
                    off += 1;
                    let _ = i;
                }
                times.sort_by(|a, b| a.partial_cmp(b).unwrap());
                println!(
                    "  {name}: median {:.3} ms, p95 {:.3} ms",
                    times[times.len() / 2],
                    times[times.len() * 95 / 100]
                );
            }
            // Policy variants on the middle insert.
            for (pname, p) in [("Debounce (big docs)", Policy::Debounce)] {
                c.model.policy = p;
                let mut times = Vec::new();
                let mut now = 1e6;
                let mut off = units.len() / 2;
                for _ in 0..200 {
                    now += 30.0; // fast typing: 30 ms apart
                    let t = Instant::now();
                    c.edit(off, off, &u16s("y"), now);
                    times.push(t.elapsed().as_secs_f64() * 1e3);
                    off += 1;
                }
                println!("  fast typing, {pname}: median {:.3} ms, p95 {:.3} ms", median(&mut times), {
                    times.sort_by(|a, b| a.partial_cmp(b).unwrap());
                    times[times.len() * 95 / 100]
                });
                c.model.policy = Policy::Always;
            }
            // A 1 MB paste at the middle: the large file's text repeated to 1 MB (or the file itself).
            let mut paste = String::new();
            while paste.len() < 1_000_000 {
                paste.push_str(&src);
            }
            let pu = u16s(&paste);
            let t = Instant::now();
            c.edit(units.len() / 2, units.len() / 2, &pu, 1e7);
            println!("  1 MB paste at the middle ({} bytes): {:.2} ms", paste.len(), t.elapsed().as_secs_f64() * 1e3);
        }
    }
}
