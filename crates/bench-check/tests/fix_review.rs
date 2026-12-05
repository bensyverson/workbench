//! Probes from the independent review of the warnings and `fix` commit: what must keep holding
//! (multi-byte text, CRLF, every position of a `try`, decl isolation) and, ignored, what does
//! not yet (each names its reason).

use bench_check::*;
use wb_base::Applicability::Suggested;

const RISKY: &str = "fn risky(n: int) -> int fails { if n < 0 { fail(\"neg\") }\nreturn n }\n";

fn suggested() -> FixOptions {
    FixOptions {
        up_to: Suggested,
        ..FixOptions::default()
    }
}

fn codes_of(body: &str) -> Vec<String> {
    let c = check("main.bench", &format!("bench 1\n{body}\n"), &MemorySources::new());
    c.diagnostics.iter().map(|d| d.diagnostic.code.clone()).collect()
}

#[test]
fn multibyte_text_and_crlf_survive_every_fix() {
    let src = "bench 1\r\n// héllo ✓ 日本\r\nfn total(xs: inout [int]) -> int { return xs.count() }\r\nfn g() -> int {\r\n  var a = [1]\r\n  let s = \"é✓\"\r\n  return total(&a) + s.chars.count()\r\n}\r\n";
    let f = fix("main.bench", src, &MemorySources::new(), &suggested());
    assert!(f.remaining.diagnostics.is_empty());
    let after = &f.files[0].after;
    assert!(
        after.contains("héllo ✓ 日本\r\n") && after.contains("\"é✓\""),
        "{after}"
    );
    assert!(
        after.contains("fn total(xs: [int]) -> int { return xs.count }\r\n"),
        "{after}"
    );
    assert!(!after.replace("\r\n", "").contains('\n'), "CRLF kept: {after:?}");
}

#[test]
fn a_removed_expression_statement_takes_its_crlf_line() {
    let src = "bench 1\r\nfn f(xs: [int]) -> int {\r\n  xs.count\r\n  return 1\r\n}\r\n";
    let f = fix("main.bench", src, &MemorySources::new(), &suggested());
    assert_eq!(
        f.files[0].after,
        "bench 1\r\nfn f(xs: [int]) -> int {\r\n  return 1\r\n}\r\n"
    );
}

#[test]
fn a_missing_try_is_added_and_checks_wherever_the_call_stands() {
    for e in [
        "risky(n) + risky(n)",
        "-risky(n)",
        "[risky(n), 2].count",
        "risky(n) * 2 + 1",
        "\"{risky(n)}\".chars.count",
        "(if n > 1 { risky(n) } else { 0 })",
        "max(risky(n), 3)",
        "[risky(n)].map((x: int) => x + 1)[0]",
    ] {
        let src = format!("bench 1\n{RISKY}fn f(n: int) -> int fails {{\nreturn {e}\n}}\n");
        let f = fix("main.bench", &src, &MemorySources::new(), &FixOptions::default());
        assert!(f.remaining.diagnostics.is_empty(), "{e}: {:?}", f.remaining.codes());
        assert_eq!(f.stop, Stop::NothingLeft, "{e}");
    }
}

#[test]
fn declaration_indexes_do_not_leak_between_functions() {
    // Local ids restart in every function: `b`'s unchanged `x` is local 0 like `a`'s changed one.
    let c = codes_of(
        "fn a(x: inout int) { x += 1 }\nrecord R { v: int }\nfn b(x: inout int) -> int { return x }\nfn c(x: inout int) { x += 1 }",
    );
    assert_eq!(c, ["W001"]);
}

#[test]
fn a_reason_read_in_a_later_call_keeps_the_function_quiet() {
    let c = codes_of(&format!(
        "{RISKY}fn f(n: int) -> String {{\nlet a = match risky(n) {{\n.ok(v) => 1\n.failed(e) => 0\n}}\nreturn match risky(a) {{\n.ok(v) => \"x\"\n.failed(e) => e\n}}\n}}"
    ));
    assert!(c.is_empty(), "{c:?}");
}

#[test]
#[ignore = "to file: `try (call)` is refused with A014 (try_expr does not peel parentheses as is_call_statement does), and the Safe fix then bounces through A049"]
fn try_of_a_parenthesized_failing_call_is_accepted() {
    let c = codes_of(&format!(
        "{RISKY}fn f(n: int) -> int fails {{\nreturn try (risky(n))\n}}"
    ));
    assert!(!c.contains(&"A014".to_string()), "{c:?}");
}

#[test]
#[ignore = "to file: a package's W001 reaches the user's check, though the user cannot edit it (fix can only count it as skipped_unwritable); --deny-warnings would fail on it"]
fn a_packages_own_warnings_are_not_the_users() {
    let files = MemorySources::new().with_package(
        "geometry",
        "bench 1\npub fn total(xs: inout [int]) -> int { return xs.count }\n",
    );
    let main = "bench 1\nuse \"geometry\" { total }\nfn f() -> int {\n  return 1\n}\n";
    let c = check("main.bench", main, &files);
    assert_eq!(c.warnings().count(), 0);
}
