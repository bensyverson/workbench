//! One finding per mistake (the stage 2 dogfood's data legs): a call that was refused leaves its
//! arguments unreported, a name a refused step would have declared is not called undeclared, a missing
//! import is one finding with its fix, and a value written without its label is one finding that names
//! the label. The shapes are the legs' (`scripts/bench-pkg-dogfood/legs/data-*`), cut down.

use crate::common;

use bench_check::*;
use common::*;

/// A data language in the legs' shape: typed columns, a case that declares one by its lambda's result, tables.
const LIB: &str = "name Col<T in f64, String> shared
name Frame
pub type Row = [Col<T>: T]
pub union Step { derive(c: new Col<T>, make: (Row) -> T?), filter((Row) -> bool) }
pub builder Tab { from: Frame, step: [Step] }
pub builder An { num: [new Col<f64>], table: [Frame: Tab], plot: Col }
pub language An {}
";

/// The program's text, with the legs' two table steps and a use of a column a table derives.
fn entry(import: &str, tab: &str) -> String {
    format!(
        "{import}
pub let p = An()
  .num(units)
  .table(big, {tab}()
    .from(orders)
    .filter((r) => (r[units] ?? 0.0) > 1.0)
    .derive(month, make: (r) => 2.5))
  .table(small, {tab}()
    .from(big)
    .filter((r) => (r[month] ?? 0.0) > 1.0))
  .plot(month)"
    )
}

fn codes_of(c: &Checked) -> Vec<&str> {
    c.diagnostics.iter().map(|d| d.diagnostic.code.as_str()).collect()
}

#[test]
fn a_missing_import_is_one_finding_not_thirty() {
    let c = program(&entry("use \"lib.bench\" { An }", "Tab"), &[("lib.bench", LIB)]);
    assert!(
        codes_of(&c).contains(&"A001"),
        "the missing name is still refused:\n{}",
        describe(&c)
    );
    // `orders` is undeclared too, but a refused chain declares nothing: the first mistake is the only one shown.
    assert_eq!(codes_of(&c), ["A001"], "{}", describe(&c));
}

#[test]
fn a_missing_import_is_reported_once_for_every_use_of_the_name() {
    let c = program(&entry("use \"lib.bench\" { An }", "Tab"), &[("lib.bench", LIB)]);
    let n = c
        .diagnostics
        .iter()
        .filter(|d| d.diagnostic.message.contains("`Tab`"))
        .count();
    assert_eq!(n, 1, "{}", describe(&c));
}

#[test]
fn a_missing_import_adds_the_name_to_the_use_braces() {
    let source = format!("bench 1\n{}\n", entry("use \"lib.bench\" { An }", "Tab"));
    let c = program(&entry("use \"lib.bench\" { An }", "Tab"), &[("lib.bench", LIB)]);
    let d = &c.diagnostics[0].diagnostic;
    assert!(d.message.contains("`Tab`"), "{}", describe(&c));
    assert_eq!(d.applicability, wb_base::Applicability::Suggested);
    let fixed = apply_edits(&source, &d.edits);
    assert!(fixed.contains("use \"lib.bench\" { An, Tab }"), "{fixed}");
    let again = check(
        "main.bench",
        &fixed,
        &MemorySources::new().with_file("lib.bench", &format!("bench 1\n{LIB}\n")),
    );
    // Only the undeclared `orders` is left: that was behind the first finding.
    assert_eq!(codes_of(&again), ["A066"], "{}", describe(&again));
}

#[test]
fn a_missing_import_with_no_braces_writes_the_use_line() {
    let source = "bench 1\nuse \"lib.bench\"\nfn f() -> int { return five() }\n";
    let files = MemorySources::new().with_file(
        "lib.bench",
        &format!("bench 1\n{LIB}pub fn five() -> int {{ return 5 }}\n"),
    );
    let c = check("main.bench", source, &files);
    assert_eq!(codes_of(&c), ["A001"], "{}", describe(&c));
    let fixed = apply_edits(source, &c.diagnostics[0].diagnostic.edits);
    assert!(
        fixed.contains("use \"lib.bench\"\nuse \"lib.bench\" { five }"),
        "{fixed}"
    );
    assert!(check("main.bench", &fixed, &files).ok());
}

