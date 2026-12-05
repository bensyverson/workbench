//! Probes from the independent review of the lazy map default (rev49-lower). A `red_probe_*` is
//! an open finding.

mod common;

/// RED, to file. The value of a compound assignment changes the map so that the key the place
/// resolved as present is gone: the lazy default was never evaluated, so `nav` inserts `none`
/// into an `int` map and the run answers `null` for an `int` function. The eager rule gave 6
/// (the default 5 plus 1); lowering's IR gives 11 (the value the key had). Either is a
/// meaning; `null` is not.
#[test]
#[ignore = "red probe (rev49-lower), see its leaf"]
fn red_probe_a_key_removed_by_the_value_of_a_compound_assignment() {
    let got = common::show(
        "fn rem(m: inout [String: int]) -> int {\n  m.remove(\"a\")\n  return 1\n}\nfn main() -> int {\n  var m: [String: int] = [\"a\": 10]\n  m[\"a\", default: 5] += rem(&m)\n  return m[\"a\", default: 99]\n}",
    );
    assert!(got == "6" || got == "11", "{got}");
}
