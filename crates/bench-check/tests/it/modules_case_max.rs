//! MODULES.md `[port.case-max]`: a union event input's type may give cases their own per-step
//! limit, `[<Union> max <n>, <case> max <m>]`. Each refusal is tested with the accepted form
//! beside it.

use crate::common;

use bench_check::*;
use common::*;

/// A module whose `step` takes `$ports` after the state and the Program.
macro_rules! step {
    ($ports:literal) => {
        concat!(
            "record Edit { at: int }\nunion Ev { a(x: int), b, c }\nrecord St { out level: f64 = 0.0, n: int }\n",
            "let CAP: int = 3\n",
            "pub builder B { t: [int] }\npub language B {\n",
            "fn init(p: B) -> St { return St(n: 0) }\n",
            "fn step(st: inout St, p: B, ",
            $ports,
            ") { st.n += 1 }\n}\n"
        )
    };
}

/// `bad` is refused with `code` saying `needle`; `good` still checks.
fn pair(bad: &str, good: &str, code: &str, needle: &str) {
    let _rule = "port.case-max";
    refuses_with(bad, code, needle);
    accepts(good);
}

ok!(case_max_ok, "port.case-max", step!("ev: [Ev max 8, a max 4, b max 4]"));
bad!(
    case_max_bad,
    "port.case-max",
    codes::PORT,
    step!("ev: [Ev max 8, zz max 4]"),
    "zz"
);

#[test]
fn a_case_may_equal_the_total_or_leave_others_unnamed() {
    let _rule = "port.case-max";
    accepts(step!("ev: [Ev max 8, a max 8]"));
    accepts(step!("ev: [Ev max 8, c max 1]"));
}

#[test]
fn a_case_limit_may_be_a_constant() {
    let _rule = "port.case-max";
    accepts(step!("ev: [Ev max 8, a max CAP]"));
    refuses(step!("ev: [Ev max 8, a max NOPE]"), codes::CAPACITY);
}

#[test]
fn a_name_that_is_no_case_is_refused() {
    pair(
        step!("ev: [Ev max 8, zz max 2]"),
        step!("ev: [Ev max 8, b max 2]"),
        codes::PORT,
        "not a case of `Ev`",
    );
}

#[test]
fn a_case_named_twice_is_refused() {
    pair(
        step!("ev: [Ev max 8, a max 2, a max 3]"),
        step!("ev: [Ev max 8, a max 2, b max 3]"),
        codes::PORT,
        "twice",
    );
}

#[test]
fn a_case_past_the_total_is_refused() {
    pair(
        step!("ev: [Ev max 8, a max 9]"),
        step!("ev: [Ev max 8, a max 8]"),
        codes::PORT,
        "more than the total",
    );
}

#[test]
fn a_case_under_one_is_refused() {
    pair(
        step!("ev: [Ev max 8, a max 0]"),
        step!("ev: [Ev max 8, a max 1]"),
        codes::PORT,
        "at least 1",
    );
}

#[test]
fn the_total_is_still_required() {
    pair(
        step!("ev: [Ev, a max 2]"),
        step!("ev: [Ev max 8, a max 2]"),
        codes::PORT,
        "takes `max <n>`",
    );
}

#[test]
fn a_plain_record_list_has_no_cases() {
    pair(
        step!("edits: [Edit max 8, at max 2]"),
        step!("edits: [Edit max 8]"),
        codes::PORT,
        "union",
    );
}

#[test]
fn a_last_list_has_no_case_limits() {
    pair(
        step!("edits: [Edit last 2, at max 1]"),
        step!("edits: [Edit last 2]"),
        codes::PORT,
        "union",
    );
    refuses_with(step!("ev: [Ev last 2, a max 1]"), codes::PORT, "keeps every event");
}

#[test]
fn an_event_output_has_no_case_limits() {
    pair(
        step!("sent: inout [Edit max 4, at max 1]"),
        step!("sent: inout [Edit max 4]"),
        codes::PORT,
        "event input",
    );
}

#[test]
fn only_an_event_input_ports_type_may_carry_them() {
    pair(
        "union Ev { a, b }\nrecord R { f: [Ev max 8, a max 2] }",
        "union Ev { a, b }\nrecord R { f: [Ev max 8] }",
        codes::PORT,
        "event input",
    );
    pair(
        step!("v: [f64 max 8, a max 2]"),
        step!("v: [f64 max 8]"),
        codes::PORT,
        "event input",
    );
    pair(
        "union Ev { a, b }\nfn f(x: [Ev max 8, a max 2]) {}",
        "union Ev { a, b }\nfn f(x: [Ev max 8]) {}",
        codes::PORT,
        "event input",
    );
}
