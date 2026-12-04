//! Reviewer probe (review-syntax46): diagnostic ranges and `loc` against an oracle that counts
//! UTF-16 units straight from the text, over sources full of emoji, CJK, combining marks and CRLF.

use bench_syntax::parse;
use wb_base::{OffsetMap, Rng};

fn oracle(src: &str, byte: usize) -> (usize, u32, u32) {
    assert!(
        src.is_char_boundary(byte),
        "byte {byte} is inside a character of {src:?}"
    );
    let before = &src[..byte];
    let u = before.encode_utf16().count();
    let line = before.matches('\n').count() as u32 + 1;
    let col = before.rsplit('\n').next().unwrap().encode_utf16().count() as u32;
    (u, line, col)
}

#[test]
fn diagnostics_map_like_the_oracle_on_wide_text() {
    let pieces = [
        "bench 1\n",
        "fn f() {\n",
        "}\n",
        "let a = ",
        "\"é😀{x}中文\"",
        "\"😀",
        "\"{😀}\"",
        "'😀'",
        "'e\u{301}'",
        "//😀\n",
        "///中\n",
        "/*😀*/",
        "😀",
        "中",
        "e\u{301}",
        "\r\n",
        "\\",
        "\"\\😀\"",
        "1_0",
        "0x",
        " + ",
        "(",
        ")",
        "{",
        "\n",
        "x",
        "\u{feff}",
        "\u{2028}",
    ];
    let mut rng = Rng::new(2024);
    for _ in 0..20_000 {
        let n = rng.int(1, 14);
        let src: String = (0..n).map(|_| *rng.pick(&pieces)).collect();
        let p = parse(&src);
        let map = OffsetMap::new(&src);
        for d in &p.diagnostics {
            let ([s16, e16], loc) = (
                map.range16(d.range).unwrap_or_else(|| panic!("{src:?}: {d:?}")),
                map.loc(d.range).unwrap(),
            );
            assert!(
                d.range.end <= src.len() && d.range.start <= d.range.end,
                "{src:?}: {d:?}"
            );
            let (us, ls, cs) = oracle(&src, d.range.start);
            let (ue, le, ce) = oracle(&src, d.range.end);
            assert_eq!([s16, e16], [us, ue], "{src:?}: {d:?}");
            assert_eq!(
                (loc.start.line, loc.start.column, loc.end.line, loc.end.column),
                (ls, cs, le, ce),
                "{src:?}: {d:?}"
            );
        }
    }
}
