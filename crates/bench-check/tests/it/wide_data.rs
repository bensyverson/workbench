//! A data file's 64-bit integers (`[num.wide]`): the check reads them as the run does, a string of
//! digits in range, or a whole number of at most 53 bits (review 86).

use crate::common;

use bench_check::*;
use common::*;

fn data(ty: &str, json: &str) -> bool {
    let src = format!("bench 1\nfile n: [{ty}] = \"data/n.json\"\nfn main() -> int {{ return n.count }}\n");
    let m = MemorySources::new().with_data_file("data/n.json", json.as_bytes());
    check("main.bench", &src, &m).ok()
}

#[test]
fn a_data_file_holds_a_64_bit_integer_as_a_string_of_digits_or_a_small_number() {
    assert!(data("u64", "[\"18446744073709551615\", 5, \"0\"]"));
    assert!(data(
        "i64",
        "[\"-9223372036854775808\", \"9223372036854775807\", -7, 9007199254740991]"
    ));
    for (ty, bad) in [
        ("u64", "[\"18446744073709551616\"]"),
        ("u64", "[\"-1\"]"),
        ("i64", "[\"9223372036854775808\"]"),
        ("i64", "[\"+5\"]"),
        ("i64", "[\"1e3\"]"),
        ("i64", "[\"\"]"),
        ("i64", "[9007199254740992]"),
        ("i64", "[9007199254740993]"),
        ("u64", "[18446744073709551615]"),
        ("u64", "[-1]"),
    ] {
        assert!(!data(ty, bad), "{ty} {bad}");
    }
}

/// Review 86, left open: `Key::Int(*value as i64)` in `pat.rs` takes a literal pattern's `f64`, so
/// two arms past 2^53 (or past `i64`) look like one and the second is refused as already covered.
#[test]
fn literal_patterns_past_53_bits_are_distinct_arms() {
    for src in [
        "fn f(a: u64) -> int {\n  return match a {\n    18446744073709551615 => 1\n    9223372036854775808 => 2\n    _ => 3\n  }\n}",
        "fn f(a: i64) -> int {\n  return match a {\n    9007199254740992 => 1\n    9007199254740993 => 2\n    _ => 3\n  }\n}",
    ] {
        let c = check("main.bench", &format!("bench 1\n{src}\n"), &MemorySources::new());
        assert!(c.ok(), "{src}\n{}", describe(&c));
    }
}
