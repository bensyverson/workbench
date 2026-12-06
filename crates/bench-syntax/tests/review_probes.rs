//! Reviewer probes (review-syntax46): shapes the author's stack and timing tests do not reach.

use bench_syntax::parse;
use std::time::Instant;
use wb_base::OffsetMap;

fn on_one_mib(shapes: Vec<String>) {
    std::thread::Builder::new()
        .stack_size(1 << 20)
        .spawn(move || {
            for s in &shapes {
                let p = parse(s);
                assert!(!p.ok() || s.len() < 100, "{:?}", &s[..s.len().min(40)]);
            }
        })
        .expect("spawn")
        .join()
        .expect("parse overflowed 1 MiB or panicked");
}

#[test]
fn else_if_statement_chain_fits_one_mib() {
    let n = 20_000;
    let s = format!("bench 1\nfn f() {{\nif a {{\n}}{}\n}}\n", " else if a {\n}".repeat(n));
    on_one_mib(vec![s]);
}

#[test]
fn else_if_expression_chain_fits_one_mib() {
    let n = 20_000;
    let s = format!(
        "bench 1\nlet X: int = if a {{ 1 }}{} else {{ 2 }}\n",
        " else if a { 1 }".repeat(n)
    );
    on_one_mib(vec![s]);
}

#[test]
fn a_hundred_else_ifs_still_parse_and_the_cap_names_a_longer_chain() {
    let chain = |n: usize| format!("bench 1\nfn f() {{\nif a {{\n}}{}\n}}\n", " else if a {\n}".repeat(n));
    assert!(parse(&chain(100)).ok());
    assert!(parse(&chain(400)).diagnostics.iter().any(|d| d.code == "E021"));
    let expr = |n: usize| {
        format!(
            "bench 1\nlet X: int = if a {{ 1 }}{} else {{ 2 }}\n",
            " else if a { 1 }".repeat(n)
        )
    };
    assert!(parse(&expr(100)).ok());
    assert!(parse(&expr(400)).diagnostics.iter().any(|d| d.code == "E021"));
}

/// The best of three parses, in microseconds.
fn best_us(src: &str) -> u128 {
    (0..3)
        .map(|_| {
            let t = Instant::now();
            let p = parse(src);
            let us = t.elapsed().as_micros();
            let map = OffsetMap::new(src);
            for d in &p.diagnostics {
                assert!(map.range16(d.range).is_some());
            }
            us
        })
        .min()
        .unwrap_or(0)
}

/// Not quadratic: four times the lines take under eight times as long (quadratic is sixteen).
/// A ratio, not a wall-clock limit, so a loaded machine slows both sides alike; the floor keeps
/// sub-millisecond timer noise from deciding it.
fn timed(name: &str, src: impl Fn(usize) -> String) {
    let (small, large) = (best_us(&src(5_000)), best_us(&src(20_000)));
    assert!(
        large < 8 * small.max(1_000),
        "{name}: {large} us for 20,000 lines against {small} us for 5,000"
    );
}

#[test]
#[ignore = "red probe for qdlxbx"]
fn red_probe_many_unclosed_parens_are_not_quadratic() {
    timed("parens", |n| format!("bench 1\nfn f() {{\n{}}}\n", "x = (\n".repeat(n)));
}

#[test]
#[ignore = "red probe for qdlxbx"]
fn red_probe_many_unclosed_brackets_are_not_quadratic() {
    timed("brackets", |n| {
        format!("bench 1\nfn f() {{\n{}}}\n", "x = [\n".repeat(n))
    });
}

#[test]
#[ignore = "red probe for qdlxbx"]
fn red_probe_many_lambda_probes_are_not_quadratic() {
    timed("lambda", |n| {
        format!("bench 1\nfn f() {{\n{}}}\n", "x = (a, b\n".repeat(n))
    });
}

#[test]
fn many_broken_statements_are_not_quadratic() {
    timed("broken", |n| {
        format!("bench 1\nfn f() {{\n{}}}\n", "let = {\n".repeat(n))
    });
}

#[test]
fn many_dot_lines_are_not_quadratic() {
    timed("dots", |n| {
        format!("bench 1\nfn f() {{\nmatch x {{\n{}}}\n}}\n", ".a(\n".repeat(n))
    });
}
