//! Reviewer probe (review-syntax46): every node and part span of a tree built from wide-character
//! soup lies on character boundaries inside the source (the dump's `expect`s fire otherwise), and
//! no node span covers fewer bytes than its children (checked on the dump).

use crate::common;

use bench_syntax::parse;
use common::dump::dump;
use wb_base::Rng;

#[test]
fn node_spans_are_on_boundaries_for_wide_soup() {
    let pieces = [
        "bench 1\n",
        "fn f(a: int) -> int {\n",
        "}\n",
        "let a = ",
        "\"é😀{x}中文\"",
        "\"{a + \"😀{b}\"}\"",
        "'😀'",
        "//😀\n",
        "///中\n",
        "😀",
        "e\u{301}",
        "\r\n",
        "\\",
        "if x {\n",
        "} else {\n",
        "match x {\n",
        ".a(b) => ",
        "(a, b) => ",
        "Set<Set<int>>",
        "[int max 3]",
        " + ",
        "(",
        ")",
        "\n",
        "x",
        "1",
        "return ",
        "try ",
        "is .a",
        "for i in 0 ..< 3 {\n",
    ];
    common::big_stack(|| {
        let mut rng = Rng::new(31337);
        for _ in 0..20_000 {
            let n = rng.int(1, 16);
            let src: String = (0..n).map(|_| *rng.pick(&pieces)).collect();
            let p = parse(&src);
            let _ = dump(&src, &p);
        }
    });
}
