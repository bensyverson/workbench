//! The flow pass: narrowing, definite assignment, all-paths-return, marks on failing calls and
//! the `inout` rules that need two arguments or a lifetime. One passing (`ok!`) and one refusing
//! (`bad!`) test per rule, the rule id in the macro.

use crate::common;

use bench_check::*;

const R: &str = "record R { f: int, o: int? }\nrecord P { x: int, y: int }\nfn touch(r: inout R) { r.f += 1 }\nfn touch2(a: inout P, b: P) { a.x += b.x }\nfn touch3(a: inout P, b: inout P) { a.x += b.x }\nfn bump(n: inout int) { n += 1 }\nfn use_int(n: int) -> int { return n }\nfn two(a: inout int, b: inout int) { a += b }\nfn inc_by(n: inout int, p: P) { n += p.x }\n";

fn with(body: &str) -> String {
    format!("{R}{body}")
}

// ---- [absent.narrowing] and [decide.narrowing-forms] ----

ok!(
    narrowing_if_ok,
    "absent.narrowing",
    &with("fn f(x: int?) -> int {\nif x != none { return x + 1 }\nreturn 0\n}")
);
ok!(
    narrowing_early_return_ok,
    "absent.narrowing",
    &with("fn f(x: int?) -> int {\nif x == none { return 0 }\nreturn x + 1\n}")
);
ok!(
    narrowing_else_ok,
    "absent.narrowing",
    &with("fn f(x: int?) -> int {\nif x == none { return 0 } else { return x + 1 }\n}")
);
ok!(
    narrowing_and_right_ok,
    "absent.narrowing",
    &with("fn f(r: R?) -> bool { return r != none && r.f > 0 }")
);
ok!(
    narrowing_break_continue_ok,
    "absent.narrowing",
    &with(
        "fn f(xs: [int?]) -> int {\nvar t = 0\nfor i in 0 ..< xs.count {\nlet x = xs[i]\nif x == none { continue }\nt += x\n}\nreturn t\n}"
    )
);
ok!(
    narrowing_fail_exit_ok,
    "absent.narrowing",
    &with("fn f(x: int?) -> int fails {\nif x == none { fail(\"none\") }\nreturn x\n}")
);
bad!(
    narrowing_missing_test_bad,
    "absent.narrowing",
    codes::NOT_NARROWED,
    &with("fn f(x: int?) -> int { return x + 1 }"),
    "none"
);
bad!(
    narrowing_after_the_if_bad,
    "absent.narrowing",
    codes::NOT_NARROWED,
    &with("fn f(x: int?) -> int {\nif x != none { use_int(x) }\nreturn x + 1\n}")
);
bad!(
    narrowing_test_on_the_right_bad,
    "absent.narrowing",
    codes::NOT_NARROWED,
    &with("fn f(r: R?) -> bool { return r.f > 0 && r != none }")
);
bad!(
    narrowing_wrong_branch_bad,
    "absent.narrowing",
    codes::NOT_NARROWED,
    &with("fn f(x: int?) -> int {\nif x == none { return x + 1 }\nreturn 0\n}")
);
ok!(
    narrowing_places_ok,
    "absent.narrowing-places",
    &with(
        "fn f(r: R, m: [String: int]) -> int {\nif r.o != none && m[\"k\"] != none { return r.o + m[\"k\"] }\nreturn 0\n}"
    )
);
bad!(
    narrowing_map_key_other_bad,
    "absent.narrowing-places",
    codes::NOT_NARROWED,
    &with("fn f(m: [String: int]) -> int {\nif m[\"a\"] != none { return m[\"b\"] }\nreturn 0\n}")
);
bad!(
    narrowing_other_field_bad,
    "absent.narrowing-places",
    codes::NOT_NARROWED,
    &with("fn f(r: R, s: R) -> int {\nif r.o != none { return s.o }\nreturn 0\n}")
);

ok!(
    forms_none_first_ok,
    "decide.narrowing-forms",
    &with("fn f(x: int?) -> int {\nif none != x { return x }\nreturn 0\n}")
);
ok!(
    forms_none_first_eq_ok,
    "decide.narrowing-forms",
    &with("fn f(x: int?) -> int {\nif none == x { return 0 }\nreturn x\n}")
);
ok!(
    forms_not_ok,
    "decide.narrowing-forms",
    &with("fn f(x: int?) -> int {\nif !(x == none) { return x }\nreturn 0\n}")
);
ok!(
    forms_or_opens_both_ok,
    "decide.narrowing-forms",
    &with("fn f(x: int?, y: int?) -> int {\nif x == none || y == none { return 0 }\nreturn x + y\n}")
);
ok!(
    forms_or_right_sees_negation_ok,
    "decide.narrowing-forms",
    &with("fn f(r: R?) -> bool { return r == none || r.f > 0 }")
);
ok!(
    forms_else_if_chain_ok,
    "decide.narrowing-forms",
    &with(
        "fn f(x: int?, y: int?) -> int {\nif x == none { return 0 } else if y == none { return x } else { return x + y }\n}"
    )
);
ok!(
    forms_while_body_ok,
    "decide.narrowing-forms",
    &with("fn f(x: int?) -> int {\nvar t = 0\nwhile x != none && t < 3 {\nt += x\n}\nreturn t\n}")
);
ok!(
    forms_paren_ok,
    "decide.narrowing-forms",
    &with("fn f(x: int?) -> int {\nif (x != none) { return x }\nreturn 0\n}")
);
bad!(
    forms_or_true_bad,
    "decide.narrowing-forms",
    codes::NOT_NARROWED,
    &with("fn f(x: int?, y: bool) -> int {\nif x != none || y { return x }\nreturn 0\n}")
);
bad!(
    forms_and_false_bad,
    "decide.narrowing-forms",
    codes::NOT_NARROWED,
    &with("fn f(x: int?, y: bool) -> int {\nif x == none && y { return 0 }\nreturn x\n}")
);
bad!(
    forms_not_true_bad,
    "decide.narrowing-forms",
    codes::NOT_NARROWED,
    &with("fn f(x: int?) -> int {\nif !(x != none) { return x }\nreturn 0\n}")
);
bad!(
    forms_else_if_first_bad,
    "decide.narrowing-forms",
    codes::NOT_NARROWED,
    &with("fn f(x: int?, y: int?) -> int {\nif y == none { return 0 } else if y > 1 { return x } else { return 1 }\n}")
);

