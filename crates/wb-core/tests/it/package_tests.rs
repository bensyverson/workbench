//! The Tests row: each example of a package's manifest checked clean and each refusal refused with its code, one case at a
//! time (leaf GUsoRN, question 11 of the page core design).

use wb_core::package_tests::{Kind, PackageTests};
use wb_package::{Files, file_hashes};

pub(crate) fn fixture(example: &str, refused: &str) -> Vec<(String, String)> {
    let mut files = Files::new();
    for (p, t) in [
        ("lang.bench", "bench 1\nexport fn pi() -> f64 { return 3.0 }\n"),
        ("ex.bench", example),
        ("bad.bench", refused),
    ] {
        files.insert(p.into(), t.as_bytes().to_vec());
    }
    let h = file_hashes(&files);
    let hashes: Vec<String> = ["bad.bench", "ex.bench", "lang.bench"]
        .iter()
        .map(|p| format!("\"{p}\": \"{}\"", h.get(*p).expect("hashed")))
        .collect();
    let manifest = format!(
        "{{\"name\": \"lang\", \"version\": \"0.1.0\", \"modules\": [\"lang.bench\"], \"examples\": [\"ex.bench\"], \
         \"refusals\": [{{\"module\": \"bad.bench\", \"code\": \"A002\"}}], \"files\": {{{}}}}}",
        hashes.join(", ")
    );
    let mut out = vec![("wb-package.json".to_owned(), manifest)];
    for (p, t) in [
        ("lang.bench", "bench 1\nexport fn pi() -> f64 { return 3.0 }\n"),
        ("ex.bench", example),
        ("bad.bench", refused),
    ] {
        out.push((p.to_owned(), t.to_owned()));
    }
    out
}

pub(crate) const GOOD_EXAMPLE: &str = "bench 1\nuse \"lang\" { pi }\nfn main() -> f64 { return pi() }\n";
pub(crate) const BAD_MODULE: &str = "bench 1\nfn f() -> Nope { return 1 }\n";

fn run_all(t: &mut PackageTests) {
    let mut n = 0;
    while t.pending() {
        t.step();
        n += 1;
        assert!(n < 50, "a case per step ends");
    }
}

#[test]
fn a_package_without_a_manifest_or_cases_has_no_tests() {
    assert!(PackageTests::plan("lang", &[("a.bench".into(), "bench 1\n".into())]).is_none());
    let mut f = fixture(GOOD_EXAMPLE, BAD_MODULE);
    f[0].1 = f[0]
        .1
        .replace("\"examples\": [\"ex.bench\"], ", "")
        .replace("\"refusals\": [{\"module\": \"bad.bench\", \"code\": \"A002\"}], ", "");
    assert!(
        PackageTests::plan("lang", &f).is_none(),
        "no examples and no refusals: nothing to check"
    );
}

#[test]
fn each_example_and_each_refusal_is_one_case_and_passes_when_it_holds() {
    let mut t = PackageTests::plan("lang", &fixture(GOOD_EXAMPLE, BAD_MODULE)).expect("a plan");
    assert_eq!(t.rows().len(), 2);
    assert!(t.pending());
    assert!(t.rows().iter().all(|r| r.pass.is_none()), "nothing ran yet");
    t.step();
    assert_eq!(
        t.rows().iter().filter(|r| r.pass.is_some()).count(),
        1,
        "one case a step"
    );
    run_all(&mut t);
    let rows = t.rows();
    assert_eq!(
        (rows[0].kind, rows[0].path.as_str(), rows[0].pass),
        (Kind::Example, "ex.bench", Some(true)),
        "{}",
        rows[0].detail
    );
    assert_eq!(
        (rows[1].kind, rows[1].path.as_str(), rows[1].pass),
        (Kind::Refusal, "bad.bench", Some(true))
    );
    assert_eq!(t.presets(), vec!["ex.bench".to_owned()]);
    assert!(t.failures().is_empty());
}

#[test]
fn an_example_that_does_not_check_and_a_refusal_with_another_code_fail_and_say_why() {
    // the example uses a type nobody declares; the module the manifest says A002 for is fine
    let mut t =
        PackageTests::plan("lang", &fixture("bench 1\nfn f() -> Nope { return 1 }\n", GOOD_EXAMPLE)).expect("a plan");
    run_all(&mut t);
    let rows = t.rows();
    assert_eq!(rows[0].pass, Some(false));
    assert!(
        rows[0].detail.contains("A002"),
        "the example's finding: {}",
        rows[0].detail
    );
    assert_eq!(rows[1].pass, Some(false));
    assert!(
        rows[1].detail.contains("A002"),
        "names the code it expected: {}",
        rows[1].detail
    );
    let failed = t.failures();
    assert_eq!(failed.len(), 2);
    assert!(failed[0].message.contains("ex.bench"), "{}", failed[0].message);
}
