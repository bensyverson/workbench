//! `[wb.required-input]`, `[wb.wire-options]` (S102, S116), `[wb.clock]` (S123), `[wb.part-clock]`
//! (S128) and `[wb.param-wire]` (S201, S102, S112, S117, S118): each rule a file that is refused and
//! one that must still compose.

use crate::common;
use common::*;
use wb_base::Severity;

const STRICT_LETS: &str = "let p = Hub()\nlet s = Strict()\n  .lane(north)\n";

fn strict(steps: &str) -> wb_workbench::Composition {
    file(STRICT_LETS, &["p", "s"], steps)
}

// ---- [wb.required-input] ----

#[test]
fn s113_an_input_with_no_default_and_an_input_per_name_must_be_wired() {
    let c = strict("");
    assert_eq!(codes(&c), ["S113", "S113"], "{}", describe(&c));
    refused(&c, "S113", "s.in.need");
    refused(&c, "S113", "s.in.level.north");
}

#[test]
fn s113_ok_every_required_input_wired_and_an_event_input_left() {
    clean(&strict(
        "  .wire(from: p.out.level, to: s.in.need)\n  .wire(from: p.out.level, to: s.in.level.north)",
    ));
}

#[test]
fn s112_an_input_per_name_wired_twice() {
    let c = strict(
        "  .wire(from: p.out.level, to: s.in.need)\n  .wire(from: p.out.level, to: s.in.level.north)\n  .wire(from: p.out.level, to: s.in.level.north)",
    );
    only(&c, "S112", "level.north");
}

// ---- [wb.wire-options] ----

#[test]
fn s102_overflow_on_a_value_wire() {
    only(
        &hub("  .wire(from: p.out.level, to: q.in.opt, overflow: .keepLast)"),
        "S102",
        "value wire",
    );
}

#[test]
fn s102_overflow_on_a_wire_into_a_last_input() {
    only(
        &hub("  .wire(from: p.out.few, to: q.in.keep, overflow: .keepLast)"),
        "S102",
        "last",
    );
}

#[test]
fn s116_a_queue_that_can_overflow_needs_overflow() {
    let c = hub("  .wire(from: p.out.sent, to: q.in.small)");
    only(&c, "S116", "8 records");
    refused(&c, "S116", "q.in.small takes at most 2");
    assert_eq!(c.diagnostics[0].diagnostic.severity, Severity::Error);
}

#[test]
fn s116_with_overflow_it_is_a_warning_naming_the_policy() {
    let c = hub("  .wire(from: p.out.sent, to: q.in.small, overflow: .keepFirst)");
    only(&c, "S116", "keepFirst");
    assert_eq!(c.diagnostics[0].diagnostic.severity, Severity::Warning);
}

#[test]
fn s116_ok_a_queue_that_cannot_overflow() {
    clean(&hub(
        "  .wire(from: p.out.few, to: q.in.small)\n  .wire(from: p.out.sent, to: q.in.a)",
    ));
}

#[test]
fn s116_a_frame_producer_into_a_tick_consumer_counts_the_frames_between_two_steps() {
    // A frame part steps at most every 1/240 s: 24 times in the consumer's 0.1 s tick, one record each.
    let c = hub_paced(".pace(2)", ".pace(1)", "  .wire(from: p.out.few, to: q.in.small)");
    only(&c, "S116", "24 records");
}

#[test]
fn s116_ok_two_parts_on_one_tick() {
    clean(&hub_paced(
        ".pace(1)",
        ".pace(1)",
        "  .wire(from: p.out.few, to: q.in.small)",
    ));
}

// ---- [wb.clock] ----

#[test]
fn s123_a_clock_of_none_beside_a_part_that_must_tick_once_for_each() {
    let c = hub_paced(".pace(1)", ".pace(2)", "  .clock(.none)");
    assert_eq!(codes(&c), ["S123", "S123"], "{}", describe(&c));
    refused(&c, "S123", "`p`");
    refused(&c, "S123", "`q`");
}

#[test]
fn s123_ok_none_beside_demand_parts_and_display_beside_ticking_ones() {
    clean(&hub("  .clock(.none)"));
    clean(&hub_paced(".pace(1)", ".pace(2)", "  .clock(.display)"));
}