// ---- [settle.narrowing-ends] ----

ok!(
    ends_other_place_keeps_ok,
    "settle.narrowing-ends",
    &with(
        "fn f(r: R, s: R) -> int {\nvar a = r\nif a.o != none {\na.f = 3\nvar b = s\nb.f = 1\nreturn a.o\n}\nreturn 0\n}"
    )
);
ok!(
    ends_other_field_keeps_ok,
    "settle.narrowing-ends",
    &with("fn f(p: R) -> int {\nvar r = p\nif r.o != none {\nr.f = 1\nreturn r.o\n}\nreturn 0\n}")
);
ok!(
    ends_loop_without_change_keeps_ok,
    "settle.narrowing-ends",
    &with(
        "fn f(x: int?, n: int) -> int {\nvar t = 0\nif x == none { return 0 }\nfor i in 0 ..< n { t += x }\nreturn t\n}"
    )
);
ok!(
    ends_disjoint_fields_inout_ok,
    "settle.narrowing-ends",
    &with("fn f(p: P, q: R) -> int {\nvar r = q\nif r.o != none {\nbump(&r.f)\nreturn r.o\n}\nreturn 0\n}")
);
bad!(
    ends_assignment_bad,
    "settle.narrowing-ends",
    codes::NOT_NARROWED,
    &with("fn f(a: int?) -> int {\nvar x = a\nif x != none {\nx = none\nreturn x\n}\nreturn 0\n}")
);
bad!(
    ends_prefix_assignment_bad,
    "settle.narrowing-ends",
    codes::NOT_NARROWED,
    &with("fn f(q: R, s: R) -> int {\nvar r = q\nif r.o != none {\nr = s\nreturn r.o\n}\nreturn 0\n}")
);
ok!(
    parts_field_writes_keep_whole_ok,
    "decide.narrowing-parts",
    &with("fn f(q: R?) -> int {\nvar r = q\nif r != none {\nr.f = 1\nr.f = 2\nreturn r.f\n}\nreturn 0\n}")
);
bad!(
    parts_whole_assignment_ends_bad,
    "decide.narrowing-parts",
    codes::NOT_NARROWED,
    &with("fn f(q: R?, s: R?) -> int {\nvar r = q\nif r != none {\nr = s\nreturn r.f\n}\nreturn 0\n}")
);
bad!(
    parts_assigning_a_value_does_not_narrow_bad,
    "decide.narrowing-parts",
    codes::NOT_NARROWED,
    &with("fn f(q: R) -> int {\nvar r = q\nr.o = 5\nreturn r.o\n}")
);
// Was a `bad!` (a change to a part ended the whole's narrowing); `[decide.narrowing-parts]`
// overturned it: a part cannot make the whole `none`.
ok!(
    ends_part_assignment_keeps_whole_ok,
    "decide.narrowing-parts",
    &with("fn f(q: R?, s: int?) -> int {\nvar r = q\nif r != none {\nr.o = s\nreturn r.f\n}\nreturn 0\n}")
);
bad!(
    ends_inout_pass_bad,
    "settle.narrowing-ends",
    codes::NOT_NARROWED,
    &with("fn f(q: R) -> int {\nvar r = q\nif r.o != none {\ntouch(&r)\nreturn r.o\n}\nreturn 0\n}")
);
bad!(
    ends_changing_call_bad,
    "settle.narrowing-ends",
    codes::NOT_NARROWED,
    &with(
        "record Q { xs: [int]?, n: int }\nfn f(q: Q) -> int {\nvar r = q\nif r.xs != none {\nr.xs.push(1)\nreturn r.xs.count\n}\nreturn 0\n}"
    )
);
bad!(
    ends_map_key_changes_bad,
    "settle.narrowing-ends",
    codes::NOT_NARROWED,
    &with(
        "fn f(m: [String: int], k0: String, k1: String) -> int {\nvar k = k0\nif m[k] != none {\nk = k1\nreturn m[k]\n}\nreturn 0\n}"
    )
);
bad!(
    ends_map_changes_bad,
    "settle.narrowing-ends",
    codes::NOT_NARROWED,
    &with(
        "fn f(m0: [String: int]) -> int {\nvar m = m0\nif m[\"a\"] != none {\nm[\"b\"] = 1\nm = m0\nreturn m[\"a\"]\n}\nreturn 0\n}"
    )
);
bad!(
    ends_loop_drops_from_start_bad,
    "settle.narrowing-ends",
    codes::NOT_NARROWED,
    &with(
        "fn f(a: int?, n: int) -> int {\nvar x = a\nvar t = 0\nif x == none { return 0 }\nfor i in 0 ..< n {\nt += x\nx = none\n}\nreturn t\n}"
    )
);
bad!(
    ends_while_cond_changes_bad,
    "settle.narrowing-ends",
    codes::NOT_NARROWED,
    &with("fn f(a: int?) -> int {\nvar x = a\nif x == none { return 0 }\nwhile x != none {\nbump(&x)\n}\nreturn x\n}")
);

