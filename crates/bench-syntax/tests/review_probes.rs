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

fn timed(name: &str, src: String, limit_ms: u128) {
    let t = Instant::now();
    let p = parse(&src);
    let ms = t.elapsed().as_millis();
    let map = OffsetMap::new(&src);
    for d in &p.diagnostics {
        assert!(map.range16(d.range).is_some());
    }
    assert!(ms < limit_ms, "{name}: {ms} ms for {} bytes", src.len());
}

#[test]
fn many_unclosed_parens_are_not_quadratic() {
    timed(
        "parens",
        format!("bench 1\nfn f() {{\n{}}}\n", "x = (\n".repeat(20_000)),
        2000,
    );
}

#[test]
fn many_unclosed_brackets_are_not_quadratic() {
    timed(
        "brackets",
        format!("bench 1\nfn f() {{\n{}}}\n", "x = [\n".repeat(20_000)),
        2000,
    );
}

#[test]
fn many_lambda_probes_are_not_quadratic() {
    timed(
        "lambda",
        format!("bench 1\nfn f() {{\n{}}}\n", "x = (a, b\n".repeat(20_000)),
        2000,
    );
}

#[test]
fn many_broken_statements_are_not_quadratic() {
    timed(
        "broken",
        format!("bench 1\nfn f() {{\n{}}}\n", "let = {\n".repeat(20_000)),
        2000,
    );
}

#[test]
fn many_dot_lines_are_not_quadratic() {
    timed(
        "dots",
        format!("bench 1\nfn f() {{\nmatch x {{\n{}}}\n}}\n", ".a(\n".repeat(20_000)),
        2000,
    );
}
