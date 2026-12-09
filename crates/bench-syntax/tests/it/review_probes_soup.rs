//! Reviewer probe (review-syntax46): a deeper no-panic soup than tests/it/fuzz.rs, built from
//! pieces that open nested constructs so recovery paths run deep, on a 1 MiB stack, with a time
//! bound per input.

use bench_syntax::parse;
use std::time::Instant;
use wb_base::{OffsetMap, Rng};

#[test]
fn timed_deep_soup_neither_panics_nor_stalls() {
    let pieces = [
        "bench 1\n",
        "fn f<T>(a: [T max 3], b: (int) -> bool fails) -> Set<Set<T>>? {\n",
        "}\n",
        "let a = ",
        "var ",
        "\"é{x:,.2}{\"",
        "\"{a + \"{b}\"}\"",
        "'x'",
        "'",
        "//c\n",
        "///d\n",
        "/*",
        "*/",
        "😀",
        "\r\n",
        "\\",
        "if x {\n",
        "} else if y {\n",
        "} else {\n",
        "match x {\n",
        ".a(b) => ",
        ".b, .c => {\n",
        "(a, b) => ",
        "(a) -> int => ",
        "[T]()",
        "Set<int>()",
        "[int max 3]",
        "[a: b]",
        " + ",
        " ?? ",
        " < ",
        " ** ",
        "..<",
        "...",
        "..",
        "(",
        ")",
        "[",
        "]",
        "{",
        "}",
        "\n",
        "x",
        "1",
        "0x",
        "1e",
        "return ",
        "try ",
        "is .a",
        "is ",
        "for i in 0 ..< 3 {\n",
        "while ",
        "use \"a.bench\" { a as b }\n",
        "record R { a: int = 1, b: [int] }\n",
        "enum E { a, b }\n",
        "union U { a(x: int), b }\n",
        "type T = ",
        "pub ",
        "inout ",
        "&",
        "=>",
        "->",
        "?.",
        "?",
        "??",
        ".",
        ",",
        ":",
        ";",
        "=",
        "+=",
        "-",
        "!",
        "~",
        "fail(",
        "none",
        "core",
        "_",
    ];
    std::thread::Builder::new()
        .stack_size(1 << 20)
        .spawn(move || {
            let mut rng = Rng::new(555);
            let mut slowest = (0u128, String::new());
            for _ in 0..60_000 {
                let n = rng.int(1, 80);
                let src: String = (0..n)
                    .map(|_| *rng.pick(&pieces))
                    .collect::<Vec<_>>()
                    .join(if rng.chance(0.5) { " " } else { "" });
                let t = Instant::now();
                let p = parse(&src);
                let us = t.elapsed().as_micros();
                if us > slowest.0 {
                    slowest = (us, src.clone());
                }
                let map = OffsetMap::new(&src);
                for d in &p.diagnostics {
                    assert!(map.range16(d.range).is_some(), "{src:?}: {d:?}");
                }
            }
            // One timing can include a preemption on a loaded machine: a stall is slow every time.
            let best = (0..5)
                .map(|_| {
                    let t = Instant::now();
                    parse(&slowest.1);
                    t.elapsed().as_micros()
                })
                .min()
                .unwrap_or(slowest.0);
            assert!(
                best < 50_000,
                "slowest input took {} us at best of five: {:?}",
                best,
                slowest.1
            );
        })
        .expect("spawn")
        .join()
        .expect("panicked or overflowed");
}
