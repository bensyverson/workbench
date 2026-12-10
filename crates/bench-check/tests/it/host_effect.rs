//! HOST.md `[host.effect]`, `[host.outcome-port]`, `[host.outcome-needed]`: a request such as `Save` leaves on one
//! event output and its outcome (`Saved`) comes back on one event input (A098), a request is never an input and an
//! outcome never an output (A099), and an outcome's cases share no names with other inputs (A072 does not apply).

use bench_check::*;

fn program(decls: &str, params: &str, state: &str) -> String {
    format!(
        "bench 1\nuse host {{ Save, Saved, Refusal }}\n{decls}\nrecord St {{ {state} }}\npub builder B {{ n: int = 1 }}\n\
         pub language B {{\n  fn init(p: B) -> St {{ return St() }}\n  fn step(st: inout St, p: B{params}) {{ }}\n}}\n"
    )
}

fn codes_of(text: &str) -> Vec<String> {
    check_source(text)
        .diagnostics
        .iter()
        .map(|d| d.diagnostic.code.to_string())
        .collect()
}

#[track_caller]
fn ok(decls: &str, params: &str, state: &str) {
    let text = program(decls, params, state);
    let c = check_source(&text);
    assert!(c.ok(), "{text}\n{:?}", c.diagnostics);
}

#[track_caller]
fn refused(code: &str, decls: &str, params: &str, state: &str) {
    let got = codes_of(&program(decls, params, state));
    assert!(got.contains(&code.to_string()), "{code} for {params} {state}: {got:?}");
}

const PAIR: &str = ", asks: inout [Save max 2], answers: [Saved max 4]";

#[test]
fn a_request_output_with_its_outcome_input_checks() {
    ok("", PAIR, "");
}

#[test]
fn the_package_names_are_used_as_values() {
    let text = "bench 1\nuse host { Save, Saved, Refusal }\nrecord St { said: String = \"\" }\npub builder B { n: int = 1 }\n\
         pub language B {\n  fn init(p: B) -> St { return St() }\n\
         fn step(st: inout St, p: B, asks: inout [Save max 2], answers: [Saved max 4]) {\n\
           asks.push(Save(name: \"a.csv\", media: \"text/csv\", bytes: Bytes(count: 3)))\n\
           for a in answers {\n\
             match a {\n\
               .done(request) => st.said = request.name\n\
               .refused(request, why) => { if why == Refusal.declined { st.said = request.name } }\n\
               .failed(request, why) => st.said = why\n\
             }\n\
           }\n\
         }\n}\n";
    let c = check_source(text);
    assert!(c.ok(), "{:?}", c.diagnostics);
}

#[test]
fn a_request_output_with_no_outcome_input_is_a098() {
    refused("A098", "", ", asks: inout [Save max 2]", "");
    // a last-n list is no input of the outcomes either: a union list keeps every one
    refused("A098", "", ", asks: inout [Save max 2], answers: Saved? = none", "");
}

#[test]
fn two_outputs_of_one_request_or_two_inputs_of_one_outcome_are_a098() {
    refused(
        "A098",
        "",
        ", one: inout [Save max 2], two: inout [Save max 2], answers: [Saved max 4]",
        "",
    );
    refused(
        "A098",
        "",
        ", asks: inout [Save max 2], one: [Saved max 4], two: [Saved max 4]",
        "",
    );
}

#[test]
fn a_request_taken_as_an_input_is_a099() {
    refused("A099", "", ", wanted: [Save max 2]", "");
    refused("A099", "", ", wanted: Save? = none", "");
    refused("A099", "", ", wanted: [Save last 1]", "");
}

#[test]
fn an_outcome_given_as_an_output_is_a099() {
    refused("A099", "", ", given: inout [Saved max 2]", "");
    refused("A099", "", "", "out last: Saved? = none");
    // the same field kept in the state and not given out is fine
    ok("", "", "last: Saved? = none");
}

#[test]
fn an_outcome_s_cases_clash_with_no_other_input() {
    // `done` is a case of `Saved`, of the Program's own union, and the name of a port
    ok(
        "union Todo { done(index: int), added(title: String) }",
        ", asks: inout [Save max 2], answers: [Saved max 4], todos: [Todo max 4]",
        "",
    );
    ok(
        "",
        ", asks: inout [Save max 2], answers: [Saved max 4], done: int = 0",
        "",
    );
    // and two unions of the Program's own still clash
    refused(
        "A072",
        "union Todo { done(index: int) }\nunion Other { done(index: int) }",
        ", a: [Todo max 4], b: [Other max 4]",
        "",
    );
}

#[test]
fn a_user_s_own_record_called_save_is_no_request() {
    let text = "bench 1\nrecord Save { name: String }\nrecord St { n: int = 0 }\npub builder B { n: int = 1 }\n\
         pub language B {\n  fn init(p: B) -> St { return St() }\n\
         fn step(st: inout St, p: B, wanted: [Save max 2], given: inout [Save max 2]) { }\n}\n";
    let c = check_source(text);
    assert!(c.ok(), "{:?}", c.diagnostics);
}
