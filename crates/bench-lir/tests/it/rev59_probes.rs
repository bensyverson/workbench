//! rev59's probes of the native string primitives: owned operands under every cell cut, empty
//! patterns, aliasing, and long multi-byte text.

use crate::lir_common;
use crate::run_common::*;

use bench_rt::Budget;
use lir_common::*;

const B: Budget = Budget {
    steps: 400_000,
    depth: 60,
    cells: 400_000,
};

/// `src` held to bench-eval with every cell budget from 0 to the cells it uses, and every step budget
/// likewise.
fn every_cut(src: &str) {
    let full = format!("bench 1\n{src}\n");
    let c = bench_check::check_source(&full);
    assert!(c.ok(), "{src}: {:?}", c.diagnostics);
    let p = lowered(&c, "main").unwrap_or_else(|e| panic!("{src}: {e}"));
    let t = tree(&c, "main", Vec::new(), B);
    let n = t.counts;
    for cells in 0..=n.cells.min(300) {
        let b = Budget { cells, ..B };
        let (t, r) = (
            tree(&c, "main", Vec::new(), b),
            lir_run(&c, &p, "main", Vec::new(), b).expect("compiled"),
        );
        assert!(
            agree_n(&t, &r),
            "{src} cells {cells}\n tree {}\n lir {}",
            account_n(&t),
            account_n(&r)
        );
    }
    for steps in 0..=n.steps.min(300) {
        let b = Budget { steps, ..B };
        let (t, r) = (
            tree(&c, "main", Vec::new(), b),
            lir_run(&c, &p, "main", Vec::new(), b).expect("compiled"),
        );
        assert!(
            agree_n(&t, &r),
            "{src} steps {steps}\n tree {}\n lir {}",
            account_n(&t),
            account_n(&r)
        );
    }
}

#[test]
fn owned_operands_under_every_cut() {
    for src in [
        "fn main() -> String { let a = \"x\" + \"-y-z\"\nlet o = \"-\" + \"\"\nlet n = \"日\" + \"本\"\nreturn a.replace(o, n) }",
        "fn main() -> String { let a = \"x\" + \"-y-z\"\nreturn a.replace(\"-\" + \"\", \"é\" + \"é\").replace(\"é\" + \"\", \"😀\" + \"\") }",
        "fn main() -> String { let a = \"ab\" + \"cd\"\nreturn a.replace(\"\" + \"\", \"q\" + \"r\") }",
        "fn main() -> int { let a = \"a😀\" + \"é日\"\nreturn a.units.count + int(a.units[1]) }",
        "fn main() -> bool { let a = \"a😀\" + \"é日\"\nreturn a.startsWith(\"a😀\" + \"\") && !a.startsWith(a + \"x\") }",
        "fn main() -> String { let x: int = 12 - 500\nlet y: u32 = 4000000000\nreturn \"{x}/{y}/\" + \"{x}\" }",
    ] {
        every_cut(src);
    }
}

#[test]
fn replace_of_empty_pattern_charges_like_the_tree() {
    for src in [
        "fn main() -> String { return \"abcdef\".replace(\"\", \"x\") }",
        "fn main() -> String { let s = \"abc\" + \"def\"\nreturn s.replace(\"\", \"xyz\") }",
        "fn main() -> int { var n = 0\nfor _i in 0..<5 { n += \"héllo\".replace(\"\", \"x\").chars.count }\nreturn n }",
    ] {
        every_cut(src);
    }
}

#[test]
fn replace_with_aliased_and_self_operands() {
    for src in [
        "fn main() -> String { let s = \"aaa\"\nreturn s.replace(s, s) }",
        "fn main() -> String { let s = \"aaa\" + \"\"\nreturn s.replace(s, s + s) }",
        "fn main() -> String { let s = \"ab\" + \"ab\"\nreturn s.replace(\"ab\", s) }",
        "fn main() -> String { var s = \"ab\"\ns = s.replace(\"a\", s)\nreturn s }",
    ] {
        every_cut(src);
    }
}

#[test]
fn long_multibyte_text_agrees() {
    same_program(
        "fn main() -> int { var s = \"é日😀a\"\nfor _i in 0..<6 { s = s + s }\nlet r = s.replace(\"日😀\", \"x\")\nreturn r.chars.count + r.units.count + s.units.count + (if r.startsWith(\"éx\") { 1 } else { 0 }) }",
        B,
    );
}

/// `units` reads three bytes past the last code point of a string: a string that fills its chunk
/// exactly must not make that read leave the region.
#[test]
fn units_of_a_string_that_fills_its_size_class_stays_in_the_region() {
    let big = Budget {
        cells: 4_000_000,
        steps: 4_000_000,
        ..B
    };
    for len in [65_524, 65_523, 131_060, 4, 20, 52, 116] {
        same_program(
            &format!("fn main() -> int {{ let s = \"a\".repeat({len})\nreturn s.units.count }}"),
            big,
        );
        same_program(
            &format!(
                "fn main() -> int {{ let s = \"é\".repeat({})\nreturn s.units.count }}",
                len / 2
            ),
            big,
        );
    }
}

/// The same, with the string's block the last of the region: a freed block of the units list's
/// class is reused, so no later chunk follows the string.
#[test]
fn units_of_the_last_block_of_the_region() {
    let big = Budget {
        cells: 4_000_000,
        steps: 4_000_000,
        ..B
    };
    same_program(
        "fn burn() -> int { let t = \"b\".repeat(131060)\nreturn t.chars.count }\nfn main() -> int { let k = burn()\nlet s = \"a\".repeat(65524)\nreturn s.units.count + k }",
        big,
    );
}

#[test]
fn shows_in_interpolation_with_other_parts() {
    same_program(
        "fn main() -> String { let c: Char = \"😀\".chars[0]\nlet i: i16 = -32768\nlet u: u8 = 0\nlet z: int = 0\nreturn \"{c}{i}{u}{z}{c}\" }",
        B,
    );
}