// ---- [absent.returning-block], [settle.definite] (a path that ends) and [rec.match-ends-function] ----

ok!(
    returning_if_else_ok,
    "absent.returning-block",
    "fn f(b: bool) -> int {\nif b { return 1 } else { return 2 }\n}"
);
ok!(
    returning_fail_ok,
    "absent.returning-block",
    "fn f(b: bool) -> int fails {\nif b { return 1 }\nfail(\"no\")\n}"
);
ok!(
    returning_break_continue_ok,
    "absent.returning-block",
    &with(
        "fn f(xs: [int?]) -> int {\nvar t = 0\nfor x in xs {\nif x == none { break } else { t += x }\n}\nreturn t\n}"
    )
);
ok!(
    returning_unit_needs_no_return_ok,
    "absent.returning-block",
    "fn f(b: bool) { if b { return } }"
);
bad!(
    returning_if_without_else_bad,
    "absent.returning-block",
    codes::MISSING_RETURN,
    "fn f(b: bool) -> int {\nif b { return 1 }\n}"
);
bad!(
    returning_while_true_bad,
    "absent.returning-block",
    codes::MISSING_RETURN,
    "fn f() -> int {\nwhile true { return 1 }\n}"
);
bad!(
    returning_for_bad,
    "settle.definite",
    codes::MISSING_RETURN,
    "fn f(xs: [int]) -> int {\nfor x in xs { return x }\n}"
);
bad!(
    returning_lambda_block_bad,
    "absent.returning-block",
    codes::MISSING_RETURN,
    "fn f(xs: [int]) -> [int] {\nreturn xs.map((x) => {\nif x > 1 { return x }\n})\n}"
);
bad!(
    narrowing_block_that_does_not_return_bad,
    "absent.returning-block",
    codes::NOT_NARROWED,
    &with("fn f(x: int?) -> int {\nif x == none { let y = 1 }\nreturn x\n}")
);
ok!(
    match_ends_function_ok,
    "rec.match-ends-function",
    "enum C { red, green }\nfn f(c: C) -> int {\nmatch c {\n.red => { return 1 }\n.green => { return 2 }\n}\n}"
);
ok!(
    match_ends_function_fail_arm_ok,
    "rec.match-ends-function",
    "enum C { red, green }\nfn f(c: C) -> int fails {\nmatch c {\n.red => { return 1 }\n.green => fail(\"no\")\n}\n}"
);
bad!(
    match_arm_that_does_not_return_bad,
    "rec.match-ends-function",
    codes::MISSING_RETURN,
    "enum C { red, green }\nfn f(c: C) -> int {\nmatch c {\n.red => { return 1 }\n.green => { let y = 2 }\n}\n}"
);

// ---- [settle.definite] ----

ok!(
    definite_both_branches_ok,
    "settle.definite",
    "fn f(b: bool) -> int {\nlet x: int\nif b { x = 1 } else { x = 2 }\nreturn x\n}"
);
ok!(
    definite_match_arms_ok,
    "settle.definite",
    "enum C { red, green }\nfn f(c: C) -> int {\nlet x: int\nmatch c {\n.red => { x = 1 }\n.green => { x = 2 }\n}\nreturn x\n}"
);
ok!(
    definite_other_branch_returns_ok,
    "settle.definite",
    "fn f(b: bool) -> int {\nlet x: int\nif b { x = 1 } else { return 0 }\nreturn x\n}"
);
ok!(
    definite_assigned_in_loop_of_its_own_ok,
    "settle.definite",
    "fn f(n: int) -> int {\nvar t = 0\nfor i in 0 ..< n {\nlet y: int\ny = i\nt += y\n}\nreturn t\n}"
);
bad!(
    definite_one_branch_bad,
    "settle.definite",
    codes::NOT_ASSIGNED,
    "fn f(b: bool) -> int {\nlet x: int\nif b { x = 1 }\nreturn x\n}"
);
bad!(
    definite_never_assigned_bad,
    "settle.definite",
    codes::NOT_ASSIGNED,
    "fn f() {\nlet x: int\n}"
);
bad!(
    definite_read_first_bad,
    "settle.definite",
    codes::NOT_ASSIGNED,
    "fn f() -> int {\nlet x: int\nlet y = x\nx = 1\nreturn y\n}"
);
bad!(
    definite_twice_bad,
    "settle.definite",
    codes::ASSIGNED_TWICE,
    "fn f() -> int {\nlet x: int\nx = 1\nx = 2\nreturn x\n}"
);
bad!(
    definite_maybe_twice_bad,
    "settle.definite",
    codes::ASSIGNED_TWICE,
    "fn f(b: bool) -> int {\nlet x: int\nif b { x = 1 }\nx = 2\nreturn x\n}"
);
bad!(
    definite_in_loop_bad,
    "settle.definite",
    codes::ASSIGNED_TWICE,
    "fn f(n: int) -> int {\nlet x: int\nfor i in 0 ..< n { x = i }\nreturn 0\n}"
);
bad!(
    definite_in_while_bad,
    "settle.definite",
    codes::ASSIGNED_TWICE,
    "fn f(b: bool) -> int {\nlet x: int\nwhile b { x = 1\nbreak }\nx = 2\nreturn x\n}"
);
bad!(
    definite_compound_reads_bad,
    "settle.definite",
    codes::NOT_ASSIGNED,
    "fn f() -> int {\nvar x: int\nx += 1\nreturn x\n}"
);

