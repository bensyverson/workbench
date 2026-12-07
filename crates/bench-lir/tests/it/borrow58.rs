//! The lowering's borrows (own.rs): an `inout` write-back drops nothing (the slot it fills was
//! moved out), and a value read from an owner nothing writes while it is used takes no count (a
//! `match` subject that is a parameter, an arm's payload, a `let` of such a value, a `for` item).
//! Each shape has a count check on the lowering's own output (no passes), and programs where the
//! owner is changed or dropped while the borrowed value is live, held to bench-eval with no block
//! live after each result, after the lowering and after every pass.

use crate::lir_common::*;
use crate::run_common::*;
use bench_lir::{Operand, Stmt};
use bench_rt::Budget;

const B: Budget = Budget {
    steps: 400_000,
    depth: 60,
    cells: 400_000,
};

/// The `dup` and `drop` statements of a local (a constant's are no-ops: it is immortal) in the
/// lowered (no passes) LIR of the function named `name`.
fn counts(src: &str, name: &str) -> (usize, usize) {
    let c = checked(src);
    let p = lowered(&c, "main").unwrap_or_else(|e| panic!("{src}: {e}"));
    let lir = bench_lir::lower::lower_with(&p, &["main"], bench_lir::region::DATA_BASE, &[])
        .unwrap_or_else(|e| panic!("{src}: {e}"));
    let prefix = format!("{name}#");
    let f = lir
        .funcs
        .iter()
        .find(|f| f.name.starts_with(&prefix))
        .unwrap_or_else(|| panic!("no function {name}"));
    let mut n = (0, 0);
    for s in f.blocks.iter().flatten() {
        match s {
            Stmt::Dup(Operand::Local(_)) => n.0 += 1,
            Stmt::Drop {
                value: Operand::Local(_),
                ..
            } => n.1 += 1,
            _ => {}
        }
    }
    n
}

fn agrees(src: &str) {
    let pipeline = bench_lir::pass::default_pipeline();
    if let Err(e) = parity_passes(src, B, &pipeline) {
        panic!("{src}\n  after {}: {}", e.pass, e.detail);
    }
}

// ---- (1) the inout write-back ----

const PUSH: &str = "fn add(xs: inout [String], s: String) { xs.push(s) }\n";

#[test]
fn an_inout_write_back_drops_nothing() {
    // Before: one drop per write-back (always of null). After: only the scope's, once per way
    // out (the `return`, and the function's fallthrough after it).
    let src = format!(
        "{PUSH}fn main() -> int {{ var xs: [String] = []\nadd(&xs, \"a\")\nadd(&xs, \"b\")\nreturn xs.count }}"
    );
    assert_eq!(counts(&src, "main"), (0, 2));
}

#[test]
fn an_inout_write_back_through_fields_items_and_entries_agrees() {
    for body in [
        // A record field, a list item and an item of a field's list, each written back twice.
        "record S { names: [String], rows: [[String]] }\nfn main() -> (S, [[String]]) { var st = S(names: [], rows: [[\"z\" + \"z\"], []])\nvar ls = [[\"p\" + \"q\"], []]\nadd(&st.names, \"a\" + \"b\")\nadd(&st.rows[1], \"c\" + \"d\")\nadd(&ls[1], \"e\" + \"f\")\nadd(&st.names, st.rows[0][0])\nadd(&ls[1], st.names[0])\nreturn (st, ls) }",
        // The place's old value is dropped by the callee (it replaces the whole list).
        "fn reset(xs: inout [String]) { xs = [\"n\" + \"ew\"] }\nfn main() -> [String] { var xs = [\"o\" + \"ld\"]\nlet keep = xs\nreset(&xs)\nreset(&xs)\nreturn xs + keep }",
        // A failing callee: the place comes back on the failure too.
        "fn grow(xs: inout [String]) -> int fails { xs.push(\"g\" + \"o\")\nif xs.count > 1 { fail(\"big\") }\nreturn 0 }\nfn main() -> ([String], int) { var a = [\"s\" + \"t\"]\nlet r = match grow(&a) {\n.ok(v) => 0\n.failed(e) => 5\n}\nreturn (a, r) }",
    ] {
        agrees(&format!("{PUSH}{body}"));
    }
}

// ---- (2) a match on a parameter, and (4) its payloads ----

const E: &str = "union E { a(s: String), b(xs: [String]), c }\n";

#[test]
fn a_match_on_a_parameter_counts_nothing() {
    // Before: a dup of the subject (the IR's `let` of it) and of each payload, and their drops.
    let src = format!(
        "{E}fn f(e: E) -> int {{ match e {{\n.a(s) => {{ let t = s\nif t == \"x\" {{ return 1 }}\nreturn 2 }}\n.b(xs) => {{ return xs.count }}\n.c => {{ return 0 }}\n}} }}\nfn main() -> int {{ return f(.a(s: \"x\")) }}"
    );
    assert_eq!(counts(&src, "f"), (0, 0));
}

