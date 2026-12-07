//! `startsWith`, `replace`, `units` and `show` of an integer, lowered natively (no bridge call),
//! each held to bench-eval: value, trap, counts, and each budget cut one short, no block live. The
//! strings have multi-byte code points, so the byte and code point counts differ.

use crate::lir_common;
use crate::run_common;

use bench_lir::lower::LirEngine;
use bench_rt::{Budget, Engine};
use lir_common::*;
use run_common::*;

const B: Budget = Budget {
    steps: 400_000,
    depth: 60,
    cells: 400_000,
};

fn same(src: &str) -> String {
    same_program(src, B)
}

fn same_every_pass(src: &str) {
    if let Err(f) = parity_passes(src, B, &bench_lir::pass::default_pipeline()) {
        panic!("{src}: after {}: {}", f.pass, f.detail);
    }
}

#[test]
fn starts_with_agrees_on_prefixes_edges_and_multibyte_text() {
    for (s, p) in [
        ("hello", "he"),
        ("hello", "hello"),
        ("hello", "hello!"),
        ("hello", ""),
        ("", ""),
        ("", "a"),
        ("hello", "lo"),
        ("héllo", "hé"),
        ("héllo", "h\u{e9}x"),
        ("日本語", "日本"),
        ("日本語", "日語"),
        ("a😀b", "a😀"),
        ("a😀b", "a\u{1F601}"),
    ] {
        same(&format!("fn main() -> bool {{ return \"{s}\".startsWith(\"{p}\") }}"));
    }
    same(
        "fn f(s: String, p: String) -> bool { return s.startsWith(p) }\nfn main() -> [bool] { return [f(\"abc\", \"ab\"), f(\"ab\", \"abc\"), f(\"\", \"\"), f(\"abc\" + \"d\", \"abcd\")] }",
    );
}

#[test]
fn replace_agrees_on_matches_overlaps_empties_and_multibyte_text() {
    for (s, old, new) in [
        ("a-b-c", "-", "+"),
        ("a-b-c", "-", ""),
        ("a-b-c", "-", "--"),
        ("aaaa", "aa", "b"),
        ("aaaaa", "aa", "b"),
        ("aaa", "aaaa", "b"),
        ("abc", "", "x"),
        ("", "", "x"),
        ("", "a", "x"),
        ("abc", "d", "x"),
        ("abc", "abc", "xyz"),
        ("héllo wörld", "ö", "oo"),
        ("héllo wörld", "l", "日本"),
        ("日本語日本", "日本", "x"),
        ("a😀b😀", "😀", "\u{e9}"),
        ("abab", "ab", "ab"),
    ] {
        same(&format!(
            "fn main() -> String {{ return \"{s}\".replace(\"{old}\", \"{new}\") }}"
        ));
    }
    same(
        "fn main() -> int { var n = 0\nvar s = \"x.y.z\"\nfor _i in 0..<5 { s = s.replace(\".\", \"..\")\nn += s.chars.count }\nreturn n }",
    );
}

#[test]
fn replace_charges_the_code_points_it_makes_and_traps_cells_at_the_call() {
    let src = "fn main() -> int { let s = \"a-b-c-d\"\nreturn s.replace(\"-\", \"日本\").chars.count }";
    let ok = same(src);
    assert!(ok.contains("cells"), "{ok}");
    for cells in [0, 1, 5, 8, 12, 20] {
        let tight = Budget { cells, ..B };
        let full = format!("bench 1\n{src}\n");
        let c = bench_check::check_source(&full);
        let p = lowered(&c, "main").expect("lowers");
        let t = tree(&c, "main", Vec::new(), tight);
        let r = lir_run(&c, &p, "main", Vec::new(), tight).expect("compiled");
        assert!(agree_n(&t, &r), "cells {cells}: {} vs {}", account_n(&t), account_n(&r));
    }
}

#[test]
fn units_agree_on_ascii_two_three_and_four_byte_points() {
    for s in [
        "",
        "a",
        "hello",
        "héllo",
        "日本語",
        "a😀b",
        "😀😀",
        "\u{7f}\u{80}\u{7ff}\u{800}\u{ffff}\u{10000}\u{10ffff}",
    ] {
        same(&format!("fn main() -> [u16] {{ return \"{s}\".units }}"));
        same(&format!("fn main() -> int {{ return \"{s}\".units.count }}"));
    }
    same(
        "fn main() -> String { let s = \"a😀é日\"\nlet us = s.units\nreturn String(units: us.slice(1, 3)) ?? \"lone\" }",
    );
    same("fn main() -> int { var n = 0\nlet s = \"x😀y\"\nfor u in s.units { n += int(u) }\nreturn n }");
}

#[test]
fn units_charge_the_unit_count_and_trap_cells_at_the_call() {
    let src = "fn main() -> int { return \"a😀bc\".units.count }";
    let ok = same(src);
    assert!(ok.contains("cells"), "{ok}");
    for cells in 0..7 {
        let tight = Budget { cells, ..B };
        let full = format!("bench 1\n{src}\n");
        let c = bench_check::check_source(&full);
        let p = lowered(&c, "main").expect("lowers");
        let t = tree(&c, "main", Vec::new(), tight);
        let r = lir_run(&c, &p, "main", Vec::new(), tight).expect("compiled");
        assert!(agree_n(&t, &r), "cells {cells}: {} vs {}", account_n(&t), account_n(&r));
    }
}

