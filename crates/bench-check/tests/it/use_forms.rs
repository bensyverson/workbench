//! A package is imported bare, `use <package> { <name> }`; the quoted form is for files
//! (`[lines.imports]`, `[settle.namespace]`).

use super::common::*;
use bench_check::*;

const PKG: &str = "bench 1\nexport fn id(x: int) -> int { return x }\n";

fn with_pkg(main: &str) -> Checked {
    let m = MemorySources::new()
        .with_package("shapes", PKG)
        .with_file("geo.bench", "bench 1\npub fn twice(x: int) -> int { return x * 2 }\n");
    check("main.bench", main, &m)
}

#[test]
fn a_bare_package_import_resolves() {
    let c = with_pkg("bench 1\nuse shapes { id }\nfn f() -> int { return id(1) }\n");
    assert!(c.ok(), "{}", describe(&c));
}

#[test]
fn a_bare_package_with_no_braces_is_reached_by_qualifier() {
    let c = with_pkg("bench 1\nuse shapes\nfn f() -> int { return shapes.id(1) }\n");
    assert!(c.ok(), "{}", describe(&c));
}

#[test]
fn a_quoted_package_is_refused_and_the_fix_writes_the_bare_form() {
    let main = "bench 1\nuse \"shapes\" { id }\nfn f() -> int { return id(1) }\n";
    let c = with_pkg(main);
    let d = c
        .diagnostics
        .iter()
        .map(|d| &d.diagnostic)
        .find(|d| d.code == codes::USE_PACKAGE_QUOTED)
        .unwrap_or_else(|| panic!("no refusal: {}", describe(&c)));
    assert_eq!(d.applicability, wb_base::Applicability::Safe);
    let fixed = apply_edits(main, &d.edits);
    assert_eq!(fixed, "bench 1\nuse shapes { id }\nfn f() -> int { return id(1) }\n");
    assert!(with_pkg(&fixed).ok(), "{}", describe(&with_pkg(&fixed)));
}

#[test]
fn a_quoted_package_with_no_braces_is_fixed_too() {
    let main = "bench 1\nuse \"shapes\"\nfn f() -> int { return shapes.id(1) }\n";
    let c = with_pkg(main);
    let d = c
        .diagnostics
        .iter()
        .map(|d| &d.diagnostic)
        .find(|d| d.code == codes::USE_PACKAGE_QUOTED)
        .unwrap();
    assert!(with_pkg(&apply_edits(main, &d.edits)).ok());
}

#[test]
fn a_quoted_bench_file_still_works() {
    let c = with_pkg("bench 1\nuse \"geo.bench\" { twice }\nfn f() -> int { return twice(1) }\n");
    assert!(c.ok(), "{}", describe(&c));
}

#[test]
fn a_quoted_builtin_package_is_refused_too() {
    let main = "bench 1\nuse \"view\" { Node }\nfn f(n: Node) {}\n";
    let c = check("main.bench", main, &MemorySources::new());
    assert!(c.codes().contains(&codes::USE_PACKAGE_QUOTED), "{}", describe(&c));
}
