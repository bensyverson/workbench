//! Review probes (rev71): the bare-package `use`, the sharpened tips, the twice-placed pane scan, saturating gpu ops.

use super::common::*;
use bench_check::*;

/// A package whose name is a reserved word cannot be written bare, so the A090 fix must not offer it.
#[test]
fn a_quoted_package_named_by_a_keyword_gets_no_safe_fix_that_cannot_parse() {
    let main = "bench 1\nuse \"record\" { id }\nfn f() -> int { return id(1) }\n";
    let m = MemorySources::new().with_package("record", "bench 1\nexport fn id(x: int) -> int { return x }\n");
    let c = check("main.bench", main, &m);
    for d in c
        .diagnostics
        .iter()
        .map(|d| &d.diagnostic)
        .filter(|d| d.code == codes::USE_PACKAGE_QUOTED)
    {
        let fixed = apply_edits(main, &d.edits);
        assert!(
            d.edits.is_empty() || bench_syntax::parse(&fixed).ok(),
            "the fix writes `{fixed}`, which does not parse"
        );
    }
}

/// To file: a package whose name is a reserved word (the manifest allows `record`) can be imported neither bare
/// (the parser wants an identifier) nor quoted (A090), so it cannot be used at all.
#[test]
#[ignore = "a package named by a reserved word cannot be imported"]
fn a_package_named_by_a_reserved_word_can_be_imported() {
    let m = MemorySources::new().with_package("record", "bench 1\nexport fn id(x: int) -> int { return x }\n");
    let c = check(
        "main.bench",
        "bench 1\nuse record { id }\nfn f() -> int { return id(1) }\n",
        &m,
    );
    assert!(c.ok(), "{}", describe(&c));
}

#[test]
fn the_one_field_tip_names_a_record_a_record() {
    let c = run("record P { x: int }\nfn f() -> P { return P(1) }");
    let d = c
        .diagnostics
        .iter()
        .map(|d| &d.diagnostic)
        .find(|d| d.code == codes::LABEL)
        .expect("A012");
    assert!(!d.tip.contains("one-field case"), "{}", d.tip);
    assert!(d.tip.contains("one-field record"), "{}", d.tip);
}
