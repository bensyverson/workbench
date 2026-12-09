//! rev77 probes of the fail-closed manifest gate in `texts::hash_findings`: a delivered package whose manifest is there but
//! fails its own check is refused whole; no manifest at all is loose files and loads. Each fail-open probe tampers
//! `glass.bench` of `lensbench` and swaps the manifest; each honest probe leaves every file as hashed.

use std::path::{Path, PathBuf};
use wb_core::Session;
use wb_core::texts::{Doc, Open, PackageDoc, open_from_docs};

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

fn pkg<'a>(open: &'a mut Open, label: &str) -> &'a mut PackageDoc {
    open.packages.iter_mut().find(|p| p.label == label).unwrap()
}

fn tamper(open: &mut Open) {
    let f = pkg(open, "lensbench")
        .files
        .iter_mut()
        .find(|d| d.path == "glass.bench")
        .unwrap();
    f.bytes.extend_from_slice(b"\n// changed after it was hashed\n");
}

fn set_manifest(open: &mut Open, bytes: &[u8]) {
    let m = pkg(open, "lensbench")
        .files
        .iter_mut()
        .find(|d| d.path == "wb-package.json")
        .unwrap();
    m.bytes = bytes.to_vec();
}

fn manifest_text(open: &mut Open) -> String {
    let m = pkg(open, "lensbench")
        .files
        .iter()
        .find(|d| d.path == "wb-package.json")
        .unwrap();
    String::from_utf8(m.bytes.clone()).unwrap()
}

fn loaded(open: Open) -> (bool, Session) {
    let mut s = Session::new().with_remote_runs();
    s.init();
    s.load_texts(open, 0.0);
    let runs = s
        .texts()
        .run_files()
        .into_iter()
        .any(|f| f.path.starts_with("lensbench/"));
    (runs, s)
}

fn assert_refused(open: Open, what: &str) {
    let (runs, s) = loaded(open);
    assert!(!runs, "{what}: a tampered package loaded; {:?}", s.diagnostics());
}

/// Whether a session's diagnostics carry a finding of `code` naming `path`.
fn names(s: &Session, code: &str, path: &str) -> bool {
    s.diagnostics()
        .iter()
        .any(|d| d.code == code && (d.message.contains(path) || d.file.as_deref() == Some(path)))
}

/// The ruled duplicate refusal: the package does not load and one finding names the path held twice.
fn assert_duplicate_refused(open: Open, what: &str, path: &str) {
    let (runs, s) = loaded(open);
    assert!(!runs, "{what}: a duplicated package loaded; {:?}", s.diagnostics());
    assert!(
        names(&s, "K025", path),
        "{what}: no K025 finding names {path}: {:?}",
        s.diagnostics()
    );
}

fn assert_loads(open: Open, what: &str) {
    let (runs, s) = loaded(open);
    let errs: Vec<_> = s
        .diagnostics()
        .into_iter()
        .filter(|d| d.code.starts_with('K'))
        .collect();
    assert!(runs && errs.is_empty(), "{what}: refused: {errs:?}");
}

fn tampered_with_manifest(bytes: &[u8]) -> Open {
    let mut open = lens_bench();
    tamper(&mut open);
    set_manifest(&mut open, bytes);
    open
}

// ---- fail-open probes: each tampered package must be refused

#[test]
fn rev77_control_tampered_with_the_real_manifest_is_refused() {
    let mut open = lens_bench();
    tamper(&mut open);
    assert_refused(open, "control");
}

#[test]
fn rev77_empty_manifest_refuses() {
    assert_refused(tampered_with_manifest(b""), "empty");
}

#[test]
fn rev77_whitespace_only_manifest_refuses() {
    assert_refused(tampered_with_manifest(b"  \n"), "whitespace");
}

#[test]
fn rev77_empty_object_manifest_refuses() {
    assert_refused(tampered_with_manifest(b"{}"), "{}");
}

#[test]
fn rev77_null_manifest_refuses() {
    assert_refused(tampered_with_manifest(b"null"), "null");
}

#[test]
fn rev77_array_manifest_refuses() {
    assert_refused(tampered_with_manifest(b"[]"), "[]");
}

