//! Per-frame cost of a keystroke on a long file with many findings (review probe). Run it with
//! `cargo test -p wb-core --release --test it frame_cost -- --ignored --nocapture`; it prints the
//! mean microseconds of a keystroke frame and asserts nothing.

use wb_core::Session;

#[test]
#[ignore = "prerelease"]
fn frame_cost_of_a_keystroke_on_a_long_file_with_many_findings() {
    let text: String = (0..2000).map(|i| format!("let = {i} 5 5\n")).collect();
    let mut s = Session::new().with_remote_runs();
    s.init();
    let first = s.load("big.bench", &text.encode_utf16().collect::<Vec<_>>(), 0.0);
    println!("findings in the first frame: {}", first.diags.len());
    let at = text.lines().take(1000).map(|l| l.len() + 1).sum::<usize>();
    let mut now = 1000.0;
    for _ in 0..20 {
        now += 10.0;
        s.edit(at, at, &[b'x' as u16], now).unwrap();
    }
    let n = 300;
    let t0 = std::time::Instant::now();
    for _ in 0..n {
        now += 10.0;
        s.edit(at, at, &[b'x' as u16], now).unwrap();
    }
    let us = t0.elapsed().as_secs_f64() * 1e6 / n as f64;
    println!("keystroke frame: {us:.0} us mean over {n}");
}