#[test]
fn the_workbench_has_no_audio_clock_a_part_with_sound_paces_the_run_by_the_device() {
    // `[wb.audio]`: S122 is retired; `.audio` is no member of `Pace`, so the checker refuses it before the composition
    let text = "bench 1\nuse \"workbench\" { Workbench }\nuse \"hub\" { Hub }\nlet p = Hub()\npub let w = Workbench()\n  .part(p)\n  .clock(.audio)\n  .show(p)\n";
    let c = bench_check::check("main.bench", text, &packages());
    let found: Vec<String> = c.diagnostics.iter().map(|d| d.diagnostic.code.clone()).collect();
    assert_eq!(found, ["A033"], "{:?}", c.diagnostics);
}

// ---- [wb.part-clock] ----

#[test]
fn s128_a_tick_that_never_steps() {
    only(&hub_paced(".pace(3)", "", ""), "S128", "never steps");
}

#[test]
fn s128_a_clock_that_traps() {
    only(&hub_paced("", ".pace(4)", ""), "S128", "stopped");
}

#[test]
fn s128_a_part_that_does_not_build_stops_the_workbench_checks() {
    // The wire does not fit either, and is not judged: the wires are judged once every part builds.
    let c = hub_paced(".pace(3)", "", "  .wire(from: p.out.sent, to: q.in.opt)");
    only(&c, "S128", "p");
    assert!(c.record.is_none());
}

// ---- [wb.param-wire] ----

const KNOB_LETS: &str =
    "let slider = param(1.0, in: 0.0...2.0)\nlet k = Knob()\n  .amount(slider)\nlet p = Hub()\nlet q = Hub()\n";

fn knob(steps: &str) -> wb_workbench::Composition {
    file(KNOB_LETS, &["p", "k", "q"], steps)
}

#[test]
fn param_wire_ok_a_value_output_feeds_a_slider() {
    clean(&knob("  .wire(from: p.out.level, to: slider)"));
}

#[test]
fn s201_a_param_wire_from_an_event_output() {
    only(&knob("  .wire(from: p.out.sent, to: slider)"), "S201", "Event");
}

#[test]
fn s201_a_param_wire_from_an_int_into_a_float_slider() {
    only(&knob("  .wire(from: p.out.count, to: slider)"), "S201", "f64");
}

#[test]
fn s112_a_slider_wired_twice() {
    only(
        &knob("  .wire(from: p.out.level, to: slider)\n  .wire(from: q.out.level, to: slider)"),
        "S112",
        "slider",
    );
}

#[test]
fn s102_a_param_wire_takes_neither_delay_nor_overflow() {
    only(
        &knob("  .wire(from: p.out.level, to: slider, delay: true)"),
        "S102",
        "delay",
    );
    only(
        &knob("  .wire(from: p.out.level, to: slider, overflow: .keepLast)"),
        "S102",
        "overflow",
    );
}

#[test]
fn s117_a_param_wire_from_the_part_that_reads_the_slider() {
    only(&knob("  .wire(from: k.out.reading, to: slider)"), "S117", "`k`");
}

#[test]
fn s117_a_loop_of_param_wires_alone() {
    let lets = "let s1 = param(1.0, in: 0.0...2.0)\nlet s2 = param(1.0, in: 0.0...2.0)\nlet k1 = Knob()\n  .amount(s1)\nlet k2 = Knob()\n  .amount(s2)\n";
    let ok = file(lets, &["k1", "k2"], "  .wire(from: k1.out.reading, to: s2)");
    clean(&ok);
    let c = file(
        lets,
        &["k1", "k2"],
        "  .wire(from: k1.out.reading, to: s2)\n  .wire(from: k2.out.reading, to: s1)",
    );
    only(&c, "S117", "k1");
    refused(&c, "S117", "k2");
}

#[test]
fn s118_a_param_wire_fed_by_a_part_that_steps_at_a_rate_warns() {
    let lets = "let slider = param(1.0, in: 0.0...2.0)\nlet k = Knob()\n  .amount(slider)\nlet p = Hub()\n  .pace(1)\n";
    let c = file(lets, &["p", "k"], "  .wire(from: p.out.level, to: slider)");
    only(&c, "S118", "ticks");
    assert_eq!(c.diagnostics[0].diagnostic.severity, Severity::Warning);
}