#[test]
fn show_of_an_integer_agrees_for_every_width_and_sign() {
    for e in [
        "0",
        "7",
        "10",
        "99",
        "100",
        "12345",
        "999999999",
        "1000000000",
        "2147483647",
        "-1",
        "-10",
        "-2147483647",
        "0 - 2147483647 - 1",
    ] {
        same(&format!("fn main() -> String {{ let x: int = {e}\nreturn \"{{x}}\" }}"));
    }
    same(
        "fn main() -> [String] { let a: u8 = 255\nlet b: u16 = 65535\nlet c: i16 = -32768\nlet d: u32 = 4294967295\nlet e: u32 = 3000000000\nreturn [\"{a}\", \"{b}\", \"{c}\", \"{d}\", \"{e}\"] }",
    );
    same("fn main() -> String { var s = \"\"\nfor i in 0..<30 { let v = i * 37 - 500\ns += \"{v},\" }\nreturn s }");
}

#[test]
fn the_new_lowerings_hold_through_every_pass() {
    same_every_pass(
        "fn main() -> int { let s = \"héllo wörld\"\nlet r = s.replace(\"l\", \"LL\")\nvar n = r.chars.count + r.units.count\nif r.startsWith(\"hé\") { n += 1000 }\nreturn n + \"{n}\".chars.count }",
    );
    same_every_pass("fn main() -> [u16] { return \"a😀\".replace(\"a\", \"日\").units }");
}

#[test]
fn none_of_the_four_is_bridged() {
    let src = "fn main() -> int { let s = \"a-b😀\"\nlet n: int = 42\nreturn s.replace(\"-\", \"+\").units.count + (s.startsWith(\"a\") ? 1 : 0) + \"{n}\".chars.count }";
    let src = src.replace(
        "(s.startsWith(\"a\") ? 1 : 0)",
        "(if s.startsWith(\"a\") { 1 } else { 0 })",
    );
    let c = checked(&src);
    let p = lowered(&c, "main").expect("lowers to the IR");
    let mut e = LirEngine::new(&p, &["main"]).expect("compiles").with_checked(&c);
    let run = e.execute("main", Vec::new(), B);
    assert!(run.result.is_ok(), "{:?}", run.result);
    let calls = e.bridge_calls();
    for name in ["replace", "units", "startsWith", "show"] {
        assert!(calls.iter().all(|(n, _)| n != name), "{name}: {calls:?}");
        assert!(e.lir().prims.iter().all(|p| p.name != name), "{name}");
    }
}

#[test]
fn a_char_or_a_string_shown_agrees_and_is_not_bridged() {
    for s in [
        "a",
        "é",
        "日",
        "😀",
        "\u{7f}",
        "\u{80}",
        "\u{7ff}",
        "\u{800}",
        "\u{ffff}",
        "\u{10000}",
        "\u{10ffff}",
    ] {
        same(&format!(
            "fn main() -> String {{ let c: Char = \"{s}\".chars[0]\nreturn \"<{{c}}>\" }}"
        ));
    }
    same("fn main() -> String { let s = \"a\" + \"é\"\nreturn \"[{s}]\" }");
    same("fn main() -> String { let s = \"ab\"\nreturn \"{s}\" }");
    let c = checked("fn main() -> String { let c: Char = \"é\".chars[0]\nlet s = \"x\" + \"y\"\nreturn \"{c}{s}\" }");
    let p = lowered(&c, "main").expect("lowers to the IR");
    let mut e = LirEngine::new(&p, &["main"]).expect("compiles").with_checked(&c);
    let run = e.execute("main", Vec::new(), B);
    assert!(run.result.is_ok(), "{:?}", run.result);
    let calls = e.bridge_calls();
    assert!(calls.iter().all(|(n, _)| n != "show"), "{calls:?}");
}

#[test]
fn a_float_shown_is_still_bridged_and_still_agrees() {
    same("fn main() -> String { let x = 1.5\nreturn \"{x}\" }");
}

/// A seeded sweep over short strings of one-, two-, three- and four-byte points, where matches
/// overlap and sit at every offset.
#[test]
fn a_seeded_sweep_of_small_multibyte_strings_agrees() {
    const PARTS: [&str; 5] = ["a", "b", "é", "日", "😀"];
    let mut x: u32 = 0x9e37_79b9;
    let mut next = move |n: u32| {
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        x % n
    };
    let mut text = |max: u32| (0..next(max + 1)).map(|_| PARTS[next(5) as usize]).collect::<String>();
    for _ in 0..120 {
        let (s, old, new) = (text(8), text(3), text(3));
        same(&format!(
            "fn main() -> (String, bool, [u16]) {{ let s = \"{s}\"\nlet r = s.replace(\"{old}\", \"{new}\")\nreturn (r, s.startsWith(\"{old}\"), r.units) }}"
        ));
    }
}
