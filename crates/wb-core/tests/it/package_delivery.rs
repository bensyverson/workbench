//! A delivered package's hashes (leaves MTndZN, UC8ExQ): the page refuses a bundled package whose file no longer matches
//! its manifest (K006), lets the person edit a package in the page, and Download carries every document the page opened
//! on, with the packages' hashes rewritten so the saved page opens again. Lens Bench is the workbench: two packages and a
//! book page.

use std::path::{Path, PathBuf};
use wb_abi::Request;
use wb_core::Session;
use wb_core::texts::{Doc, Open, PackageDoc, Role, open_from_docs};
use wb_package::{Files, PackageSource, check_package_from};

fn examples() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/lens-bench")
}

fn collect(root: &Path, dir: &Path, out: &mut Vec<Doc>) {
    for e in std::fs::read_dir(dir).expect("a folder").flatten() {
        let path = e.path();
        if path.is_dir() {
            collect(root, &path, out);
        } else {
            out.push(Doc {
                path: path.strip_prefix(root).unwrap().to_string_lossy().into_owned(),
                bytes: std::fs::read(&path).expect("a file"),
            });
        }
    }
}

/// Lens Bench as `wb bundle` carries it: the entry, its packages and its book.
fn lens_bench() -> Open {
    let root = examples();
    let text = std::fs::read_to_string(root.join("lens-bench.bench")).expect("the entry");
    let mut dirs: Vec<_> = std::fs::read_dir(root.join("packages"))
        .expect("packages")
        .map(|e| e.expect("entry").path())
        .collect();
    dirs.sort();
    let mut packages = Vec::new();
    for p in dirs {
        let mut files = Vec::new();
        collect(&p, &p, &mut files);
        files.sort_by(|a, b| a.path.cmp(&b.path));
        packages.push(PackageDoc {
            label: p.file_name().unwrap().to_string_lossy().into_owned(),
            files,
        });
    }
    let mut book = Vec::new();
    collect(&root, &root.join("book"), &mut book);
    Open {
        program: Some(("lens-bench.bench".into(), text)),
        packages,
        book,
    }
}

fn opened(open: Open) -> Session {
    let mut s = Session::new().with_remote_runs();
    s.init();
    s.load_texts(open, 0.0);
    s
}

fn tampered() -> Open {
    let mut open = lens_bench();
    let pkg = open
        .packages
        .iter_mut()
        .find(|p| p.label == "lensbench")
        .expect("the package");
    let f = pkg
        .files
        .iter_mut()
        .find(|d| d.path == "glass.bench")
        .expect("a module");
    f.bytes.extend_from_slice(b"\n// changed after it was hashed\n");
    open
}

fn codes(s: &Session) -> Vec<String> {
    s.diagnostics().into_iter().map(|d| d.code).collect()
}

fn run_paths(s: &Session) -> Vec<String> {
    s.texts().run_files().into_iter().map(|f| f.path).collect()
}

fn index_of(s: &Session, path: &str) -> usize {
    (0..s.texts().len())
        .find(|i| s.texts().get(*i).is_some_and(|t| t.path == path && t.package.is_some()))
        .expect("the file")
}

#[test]
fn an_untampered_bundled_package_loads() {
    let s = opened(lens_bench());
    assert!(!codes(&s).iter().any(|c| c == "K006"), "{:?}", s.diagnostics());
    assert!(run_paths(&s).iter().any(|p| p == "lensbench/glass.bench"));
    let t = s.texts().get(index_of(&s, "glass.bench")).unwrap();
    assert_eq!(t.read_only, None);
}

#[test]
fn a_tampered_bundled_file_refuses_its_package_with_k006_in_the_diagnostics() {
    let s = opened(tampered());
    let found: Vec<_> = s.diagnostics().into_iter().filter(|d| d.code == "K006").collect();
    assert_eq!(found.len(), 1, "{:?}", s.diagnostics());
    assert_eq!(found[0].severity, wb_base::Severity::Error);
    assert_eq!(found[0].file.as_deref(), Some("glass.bench"));
    assert!(
        found[0].message.contains("lensbench"),
        "names the package: {}",
        found[0].message
    );
    let paths = run_paths(&s);
    assert!(
        !paths.iter().any(|p| p.starts_with("lensbench/")),
        "a refused package is not loaded by `use`: {paths:?}"
    );
    assert!(
        paths.iter().any(|p| p.starts_with("scene/")),
        "the other package still loads"
    );
    let t = s.texts().get(index_of(&s, "glass.bench")).unwrap();
    assert_eq!(t.read_only, Some(wb_core::texts::ReadOnly::ManifestRefused));
}

#[test]
fn opening_another_workbench_drops_the_refusal() {
    let mut s = opened(tampered());
    s.load_texts(lens_bench(), 0.0);
    assert!(!codes(&s).iter().any(|c| c == "K006"), "{:?}", s.diagnostics());
}