#[test]
fn a_name_no_file_exports_has_no_import_fix() {
    let c = program(&entry("use \"lib.bench\" { An }", "Nope"), &[("lib.bench", LIB)]);
    assert!(
        c.diagnostics
            .iter()
            .all(|d| d.diagnostic.code != "A001" || d.diagnostic.edits.is_empty()),
        "{}",
        describe(&c)
    );
    // Each use of a name nothing exports is still a finding: there is no one fix for them.
    assert_eq!(
        c.codes().iter().filter(|c| **c == "A001").count(),
        2,
        "{}",
        describe(&c)
    );
}

#[test]
fn a_refused_call_leaves_its_arguments_unreported() {
    let c = run("fn f(y: int) -> int { return nope(1, (x) => x + y + zzz) }");
    assert_eq!(codes_of(&c), ["A001"], "{}", describe(&c));
}

#[test]
fn an_unlabeled_lambda_is_one_finding_that_names_its_label() {
    let body = format!("{LIB_ONE}\npub let p = B().derive(revenue, (r) => (r[units] ?? 0.0) * 2.0).num(units)");
    let c = run(&body);
    assert_eq!(codes_of(&c), ["A012"], "{}", describe(&c));
    let d = &c.diagnostics[0].diagnostic;
    assert!(d.message.contains("`make`"), "{}", describe(&c));
    assert!(d.tip.contains("make: "), "{}", describe(&c));
    assert_eq!(d.applicability, wb_base::Applicability::Suggested);
    let fixed = fixes(&body, "A012", &[]);
    assert!(fixed.contains(".derive(revenue, make: (r) =>"), "{fixed}");
}

#[test]
fn an_unlabeled_value_is_one_finding_per_value_each_naming_its_field() {
    let c = run("record P { x: int, y: int }\nfn f() -> P { return P(1, 2) }");
    assert_eq!(codes_of(&c), ["A012", "A012"], "{}", describe(&c));
    assert!(c.diagnostics[0].diagnostic.message.contains("`x`"), "{}", describe(&c));
    assert!(c.diagnostics[1].diagnostic.message.contains("`y`"), "{}", describe(&c));
    let fixed = fixes(
        "record P { x: int, y: int }\nfn f() -> P { return P(1, 2) }",
        "A012",
        &[],
    );
    assert!(fixed.contains("P(x: 1, y: 2)"), "{fixed}");
}

#[test]
fn a_value_with_no_field_left_is_still_refused() {
    let c = run("record P { x: int }\nfn f() -> P { return P(x: 1, 2) }");
    assert_eq!(codes_of(&c), ["A012"], "{}", describe(&c));
}

/// The case alone, in one file, for the label tests.
const LIB_ONE: &str = "name Col<T in f64, String> shared
type Row = [Col<T>: T]
union Step { derive(c: new Col<T>, make: (Row) -> T?), filter((Row) -> bool) }
pub builder B { num: [new Col<f64>], step: [Step] }
pub language B {}";

#[test]
fn a_record_of_a_file_that_did_not_parse_has_no_findings_of_its_own() {
    let dep = "bench 1\nexport record Cell { on: bool }\nexport fn bad() -> String { return \"\\u0305\" }\n";
    let sources = MemorySources::new().with_package("m", dep);
    for entry in [
        "bench 1\nuse m { Cell }\nfn f(c: Cell) -> bool { return c.on }\n",
        "bench 1\nuse m\nfn f(c: m.Cell) -> bool { return c.on }\n",
    ] {
        let c = check("main.bench", entry, &sources);
        let codes: Vec<&str> = c.diagnostics.iter().map(|d| d.diagnostic.code.as_str()).collect();
        assert_eq!(codes, ["E003"], "{entry}: {:?}", c.diagnostics);
    }
    // a file that did parse still reports a member it lacks
    let sources = MemorySources::new().with_package("m", "bench 1\nexport record Cell { on: bool }\n");
    let c = check(
        "main.bench",
        "bench 1\nuse m { Cell }\nfn f(c: Cell) -> bool { return c.off }\n",
        &sources,
    );
    assert_eq!(c.diagnostics.len(), 1, "{:?}", c.diagnostics);
    assert_eq!(c.diagnostics[0].diagnostic.code, codes::NO_MEMBER);
}