// ---- Late tuple binders: the same rule as a name binder, per component ----

bad!(
    definite_tuple_read_first_bad,
    "settle.definite",
    codes::NOT_ASSIGNED,
    "fn f() -> int {\nlet (a, b): (int, int)\nreturn a\n}"
);
bad!(
    definite_var_tuple_read_first_bad,
    "settle.definite",
    codes::NOT_ASSIGNED,
    "fn f() -> int {\nvar (a, b): (int, int)\nreturn a\n}"
);
bad!(
    definite_tuple_never_assigned_bad,
    "settle.definite",
    codes::NOT_ASSIGNED,
    "fn f() {\nvar (a, b): (int, int)\n}"
);
bad!(
    definite_tuple_twice_bad,
    "settle.definite",
    codes::ASSIGNED_TWICE,
    "fn f() -> int {\nvar (a, b): (int, int)\na = 1\nb = 2\na = 3\nreturn a + b\n}"
);
bad!(
    definite_tuple_compound_reads_bad,
    "settle.definite",
    codes::NOT_ASSIGNED,
    "fn f() -> int {\nvar (a, b): (int, int)\na += 1\nb = 2\nreturn a + b\n}"
);
bad!(
    definite_tuple_target_bad,
    "settle.definite",
    codes::NOT_ASSIGNABLE,
    "fn f() -> int {\nvar (a, b): (int, int)\na = 1\nb = 2\n(a, b) = (3, 4)\nreturn a + b\n}"
);
ok!(
    definite_let_tuple_assign_ok,
    "settle.definite",
    "fn f(b: bool) -> int {\nlet (a, c): (int, int)\nif b { a = 1\n c = 2 } else { a = 3\n c = 4 }\nreturn a + c\n}"
);
ok!(
    definite_var_tuple_branches_ok,
    "settle.definite",
    "fn f(n: int) -> int {\nvar (a, b): (int, int)\nif n > 2 { a = 1\n b = 2 } else { a = 3\n b = 4 }\nreturn a + b\n}"
);
ok!(
    definite_tuple_destructure_ok,
    "settle.definite",
    "fn f() -> int {\nlet (a, b) = (1, 2)\nreturn a + b\n}"
);
ok!(
    definite_tuple_wildcard_ok,
    "settle.definite",
    "fn f() -> int {\nvar (a, _): (int, int)\na = 1\nreturn a\n}"
);

// ---- [fail.must-mark] and [decide.discard] ----

const FAILS: &str = "fn risky(n: int) -> int fails { if n < 0 { fail(\"neg\") }\nreturn n }\nfn risky_list(n: int) -> [int] fails { return [n] }\nfn check(n: int) fails { if n < 0 { fail(\"neg\") } }\n";

