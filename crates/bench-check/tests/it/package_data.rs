//! A package's data is read by (package, path): two packages holding one path each get their own
//! bytes, and the entry program's `data/n.json` is a third file (leaf O5j7ea).

use crate::common;

use bench_check::*;
use common::*;

const A: &str = "file n: [int] = \"data/n.json\"\nexport fn a_total() -> int { return n.count }\n";
const B: &str = "file n: [String] = \"data/n.json\"\nexport fn b_total() -> int { return n.count }\n";
const ENTRY: &str =
    "bench 1\nuse a { a_total }\nuse b { b_total }\nfn main() -> int { return a_total() + b_total() }\n";

fn two_packages() -> MemorySources {
    MemorySources::new()
        .with_package_files("a", &[("a.bench", &format!("bench 1\n{A}"))])
        .with_package_files("b", &[("b.bench", &format!("bench 1\n{B}"))])
}

#[test]
fn two_packages_with_one_data_path_each_read_their_own_bytes() {
    let m = two_packages()
        .with_package_data_file("a", "data/n.json", b"[1, 2]")
        .with_package_data_file("b", "data/n.json", br#"["x"]"#);
    let c = check("main.bench", ENTRY, &m);
    assert!(c.ok(), "{}", describe(&c));
    let mut shown: Vec<String> = c.data_files.iter().map(|(_, v)| format!("{v:?}")).collect();
    shown.sort();
    assert_eq!(shown.len(), 2, "{shown:?}");
    assert_ne!(shown[0], shown[1]);
}

#[test]
fn a_package_does_not_read_the_entrys_or_another_packages_file() {
    // Only the entry holds `data/n.json`: the packages hold none, so each reads nothing.
    let m = two_packages().with_data_file("data/n.json", b"not json at all");
    let c = check("main.bench", ENTRY, &m);
    assert!(c.ok(), "{}", describe(&c));
    assert!(c.data_files.is_empty(), "{:?}", c.data_files);
}

#[test]
fn a_package_data_file_that_does_not_decode_is_refused_for_that_package_only() {
    let m = two_packages()
        .with_package_data_file("a", "data/n.json", b"[1, 2]")
        .with_package_data_file("b", "data/n.json", b"[1, 2]");
    let c = check("main.bench", ENTRY, &m);
    assert!(c.codes().contains(&codes::FILE_DATA), "{}", describe(&c));
    assert_eq!(c.data_files.len(), 1, "{:?}", c.data_files);
}

#[test]
fn two_packages_globs_list_their_own_files() {
    let pa = "bench 1\nfile ns: [String: int] = \"data/*.json\"\nexport fn a_total() -> int { return ns.count }\n";
    let pb = "bench 1\nfile ns: [String: int] = \"data/*.json\"\nexport fn b_total() -> int { return ns.count }\n";
    let m = MemorySources::new()
        .with_package_files("a", &[("a.bench", pa)])
        .with_package_files("b", &[("b.bench", pb)])
        .with_package_data_file("a", "data/x.json", b"1")
        .with_package_data_file("b", "data/y.json", b"2")
        .with_package_data_file("b", "data/z.json", b"3");
    let c = check("main.bench", ENTRY, &m);
    assert!(c.ok(), "{}", describe(&c));
    let mut counts: Vec<usize> = c.data_glob_files.iter().map(|(_, v)| v.len()).collect();
    counts.sort();
    assert_eq!(counts, vec![1, 2]);
}

/// A provider that explains why a package is missing.
struct Notes;

impl SourceProvider for Notes {
    fn file(&self, _path: &str) -> Option<String> {
        None
    }
    fn package(&self, _name: &str) -> Option<String> {
        None
    }
    fn package_notes(&self, name: &str) -> Vec<PackageNote> {
        vec![
            PackageNote::error(
                "K001",
                format!("Package `{name}` is refused: no manifest."),
                "Add wb-package.json.",
            ),
            PackageNote::error("K002", "second", ""),
        ]
    }
}

#[test]
fn a_host_explains_a_missing_package_in_place_of_a005() {
    let c = check("main.bench", "bench 1\nuse zed { f }\n", &Notes);
    let got = c.codes();
    assert!(got.contains(&"K001") && got.contains(&"K002"), "{}", describe(&c));
    assert!(!got.contains(&codes::USE_UNRESOLVED), "{}", describe(&c));
}

/// A package a host loads, with a finding of its own at a lower severity.
struct Loaded(MemorySources);

impl SourceProvider for Loaded {
    fn file(&self, path: &str) -> Option<String> {
        self.0.file(path)
    }
    fn package(&self, name: &str) -> Option<String> {
        self.0.package(name)
    }
    fn package_paths(&self, name: &str) -> Option<Vec<String>> {
        self.0.package_paths(name)
    }
    fn package_file(&self, name: &str, path: &str) -> Option<String> {
        self.0.package_file(name, path)
    }
    fn package_notes(&self, _name: &str) -> Vec<PackageNote> {
        vec![PackageNote::warning(
            "K006",
            "a.bench changed since it was hashed.",
            "Run `wb package hash`.",
        )]
    }
}

#[test]
fn a_host_note_on_a_package_it_loaded_is_a_warning_at_the_use_and_the_program_still_checks() {
    let m = Loaded(
        MemorySources::new().with_package_files("a", &[("a.bench", "bench 1\nexport fn a() -> int { return 1 }\n")]),
    );
    let c = check(
        "main.bench",
        "bench 1\nuse a { a }\nfn main() -> int { return a() }\n",
        &m,
    );
    assert!(c.ok(), "{}", describe(&c));
    let w: Vec<_> = c.warnings().map(|d| d.diagnostic.code.as_str()).collect();
    assert_eq!(w, ["K006"], "{}", describe(&c));
}