#[test]
fn a_matched_value_changed_while_its_payload_is_live_agrees() {
    for body in [
        // The parameter's owner is an owned temporary, dropped after the call.
        "fn f(e: E) -> String { match e {\n.a(s) => { let t = s\nreturn t + t }\n.b(xs) => { return xs[0] }\n.c => { return \"\" }\n} }\nfn main() -> String { return f(.a(s: \"x\" + \"y\")) + f(.b(xs: [\"p\" + \"q\"])) + f(.c) }",
        // An inout subject written in the arm while its payload is used after.
        "fn g(v: inout E) -> String { match v {\n.a(s) => { v = .c\nlet t = s\nv = .a(s: \"w\" + \"x\")\nreturn t + \"!\" }\n.b(xs) => { v = .c\nreturn xs[0] }\n.c => { return \"\" }\n} }\nfn main() -> (String, E) { var v: E = .a(s: \"o\" + \"ld\")\nlet r = g(&v)\nvar u: E = .b(xs: [\"l\" + \"i\"])\nreturn (r + g(&u) + g(&v), u) }",
        // A local subject reassigned in the arm while its payload is used after.
        "fn main() -> String { var v: E = .a(s: \"o\" + \"ld\")\nmatch v {\n.a(s) => { v = .a(s: \"n\" + \"ew\")\nlet t = s\nv = .c\nreturn t + s }\n.b(xs) => { return \"\" }\n.c => { return \"\" }\n} }",
        // A subject made by a call: the payloads borrow the switch's temporary.
        "fn mk(n: int) -> E { if n > 0 { return .b(xs: [\"m\" + \"k\", \"z\"]) }\nreturn .a(s: \"a\" + \"b\") }\nfn main() -> String { var out = \"\"\nfor i in 0 ..< 3 { match mk(i) {\n.a(s) => { let t = s\nout = out + t }\n.b(xs) => { for x in xs { out = out + x } }\n.c => { }\n} }\nreturn out }",
    ] {
        agrees(&format!("{E}{body}"));
    }
}

// ---- (3) a for item ----

#[test]
fn a_for_item_of_a_parameter_counts_nothing() {
    // Before: a dup of the list held for the loop and of each item, and their drops.
    let src = "fn total(xs: [String]) -> int { var n = 0\nfor x in xs { if x == \"bc\" { n += 1 } }\nreturn n }\nfn main() -> int { return total([\"a\", \"bc\"]) }";
    assert_eq!(counts(src, "total"), (0, 0));
}

#[test]
fn a_for_item_of_a_written_list_keeps_the_held_count_only() {
    // The local list is written in the body, so the loop holds it; its items borrow the held list.
    let src = "fn main() -> int { var xs = [\"a\", \"b\"]\nvar n = 0\nfor x in xs { xs = []\nif x == \"b\" { n += 1 } }\nreturn n + xs.count }";
    let (dups, _) = counts(src, "main");
    assert_eq!(dups, 1, "only the held list takes a count");
}

#[test]
fn a_list_changed_while_its_item_is_live_agrees() {
    for src in [
        "fn main() -> (int, [String]) { var xs = [\"a\" + \"b\", \"c\" + \"d\"]\nvar n = 0\nfor x in xs { xs.push(x + \"!\")\nxs = [\"r\" + \"e\"]\nn += x.units.count\nxs.push(x) }\nreturn (n, xs) }",
        "fn main() -> String { var xs = [\"a\" + \"b\", \"c\" + \"d\", \"e\" + \"f\"]\nvar out = \"\"\nfor x in xs { let gone = xs.removeLast()\nout = out + x + gone\nxs.truncate(0) }\nreturn out }",
        "fn total(xs: [String]) -> int { var n = 0\nfor x in xs { let y = x\nn += y.units.count }\nreturn n }\nfn main() -> int { var xs = [\"a\" + \"b\"]\nlet n = total(xs)\nxs = []\nreturn n + total([\"c\" + \"d\"]) }",
        "fn main() -> int { var m = [[\"a\" + \"b\"], [\"c\" + \"d\", \"e\"]]\nvar n = 0\nfor row in m { m[0] = []\nfor x in row { m[1].push(x)\nn += x.units.count } }\nreturn n + m[1].count }",
    ] {
        agrees(src);
    }
}

// ---- a let of a borrowed value ----

#[test]
fn a_let_of_an_unwritten_owner_counts_nothing() {
    // Before: the let's dup and its drop at the scope's end.
    let src = "record R { name: String, n: int }\nfn f(r: R) -> int { let s = r.name\nlet t = s\nif t == s { return 1 }\nreturn 0 }\nfn main() -> int { return f(R(name: \"x\", n: 1)) }";
    assert_eq!(counts(src, "f"), (0, 0));
}

#[test]
fn a_let_of_a_written_owner_keeps_its_count() {
    // `s` reads `r`, which is written while `s` is live: `s` takes a count of its own.
    let src = "record R { name: String, n: int }\nfn main() -> int { var r = R(name: \"x\" + \"y\", n: 1)\nlet s = r.name\nr = R(name: \"z\", n: 2)\nreturn s.units.count + r.name.units.count }";
    agrees(src);
    let (dups, _) = counts(src, "main");
    assert!(dups >= 1, "the let of a written owner's field takes a count");
}
