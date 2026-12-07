//! Review probes for the borrow leaf (0b30393d): shapes that try to make a borrowed value outlive
//! or outlast its owner.

use crate::lir_common::*;
use bench_rt::Budget;

const B: Budget = Budget {
    steps: 400_000,
    depth: 60,
    cells: 400_000,
};

fn agrees(src: &str) {
    let pipeline = bench_lir::pass::default_pipeline();
    if let Err(e) = parity_passes(src, B, &pipeline) {
        panic!("{src}\n  after {}: {}", e.pass, e.detail);
    }
}

/// The write-back stores into a moved-out place only because the checker keeps every other name
/// off it for the call: these shapes must stay refused.
fn refused_a051(src: &str) {
    let c = bench_check::check_source(&format!("bench 1\n{src}\n"));
    assert!(
        c.diagnostics.iter().any(|d| d.diagnostic.code == "A051"),
        "{src}: expected A051, got {:?}",
        c.diagnostics.first()
    );
}

const E: &str = "union E { a(s: String), b(xs: [String]), c }\nfn mk(n: int) -> E { if n > 1 { return .b(xs: [\"m\" + \"k\", \"z\"]) }\nif n > 0 { return .a(s: \"a\" + \"b\") }\nreturn .c }\n";

#[test]
fn p01_return_payload_of_temp_subject() {
    agrees(&format!(
        "{E}fn g(n: int) -> String {{ match mk(n) {{\n.a(s) => {{ return s }}\n.b(xs) => {{ return xs[0] }}\n.c => {{ return \"\" }}\n}} }}\nfn main() -> String {{ return g(0) + g(1) + g(2) }}"
    ));
}

#[test]
fn p02_break_continue_payload_of_temp_subject() {
    agrees(&format!(
        "{E}fn main() -> [String] {{ var out: [String] = []\nfor i in 0 ..< 4 {{ match mk(i) {{\n.a(s) => {{ out.push(s)\ncontinue }}\n.b(xs) => {{ out.push(xs[1])\nbreak }}\n.c => {{ }}\n}} }}\nreturn out }}"
    ));
}

#[test]
fn p03_store_payload_into_record_list_after_owner_gone() {
    agrees(&format!(
        "{E}record H {{ keep: [String], one: String }}\nfn main() -> H {{ var h = H(keep: [], one: \"\")\nfor i in 0 ..< 3 {{ match mk(i) {{\n.a(s) => {{ h.one = s\nh.keep.push(s) }}\n.b(xs) => {{ h.keep = xs\nh.one = xs[0] }}\n.c => {{ }}\n}} }}\nreturn h }}"
    ));
}

#[test]
fn p04_for_alias_through_record_field() {
    agrees(
        "record R { items: [String], other: [String] }\nfn go(r: inout R) -> int { var n = 0\nfor x in r.items { r.items = []\nr.other.push(x)\nn += 1 }\nreturn n }\nfn main() -> (R, int) { var r = R(items: [\"a\" + \"b\", \"c\" + \"d\"], other: [])\nlet n = go(&r)\nreturn (r, n) }",
    );
}

#[test]
fn p05_for_over_param_list_while_inout_other_part() {
    agrees(
        "record R { items: [String], other: [String] }\nfn go(xs: [String], o: inout [String]) -> int { var n = 0\nfor x in xs { o.push(x)\no = []\no.push(x)\nn += 1 }\nreturn n }\nfn main() -> (R, int) { var r = R(items: [\"a\" + \"b\", \"c\" + \"d\"], other: [])\nlet n = go(r.items, &r.other)\nreturn (r, n) }",
    );
}

#[test]
fn p06_inout_index_local_shared_is_refused() {
    refused_a051(
        "fn f(a: inout String, i: inout int) { a = a + \"!\"\ni = 0 }\nfn main() -> ([String], int) { var xs = [\"a\" + \"b\", \"c\" + \"d\"]\nvar i = 1\nf(&xs[i], &i)\nreturn (xs, i) }",
    );
}