ok!(
    must_mark_try_ok,
    "fail.must-mark",
    &format!("{FAILS}fn f(n: int) -> int fails {{\nlet v = try risky(n)\nreturn v + (try risky(n))\n}}")
);
ok!(
    must_mark_match_ok,
    "fail.must-mark",
    &format!("{FAILS}fn f(n: int) -> int {{\nreturn match risky(n) {{\n.ok(v) => v\n.failed(e) => 0\n}}\n}}")
);
ok!(
    must_mark_parenthesized_chain_ok,
    "fail.must-mark",
    &format!("{FAILS}fn f(n: int) -> int fails {{\nreturn (try risky_list(n)).count\n}}")
);
ok!(
    must_mark_lambda_ok,
    "fail.must-mark",
    &format!("{FAILS}fn f(xs: [int]) -> [int] fails {{\nreturn try xs.map((x) => try risky(x))\n}}")
);
bad!(
    must_mark_plain_use_bad,
    "fail.must-mark",
    codes::UNMARKED_FAILURE,
    &format!("{FAILS}fn f(n: int) -> int fails {{\nlet v = risky(n)\nreturn v\n}}")
);
bad!(
    must_mark_in_operand_bad,
    "fail.must-mark",
    codes::UNMARKED_FAILURE,
    &format!("{FAILS}fn f(n: int) -> int fails {{\nreturn 1 + risky(n)\n}}")
);
bad!(
    must_mark_in_argument_bad,
    "fail.must-mark",
    codes::UNMARKED_FAILURE,
    &format!("{FAILS}fn f(n: int) -> int fails {{\nreturn try risky(risky(n))\n}}")
);
bad!(
    must_mark_lambda_body_bad,
    "fail.must-mark",
    codes::UNMARKED_FAILURE,
    &format!(
        "{FAILS}fn apply(f: (int) -> int fails, n: int) -> int fails {{ return try f(n) }}\nfn g() -> int fails {{\nreturn try apply((x) => risky(x), 1)\n}}"
    )
);
bad!(
    must_mark_pass_through_call_bad,
    "fail.must-mark",
    codes::UNMARKED_FAILURE,
    &format!("{FAILS}fn f(xs: [int]) -> [int] fails {{\nreturn xs.map((x) => try risky(x))\n}}")
);
ok!(
    discard_try_statement_ok,
    "decide.discard",
    &format!("{FAILS}fn f(n: int) fails {{\ntry check(n)\n}}")
);
ok!(
    discard_call_statement_ok,
    "decide.discard",
    "fn show(n: int) -> int { return n }\nfn f(n: int) {\nshow(n)\n}"
);
bad!(
    discard_failing_statement_bad,
    "decide.discard",
    codes::UNMARKED_FAILURE,
    &format!("{FAILS}fn f(n: int) fails {{\ncheck(n)\n}}")
);

// ---- [inout.one-place] and [decide.capture] ----

ok!(
    one_place_two_fields_ok,
    "inout.one-place",
    &with("fn f(q: P) -> int {\nvar a = q\ntwo(&a.x, &a.y)\nreturn 0\n}")
);
ok!(
    one_place_different_names_ok,
    "inout.one-place",
    &with("fn f(q: P) -> int {\nvar a = q\nvar b = q\ntouch3(&a, &b)\nreturn a.x\n}")
);
ok!(
    one_place_read_of_other_field_ok,
    "inout.one-place",
    "record S { xs: [int], n: int }\nfn add(xs: inout [int], k: int) { xs.push(k) }\nfn f(q: S) -> int {\nvar s = q\nadd(&s.xs, s.n)\nreturn s.n\n}"
);
bad!(
    one_place_same_twice_bad,
    "inout.one-place",
    codes::OVERLAPPING_PLACES,
    &with("fn f(q: P) -> int {\nvar a = q\ntouch3(&a, &a)\nreturn 0\n}")
);
bad!(
    one_place_field_and_whole_bad,
    "inout.one-place",
    codes::OVERLAPPING_PLACES,
    &with("fn f(q: P) -> int {\nvar a = q\ninc_by(&a.x, a)\nreturn 0\n}")
);
bad!(
    one_place_whole_and_field_read_bad,
    "inout.one-place",
    codes::OVERLAPPING_PLACES,
    &with("fn f(q: P) -> int {\nvar a = q\ntouch2(&a, a)\nreturn 0\n}")
);
bad!(
    one_place_elements_bad,
    "inout.one-place",
    codes::OVERLAPPING_PLACES,
    "fn two(a: inout int, b: inout int) { a += b }\nfn f(xs0: [int]) -> int {\nvar xs = xs0\ntwo(&xs[0], &xs[1])\nreturn 0\n}"
);
bad!(
    one_place_element_indexes_bad,
    "inout.one-place",
    codes::OVERLAPPING_PLACES,
    "fn two(a: inout int, b: inout int) { a += b }\nfn f(xs0: [int], i: int, j: int) -> int {\nvar xs = xs0\ntwo(&xs[i], &xs[j])\nreturn 0\n}"
);
// `[decide.changing-call-reads]`: a core changing call reads its arguments before it changes
// its receiver.
ok!(
    one_place_changing_call_reads_receiver_ok,
    "decide.changing-call-reads",
    "fn f(xs0: [int]) -> int {\nvar xs = xs0\nxs.push(xs.count)\nxs.push(xs[0])\nreturn xs.count\n}"
);
bad!(
    one_place_own_function_still_refused_bad,
    "decide.changing-call-reads",
    codes::OVERLAPPING_PLACES,
    "fn add(xs: inout [int], k: int) { xs.push(k) }\nfn f(xs0: [int]) -> int {\nvar xs = xs0\nadd(&xs, xs.count)\nreturn 0\n}"
);
ok!(
    capture_reads_other_place_ok,
    "decide.capture",
    "fn apply(a: inout int, f: (int) -> int) { a = f(a) }\nfn f(k: int) -> int {\nvar a = 1\napply(&a, (x) => x + k)\nreturn a\n}"
);
bad!(
    capture_counts_as_read_bad,
    "decide.capture",
    codes::OVERLAPPING_PLACES,
    "fn apply(a: inout int, f: (int) -> int) { a = f(a) }\nfn f() -> int {\nvar a = 1\napply(&a, (x) => x + a)\nreturn a\n}"
);

// ---- [inout.lifetime] and [inout.pass-on] ----