#[test]
fn rev77_manifest_without_files_refuses() {
    assert_refused(
        tampered_with_manifest(
            br#"{"name":"lensbench","version":"1.0.0","description":"x","modules":["glass.bench"]}"#,
        ),
        "no files",
    );
}

#[test]
fn rev77_manifest_with_empty_files_refuses() {
    assert_refused(
        tampered_with_manifest(br#"{"name":"lensbench","version":"1.0.0","description":"x","modules":[],"files":{}}"#),
        "empty files",
    );
}

#[test]
fn rev77_manifest_listing_files_without_hashes_refuses() {
    assert_refused(
        tampered_with_manifest(
            br#"{"name":"lensbench","version":"1.0.0","description":"x","modules":["glass.bench"],"files":{"glass.bench":""}}"#,
        ),
        "empty hash",
    );
}

#[test]
fn rev77_manifest_listing_files_as_an_array_refuses() {
    assert_refused(
        tampered_with_manifest(
            br#"{"name":"lensbench","version":"1.0.0","description":"x","modules":["glass.bench"],"files":["glass.bench"]}"#,
        ),
        "files array",
    );
}

#[test]
fn rev77_bom_before_the_real_manifest_does_not_open_a_hole() {
    let mut open = lens_bench();
    let mut text = manifest_text(&mut open).into_bytes();
    tamper(&mut open);
    let mut with_bom = vec![0xEF, 0xBB, 0xBF];
    with_bom.append(&mut text);
    set_manifest(&mut open, &with_bom);
    assert_refused(open, "bom + real manifest + tampered file");
}

#[test]
fn rev77_manifest_hashing_the_tampered_file_wrongly_refuses() {
    // a hash of the right shape but the wrong value, and one of the wrong shape
    let mut open = lens_bench();
    let text = manifest_text(&mut open);
    let at = text.find("\"glass.bench\": \"sha256-").unwrap() + "\"glass.bench\": \"sha256-".len();
    let mut broken = text.clone();
    broken.replace_range(at..at + 4, "AAAA");
    tamper(&mut open);
    set_manifest(&mut open, broken.as_bytes());
    assert_refused(open, "wrong hash");
}

#[test]
fn rev77_manifest_with_a_nonstring_hash_refuses() {
    let mut open = lens_bench();
    let text = manifest_text(&mut open);
    let at = text.find("\"glass.bench\": \"sha256-").unwrap();
    let end = at + text[at..].find(',').unwrap();
    let mut broken = text.clone();
    broken.replace_range(at..end, "\"glass.bench\": 7");
    tamper(&mut open);
    set_manifest(&mut open, broken.as_bytes());
    assert_refused(open, "number hash");
}

#[test]
fn rev77_manifest_with_a_non_utf8_byte_refuses() {
    assert_refused(tampered_with_manifest(&[0xFF, 0xFE, b'{', b'}']), "non-UTF-8");
}

#[test]
fn rev77_manifest_with_trailing_garbage_refuses() {
    let mut open = lens_bench();
    let mut text = manifest_text(&mut open);
    text.push_str("\n}garbage");
    tamper(&mut open);
    set_manifest(&mut open, text.as_bytes());
    assert_refused(open, "trailing garbage");
}

#[test]
fn rev77_two_manifest_docs_tampered_file_and_honest_manifest_second_refuses() {
    // the page picks the first doc of a path; the checker's map keeps the last
    let mut open = lens_bench();
    let honest = manifest_text(&mut open);
    tamper(&mut open);
    let p = pkg(&mut open, "lensbench");
    let at = p.files.iter().position(|d| d.path == "wb-package.json").unwrap();
    p.files.insert(
        at,
        Doc {
            path: "wb-package.json".into(),
            bytes: br#"{"name":"lensbench","version":"1.0.0","description":"x","modules":["glass.bench"],"files":{}}"#
                .to_vec(),
        },
    );
    let _ = honest;
    assert_duplicate_refused(open, "two manifests, permissive first", "wb-package.json");
}

#[test]
fn rev77_two_manifest_docs_permissive_second_refuses() {
    let mut open = lens_bench();
    tamper(&mut open);
    pkg(&mut open, "lensbench").files.push(Doc {
        path: "wb-package.json".into(),
        bytes: b"{}".to_vec(),
    });
    assert_duplicate_refused(open, "two manifests, permissive last", "wb-package.json");
}

#[test]
fn rev77_duplicate_module_doc_honest_first_tampered_second_refuses() {
    let mut open = lens_bench();
    let p = pkg(&mut open, "lensbench");
    let honest = p.files.iter().find(|d| d.path == "glass.bench").unwrap().bytes.clone();
    let mut bad = honest.clone();
    bad.extend_from_slice(b"\n// evil\n");
    let at = p.files.iter().position(|d| d.path == "glass.bench").unwrap();
    p.files[at].bytes = honest;
    p.files.insert(
        at + 1,
        Doc {
            path: "glass.bench".into(),
            bytes: bad,
        },
    );
    assert_duplicate_refused(open, "duplicate glass.bench", "glass.bench");
}

/// Ruling: a package that holds any path twice is refused, with one finding naming the path; no copy is picked. The
/// order does not decide it: the tampered copy first (the old hole: the hash check's map kept the last copy while the
/// page ran the first) and the honest copy first both refuse with the K025 finding.
#[test]
fn rev77_duplicate_module_doc_tampered_first_honest_second_refuses() {
    let mut open = lens_bench();
    let p = pkg(&mut open, "lensbench");
    let honest = p.files.iter().find(|d| d.path == "glass.bench").unwrap().bytes.clone();
    let mut bad = honest.clone();
    bad.extend_from_slice(b"\n// evil\n");
    let at = p.files.iter().position(|d| d.path == "glass.bench").unwrap();
    p.files[at].bytes = bad;
    p.files.insert(
        at + 1,
        Doc {
            path: "glass.bench".into(),
            bytes: honest,
        },
    );
    assert_duplicate_refused(open, "duplicate glass.bench, evil first", "glass.bench");
}

#[test]
fn rev77_an_added_unlisted_file_refuses() {
    let mut open = lens_bench();
    pkg(&mut open, "lensbench").files.push(Doc {
        path: "extra.bench".into(),
        bytes: b"// unlisted\n".to_vec(),
    });
    assert_refused(open, "unlisted file");
}

/// Ruling: K004 (a listed file not given) does not refuse a delivered package: it still loads, the file showing as a
/// missing file. But the page's Diagnostics must show the K004 finding naming the missing file, so the person sees
/// what is missing instead of an unrelated parser error.
#[test]
fn rev77_a_deleted_listed_file_loads_with_a_k004_finding_naming_it() {
    let mut open = lens_bench();
    pkg(&mut open, "lensbench").files.retain(|d| d.path != "glass.bench");
    let (runs, s) = loaded(open);
    assert!(
        runs,
        "a package missing a listed file must still load: {:?}",
        s.diagnostics()
    );
    let named: Vec<_> = s
        .diagnostics()
        .into_iter()
        .filter(|d| d.code == "K004" && (d.message.contains("glass.bench") || d.file.as_deref() == Some("glass.bench")))
        .collect();
    assert!(
        !named.is_empty(),
        "no K004 finding names glass.bench: {:?}",
        s.diagnostics()
    );
}

/// Case and path variants of the manifest name are not the manifest: the package is loose files, as with no manifest.
/// Recorded as behavior (a package with its manifest renamed loads, exactly as one with it deleted does).
#[test]
fn rev77_manifest_under_another_name_is_loose_files() {
    for name in [
        "WB-PACKAGE.JSON",
        "./wb-package.json",
        "sub/wb-package.json",
        "wb-package.json ",
    ] {
        let mut open = lens_bench();
        tamper(&mut open);
        for d in &mut pkg(&mut open, "lensbench").files {
            if d.path == "wb-package.json" {
                d.path = name.into();
            }
        }
        let (runs, s) = loaded(open);
        assert!(runs, "{name}: {:?}", s.diagnostics());
    }
}

// ---- over-blocking probes: an honest package must load

#[test]
fn rev77_control_untouched_package_loads() {
    assert_loads(lens_bench(), "control");
}

#[test]
fn rev77_crlf_manifest_loads() {
    let mut open = lens_bench();
    let text = manifest_text(&mut open).replace('\n', "\r\n");
    set_manifest(&mut open, text.as_bytes());
    assert_loads(open, "CRLF");
}

#[test]
fn rev77_manifest_without_a_trailing_newline_loads() {
    let mut open = lens_bench();
    let text = manifest_text(&mut open).trim_end().to_string();
    set_manifest(&mut open, text.as_bytes());
    assert_loads(open, "no trailing newline");
}

#[test]
fn rev77_manifest_with_extra_trailing_newlines_loads() {
    let mut open = lens_bench();
    let text = format!("{}\n\n\n", manifest_text(&mut open));
    set_manifest(&mut open, text.as_bytes());
    assert_loads(open, "extra newlines");
}

#[test]
fn rev77_single_line_manifest_loads() {
    let mut open = lens_bench();
    let text = manifest_text(&mut open).replace("\n  ", "").replace('\n', "");
    set_manifest(&mut open, text.as_bytes());
    assert_loads(open, "single line");
}

#[test]
fn rev77_manifest_with_files_listed_first_loads() {
    let mut open = lens_bench();
    let text = manifest_text(&mut open);
    let at = text.find("  \"files\"").unwrap();
    let end = text[at..].find("\n  }").unwrap() + at + "\n  }".len();
    let files = text[at..end].to_string();
    let rest = format!("{}{}", text[..at].trim_end().trim_end_matches(','), &text[end..]);
    let rest = rest.replacen("{\n", &format!("{{\n{files},\n"), 1);
    set_manifest(&mut open, rest.as_bytes());
    assert_loads(open, "files first");
}

#[test]
fn rev77_manifest_with_a_bom_loads_or_is_refused_with_a_finding() {
    // a BOM before an honest manifest: either outcome is acceptable, but a refusal must say why
    let mut open = lens_bench();
    let mut bytes = vec![0xEF, 0xBB, 0xBF];
    bytes.extend(manifest_text(&mut open).into_bytes());
    set_manifest(&mut open, &bytes);
    let (runs, s) = loaded(open);
    assert!(
        runs || s.diagnostics().iter().any(|d| d.code.starts_with('K')),
        "{:?}",
        s.diagnostics()
    );
}

#[test]
fn rev77_manifest_less_package_of_loose_files_loads() {
    let mut open = lens_bench();
    let p = pkg(&mut open, "scene");
    p.files.retain(|d| d.path != "wb-package.json");
    let (_, s) = loaded(open);
    assert!(
        s.texts().run_files().into_iter().any(|f| f.path.starts_with("scene/")),
        "{:?}",
        s.diagnostics()
    );
    assert!(
        !s.diagnostics().iter().any(|d| d.code.starts_with('K')),
        "{:?}",
        s.diagnostics()
    );
}

#[test]
fn rev77_manifest_less_tampered_package_loads_as_loose_files() {
    // by design: deleting the manifest is how an author works; recorded so a change to it is seen
    let mut open = lens_bench();
    tamper(&mut open);
    pkg(&mut open, "lensbench")
        .files
        .retain(|d| d.path != "wb-package.json");
    let (runs, _) = loaded(open);
    assert!(runs);
}

#[test]
fn rev77_downloaded_docs_roundtrip_through_json_loads() {
    let open = lens_bench();
    let json = {
        let (_, mut s) = loaded(open);
        let f = s.bundle(&[0, 97, 115, 109]);
        let wb_abi::Request::Download { bytes, .. } = f
            .requests
            .iter()
            .find(|r| matches!(r, wb_abi::Request::Download { .. }))
            .unwrap()
        else {
            unreachable!()
        };
        String::from_utf8(bytes.clone()).unwrap()
    };
    let from = json.find("id=\"wb-docs\">").unwrap() + "id=\"wb-docs\">".len();
    let docs = &json[from..from + json[from..].find("</script>").unwrap()];
    let again = open_from_docs(docs).unwrap();
    assert_loads(again, "reopened download");
}
