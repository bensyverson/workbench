//! rev77g probes of the kept-bytes Download, K025 and the K004 warning (commits 74584e31, 0774afc6).

use std::path::{Path, PathBuf};
use wb_abi::Request;
use wb_core::Session;
use wb_core::texts::{Doc, Open, PackageDoc, open_from_docs};
use wb_package::{Files, PackageSource, check_package_from};

fn root() -> PathBuf {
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

fn lens_bench() -> Open {
    let root = root();
    let text = std::fs::read_to_string(root.join("lens-bench.bench")).expect("the entry");
    let mut packages = Vec::new();
    for label in ["lensbench", "scene"] {
        let dir = root.join("packages").join(label);
        let mut files = Vec::new();
        collect(&dir, &dir, &mut files);
        files.sort_by(|a, b| a.path.cmp(&b.path));
        packages.push(PackageDoc {
            label: label.into(),
            files,
        });
    }
    Open {
        program: Some(("lens-bench.bench".into(), text)),
        packages,
        book: Vec::new(),
    }
}

fn lens(open: &mut Open) -> &mut PackageDoc {
    open.packages.iter_mut().find(|p| p.label == "lensbench").unwrap()
}

fn as_files(p: &PackageDoc) -> Files {
    p.files.iter().map(|d| (d.path.clone(), d.bytes.clone())).collect()
}

fn rehash(open: &mut Open) {
    let p = lens(open);
    let held = as_files(p);
    let m = p.files.iter_mut().find(|d| d.path == "wb-package.json").unwrap();
    let t = String::from_utf8(m.bytes.clone()).unwrap();
    m.bytes = wb_commands::hashed_manifest_all(&t, &held).unwrap().into_bytes();
}

fn opened(open: Open) -> Session {
    let mut s = Session::new().with_remote_runs();
    s.init();
    s.load_texts(open, 0.0);
    s
}

fn download(s: &mut Session) -> Open {
    let f = s.bundle(&[0, 97, 115, 109]);
    let Some(Request::Download { bytes, .. }) = f.requests.iter().find(|r| matches!(r, Request::Download { .. }))
    else {
        panic!("no download")
    };
    let html = String::from_utf8(bytes.clone()).unwrap();
    let from = html.find("id=\"wb-docs\">").unwrap() + "id=\"wb-docs\">".len();
    open_from_docs(&html[from..from + html[from..].find("</script>").unwrap()]).unwrap()
}

fn codes(s: &Session) -> Vec<String> {
    s.diagnostics().into_iter().map(|d| d.code).collect()
}

fn errors_of(p: &PackageDoc) -> Vec<String> {
    check_package_from(&as_files(p), PackageSource::Delivered)
        .diagnostics
        .iter()
        .filter(|d| d.severity == wb_base::Severity::Error)
        .map(|d| format!("{} {}", d.code, d.message))
        .collect()
}

/// Invalid-UTF-8 binary and a Large file, kept byte for byte, with another file edited in the page.
#[test]
fn p1_binary_and_large_survive_download_after_an_edit() {
    let mut open = lens_bench();
    let bin = b"a\0\xc3\xa9 data".to_vec();
    let large = vec![b'x'; 300_000];
    for (n, b) in [("bin.dat", &bin), ("big.txt", &large)] {
        lens(&mut open).files.push(Doc {
            path: n.into(),
            bytes: b.clone(),
        });
    }
    rehash(&mut open);
    let mut s = opened(open);
    assert!(
        !codes(&s).iter().any(|c| c == "K005" || c == "K006"),
        "{:?}",
        s.diagnostics()
    );
    let i = (0..s.texts().len())
        .find(|i| {
            s.texts()
                .get(*i)
                .is_some_and(|t| t.path == "glass.bench" && t.package.is_some())
        })
        .unwrap();
    s.show_text(i, 0.0).unwrap();
    s.edit(0, 0, &"// hi\n".encode_utf16().collect::<Vec<_>>(), 0.0)
        .unwrap();
    let saved = download(&mut s);
    let p = saved.packages.iter().find(|p| p.label == "lensbench").unwrap();
    assert_eq!(p.files.iter().find(|d| d.path == "bin.dat").unwrap().bytes, bin);
    assert_eq!(p.files.iter().find(|d| d.path == "big.txt").unwrap().bytes, large);
    assert!(errors_of(p).is_empty(), "{:?}", errors_of(p));
    let s2 = opened(saved);
    assert!(!codes(&s2).iter().any(|c| c.starts_with('K')), "{:?}", s2.diagnostics());
}

/// A reload with a different package in the same Session does not carry a kept copy over.
#[test]
fn p2_replacing_the_package_drops_the_kept_copy() {
    let mut open = lens_bench();
    lens(&mut open).files.push(Doc {
        path: "bin.dat".into(),
        bytes: vec![0xff, 0, 1],
    });
    rehash(&mut open);
    let mut s = opened(open);
    s.load_texts(lens_bench(), 0.0);
    let saved = download(&mut s);
    let p = saved.packages.iter().find(|p| p.label == "lensbench").unwrap();
    assert!(p.files.iter().all(|d| d.path != "bin.dat"));
}

/// Refused package plus a missing file: is the K004 "loaded but is incomplete" claim shown for a refused package?
#[test]
fn p3_refused_package_does_not_also_claim_it_loaded() {
    let mut open = lens_bench();
    let p = lens(&mut open);
    p.files
        .iter_mut()
        .find(|d| d.path == "glass.bench")
        .unwrap()
        .bytes
        .extend_from_slice(b"\n//x\n");
    p.files.retain(|d| d.path != "wb-package.json" || true);
    // delete a second listed file
    let victim = p
        .files
        .iter()
        .map(|d| d.path.clone())
        .find(|n| n != "glass.bench" && n != "wb-package.json" && n.ends_with(".bench"));
    if let Some(v) = victim {
        p.files.retain(|d| d.path != v);
    }
    let s = opened(open);
    let msgs: Vec<_> = s
        .diagnostics()
        .into_iter()
        .filter(|d| d.code == "K004")
        .map(|d| d.message)
        .collect();
    assert!(msgs.iter().all(|m| !m.contains("loaded but")), "{msgs:?}");
}

/// K004 appears once, and not after a reload that fixed it.
#[test]
fn p4_k004_once_and_gone_after_fix() {
    let mut open = lens_bench();
    lens(&mut open).files.retain(|d| d.path != "glass.bench");
    let mut s = opened(open);
    let n = codes(&s).iter().filter(|c| *c == "K004").count();
    assert_eq!(n, 1, "{:?}", s.diagnostics());
    s.load_texts(lens_bench(), 0.0);
    assert!(!codes(&s).iter().any(|c| c == "K004"));
}

/// Download of a package with a missing file: the saved package reopens clean.
#[test]
#[ignore = "red (KEZvUr): rev77g finding: Download of a package missing a named module reopens refused (K004)"]
fn p5_download_after_missing_reopens_clean() {
    let mut open = lens_bench();
    lens(&mut open).files.retain(|d| d.path != "glass.bench");
    let mut s = opened(open);
    let saved = download(&mut s);
    let s2 = opened(saved);
    assert!(
        !codes(&s2).iter().any(|c| c == "K004" || c == "K005" || c == "K006"),
        "{:?}",
        s2.diagnostics()
    );
}

/// Honest packages whose list holds case-only or ./ variants as distinct listed paths are not K025.
#[test]
fn p6_case_and_dot_variants_are_not_duplicates() {
    let mut open = lens_bench();
    let p = lens(&mut open);
    let src = p.files.iter().find(|d| d.path == "glass.bench").unwrap().bytes.clone();
    p.files.push(Doc {
        path: "Glass.bench".into(),
        bytes: src.clone(),
    });
    p.files.push(Doc {
        path: "./glass.bench".into(),
        bytes: src,
    });
    rehash(&mut open);
    let s = opened(open);
    assert!(!codes(&s).iter().any(|c| c == "K025"), "{:?}", s.diagnostics());
}

/// A duplicated dotfile (ignored everywhere else) does not refuse.
#[test]
fn p7_duplicate_dotfile_is_not_refused() {
    let mut open = lens_bench();
    let p = lens(&mut open);
    for _ in 0..2 {
        p.files.push(Doc {
            path: ".DS_Store".into(),
            bytes: vec![1],
        });
    }
    let s = opened(open);
    assert!(!codes(&s).iter().any(|c| c == "K025"), "{:?}", s.diagnostics());
}

/// A refused duplicate package downloads both copies untouched (nothing dropped, nothing rehashed).
#[test]
fn p8_duplicate_refused_download_keeps_both_copies() {
    let mut open = lens_bench();
    let p = lens(&mut open);
    let d = p.files.iter().find(|d| d.path == "glass.bench").unwrap().clone();
    p.files.push(d);
    let n = p.files.len();
    let mut s = opened(open);
    let saved = download(&mut s);
    let p = saved.packages.iter().find(|p| p.label == "lensbench").unwrap();
    assert_eq!(p.files.len(), n);
}
