//! `[wb.wire]`, `[wb.wire-fit]`, `[wb.one-wire]`, `[wb.self-loop]`, `[wb.rename]`, `[wb.set]`: each
//! code has a file that is refused and one that must still compose (WORKBENCH.md "Wires"). Parts are
//! two `Hub`s, `p` and `q` (tests/common).

use crate::common;
use common::*;

// ---- [wb.wire-fit] exact matching, both ways ----

#[test]
fn fit_ok_event_into_event() {
    clean(&hub("  .wire(from: p.out.sent, to: q.in.a)"));
}

#[test]
fn fit_ok_value_into_value_and_list_of_one_max() {
    clean(&hub(
        "  .wire(from: p.out.level, to: q.in.opt)\n  .wire(from: p.out.xs, to: q.in.xs4)",
    ));
}

#[test]
fn s201_an_event_into_a_value_input_prints_both_sides() {
    let c = hub("  .wire(from: p.out.sent, to: q.in.opt)");
    only(&c, "S201", "[Rec max 8]");
    refused(&c, "S201", "f64");
}

#[test]
fn s201_scalars_of_different_kinds() {
    only(&hub("  .wire(from: p.out.level, to: q.in.cnt)"), "S201", "f64");
}

#[test]
fn s202_a_producers_extra_field_is_refused_not_dropped() {
    only(&hub("  .wire(from: p.out.lots, to: q.in.a)"), "S202", "extra");
}

#[test]
fn s202_a_field_the_consumer_takes_and_the_producer_lacks_is_refused_not_filled() {
    only(&hub("  .wire(from: p.out.plains, to: q.in.a)"), "S202", "w");
}

#[test]
fn s203_enums_whose_members_differ() {
    only(&hub("  .wire(from: p.out.mode, to: q.in.other)"), "S203", "c");
}

#[test]
fn s203_ok_the_same_enum() {
    clean(&hub("  .wire(from: p.out.mode, to: q.in.nmode)"));
}

#[test]
fn s204_a_list_into_a_larger_max_is_refused() {
    only(&hub("  .wire(from: p.out.xs, to: q.in.xs3)"), "S204", "max 4");
}

#[test]
fn s209_ranged_numbers_with_other_bounds() {
    only(&hub("  .wire(from: p.out.unit, to: q.in.ranged)"), "S209", "bounds");
}

#[test]
fn s209_a_range_against_a_plain_number() {
    only(&hub("  .wire(from: p.out.unit, to: q.in.opt)"), "S209", "range");
}

// ---- [wb.one-wire] ----

#[test]
fn s112_an_input_wired_twice() {
    only(
        &hub("  .wire(from: p.out.sent, to: q.in.a)\n  .wire(from: p.out.sent, to: q.in.a)"),
        "S112",
        "a",
    );
}

#[test]
fn s112_ok_one_output_feeds_two_inputs() {
    clean(&hub(
        "  .wire(from: p.out.sent, to: q.in.a)\n  .wire(from: p.out.few, to: q.in.keep)",
    ));
}

// ---- [wb.self-loop] ----

#[test]
fn s114_a_part_wired_to_itself() {
    only(&hub("  .wire(from: p.out.sent, to: p.in.a)"), "S114", "p");
}

#[test]
fn s115_a_loop_of_wires_with_no_delay_names_the_loop() {
    let c = hub("  .wire(from: p.out.sent, to: q.in.a)\n  .wire(from: q.out.sent, to: p.in.a)");
    only(&c, "S115", "p");
    refused(&c, "S115", "q");
}

#[test]
fn s115_ok_a_delayed_wire_breaks_the_loop() {
    clean(&hub(
        "  .wire(from: p.out.sent, to: q.in.a)\n  .wire(from: q.out.sent, to: p.in.a, delay: true)",
    ));
}

// ---- [wb.rename] ----

#[test]
fn rename_ok_a_field_renamed_on_a_wire() {
    clean(&hub(
        "  .wire(from: p.out.sent, to: q.in.named)\n  .rename(p.out.sent.n, q.in.named.id)",
    ));
}

#[test]
fn s205_a_rename_on_an_input_no_wire_feeds() {
    only(&hub("  .rename(p.out.sent.n, q.in.named.id)"), "S205", "no wire");
}

#[test]
fn s205_two_renames_into_one_field() {
    only(
        &hub(
            "  .wire(from: p.out.sent, to: q.in.named)\n  .rename(p.out.sent.n, q.in.named.id)\n  .rename(p.out.sent.w, q.in.named.id)",
        ),
        "S205",
        "id",
    );
}

#[test]
fn s205_a_rename_into_a_field_the_producer_already_sends() {
    only(
        &hub("  .wire(from: p.out.sent, to: q.in.a)\n  .rename(p.out.sent.w, q.in.a.n)"),
        "S205",
        "already",
    );
}

#[test]
fn s205_a_rename_written_input_first_is_refused() {
    // The field handle type carries no direction, so the composition judges it (review of 3f837d40).
    // The refused rename renames nothing, so the wire's fields differ as well.
    let c = hub("  .wire(from: p.out.sent, to: q.in.named)\n  .rename(q.in.named.id, p.out.sent.n)");
    refused(&c, "S205", "output");
    assert_eq!(codes(&c), ["S205", "S202", "S202"], "{}", describe(&c));
}

#[test]
fn s205_a_rename_of_fields_of_a_wire_that_is_not_there() {
    only(
        &hub("  .wire(from: p.out.level, to: q.in.opt)\n  .rename(p.out.sent.n, q.in.named.id)"),
        "S205",
        "no wire",
    );
}

// ---- [wb.set] ----

#[test]
fn set_ok_a_constant_for_a_field_the_producer_lacks() {
    clean(&hub("  .wire(from: p.out.plains, to: q.in.a)\n  .set(q.in.a.w, 2.0)"));
}

#[test]
fn s207_a_set_on_an_input_no_wire_feeds() {
    only(&hub("  .set(q.in.a.w, 2.0)"), "S207", "no wire");
}

#[test]
fn s207_a_set_written_on_an_output_field() {
    // The refused set gives nothing, so the consumer's `w` is still lacking.
    let c = hub("  .wire(from: p.out.plains, to: q.in.a)\n  .set(p.out.plains.n, 2)");
    refused(&c, "S207", "input");
    assert_eq!(codes(&c), ["S207", "S202"], "{}", describe(&c));
}

#[test]
fn s208_a_set_on_a_field_the_producer_also_sends() {
    only(
        &hub("  .wire(from: p.out.sent, to: q.in.a)\n  .set(q.in.a.w, 2.0)"),
        "S208",
        "never override",
    );
}