ok!(
    lifetime_parts_of_it_ok,
    "inout.lifetime",
    &with("fn g(r: inout R) -> int {\nlet n = r.f\nr.f = n + 1\nreturn r.f\n}")
);
ok!(
    lifetime_read_in_lambda_ok,
    "inout.lifetime",
    "fn g(n: inout int, xs: [int]) -> [int] {\nreturn xs.map((x) => x + n)\n}"
);
// `[decide.inout-copies]`: storing or returning an `inout` parameter's value copies it.
ok!(
    lifetime_copies_ok,
    "decide.inout-copies",
    &with("fn g(r: inout R) -> [R] {\nlet copy = r\nvar other = copy\nother = r\nreturn [r, copy, other]\n}")
);
bad!(
    lifetime_copies_place_still_ends_bad,
    "decide.inout-copies",
    codes::ASSIGN_CAPTURED,
    "fn g(n: inout int, xs: [int]) -> [int] {\nreturn xs.map((x) => {\nn = x\nreturn x\n})\n}"
);
bad!(
    lifetime_lambda_assigns_bad,
    "inout.lifetime",
    codes::ASSIGN_CAPTURED,
    "fn g(n: inout int, xs: [int]) -> [int] {\nreturn xs.map((x) => {\nn = x\nreturn x\n})\n}"
);
ok!(
    pass_on_ok,
    "inout.pass-on",
    &with("fn g(r: inout R) {\ntouch(&r)\nbump(&r.f)\n}")
);
bad!(
    pass_on_twice_bad,
    "inout.pass-on",
    codes::OVERLAPPING_PLACES,
    &with("fn g(a: inout P) {\ntouch3(&a, &a)\n}")
);
bad!(
    pass_on_in_lambda_bad,
    "inout.pass-on",
    codes::ASSIGN_CAPTURED,
    "fn bump(n: inout int) { n += 1 }\nfn g(n: inout int, xs: [int]) -> [int] {\nreturn xs.map((x) => {\nbump(&n)\nreturn x\n})\n}"
);

#[test]
fn a_refused_let_in_one_function_does_not_hide_the_next() {
    let c = common::run("fn a() -> int {\nlet x: int\nreturn x\n}\nfn b() -> int {\nlet y: int\nreturn y\n}");
    let n = c.codes().iter().filter(|&&k| k == codes::NOT_ASSIGNED).count();
    assert_eq!(n, 2, "{:?}", c.codes());
}

// ---- [inout.one-place] a write through a map entry whose value passes the map as inout ----
const REM: &str = "fn rem(m: inout [String: int]) -> int {\n  m.remove(\"a\")\n  return 1\n}\n";
ok!(
    one_place_map_write_value_after_ok,
    "inout.one-place",
    &format!(
        "{REM}fn f() -> int {{\n  var m: [String: int] = [\"a\": 10]\n  var other: [String: int] = []\n  m[\"a\", default: 5] += rem(&other)\n  let k = rem(&m)\n  m[\"a\", default: 5] += k\n  return m[\"a\", default: 99]\n}}"
    )
);
bad!(
    one_place_map_write_value_bad,
    "inout.one-place",
    codes::OVERLAPPING_PLACES,
    &format!(
        "{REM}fn f() -> int {{\n  var m: [String: int] = [\"a\": 10]\n  m[\"a\", default: 5] += rem(&m)\n  return m[\"a\", default: 99]\n}}"
    )
);
bad!(
    one_place_map_write_set_bad,
    "inout.one-place",
    codes::OVERLAPPING_PLACES,
    "record S { m: [String: int] }\nfn rems(s: inout S) -> int {\n  s.m.remove(\"a\")\n  return 1\n}\nfn f(q: S) -> int {\n  var s = q\n  s.m[\"a\", default: 5] = rems(&s)\n  return 0\n}"
);

// ---- aBwZak (leaf): a read keyed by a Program name, narrowed by `!= none` ----
//
// [absent.narrowing-places] enumerates what a test opens on: "such names, paths or constants" —
// a local name, a parameter, a field path, a constant. A Program name (a bare identifier that
// resolves to `Res::Name`) is declared once and never assigned ([name.once]), so it opens a read
// like the others: the ruling of 2026-12-11 widened the rule to it.

macro_rules! prog {
    ($tail:literal) => {
        concat!(
            "name Col<T in f64, String> shared\ntype Row = [Col<T>: T]\n",
            "pub builder B { num: [Col<f64>: int], keep: (Row) -> bool, calc: [Col<T>: (Row) -> T?] }\n",
            "pub language B {}\n",
            "pub let p = B()",
            $tail
        )
    };
}

// P2, the leaf's shape, minimal, narrowed to a regression by the ruling of 2026-12-11: a `!= none`
// test opens the reads keyed by the Program names `a` and `b` ([absent.narrowing-places]), and the
// `else` branch gives a plain value, so the line checks end to end. It calls `.keep`, which the
// builder requires (A064 without it).
ok!(
    abwzak_name_key_narrows_ok,
    "absent.narrowing-places",
    prog!(
        ".num(a, 1).num(b, 2).keep((r) => r[a] != none).calc(c, (r) => if r[a] != none && r[b] != none { r[a] * r[b] } else { 0.0 })"
    )
);

