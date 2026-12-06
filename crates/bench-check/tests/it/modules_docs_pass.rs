//! What the stage 2 dogfood legs had to guess and MODULES.md did not say
//! (`project/2026-12-05-stage2-dogfood-findings.md`, items 6 and 7), each pinned as the checker
//! behaves so the text states what is true.

use crate::common;

use bench_check::*;
use common::*;

/// `<Name>(<text>)` for a kind a Program declares runs in `init` (`[settle.name-from-text]`).
#[test]
fn a_name_from_text_may_run_in_init() {
    let _rule = "settle.name-from-text";
    accepts(
        "name Op\npub builder B { op: [new Op] }\nrecord St { cur: Op?, n: int }\npub language B {\nfn init(p: B) -> St { return St(cur: Op(\"a\"), n: 0) }\n}",
    );
}

/// A state record's construction omits its `out <port> = <path>` fields, and giving one is refused
/// (`[port.out-path]`); the pair is tested in `modules_ports.rs` (`port_out_path_ok`,
/// `port_out_path_given_bad`).
#[test]
fn a_derived_out_field_is_omitted_in_construction() {
    let _rule = "port.out-path";
    let state = |construct: &str| {
        format!(
            "record Osc {{ level: f64 }}\nrecord St {{ osc: Osc, out gain = osc.level }}\npub builder B {{ t: [int] }}\npub language B {{\nfn init(p: B) -> St {{ return {construct} }}\n}}"
        )
    };
    accepts(&state("St(osc: Osc(level: 0.5))"));
    refuses(&state("St(osc: Osc(level: 0.5), gain: 0.5)"), codes::LABEL);
}

/// A function reached through `use "<file>"` with no braces is `<file>.<f>(x)` only; the dot call
/// `x.<f>()` needs `<f>` as a bare name: imported in braces, or declared in the file.
#[test]
fn a_dot_call_needs_the_function_as_a_bare_name() {
    let _rule = "call.ufcs";
    let lib = [(
        "lib.bench",
        "pub fn double(x: int) -> int { return x * 2 }\npub fn other() -> int { return 1 }",
    )];
    program_accepts(
        "use \"lib.bench\" { double }\nfn f() -> int { return 2.double() }",
        &lib,
    );
    program_accepts("use \"lib.bench\"\nfn f() -> int { return lib.double(2) }", &lib);
    program_refuses(
        "use \"lib.bench\"\nfn f() -> int { return 2.double() }",
        &lib,
        codes::NO_FUNCTION,
    );
    program_refuses(
        "use \"lib.bench\" { other }\nfn f() -> int { return 2.double() }",
        &lib,
        codes::NO_FUNCTION,
    );
}

/// An empty cell of a typed row is a key the row does not hold: reading it gives `none`
/// (`[typed.generic-alias]`, `[decide.plain-read]`).
#[test]
fn an_empty_typed_cell_is_an_absent_key() {
    let _rule = "typed.generic-alias";
    let module = "name Key<T in f64, String, bool> shared\ntype Row = [Key<T>: T]\npub builder B { num: [Key<f64>: f64] }\npub language B {}\n";
    accepts(&format!(
        "{module}fn get(row: Row, c: Key<f64>) -> f64? {{ return row[c] }}\nfn has(row: Row, c: Key<f64>) -> bool {{ return row[c] != none }}"
    ));
    refuses(
        &format!("{module}fn get(row: Row, c: Key<f64>) -> f64 {{ return row[c] }}"),
        codes::NOT_NARROWED,
    );
}
