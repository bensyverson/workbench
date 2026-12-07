//! `[control.kinds]`: `.number` plays `{ value: f64 in <lo>...<hi> }` or `{ value: int in <lo>...<hi> }`
//! (an integer knob or slider; Ben, 2026-12-06). Built over an FM synth's voice count and a
//! sequencer's step count, not a founding example.

use bench_check::*;

fn codes_of(records: &str, params: &str, controls: &str) -> Vec<String> {
    let text = format!(
        "bench 1\nuse \"view\" {{ Node, View, el }}\n{records}pub record State {{ n: int }}\npub builder Synth {{ title: String }}\npub language Synth {{\n  fn init(p: Synth) -> State {{ return State(n: 0) }}\n  fn step(st: inout State, p: Synth, {params}) {{}}\n  fn text(st: State, p: Synth) -> String {{ return p.title }}\n}}\npub ui Synth {{\n{controls}}}\n"
    );
    check_source(&text)
        .diagnostics
        .iter()
        .map(|d| d.diagnostic.code.to_string())
        .collect()
}

#[test]
fn a_number_control_takes_an_int_range_as_well_as_an_f64_one() {
    let ok = codes_of(
        "record Voices { value: int in 1...16 = 4 }\nrecord Ratio { value: f64 in 0.5...8.0 = 1.0 }\n",
        "voices: [Voices max 4], ratio: [Ratio max 4]",
        "  control voices = .number(step: 2.0, look: .knob)\n  control ratio = .number()\n",
    );
    assert!(ok.is_empty(), "{ok:?}");
}

#[test]
fn a_number_control_still_refuses_what_is_no_ranged_number() {
    for (rec, ty) in [
        ("record Steps { value: int = 4 }\n", "an unranged int"),
        ("record Steps { value: bool }\n", "a bool"),
        ("record Steps { value: int in 1...16, other: int }\n", "a second field"),
    ] {
        let got = codes_of(rec, "steps: [Steps max 4]", "  control steps = .number()\n");
        assert!(got.iter().any(|c| c == "A086"), "{ty}: {got:?}");
    }
}
