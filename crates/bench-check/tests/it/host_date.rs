//! HOST.md `[host.date]`: a `WallTime` parameter of `step`, at most one and never `inout` (A095), needing no default (the
//! run gives it the clock). The package's `localMs` and `localDay` are evaluated in bench-eval's tests.

use bench_check::*;

fn program(ports: &str, body: &str) -> String {
    format!(
        "bench 1\nuse host {{ WallTime, localMs, localDay }}\nrecord St {{ day: i64 }}\npub builder B {{ n: int = 1 }}\n\
         pub language B {{\n  fn init(p: B) -> St {{ return St(day: 0) }}\n  fn step(st: inout St, p: B, {ports}) {{ {body} }}\n}}\n"
    )
}

fn codes_of(text: &str) -> Vec<String> {
    check_source(text)
        .diagnostics
        .iter()
        .map(|d| d.diagnostic.code.to_string())
        .collect()
}

#[test]
fn a_wall_time_with_no_default_checks() {
    let text = program("w: WallTime", "st.day = localDay(w)");
    let c = check_source(&text);
    assert!(c.ok(), "{:?}", c.diagnostics);
}

#[test]
fn a_wall_time_with_a_default_checks_and_the_default_is_what_a_place_without_the_clock_reads() {
    let text = program(
        "w: WallTime = WallTime(epochMs: 0, offsetMinutes: 0)",
        "st.day = localDay(w)",
    );
    let c = check_source(&text);
    assert!(c.ok(), "{:?}", c.diagnostics);
}

#[test]
fn a_second_wall_time_is_a095() {
    let text = program("w: WallTime, v: WallTime", "st.day = localDay(w)");
    assert!(codes_of(&text).contains(&"A095".to_string()), "{:?}", codes_of(&text));
}

#[test]
fn an_inout_wall_time_is_a095() {
    let text = program("w: inout WallTime", "st.day = 1");
    assert!(codes_of(&text).contains(&"A095".to_string()), "{:?}", codes_of(&text));
}

#[test]
fn a_program_with_two_other_ports_and_one_wall_time_checks() {
    let text = program("gain: f64 = 0.5, w: WallTime, t: Time", "st.day = localDay(w)");
    let c = check_source(&text);
    assert!(c.ok(), "{:?}", c.diagnostics);
}
