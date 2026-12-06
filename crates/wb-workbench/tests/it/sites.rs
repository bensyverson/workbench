//! A finding is at the step that caused it (`[wb.check]`): the range covers the step's call, from its
//! dot to its closing parenthesis.

use crate::common;
use common::*;

#[test]
fn a_wire_finding_is_at_its_wire() {
    let (text, c) = hub_text("", "", "  .wire(from: p.out.sent, to: p.in.a)");
    assert_eq!(codes(&c), ["S114"]);
    assert_eq!(at(&text, &c, 0), ".wire(from: p.out.sent, to: p.in.a)");
}

#[test]
fn a_rename_finding_is_at_its_rename() {
    let (text, c) = hub_text("", "", "  .rename(p.out.sent.n, q.in.named.id)");
    assert_eq!(codes(&c), ["S205"]);
    assert_eq!(at(&text, &c, 0), ".rename(p.out.sent.n, q.in.named.id)");
}

#[test]
fn a_set_finding_is_at_its_set() {
    let (text, c) = hub_text("", "", "  .set(q.in.a.w, 2.0)");
    assert_eq!(codes(&c), ["S207"]);
    assert_eq!(at(&text, &c, 0), ".set(q.in.a.w, 2.0)");
}

#[test]
fn a_clock_finding_is_at_its_clock() {
    let (text, c) = hub_text(".pace(1)", "", "  .clock(.none)");
    assert_eq!(codes(&c), ["S123"]);
    assert_eq!(at(&text, &c, 0), ".clock(.none)");
}

#[test]
fn a_part_finding_is_at_its_part() {
    let (text, c) = hub_text(".pace(3)", "", "");
    assert_eq!(codes(&c), ["S128"]);
    assert_eq!(at(&text, &c, 0), ".part(p)");
}
