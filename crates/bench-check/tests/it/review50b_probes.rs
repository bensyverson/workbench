//! Probes from the independent review of commit fdaf77af (rev50-mod2). Each is red on that commit
//! and names the rule it holds. A probe passes when the checker does what MODULES.md says.

use crate::common;

use bench_check::*;
use common::*;

/// A module whose `step` takes `$ports` after the state and the Program.
macro_rules! step {
    ($decls:literal, $ports:literal) => {
        concat!(
            "record Edit { at: int }\nunion Ev { a(x: int), b }\nrecord St { out level: f64 = 0.0, n: int }\n",
            $decls,
            "pub builder B { t: [int], c: [Col: (f64) -> f64] }\nname Col\npub language B {\n",
            "fn init(p: B) -> St { return St(n: 0) }\n",
            "fn step(st: inout St, p: B, ",
            $ports,
            ") { st.n += 1 }\n}\n"
        )
    };
}

// ---- [later.list]: "an event output of a union" is not in the language yet.

#[test]
fn later_list_an_event_output_of_a_union_is_not_in_the_language() {
    refuses(step!("", "sent: inout [Ev max 4]"), codes::PORT);
}

// ---- [port.union] / [settle.port-names]: a union port is "one event input per case, each named
// by its case", and port names are unique "inputs and outputs together".

#[test]
fn port_names_a_union_case_name_clashes_with_a_value_input() {
    refuses(step!("", "ev: [Ev max 8], a: int"), codes::PORT);
}

#[test]
fn port_names_two_union_ports_share_case_names() {
    refuses(step!("", "ev: [Ev max 8], more: [Ev max 2]"), codes::PORT);
}

// ---- [settle.port-items]: "A value input's type is any type with no function in it."

#[test]
fn port_items_a_list_of_numbers_with_max_is_a_value_input() {
    accepts(step!("", "xs: [f64 max 8]"));
}

#[test]
fn port_value_an_event_port_has_no_default() {
    // [port.value]: only a value input has a default and "need not be connected".
    refuses(step!("", "edits: [Edit max 4] = []"), codes::PORT);
}

// ---- [decide.build-only-code]: `reads` and `site` are "refused in code reachable from ... a
// builder's function". A lambda written in a Program's `let` is a builder's function and runs
// while the Program plays; today every top-level `let` is a build-time root, lambdas included.

#[test]
fn build_only_code_reads_reached_from_a_program_lambda_is_refused() {
    refuses(
        "name Col\npub builder B { t: [int], f: (f64) -> f64 }\npub language B {}\nfn h(f: (f64) -> f64) -> int { return reads(f, Col).count }\nlet p = B().t(1).f((x) => f64(h((y) => y)))",
        codes::BUILD_ONLY,
    );
}

// ---- [settle.kit-types]: `Site` and `Rng` are opaque. `.with(...)` rebuilds a record from its
// fields, so on an opaque kit type it is the same hand-made value A073 refuses for `Site(id: 1)`.

#[test]
fn kit_types_rng_with_is_refused() {
    refuses("fn f(r: Rng) -> Rng { return r.with(state: 3) }", codes::KIT_OPAQUE);
}

#[test]
fn kit_types_site_with_is_refused() {
    refuses("fn f(a: Site) -> Site { return a.with(id: 3) }", codes::KIT_OPAQUE);
}

// ---- [port.out] / [settle.mod-words]: `out` marks a field of the state, "only before a state
// field". A record that is not the state, and a builder, accept it silently.

#[test]
fn port_out_on_a_record_that_is_not_the_state_is_refused() {
    let c = run("record R { out x: int }\nfn f(r: R) -> int { return r.x }");
    assert!(!c.ok(), "`out` on a field of a record that is no state: accepted");
}

#[test]
fn port_out_on_a_builder_field_is_refused() {
    let c = run("builder B { out x: int }");
    assert!(!c.ok(), "`out` on a builder field: accepted");
}

// ---- [settle.optional-list]: "elsewhere a list type takes only `max`"; `min` is for builder
// fields. A port's list takes `max` or `last`, never `min`.

#[test]
fn optional_list_min_on_an_event_port_is_refused() {
    refuses(step!("", "edits: [Edit max 4 min 2]"), codes::PORT);
}