// P3: the same body in a module function with local keys: the key is a local, the test opens the
// read, and the declared return type gives `none` a place.
ok!(
    abwzak_probe_local_keys_module_fn,
    "absent.narrowing-places",
    "fn f(m: [String: f64], k1: String, k2: String) -> f64? {\n  if m[k1] != none && m[k2] != none { return m[k1] * m[k2] }\n  return none\n}"
);

// P1: a Program lambda with a literal key: the lambda context is innocent; the name key is what
// does not open.
ok!(
    abwzak_probe_literal_key_in_program,
    "absent.narrowing-places",
    "pub builder B { sift: ([String: f64]) -> bool }\npub language B {}\npub let p = B().sift((m) => if m[\"k\"] != none { m[\"k\"] > 1.0 } else { false })"
);

// P4: a top-level constant as a map key: the checker does not narrow only locals — constants
// narrow too.
ok!(
    abwzak_probe_constant_keys_module_fn,
    "absent.narrowing-places",
    "let K: String = \"k\"\nlet J: String = \"j\"\nfn f(m: [String: f64]) -> f64? {\n  if m[K] != none && m[J] != none { return m[K] * m[J] }\n  return none\n}"
);

// P6 (workaround, checks today): the dogfood's shape: `unwrap` opens the name-keyed reads inside
// the lambda (examples/data-desk/roastery.bench writes it this way).
ok!(
    abwzak_probe_unwrap_name_key_ok,
    "absent.unwrap",
    prog!(".num(a, 1).num(b, 2).keep((r) => r[a] != none).calc(c, (r) => unwrap(r[a], r[b], (x, y) => x * y))")
);

// P5 (leaf o3xNyG, now fixed): binding the name to a typed local and reading by the local works
// inside a Program lambda. A typed name is a name of its kind (`[typed.is-a-name]`), so a
// `Col<f64>` local fits a place typed `Col` (`[decide.name-vs-local]`) and `r[k]` is an `f64?`
// (`[typed.read]`). This test pinned the old A066 refusal; o3xNyG changes it on purpose.
ok!(
    abwzak_probe_bound_typed_local_key,
    "absent.narrowing-places",
    prog!(
        ".num(a, 1).keep((r) => r[a] != none).calc(c, (r) => {\nlet k: Col<f64> = a\nif r[k] != none { return r[k] * 2.0 }\nreturn 0.0\n})"
    )
);

// P7 (leaf ry7xe3, now fixed): a bare `none` in a `[Col<T>: (Row) -> T?]` lambda's body is the
// step's declared return type giving it a place ([typed.declaring-field]: such a lambda "may give
// nothing"), so the body is checked against it: `return none` gives nothing, and the name's type
// comes from the lambda's other results. This test pinned the old A034 refusal; ry7xe3 changes it
// on purpose.
ok!(
    abwzak_probe_none_in_calc_lambda,
    "absent.narrowing-places",
    prog!(".num(a, 1).keep((r) => r[a] != none).calc(c, (r) => {\nif r[a] == none { return none }\nreturn 0.0\n})")
);

// ---- ry7xe3 (leaf): a bare `none` in a `(Row) -> T?` Program lambda ----
//
// The lambda body is checked against the step's declared return type when the step declares one
// ([typed.declaring-field]): a `none` branch gives nothing, the join of the branches widens to the
// optional, and the name takes the inner type. A `none` where the step's return is no optional, or
// in a lambda no place types, is still refused.

// The aBwZak leaf's own line: an `if` with a value in one branch and `none` in the other.
ok!(
    ry7xe3_else_none_ok,
    "decide.inference",
    prog!(
        ".num(bags, 1).num(price, 2).keep((r) => r[bags] != none && r[price] != none).calc(c, (r) => if r[bags] != none && r[price] != none { r[bags] * r[price] } else { none })"
    )
);

// A `match` arm giving `none` joins like an `if` branch does.
ok!(
    ry7xe3_match_arm_none_ok,
    "decide.inference",
    "name Tag<T in String> shared\ntype Row2 = [Tag<T>: T]\npub builder S { str: [Tag<String>: String], keep: (Row2) -> bool, calc: [Tag<T>: (Row2) -> T?] }\npub language S {}\npub let p = S().str(s, \"x\").keep((r) => r[s] != none).calc(c, (r) => if r[s] != none { match r[s] {\n\"x\" => \"x\"\n_ => none\n} } else { none })"
);

// A `return` through parentheses gives nothing too, as the branches' `(none)` does.
ok!(
    ry7xe3_paren_return_none_ok,
    "decide.inference",
    prog!(".num(a, 1).keep((r) => r[a] != none).calc(c, (r) => {\nif r[a] == none { return (none) }\nreturn 0.0\n})")
);

// The same join reaches a `let` inside the lambda: the `none` branch makes the local optional.
ok!(
    ry7xe3_let_none_branch_ok,
    "decide.inference",
    prog!(
        ".num(a, 1).keep((r) => r[a] != none).calc(c, (r) => {\nlet y = if r[a] != none { 0.0 } else { none }\nreturn y ?? 0.0\n})"
    )
);

// A bare `none` where the step declares a non-optional return is still refused: the declared
// return says nothing may give nothing.
bad!(
    ry7xe3_non_optional_return_none_bad,
    "decide.inference",
    codes::NEEDS_TYPE,
    "name Col<T in f64, String> shared\ntype Row = [Col<T>: T]\npub builder D { num: [Col<f64>: int], calc2: [Col<T>: (Row) -> T] }\npub language D {}\npub let q = D().num(a, 1).calc2(c, (r) => {\nif r[a] == none { return none }\nreturn 0.0\n})"
);