#[test]
fn an_edit_in_the_page_is_not_refused_and_its_package_still_loads() {
    let mut s = opened(lens_bench());
    let i = index_of(&s, "glass.bench");
    s.show_text(i, 0.0).expect("shown");
    let at = s.texts().model().text.len();
    s.edit(at, at, &"\n// my edit\n".encode_utf16().collect::<Vec<_>>(), 1.0)
        .expect("the edit applies");
    assert!(!codes(&s).iter().any(|c| c == "K006"), "{:?}", s.diagnostics());
    assert!(run_paths(&s).iter().any(|p| p == "lensbench/glass.bench"));
    // opening one of its examples alone (the Presets) reopens the package from what it holds now: that must load too
    s.open_file(
        "lensbench",
        index_of_pkg(&s, "lensbench"),
        "examples/singlet.bench",
        2.0,
    )
    .expect("the preset opens");
    assert!(!codes(&s).iter().any(|c| c == "K006"), "{:?}", s.diagnostics());
    assert!(run_paths(&s).iter().any(|p| p == "lensbench/glass.bench"));
}

fn index_of_pkg(s: &Session, label: &str) -> usize {
    s.texts()
        .get(index_of(s, "glass.bench"))
        .filter(|t| t.package.as_deref() == Some(label))
        .map(|t| t.pkg)
        .expect("the package")
}

fn downloaded(s: &mut Session) -> String {
    let f = s.bundle(&[0, 97, 115, 109]);
    let Some(Request::Download { name, bytes, .. }) = f.requests.iter().find(|r| matches!(r, Request::Download { .. }))
    else {
        panic!("no download")
    };
    assert_eq!(name, "lens-bench.html");
    String::from_utf8(bytes.clone()).expect("text")
}

fn docs_of(html: &str) -> Open {
    let from = html.find("id=\"wb-docs\">").expect("the docs") + "id=\"wb-docs\">".len();
    let json = &html[from..from + html[from..].find("</script>").expect("closed")];
    open_from_docs(json).expect("a docs list")
}

fn as_files(p: &PackageDoc) -> Files {
    p.files.iter().map(|d| (d.path.clone(), d.bytes.clone())).collect()
}

#[test]
fn download_carries_the_program_every_package_and_the_book_and_each_package_passes_the_delivered_check() {
    let mut s = opened(lens_bench());
    let html = downloaded(&mut s);
    let saved = docs_of(&html);
    let original = lens_bench();
    assert_eq!(saved.program, original.program);
    let labels: Vec<_> = saved.packages.iter().map(|p| p.label.as_str()).collect();
    assert_eq!(labels, ["lensbench", "scene"]);
    assert_eq!(saved.book.len(), 1);
    assert_eq!(saved.book[0].path, "book/quick-start.md");
    for p in &saved.packages {
        let checked = check_package_from(&as_files(p), PackageSource::Delivered);
        assert!(
            checked
                .diagnostics
                .iter()
                .all(|d| d.severity != wb_base::Severity::Error),
            "{}: {:?}",
            p.label,
            checked.diagnostics
        );
    }
    // and the saved page opens with all three
    let again = opened(saved);
    assert!(!codes(&again).iter().any(|c| c == "K006"), "{:?}", again.diagnostics());
    assert!((0..again.texts().len()).any(|i| again.texts().get(i).is_some_and(|t| t.role == Role::Book)));
}

#[test]
fn download_after_an_edit_carries_the_edit_with_the_hashes_rewritten() {
    let mut s = opened(lens_bench());
    let i = index_of(&s, "glass.bench");
    s.show_text(i, 0.0).expect("shown");
    let at = s.texts().model().text.len();
    s.edit(at, at, &"\n// my edit\n".encode_utf16().collect::<Vec<_>>(), 1.0)
        .expect("the edit applies");
    let saved = docs_of(&downloaded(&mut s));
    let pkg = saved
        .packages
        .iter()
        .find(|p| p.label == "lensbench")
        .expect("the package");
    let glass = pkg.files.iter().find(|d| d.path == "glass.bench").expect("the file");
    assert!(String::from_utf8_lossy(&glass.bytes).ends_with("\n// my edit\n"));
    let checked = check_package_from(&as_files(pkg), PackageSource::Delivered);
    assert!(
        checked
            .diagnostics
            .iter()
            .all(|d| d.severity != wb_base::Severity::Error),
        "{:?}",
        checked.diagnostics
    );
    assert!(!codes(&opened(saved)).iter().any(|c| c == "K006"));
}

#[test]
fn download_does_not_launder_a_refused_package() {
    let mut s = opened(tampered());
    let saved = docs_of(&downloaded(&mut s));
    let pkg = saved
        .packages
        .iter()
        .find(|p| p.label == "lensbench")
        .expect("the package");
    let checked = check_package_from(&as_files(pkg), PackageSource::Delivered);
    assert!(checked.diagnostics.iter().any(|d| d.code == "K006"), "still tampered");
}