#[test]
fn p07_two_inout_same_list_is_refused() {
    refused_a051(
        "fn f(a: inout String, b: inout String) { a = a + b\nb = \"z\" + \"z\" }\nfn main() -> [String] { var xs = [\"a\" + \"b\", \"c\" + \"d\"]\nf(&xs[0], &xs[1])\nreturn xs }",
    );
}

#[test]
fn p08_two_inout_same_record_fields() {
    agrees(
        "record R { a: String, b: [String] }\nfn f(a: inout String, b: inout [String]) { b.push(a)\na = \"q\" + \"q\" }\nfn main() -> R { var r = R(a: \"a\" + \"b\", b: [])\nf(&r.a, &r.b)\nf(&r.a, &r.b)\nreturn r }",
    );
}

#[test]
fn p09_inout_value_arg_from_sibling_field() {
    agrees(
        "record R { a: [String], b: [String] }\nfn f(a: inout [String], b: [String]) { a.push(b[0])\na = a + b }\nfn main() -> R { var r = R(a: [\"a\" + \"b\"], b: [\"c\" + \"d\"])\nf(&r.a, r.b)\nf(&r.a, r.b)\nreturn r }",
    );
}

#[test]
fn p10_inout_value_arg_from_shared_block() {
    agrees(
        "record R { a: [String], b: [String] }\nfn f(a: inout [String], b: [String]) { a.push(\"x\" + \"y\")\na.push(b[0]) }\nfn main() -> R { let s = [\"a\" + \"b\"]\nvar r = R(a: s, b: s)\nf(&r.a, r.b)\nf(&r.a, r.b)\nreturn r }",
    );
}

#[test]
fn p11_failing_callee_write_back() {
    agrees(
        "fn grow(xs: inout [String], ys: inout [String]) -> int fails { xs.push(\"g\" + \"o\")\nys = xs\nif xs.count > 1 { fail(\"big\") }\nreturn 0 }\nfn main() -> ([String], [String], int) { var a = [\"s\" + \"t\"]\nvar b = [\"u\" + \"v\"]\nlet r = match grow(&a, &b) {\n.ok(v) => 0\n.failed(e) => 5\n}\nlet q = match grow(&a, &b) {\n.ok(v) => 0\n.failed(e) => 6\n}\nreturn (a, b, r + q) }",
    );
}

#[test]
fn p12_lambda_captures_borrowed() {
    agrees(
        "fn main() -> String { var xs = [\"a\" + \"b\", \"c\" + \"d\"]\nlet s = xs[0]\nlet f = (t: String) => t + s\nxs = []\nreturn f(\"q\") }",
    );
}

#[test]
fn p13_let_borrow_then_owner_replaced_in_loop() {
    agrees(
        "record R { name: String, tags: [String] }\nfn main() -> String { var out = \"\"\nvar r = R(name: \"n\" + \"m\", tags: [\"t\" + \"1\"])\nfor i in 0 ..< 3 { let a = r.tags\nr = R(name: out + \"x\", tags: [\"t\" + \"2\"])\nout = out + a[0] + r.tags[0] }\nreturn out }",
    );
}

#[test]
fn p14_declare_then_set_in_loop() {
    agrees(
        "fn main() -> String { var out = \"\"\nfor i in 0 ..< 3 { let a = if i > 0 { [\"x\" + \"y\", out] } else { [\"a\" + \"b\"] }\nlet b = a[0]\nout = out + b + a[a.count - 1] }\nreturn out }",
    );
}

#[test]
fn p15_nested_for_alias() {
    agrees(
        "fn main() -> int { var g = [[\"a\" + \"b\"], [\"c\" + \"d\", \"e\"]]\nvar n = 0\nfor row in g { for x in row { g[0] = []\ng.push(row)\nn += x.units.count } }\nreturn n + g.count }",
    );
}