// The giving does not leak into a nested lambda no place types: a `map` lambda inside a calc
// lambda still finds its `none` with no place (and `map` still cannot tell its result).
bad!(
    ry7xe3_inner_map_lambda_bad,
    "decide.inference",
    codes::MISMATCH,
    prog!(".num(a, 1).keep((r) => r[a] != none).calc(c, (r) => [1, 2].map((x) => if x > 1 { x } else { none }))")
);

// A lambda whose place says a plain (non-optional) return still refuses `none` in its branches.
bad!(
    ry7xe3_keep_lambda_none_bad,
    "decide.inference",
    codes::MISMATCH,
    prog!(".num(a, 1).keep((r) => if r[a] != none { true } else { none })")
);

// ---- the narrowing of a Program name key (leaf aBwZak): the tests above pin the rule; these
// hold it to its edges. Each name is declared once and never assigned ([name.once]), so a test
// opens its read like it opens a local's or a constant's.

// One name tested does not open the other's read: the two reads are different places.
bad!(
    abwzak_name_key_one_tested_bad,
    "absent.narrowing-places",
    codes::NOT_NARROWED,
    prog!(
        ".num(a, 1).num(b, 2).keep((r) => r[a] != none).calc(c, (r) => if r[a] != none { r[a] * r[b] } else { 0.0 })"
    )
);

// A name narrowed in one branch is not narrowed in the other, nor after the `if`.
bad!(
    abwzak_name_key_else_bad,
    "absent.narrowing-places",
    codes::NOT_NARROWED,
    prog!(".num(a, 1).keep((r) => r[a] != none).calc(c, (r) => if r[a] != none { r[a] * 2.0 } else { r[a] * 3.0 })")
);
bad!(
    abwzak_name_key_after_if_bad,
    "absent.narrowing-places",
    codes::NOT_NARROWED,
    prog!(
        ".num(a, 1).keep((r) => r[a] != none).calc(c, (r) => {\nif r[a] != none { return r[a] * 2.0 }\nreturn r[a] * 3.0\n})"
    )
);

// A key that CAN change still ends the narrowing: a local re-assigned between the test and the
// use is no [name.once] name, and the rule stops at it.
bad!(
    abwzak_local_key_reassigned_bad,
    "absent.narrowing-places",
    codes::NOT_NARROWED,
    "fn f(m: [String: f64]) -> f64? {\nvar k = \"a\"\nif m[k] != none { k = \"b\"\nreturn m[k] * 2.0 }\nreturn 0.0\n}"
);

// A name of the wrong kind is no key of the map: the name place refuses it before any narrowing.
bad!(
    abwzak_name_wrong_kind_bad,
    "absent.narrowing-places",
    codes::NAME_UNKNOWN,
    "name Col<T in f64, String> shared\nname Tag<T in String> shared\ntype Row = [Col<T>: T]\npub builder B { num: [Col<f64>: int], tag: [Tag<String>: int], keep: (Row) -> bool, calc: [Col<T>: (Row) -> T?] }\npub language B {}\npub let p = B().num(a, 1).tag(t, 1).keep((r) => r[a] != none).calc(c, (r) => if r[t] != none { r[a] * 2.0 } else { 0.0 })"
);

// A narrowing does not leak across lambdas: one lambda's test opens nothing in another's body.
bad!(
    abwzak_name_key_no_leak_bad,
    "absent.narrowing-places",
    codes::NOT_NARROWED,
    prog!(
        ".num(a, 1).num(b, 2).keep((r) => r[a] != none).calc(c, (r) => if r[a] != none { r[a] * 2.0 } else { 0.0 }).calc(d, (r) => r[a] * 2.0)"
    )
);

// ---- a call of an optional function ----

const BOT: &str = "builder B { bot: ((int) -> int)? }\n";

ok!(
    narrowing_call_of_a_let_copy_ok,
    "absent.narrowing-places",
    &format!("{BOT}fn f(p: B) -> int {{\nlet g = p.bot\nif g != none {{ return g(1) }}\nreturn 0\n}}")
);
ok!(
    narrowing_call_of_a_let_copy_after_an_early_return_ok,
    "absent.narrowing-places",
    &format!("{BOT}fn f(p: B) -> int {{\nlet g = p.bot\nif g == none {{ return 0 }}\nreturn g(1)\n}}")
);
bad!(
    narrowing_call_of_an_untested_let_copy_bad,
    "absent.narrowing-places",
    codes::NOT_NARROWED,
    &format!("{BOT}fn f(p: B) -> int {{\nlet g = p.bot\nreturn g(1)\n}}"),
    "`g` may be `none`"
);

/// An optional function type is written with its parentheses: `(int) -> int?` is another type.
#[test]
fn an_optional_function_type_is_shown_with_its_parentheses() {
    common::refuses_with(
        &format!("{BOT}fn f(p: B) -> int {{\nlet x: int = p.bot\nreturn x\n}}"),
        codes::MISMATCH,
        "`((int) -> int)?`",
    );
}
