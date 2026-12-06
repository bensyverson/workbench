//! The parser never panics: the 4,000 seeded mutants the parity goldens use, plus random
//! character and byte soup. Every diagnostic it gives must also land on character boundaries
//! inside the source, since the offset map refuses anything else.

use crate::common;

use bench_syntax::parse;
use common::{goldens, mutate};
use wb_base::{OffsetMap, Rng};

fn check(src: &str) {
    let p = parse(src);
    let map = OffsetMap::new(src);
    for d in &p.diagnostics {
        assert!(
            d.range.start <= d.range.end && map.range16(d.range).is_some(),
            "{:?}: {d:?}",
            src
        );
    }
    let tree = p.file.span;
    assert!(tree.start <= tree.end && tree.end <= src.len(), "{src:?}");
}

#[test]
fn no_mutant_panics() {
    let (corpus, strings, golden) = (goldens::corpus(), goldens::test_strings(), goldens::mutants());
    let pool = goldens::pool(&corpus, &strings);
    let mutants = mutate::mutants(&pool, golden.seed, golden.count);
    assert_eq!(mutants.len(), 4000);
    for m in &mutants {
        check(m);
    }
}

/// Source-shaped soup: tokens the lexer knows, glued at random, so the parser's recovery gets exercised
/// and not only the lexer's refusals.
#[test]
fn no_soup_panics() {
    let pieces = [
        "bench 1",
        "fn",
        "pub",
        "record",
        "enum",
        "union",
        "type",
        "let",
        "var",
        "use",
        "if",
        "else",
        "match",
        "for",
        "in",
        "while",
        "return",
        "try",
        "fail",
        "fails",
        "is",
        "none",
        "true",
        "x",
        "y",
        "_",
        "1",
        "2.5",
        "0x",
        "1e",
        "'a'",
        "'",
        "\"s{x:,.2}\"",
        "\"",
        "\"{",
        "{",
        "}",
        "(",
        ")",
        "[",
        "]",
        "<",
        ">",
        ">>",
        "=>",
        "->",
        "..<",
        "..",
        "...",
        ".",
        "?.",
        "??",
        "?",
        ",",
        ":",
        ";",
        "=",
        "+=",
        "&",
        "!",
        "~",
        "**",
        "-",
        "\n",
        "\n\n",
        "///d\n",
        "//c\n",
        "/*",
        " ",
        "\t",
        "\r\n",
        "é",
        "😀",
        "\\",
        "\u{0}",
    ];
    let mut rng = Rng::new(7);
    for _ in 0..1500 {
        let n = rng.int(0, 60);
        let src: String = (0..n)
            .map(|_| *rng.pick(&pieces))
            .collect::<Vec<_>>()
            .join(if rng.chance(0.5) { " " } else { "" });
        check(&src);
    }
}

#[test]
fn no_character_or_byte_soup_panics() {
    let mut rng = Rng::new(99);
    for _ in 0..1000 {
        let n = rng.int(0, 80);
        let src: String = (0..n)
            .map(|_| match rng.int(0, 3) {
                0 => char::from_u32(rng.int(0, 127) as u32).unwrap(),
                1 => char::from_u32(rng.int(0x80, 0x7ff) as u32).unwrap(),
                2 => char::from_u32(rng.int(0x800, 0xd7ff) as u32).unwrap(),
                _ => char::from_u32(rng.int(0x10000, 0x10ffff) as u32).unwrap(),
            })
            .collect();
        check(&src);
    }
    for _ in 0..1000 {
        let bytes: Vec<u8> = (0..rng.int(0, 120)).map(|_| rng.int(0, 255) as u8).collect();
        check(&String::from_utf8_lossy(&bytes));
    }
}