#[test]
fn p16_for_over_param_with_callee_changing_caller_alias_is_refused() {
    refused_a051(
        "fn clear(xs: inout [String]) { xs = [] }\nfn total(xs: [String], ys: inout [String]) -> int { var n = 0\nfor x in xs { clear(&ys)\nys.push(x)\nn += x.units.count }\nreturn n }\nfn main() -> ([String], int) { var a = [\"a\" + \"b\", \"c\" + \"d\"]\nlet n = total(a, &a)\nreturn (a, n) }",
    );
}

const U: &str = "union E { a(s: String), b(xs: [String]), c }\nrecord H { e: E, o: E?, l: [E] }\n";

#[test]
fn p17_match_on_list_item_and_field_and_unwrap() {
    agrees(&format!(
        "{U}fn pick(h: H, i: int) -> String {{ var out = \"\"\nmatch h.l[i] {{\n.a(s) => {{ let t = s\nout = out + t }}\n.b(xs) => {{ for x in xs {{ out = out + x }} }}\n.c => {{ }}\n}}\nmatch h.e {{\n.a(s) => {{ out = out + s }}\n.b(xs) => {{ out = out + xs[0] }}\n.c => {{ }}\n}}\nif h.o != none {{ match h.o {{\n.a(s) => {{ out = out + s }}\n.b(xs) => {{ out = out + xs[0] }}\n.c => {{ }}\n}} }}\nreturn out }}\nfn main() -> String {{ let h = H(e: .a(s: \"e\" + \"1\"), o: .b(xs: [\"o\" + \"1\"]), l: [.a(s: \"l\" + \"0\"), .b(xs: [\"l\" + \"1\", \"l\" + \"2\"]), .c])\nreturn pick(h, 0) + pick(h, 1) + pick(h, 2) }}"
    ));
}

#[test]
fn p18_match_on_written_list_item_changed_in_arm() {
    agrees(&format!(
        "{U}fn main() -> String {{ var l: [E] = [.a(s: \"l\" + \"0\"), .b(xs: [\"l\" + \"1\", \"l\" + \"2\"])]\nvar out = \"\"\nfor i in 0 ..< 2 {{ match l[i] {{\n.a(s) => {{ l[i] = .c\nl.truncate(0)\nout = out + s }}\n.b(xs) => {{ l = []\nout = out + xs[1] + xs[0] }}\n.c => {{ }}\n}} }}\nreturn out }}"
    ));
}

#[test]
fn p19_let_in_while_test_and_try() {
    agrees(
        "fn pos(xs: [String], k: int) -> String fails { if k >= xs.count { fail(\"end\") }\nreturn xs[k] }\nfn all(xs: [String]) -> String { var k = 0\nvar out = \"\"\nwhile k < xs.count { let r = match pos(xs, k) {\n.ok(v) => v\n.failed(e) => \"?\"\n}\nlet again = r\nout = out + again\nk += 1 }\nreturn out }\nfn main() -> String { return all([\"a\" + \"b\", \"c\" + \"d\"]) }",
    );
}

#[test]
fn p20_return_borrowed_item_from_held_loop() {
    agrees(
        "fn find(xs: [String], w: String) -> String { for x in xs { if x == w { return x } }\nreturn \"\" }\nfn main() -> String { var out = \"\"\nfor i in 0 ..< 3 { out = out + find([\"a\" + \"b\", \"c\" + \"d\", out], \"cd\") }\nreturn out }",
    );
}

#[test]
fn p21_item_pushed_to_outer_via_closure_result() {
    agrees(
        "record R { items: [String] }\nfn main() -> (R, [String]) { var keep: [String] = []\nvar r = R(items: [\"a\" + \"b\", \"c\" + \"d\"])\nfor x in r.items { keep.push(x)\nlet f = (y: String) => y + x\nkeep.push(f(\"!\")) }\nr.items = []\nreturn (r, keep) }",
    );
}
