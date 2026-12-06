//! Probes from the independent review of commit d706123f (rev47-flow, leaf 92V5IG).

use crate::common;

use bench_check::*;
use common::*;

// A changing call inside a condition ends the narrowing for the parts of the condition after it,
// whatever the nesting of `&&` and `||`.
bad!(
    and_chain_changing_call_then_use_bad,
    "settle.narrowing-ends",
    codes::NOT_NARROWED,
    &with("fn f(x0: int) -> bool {\nvar x: int? = x0\nreturn x != none && clr(&x) && x > 0\n}")
);
bad!(
    or_chain_changing_call_then_use_bad,
    "settle.narrowing-ends",
    codes::NOT_NARROWED,
    &with("fn f(x0: int) -> bool {\nvar x: int? = x0\nreturn x == none || clr(&x) || x > 0\n}")
);
bad!(
    and_left_changing_call_then_use_bad,
    "settle.narrowing-ends",
    codes::NOT_NARROWED,
    &with("fn f(x0: int) -> bool {\nvar x: int? = x0\nreturn (x != none && clr(&x)) && x > 0\n}")
);
bad!(
    while_cond_changing_call_then_use_bad,
    "settle.narrowing-ends",
    codes::NOT_NARROWED,
    &with("fn f(x0: int) -> int {\nvar x: int? = x0\nwhile x != none && clr(&x) && x > 0 { return 1 }\nreturn 0\n}")
);
bad!(
    if_expr_cond_changing_call_then_use_bad,
    "settle.narrowing-ends",
    codes::NOT_NARROWED,
    &with("fn f(x0: int) -> int {\nvar x: int? = x0\nreturn if x != none && clr(&x) && x > 0 { 1 } else { 0 }\n}")
);
// What must still work: a change to another place, and a test after the change.
ok!(
    and_chain_other_place_changed_ok,
    "settle.narrowing-ends",
    &with(
        "fn f(x0: int, y0: int) -> bool {\nvar x: int? = x0\nvar y: int? = y0\nreturn x != none && clr(&y) && x > 0\n}"
    )
);
// `try` before a call that starts where another failing call starts.
#[test]
fn nested_try_fixits_at_one_position_apply_in_order() {
    let fixed = fixes(
        "fn risky(n: int) -> int fails { if n < 0 { fail(\"neg\") }\nreturn n }\nfn f(n: int) -> int fails {\nreturn n.risky().risky()\n}",
        codes::UNMARKED_FAILURE,
        &[],
    );
    assert!(fixed.contains("try (try n.risky()).risky()"), "{fixed}");
}

const R: &str = "record R { f: int, o: int?, xs: [int]?, m: [String: int] }\nfn touch(r: inout R) { r.f += 1 }\nfn bump(n: inout int) { n += 1 }\nfn chg(r: inout R) -> bool { r.f += 1\nreturn true }\nfn chgi(n: inout int) -> bool { n += 1\nreturn true }\nfn setk(k: inout String) { k = \"q\" }\nfn c2(n: int) { }\nfn risky_l(n: int) -> [int] fails { return [n] }\nfn use_int(n: int) -> int { return n }\nfn clr(n: inout int?) -> bool { n = none\nreturn true }\nfn clrr(r: inout R) -> bool { r.o = none\nreturn true }\nfn risky(n: int) -> int fails { if n < 0 { fail(\"neg\") }\nreturn n }\n";

fn with(body: &str) -> String {
    format!("{R}{body}")
}

// ---- [decide.narrowing-parts] ----

ok!(
    parts_field_writes_keep_whole_ok,
    "decide.narrowing-parts",
    &with("fn f(q: R?) -> int {\nvar r = q\nif r != none {\nr.f = 1\nr.f = 2\nreturn r.f\n}\nreturn 0\n}")
);
ok!(
    parts_element_write_keeps_list_ok,
    "decide.narrowing-parts",
    &with("fn f(q: R) -> int {\nvar r = q\nif r.xs != none {\nr.xs[0] = 1\nreturn r.xs.count\n}\nreturn 0\n}")
);
bad!(
    parts_whole_assignment_ends_bad,
    "decide.narrowing-parts",
    codes::NOT_NARROWED,
    &with("fn f(q: R?, s: R?) -> int {\nvar r = q\nif r != none {\nr = s\nreturn r.f\n}\nreturn 0\n}")
);
bad!(
    parts_containing_place_ends_bad,
    "decide.narrowing-parts",
    codes::NOT_NARROWED,
    &with("fn f(q: R, s: R) -> int {\nvar r = q\nif r.o != none {\nr = s\nreturn r.o\n}\nreturn 0\n}")
);
bad!(
    parts_assigning_a_value_does_not_narrow_bad,
    "decide.narrowing-parts",
    codes::NOT_NARROWED,
    &with("fn f(q: R) -> int {\nvar r = q\nr.o = 5\nreturn r.o\n}")
);
bad!(
    parts_map_key_part_change_ends_bad,
    "decide.narrowing-parts",
    codes::NOT_NARROWED,
    &with(
        "record K { s: String }\nfn f(m: [String: int], k0: K) -> int {\nvar k = k0\nif m[k.s] != none {\nk.s = \"z\"\nreturn m[k.s]\n}\nreturn 0\n}"
    )
);

// ---- one finding per place ----

#[test]
fn one_narrowing_finding_per_place_until_narrowed_again() {
    let c = run(&with("fn f(x: int?) -> int {\nreturn x + x + x\n}"));
    assert_eq!(c.codes(), vec![codes::NOT_NARROWED], "{}", describe(&c));
    // Narrowed in between, then lost: the place is reported again.
    let c = run(&with(
        "fn f(x0: int?) -> int {\nvar x = x0\nlet a = x + 1\nif x != none { c2(x) }\nreturn x + 1\n}",
    ));
    assert_eq!(
        c.codes(),
        vec![codes::NOT_NARROWED, codes::NOT_NARROWED],
        "{}",
        describe(&c)
    );
    // Two places, two findings.
    let c = run(&with("fn f(x: int?, y: int?) -> int {\nreturn x + y + x\n}"));
    assert_eq!(
        c.codes(),
        vec![codes::NOT_NARROWED, codes::NOT_NARROWED],
        "{}",
        describe(&c)
    );
}

// ---- the order of edits ----

#[test]
fn edits_at_one_offset_apply_in_the_order_given() {
    let e = |t: &str| wb_base::Edit {
        range: wb_base::Span::new(2, 2),
        text: t.to_string(),
    };
    assert_eq!(apply_edits("abcd", &[e("1"), e("2")]), "ab12cd");
    assert_eq!(apply_edits("abcd", &[e("2"), e("1")]), "ab21cd");
}

// ---- unreachable code ----

#[test]
fn unmarked_failures_and_overlaps_in_unreachable_code_are_not_reported() {
    let c = run(&with(
        "fn two(a: inout int, b: int) { a += b }\nfn f(n: int) -> int fails {\nreturn 0\nlet v = risky(n)\nvar a = 1\ntwo(&a, a)\nreturn v\n}",
    ));
    assert!(c.ok(), "{}", describe(&c));
}