/// rev77b probe: a delivered package whose manifest does not even parse is not hash-checked (check_package_from returns
/// at the manifest), and its files still run (`sources_of` loads every file of a package with no valid manifest).
#[test]
fn rev77b_a_package_with_a_broken_manifest_is_not_loaded() {
    let mut open = tampered();
    let pkg = open.packages.iter_mut().find(|p| p.label == "lensbench").unwrap();
    let m = pkg.files.iter_mut().find(|d| d.path == "wb-package.json").unwrap();
    m.bytes = b"{ not json".to_vec();
    let s = opened(open);
    let paths = run_paths(&s);
    assert!(
        !paths.iter().any(|p| p.starts_with("lensbench/")),
        "a package that fails its manifest must not load: {paths:?}\n{:?}",
        s.diagnostics()
    );
}

/// rev77b probe: a package file over the page's size cap (200,000 bytes; a NUL-holding file is dropped the same way) is
/// hashed and bundled by `wb bundle`, held by the page as read-only with no text, and so left out of Download.
#[test]
fn rev77b_download_keeps_a_large_package_file() {
    let mut open = lens_bench();
    let big = format!("// {}\n", "x".repeat(200_100));
    let pkg = open.packages.iter_mut().find(|p| p.label == "lensbench").unwrap();
    pkg.files.push(Doc {
        path: "big.txt".into(),
        bytes: big.into_bytes(),
    });
    let held = as_files(pkg);
    let m = pkg.files.iter_mut().find(|d| d.path == "wb-package.json").unwrap();
    let text = String::from_utf8(m.bytes.clone()).unwrap();
    m.bytes = wb_commands::hashed_manifest(&text, &held).unwrap().into_bytes();
    let mut s = opened(open);
    assert!(
        !codes(&s).iter().any(|c| c == "K006" || c == "K005"),
        "{:?}",
        s.diagnostics()
    );
    let saved = docs_of(&downloaded(&mut s));
    let p = saved.packages.iter().find(|p| p.label == "lensbench").unwrap();
    assert!(
        p.files.iter().any(|d| d.path == "big.txt"),
        "the saved page lost big.txt"
    );
}

/// 44Rc9h: the refusal names why (the manifest's own findings), so the person can fix it.
#[test]
fn a_broken_manifest_shows_its_findings() {
    let mut open = lens_bench();
    let pkg = open.packages.iter_mut().find(|p| p.label == "lensbench").unwrap();
    let m = pkg.files.iter_mut().find(|d| d.path == "wb-package.json").unwrap();
    m.bytes = b"{ not json".to_vec();
    let s = opened(open);
    assert!(codes(&s).iter().any(|c| c == "K001"), "{:?}", s.diagnostics());
}

/// 44Rc9h: a package with no manifest at all is loose files, an author's work in progress, and still loads.
#[test]
fn a_package_with_no_manifest_still_loads() {
    let mut open = lens_bench();
    let pkg = open.packages.iter_mut().find(|p| p.label == "lensbench").unwrap();
    pkg.files.retain(|d| d.path != "wb-package.json");
    let s = opened(open);
    let paths = run_paths(&s);
    assert!(
        paths.iter().any(|p| p.starts_with("lensbench/glass.bench")),
        "a manifest-less package loads: {paths:?}"
    );
}

/// XPKYg2: a package file holding a NUL is kept by Download as delivered, and the saved package still verifies.
#[test]
fn download_keeps_a_package_file_holding_a_nul() {
    let mut open = lens_bench();
    let pkg = open.packages.iter_mut().find(|p| p.label == "lensbench").unwrap();
    let raw = b"a\0b data".to_vec();
    pkg.files.push(Doc {
        path: "blob.txt".into(),
        bytes: raw.clone(),
    });
    let held = as_files(pkg);
    let m = pkg.files.iter_mut().find(|d| d.path == "wb-package.json").unwrap();
    let text = String::from_utf8(m.bytes.clone()).unwrap();
    m.bytes = wb_commands::hashed_manifest(&text, &held).unwrap().into_bytes();
    let mut s = opened(open);
    assert!(
        !codes(&s).iter().any(|c| c == "K006" || c == "K005"),
        "{:?}",
        s.diagnostics()
    );
    let saved = docs_of(&downloaded(&mut s));
    let p = saved.packages.iter().find(|p| p.label == "lensbench").unwrap();
    let d = p.files.iter().find(|d| d.path == "blob.txt").expect("kept");
    assert_eq!(d.bytes, raw);
    let checked = check_package_from(&as_files(p), PackageSource::Delivered);
    assert!(
        checked
            .diagnostics
            .iter()
            .all(|d| d.severity != wb_base::Severity::Error),
        "{:?}",
        checked.diagnostics
    );
    assert!(!codes(&opened(saved)).iter().any(|c| c == "K006" || c == "K005"));
}
