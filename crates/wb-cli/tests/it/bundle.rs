//! `wb bundle` on real files: the single-file page, and its refusals.

use std::path::Path;
use std::process::{Command, Output};

const WB: &str = env!("CARGO_BIN_EXE_wb");

fn wb(args: &[&str]) -> Output {
    Command::new(WB).args(args).output().expect("run wb")
}
fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}
fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}
fn code(o: &Output) -> i32 {
    o.status.code().expect("exit code")
}

fn scratch(name: &str, bytes: &[u8]) -> String {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("wb-bundle-tests");
    std::fs::create_dir_all(&dir).expect("mkdir");
    let p = dir.join(name);
    std::fs::write(&p, bytes).expect("write");
    p.to_string_lossy().into_owned()
}

#[test]
fn bundle_writes_one_html_file_with_the_wasm_and_the_documents_inside() {
    let wasm = scratch("core.wasm", &[0, 97, 115, 109, 1, 0, 0, 0]);
    let doc = scratch("a.bench", b"bench 1\nfn one() -> int { return 1 }\n");
    let page = scratch("page.html", b"stale");
    let o = wb(&["bundle", &doc, "--wasm", &wasm, "--out", &page]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    assert!(out(&o).contains("page.html"), "{}", out(&o));
    let html = std::fs::read_to_string(&page).expect("page written");
    assert!(html.starts_with("<!doctype html>"), "{}", &html[..60.min(html.len())]);
    assert!(
        html.contains("id=\"wb-wasm\" data-encoding=\"gzip\">H4sI"),
        "the wasm, gzipped, as base64 (a gzip member starts 1f 8b 08)"
    );
    assert!(html.contains("fn one() -> int { return 1 }"));
    assert!(
        html.contains("\"name\":\"a.bench\""),
        "documents are named by their file name"
    );
    assert!(!html.contains("<!--wb:"));
}

/// An artifact host refuses a page that holds U+FFFD, taking it for a sign of broken UTF-8, so none of the page's own
/// files may write one: they spell it as an escape.
#[test]
fn a_bundled_page_holds_no_replacement_character() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("bundle-replacement");
    std::fs::create_dir_all(&dir).unwrap();
    let bench = dir.join("x.bench");
    std::fs::write(&bench, "bench 1\n").unwrap();
    let html = dir.join("x.html");
    let o = wb(&["bundle", bench.to_str().unwrap(), "--out", html.to_str().unwrap()]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let page = std::fs::read_to_string(&html).unwrap();
    let at = page.lines().position(|l| l.contains('\u{fffd}'));
    assert_eq!(at, None, "line {:?} of the page holds U+FFFD", at.map(|n| n + 1));
}

#[test]
fn bundle_titles_the_page_by_the_programs_stem_and_title_overrides_it() {
    let wasm = scratch("core-title.wasm", &[0, 97, 115, 109, 1, 0, 0, 0]);
    let doc = scratch("pendulum.bench", b"bench 1\nfn one() -> int { return 1 }\n");
    let page = scratch("title-page.html", b"stale");
    let o = wb(&["bundle", &doc, "--wasm", &wasm, "--out", &page]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    let html = std::fs::read_to_string(&page).expect("page written");
    assert!(html.contains("<title>pendulum</title>"), "{}", &html[..200]);
    let o = wb(&["bundle", &doc, "--wasm", &wasm, "--out", &page, "--title", "Swing <1>"]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    let html = std::fs::read_to_string(&page).expect("page written");
    assert!(html.contains("<title>Swing &lt;1&gt;</title>"), "{}", &html[..200]);
    let o = wb(&["bundle", &doc, "--wasm", &wasm, "--out", &page, "--title"]);
    assert_eq!(code(&o), 2, "{}{}", out(&o), err(&o));
    assert!(err(&o).contains("--title"), "{}", err(&o));
}

#[test]
fn bundle_output_is_the_same_bytes_every_time() {
    let wasm = scratch("core2.wasm", &[0, 97, 115, 109]);
    let doc = scratch("b.bench", b"bench 1\n");
    let (p1, p2) = (scratch("p1.html", b""), scratch("p2.html", b""));
    assert_eq!(code(&wb(&["bundle", &doc, "--wasm", &wasm, "--out", &p1])), 0);
    assert_eq!(code(&wb(&["bundle", &doc, "--wasm", &wasm, "--out", &p2])), 0);
    assert_eq!(std::fs::read(&p1).unwrap(), std::fs::read(&p2).unwrap());
}

#[test]
fn bundle_script_is_valid_javascript_when_node_is_there() {
    let wasm = scratch("core3.wasm", &[0, 97, 115, 109]);
    let doc = scratch("c.bench", b"bench 1\n");
    let page = scratch("p3.html", b"");
    assert_eq!(code(&wb(&["bundle", &doc, "--wasm", &wasm, "--out", &page])), 0);
    let html = std::fs::read_to_string(&page).unwrap();
    let start = html.find("<script type=\"module\">").expect("module script") + "<script type=\"module\">".len();
    let end = html[start..].find("</script>").expect("end") + start;
    let js = scratch("p3.mjs", &html.as_bytes()[start..end]);
    let Ok(node) = Command::new("node").arg("--check").arg(&js).output() else {
        return; // no node on this machine; the check is a bonus
    };
    assert!(node.status.success(), "{}", String::from_utf8_lossy(&node.stderr));
}

#[test]
fn a_core_that_is_not_wasm_is_refused_and_nothing_is_written() {
    let doc = scratch("notwasm.bench", b"bench 1\n");
    for (name, bytes) in [("empty.wasm", &b""[..]), ("text.wasm", &b"not a module"[..])] {
        let wasm = scratch(name, bytes);
        let page = scratch("notwasm.html", b"stale");
        let o = wb(&["bundle", &doc, "--wasm", &wasm, "--out", &page]);
        assert_eq!(code(&o), 4, "{name}: {}{}", out(&o), err(&o));
        assert!(err(&o).contains("not a wasm module"), "{name}: {}", err(&o));
        assert_eq!(std::fs::read(&page).unwrap(), b"stale", "{name}: the page was written");
    }
}

#[test]
fn bundle_usage_errors_say_what_to_do() {
    let o = wb(&["bundle"]);
    assert_eq!(code(&o), 2);
    assert!(err(&o).contains("wb bundle --help"), "{}", err(&o));
    let doc = scratch("d.bench", b"bench 1\n");
    let o = wb(&["bundle", &doc]);
    assert_eq!(code(&o), 2);
    assert!(err(&o).contains("--wasm") && err(&o).contains("--out"), "{}", err(&o));
    let o = wb(&["bundle", &doc, "--wasm", "nope/core.wasm", "--out", "x.html"]);
    assert_eq!(code(&o), 4);
    assert!(err(&o).contains("nope/core.wasm"), "{}", err(&o));
    let o = wb(&["bundle", "--help"]);
    assert_eq!(code(&o), 0);
    assert!(out(&o).contains("example"));
}

#[test]
fn bundle_takes_a_package_folder_its_manifest_and_every_file_it_lists() {
    let wasm = scratch("core-pkg.wasm", &[0, 97, 115, 109]);
    let main = scratch("w.bench", b"bench 1\nuse lang { pi }\n");
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("wb-bundle-tests")
        .join("lang");
    std::fs::create_dir_all(&dir).expect("mkdir");
    let module = "bench 1\nexport fn pi() -> f64 { return 3.0 }\n";
    std::fs::write(dir.join("lang.bench"), module).expect("write");
    let manifest = r#"{"name": "lang", "version": "0.1.0", "modules": ["lang.bench"], "files": {"lang.bench": "sha256-poCJyz7xME01rnlyZDYSje9b9xJ/drhcWTvv/tr8Y8g="}}"#;
    std::fs::write(dir.join("wb-package.json"), manifest).expect("write");
    let page = scratch("pkg.html", b"");
    let o = wb(&[
        "bundle",
        &main,
        "--package",
        dir.to_str().expect("a path"),
        "--wasm",
        &wasm,
        "--out",
        &page,
    ]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    let html = std::fs::read_to_string(&page).expect("page written");
    assert!(
        html.contains(r#""name":"lang.bench","text":"bench 1\nexport fn pi()"#),
        "{html}"
    );
    assert!(html.contains(r#""package":"lang""#));
    assert!(html.contains(r#""name":"wb-package.json""#));
    let missing = wb(&[
        "bundle",
        &main,
        "--package",
        "/no/such/dir",
        "--wasm",
        &wasm,
        "--out",
        &page,
    ]);
    assert_eq!(code(&missing), 4, "{}", err(&missing));
}

/// A package folder `packages/lang/` under `root`, holding `pi`.
fn lang_package(root: &Path) {
    let dir = root.join("packages").join("lang");
    std::fs::create_dir_all(&dir).expect("mkdir");
    std::fs::write(
        dir.join("lang.bench"),
        "bench 1\nexport fn pi() -> f64 { return 3.0 }\n",
    )
    .expect("write");
    let manifest = r#"{"name": "lang", "version": "0.1.0", "modules": ["lang.bench"], "files": {"lang.bench": "sha256-poCJyz7xME01rnlyZDYSje9b9xJ/drhcWTvv/tr8Y8g="}}"#;
    std::fs::write(dir.join("wb-package.json"), manifest).expect("write");
}

fn fresh(name: &str) -> std::path::PathBuf {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("wb-bundle-found")
        .join(name);
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("mkdir");
    root
}

fn bundle(main: &Path, wasm: &str, page: &Path) -> Output {
    wb(&[
        "bundle",
        main.to_str().expect("path"),
        "--wasm",
        wasm,
        "--out",
        page.to_str().expect("path"),
    ])
}

/// A workbench file's packages are found as `wb check` finds them (`packages/<name>/` beside the file or in a folder
/// above), so a bundle with no `--package` carries them (leaf 6pMpyq: the page said A005 for a lone file).
#[test]
fn bundle_finds_the_packages_a_file_uses_beside_it_and_above_it() {
    let wasm = scratch("core-found.wasm", &[0, 97, 115, 109]);
    for (name, entry_dir) in [("beside", ""), ("above", "apps/deep")] {
        let root = fresh(name);
        lang_package(&root);
        let folder = root.join(entry_dir);
        std::fs::create_dir_all(&folder).expect("mkdir");
        let main = folder.join("w.bench");
        std::fs::write(&main, "bench 1\nuse lang { pi }\n").expect("write");
        let page = root.join("page.html");
        let o = bundle(&main, &wasm, &page);
        assert_eq!(code(&o), 0, "{name}: {}{}", out(&o), err(&o));
        let html = std::fs::read_to_string(&page).expect("page written");
        assert!(
            html.contains(r#""name":"lang.bench""#),
            "{name}: the package is in the page"
        );
        assert!(html.contains(r#""package":"lang""#), "{name}");
    }
}

/// The files of the package `name` as a bundled page carries them (its `wb-docs` script): path to bytes.
fn page_package(html: &str, name: &str) -> wb_package::Files {
    let open = r#"id="wb-docs">"#;
    let start = html.find(open).expect("a wb-docs script") + open.len();
    let end = start + html[start..].find("</script>").expect("its end");
    let docs = wb_base::parse(&html[start..end]).expect("the documents are JSON");
    docs.as_array()
        .expect("an array")
        .iter()
        .filter(|d| d.get("package").and_then(|p| p.as_str()) == Some(name))
        .map(|d| {
            let path = d.get("name").and_then(|v| v.as_str()).expect("a name");
            let text = d.get("text").and_then(|v| v.as_str()).expect("a text");
            (path.to_string(), text.as_bytes().to_vec())
        })
        .collect()
}

/// What `wb bundle` carries passes the `Delivered` check (a caller that runs it on a page's documents refuses a tampered file): a bundled package passes, and one of its files
/// changed after bundling is a K006 error where the same files on the author's disk would only warn.
#[test]
fn a_bundled_package_with_a_file_tampered_after_bundling_is_a_k006_error_when_delivered() {
    use wb_package::{PackageSource, check_package, check_package_from};
    let wasm = scratch("core-tamper.wasm", &[0, 97, 115, 109]);
    let root = fresh("tamper");
    lang_package(&root);
    let main = root.join("w.bench");
    std::fs::write(&main, "bench 1\nuse lang { pi }\n").expect("write");
    let page = root.join("page.html");
    let o = bundle(&main, &wasm, &page);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    let html = std::fs::read_to_string(&page).expect("page written");

    let files = page_package(&html, "lang");
    assert!(files.contains_key("lang.bench") && files.contains_key("wb-package.json"));
    let clean = check_package(&files);
    assert_eq!(
        clean.diagnostics,
        vec![],
        "the bundled package checks clean as delivered"
    );

    let mut tampered = files.clone();
    let module = tampered.get_mut("lang.bench").expect("module");
    *module = String::from_utf8(module.clone())
        .expect("text")
        .replace("3.0", "4.0")
        .into_bytes();
    let c = check_package(&tampered);
    assert_eq!(
        c.diagnostics.iter().map(|d| (d.code, d.severity)).collect::<Vec<_>>(),
        [("K006", wb_base::Severity::Error)]
    );
    assert_eq!(c.diagnostics[0].file.as_deref(), Some("lang.bench"));
    let own = check_package_from(&tampered, PackageSource::Authored);
    assert_eq!(own.diagnostics[0].severity, wb_base::Severity::Warning);
}

#[test]
fn bundle_finds_the_packages_of_the_repos_own_workbench_files() {
    let wasm = scratch("core-repo.wasm", &[0, 97, 115, 109]);
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates/fixtures/workbench-page");
    for (file, package) in [("camera/camera.bench", "scene"), ("survey/survey.bench", "tally")] {
        let page = Path::new(&scratch(&format!("repo-{package}.html"), b"")).to_path_buf();
        let o = bundle(&repo.join(file), &wasm, &page);
        assert_eq!(code(&o), 0, "{file}: {}{}", out(&o), err(&o));
        let html = std::fs::read_to_string(&page).expect("page written");
        assert!(
            html.contains(&format!(r#""package":"{package}""#)),
            "{file}: {package} is in the page"
        );
    }
}

/// The check reads a package's `modules` only: its examples and refusals (which do not check clean on purpose) are
/// bundled but not part of what `use` finds.
#[test]
fn bundle_checks_a_package_by_its_modules_not_its_examples_and_refusals() {
    let wasm = scratch("core-lens.wasm", &[0, 97, 115, 109]);
    let main = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/lens-bench/lens-bench.bench");
    let page = Path::new(&scratch("repo-lens.html", b"")).to_path_buf();
    let o = bundle(&main, &wasm, &page);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
}

#[test]
fn bundle_refuses_a_package_it_cannot_find_and_says_where_it_looked() {
    let wasm = scratch("core-lost.wasm", &[0, 97, 115, 109]);
    let root = fresh("lost");
    let main = root.join("w.bench");
    std::fs::write(&main, "bench 1\nuse lang { pi }\n").expect("write");
    let page = root.join("page.html");
    let o = bundle(&main, &wasm, &page);
    assert_eq!(code(&o), 4, "{}{}", out(&o), err(&o));
    let e = err(&o);
    assert!(
        e.contains("lang") && e.contains("packages/lang") && e.contains("--package"),
        "{e}"
    );
    assert!(!page.exists(), "nothing is written");
}

#[test]
fn bundle_needs_no_folder_for_the_kits_own_packages() {
    let wasm = scratch("core-kit.wasm", &[0, 97, 115, 109]);
    let root = fresh("kit");
    let main = root.join("w.bench");
    std::fs::write(&main, "bench 1\nuse view { el }\nuse units { mm }\n").expect("write");
    let page = root.join("page.html");
    let o = bundle(&main, &wasm, &page);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
}

const BROKEN: &[u8] = b"bench 1\nfn total(xs: [int]) -> int { return missing }\n";
const WARNING_ONLY: &[u8] = b"bench 1\nfn total(xs: inout [int]) -> int { return xs.count }\n";

/// A package `lang` under `root/packages/` whose one module does not check, hashed so the manifest is honest.
fn broken_package(root: &Path) {
    let dir = root.join("packages").join("lang");
    std::fs::create_dir_all(&dir).expect("mkdir");
    std::fs::write(
        dir.join("lang.bench"),
        "bench 1\nexport fn pi() -> f64 { return missing }\n",
    )
    .expect("write");
    let manifest = r#"{"name": "lang", "version": "0.1.0", "modules": ["lang.bench"], "files": {}}"#;
    std::fs::write(dir.join("wb-package.json"), manifest).expect("write");
    let o = wb(&["package", "hash", dir.to_str().expect("path")]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
}

#[test]
fn bundle_refuses_an_entry_that_does_not_check_and_writes_nothing() {
    let wasm = scratch("core-bad.wasm", &[0, 97, 115, 109]);
    let root = fresh("bad-entry");
    let main = root.join("w.bench");
    std::fs::write(&main, BROKEN).expect("write");
    let page = root.join("page.html");
    let o = bundle(&main, &wasm, &page);
    assert_eq!(code(&o), 1, "{}{}", out(&o), err(&o));
    assert!(
        out(&o).contains("w.bench:2:") && out(&o).contains("1 finding"),
        "{}",
        out(&o)
    );
    assert!(err(&o).contains("--allow-errors"), "{}", err(&o));
    assert!(!page.exists(), "a refusal writes no --out");
}

#[test]
fn bundle_refuses_a_second_file_that_does_not_check() {
    let wasm = scratch("core-bad2.wasm", &[0, 97, 115, 109]);
    let root = fresh("bad-second");
    let (a, b) = (root.join("a.bench"), root.join("b.bench"));
    std::fs::write(&a, "bench 1\n").expect("write");
    std::fs::write(&b, BROKEN).expect("write");
    let page = root.join("page.html");
    let o = wb(&[
        "bundle",
        a.to_str().expect("path"),
        b.to_str().expect("path"),
        "--wasm",
        &wasm,
        "--out",
        page.to_str().expect("path"),
    ]);
    assert_eq!(code(&o), 1, "{}{}", out(&o), err(&o));
    assert!(out(&o).contains("b.bench:2:"), "{}", out(&o));
    assert!(!page.exists());
}

#[test]
fn bundle_refuses_a_package_module_that_does_not_check() {
    let wasm = scratch("core-bad-pkg.wasm", &[0, 97, 115, 109]);
    let root = fresh("bad-package");
    broken_package(&root);
    let main = root.join("w.bench");
    std::fs::write(&main, "bench 1\nuse lang { pi }\n").expect("write");
    let page = root.join("page.html");
    let o = bundle(&main, &wasm, &page);
    assert_eq!(code(&o), 1, "{}{}", out(&o), err(&o));
    assert!(
        out(&o).contains("lang.bench"),
        "the finding names the module: {}",
        out(&o)
    );
    assert!(!page.exists());
}

#[test]
fn bundle_refuses_a_package_named_with_package_that_does_not_check() {
    let wasm = scratch("core-bad-pkg2.wasm", &[0, 97, 115, 109]);
    let root = fresh("bad-named-package");
    broken_package(&root);
    let main = root.join("elsewhere").join("w.bench");
    std::fs::create_dir_all(main.parent().expect("dir")).expect("mkdir");
    std::fs::write(&main, "bench 1\nuse lang { pi }\n").expect("write");
    let page = root.join("page.html");
    let o = wb(&[
        "bundle",
        main.to_str().expect("path"),
        "--package",
        root.join("packages").join("lang").to_str().expect("path"),
        "--wasm",
        &wasm,
        "--out",
        page.to_str().expect("path"),
    ]);
    assert_eq!(code(&o), 1, "{}{}", out(&o), err(&o));
    assert!(out(&o).contains("lang.bench"), "{}", out(&o));
    assert!(!page.exists());
}

#[test]
fn bundle_prints_warnings_and_still_writes() {
    let wasm = scratch("core-warn.wasm", &[0, 97, 115, 109]);
    let root = fresh("warning-only");
    let main = root.join("w.bench");
    std::fs::write(&main, WARNING_ONLY).expect("write");
    let page = root.join("page.html");
    let o = bundle(&main, &wasm, &page);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    assert!(out(&o).contains("W001"), "the warning is printed: {}", out(&o));
    assert!(out(&o).contains("wrote"), "{}", out(&o));
    assert!(page.exists());
}

#[test]
fn bundle_prints_the_declaration_an_artifact_host_needs() {
    let wasm = scratch("core-declare.wasm", &[0, 97, 115, 109]);
    let root = fresh("declaration");
    let main = root.join("w.bench");
    std::fs::write(&main, WARNING_ONLY).expect("write");
    let page = root.join("page.html");
    let o = bundle(&main, &wasm, &page);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    assert!(
        out(&o).contains("artifact declaration: {\"downloads\": true, \"sample\": {}}\n"),
        "{}",
        out(&o)
    );
}

#[test]
fn allow_errors_writes_the_page_anyway_and_says_so() {
    let wasm = scratch("core-allow.wasm", &[0, 97, 115, 109]);
    let root = fresh("allow-errors");
    let main = root.join("w.bench");
    std::fs::write(&main, BROKEN).expect("write");
    let page = root.join("page.html");
    let o = wb(&[
        "bundle",
        main.to_str().expect("path"),
        "--allow-errors",
        "--wasm",
        &wasm,
        "--out",
        page.to_str().expect("path"),
    ]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    assert!(err(&o).contains("--allow-errors"), "{}", err(&o));
    assert!(page.exists());
    // what a file that does not check uses cannot be known, so no short declaration is printed
    assert!(!out(&o).contains("artifact declaration:"), "{}", out(&o));
    assert!(err(&o).contains("no artifact declaration"), "{}", err(&o));
}

#[test]
fn allow_errors_still_declares_what_a_checking_file_uses() {
    let wasm = scratch("core-allow-kept.wasm", &[0, 97, 115, 109]);
    let root = fresh("allow-errors-kept");
    let main = root.join("w.bench");
    std::fs::write(
        &main,
        "bench 1\nrecord St { persist n: int = 0 }\npub builder B { x: int = 0 }\npub language B {\n  fn init(p: B) -> St { return St() }\n}\npub let b = B()\n",
    )
    .expect("write");
    let page = root.join("page.html");
    let o = wb(&[
        "bundle",
        main.to_str().expect("path"),
        "--allow-errors",
        "--wasm",
        &wasm,
        "--out",
        page.to_str().expect("path"),
    ]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    assert!(
        out(&o).contains("artifact declaration: {\"downloads\": true, \"sample\": {}, \"db\": {}, \"user\": {}}\n"),
        "{}",
        out(&o)
    );
}

#[test]
fn bundle_refuses_a_workbench_file_that_does_not_check() {
    let wasm = scratch("core-bad-wb.wasm", &[0, 97, 115, 109]);
    let root = fresh("bad-workbench");
    let main = root.join("w.bench");
    std::fs::write(
        &main,
        "bench 1\nuse workbench { Workbench }\nfn f() -> int { return missing }\n",
    )
    .expect("write");
    let page = root.join("page.html");
    let o = bundle(&main, &wasm, &page);
    assert_eq!(code(&o), 1, "{}{}", out(&o), err(&o));
    assert!(!page.exists());
}

/// An author edits a package and never rehashes it: the bundle computes the hashes from the folder and writes them
/// into the manifest it carries, so what the page receives is a hashed package.
#[test]
fn bundle_writes_the_hashes_of_the_package_folder_into_the_bundled_manifest() {
    let wasm = scratch("core-hashes.wasm", &[0, 97, 115, 109]);
    let root = fresh("rehash");
    let dir = root.join("packages").join("lang");
    std::fs::create_dir_all(&dir).expect("mkdir");
    let module = "bench 1\nexport fn pi() -> f64 { return 3.14 }\n";
    std::fs::write(dir.join("lang.bench"), module).expect("write");
    std::fs::write(dir.join("notes.txt"), "an unlisted file").expect("write");
    let stale = wb_package::hash_bytes(b"an older edit");
    let manifest = format!(
        r#"{{"name": "lang", "version": "0.1.0", "modules": ["lang.bench"], "files": {{"lang.bench": "{stale}"}}}}"#
    );
    std::fs::write(dir.join("wb-package.json"), manifest).expect("write");
    let main = root.join("w.bench");
    std::fs::write(&main, "bench 1\nuse lang { pi }\n").expect("write");
    let page = root.join("page.html");
    let o = bundle(&main, &wasm, &page);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    let html = std::fs::read_to_string(&page).expect("page written");
    let json = |h: &str| h.replace('/', "\\/");
    let fresh_hash = wb_package::hash_bytes(module.as_bytes());
    assert!(
        html.contains(&fresh_hash) || html.contains(&json(&fresh_hash)),
        "the module's current hash is in the bundled manifest"
    );
    assert!(
        !html.contains(&stale) && !html.contains(&json(&stale)),
        "the stale hash is gone"
    );
    assert!(
        html.contains(r#""name":"notes.txt""#),
        "an unlisted file is carried and hashed"
    );
}

/// A picture a package carries: a PNG's signature and bytes no UTF-8 text holds.
fn picture() -> Vec<u8> {
    let mut png = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D];
    png.extend((0..=255u8).rev());
    png
}

/// A workbench folder: `w.bench` uses the package `pic`, whose module reads `img.png` as `Bytes`. `listed` says whether
/// the package's manifest lists the picture (it is then the package's file) or the folder just holds it.
fn pic_workbench(name: &str, listed: bool) -> std::path::PathBuf {
    let root = fresh(name);
    let dir = root.join("packages").join("pic");
    std::fs::create_dir_all(&dir).expect("mkdir");
    let module = "bench 1\nfile IMG: Bytes = \"img.png\"\nexport fn image() -> Bytes { return IMG }\n";
    std::fs::write(dir.join("pic.bench"), module).expect("write");
    std::fs::write(dir.join("img.png"), picture()).expect("write");
    let files = if listed {
        format!(
            r#", "files": {{"img.png": "{}", "pic.bench": "{}"}}"#,
            wb_package::hash_bytes(&picture()),
            wb_package::hash_bytes(module.as_bytes())
        )
    } else {
        String::new()
    };
    std::fs::write(
        dir.join("wb-package.json"),
        format!(r#"{{"name": "pic", "version": "0.1.0", "modules": ["pic.bench"]{files}}}"#),
    )
    .expect("write");
    std::fs::write(
        root.join("w.bench"),
        "bench 1\nuse pic { image }\nfn all() -> Bytes { return image() }\n",
    )
    .expect("write");
    root
}

/// What the page core's run gives for `all` over the documents of a bundled page.
fn page_all(html: &str) -> String {
    let open = r#"id="wb-docs">"#;
    let start = html.find(open).expect("a wb-docs script") + open.len();
    let json = &html[start..start + html[start..].find("</script>").expect("its end")];
    let opened = wb_core::texts::open_from_docs(json).expect("a documents list");
    let program = opened.program.clone().expect("a Program").1;
    let texts = wb_core::texts::Texts::open(opened);
    let sources = wb_core::sources::sources_of(&texts.run_files());
    match wb_core::run::run_function_in("w.bench", &program, "all", &sources, None) {
        wb_core::result::Outcome::Value(v) => wb_base::canonical(&v),
        other => panic!("{other:?}"),
    }
}

/// The Stage 1 image filter's path: a PNG a package lists is bundled as bytes (base64 in the page), and the page core
/// reads the same bytes headless does.
#[test]
fn a_bundled_package_carries_the_png_it_lists_and_the_page_reads_what_headless_does() {
    let wasm = scratch("core-png.wasm", &[0, 97, 115, 109, 1, 0, 0, 0]);
    let root = pic_workbench("png-listed", true);
    let main = root.join("w.bench");
    let page = root.join("page.html");
    let o = bundle(&main, &wasm, &page);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    assert!(
        !format!("{}{}", out(&o), err(&o)).contains("skipped"),
        "{}{}",
        out(&o),
        err(&o)
    );
    let html = std::fs::read_to_string(&page).expect("page written");
    assert!(
        html.contains(r#""encoding":"base64""#),
        "the picture is base64 in the page"
    );
    let headless = wb(&["bench", "run", main.to_str().expect("utf-8"), "all"]);
    assert_eq!(code(&headless), 0, "{}{}", out(&headless), err(&headless));
    let headless = wb_base::canonical(&wb_base::parse(out(&headless).trim()).expect("JSON"));
    let want = wb_base::canonical(&wb_base::Value::Array(
        picture()
            .iter()
            .map(|b| wb_base::Value::Number(f64::from(*b)))
            .collect(),
    ));
    assert_eq!(headless, want, "headless reads the picture's bytes");
    assert_eq!(page_all(&html), headless, "so does the page core");
}

/// A non-text file the manifest does not list is still no part of the package: skipped with K024's message.
#[test]
fn a_png_the_manifest_does_not_list_is_still_skipped_and_said_so() {
    let wasm = scratch("core-png2.wasm", &[0, 97, 115, 109, 1, 0, 0, 0]);
    let root = pic_workbench("png-unlisted", false);
    let page = root.join("page.html");
    let o = bundle(&root.join("w.bench"), &wasm, &page);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    assert!(
        format!("{}{}", out(&o), err(&o)).contains("skipped"),
        "{}{}",
        out(&o),
        err(&o)
    );
    let html = std::fs::read_to_string(&page).expect("page written");
    assert!(!html.contains(r#""name":"img.png""#), "an unlisted file is not carried");
}

/// A package folder that holds a non-text file the manifest does not list (a screenshot, say): it is no part of the
/// package, so `wb bundle` skips the file with a warning and bundles the rest (the same file is a K024 warning in
/// `wb bench check`; the manifest `wb bundle` writes does not list the file either).
#[test]
fn bundle_skips_a_non_text_file_in_a_package_and_warns() {
    let wasm = scratch("core-binary.wasm", &[0, 97, 115, 109, 1, 0, 0, 0]);
    let root = fresh("binary-file");
    let dir = root.join("packages").join("lang");
    std::fs::create_dir_all(&dir).expect("mkdir");
    std::fs::write(
        dir.join("lang.bench"),
        "bench 1\nexport fn pi() -> f64 { return 3.14 }\n",
    )
    .expect("write");
    std::fs::write(dir.join("shot.png"), [0xff, 0xfe, 1, 2]).expect("write");
    std::fs::write(
        dir.join("wb-package.json"),
        r#"{"name": "lang", "version": "0.1.0", "modules": ["lang.bench"]}"#,
    )
    .expect("write");
    let main = root.join("w.bench");
    std::fs::write(&main, "bench 1\nuse lang { pi }\n").expect("write");
    let page = root.join("page.html");
    let o = bundle(&main, &wasm, &page);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    let said = format!("{}{}", out(&o), err(&o));
    assert!(said.contains("skipped") && said.contains("shot.png"), "{said}");
    let html = std::fs::read_to_string(&page).expect("page written");
    assert!(!html.contains("shot.png"), "the file is not carried in the bundle");
}

/// D6TArU: a package module that is not UTF-8 is refused with one K007 line naming it, the skip warnings before it
/// still printed, and no Debug dump.
#[test]
fn bundle_names_a_module_that_is_not_utf8_and_prints_its_warnings() {
    let wasm = scratch("core-k007.wasm", &[0, 97, 115, 109, 1, 0, 0, 0]);
    let root = fresh("non-utf8-module");
    let dir = root.join("packages").join("pk");
    std::fs::create_dir_all(&dir).expect("mkdir");
    std::fs::write(
        dir.join("wb-package.json"),
        r#"{"name": "pk", "version": "1.0.0", "modules": ["tiles.bench"], "files": {}}"#,
    )
    .expect("write");
    std::fs::write(dir.join("tiles.bench"), b"bench 1\n\xff\n").expect("write");
    std::fs::write(dir.join("shot.png"), b"\x89PNG\xff").expect("write");
    let main = root.join("w.bench");
    std::fs::write(&main, "bench 1\nuse pk\n").expect("write");
    let page = root.join("page.html");
    let o = bundle(&main, &wasm, &page);
    let all = format!("{}{}", out(&o), err(&o));
    assert_eq!(code(&o), 4, "{all}");
    assert!(all.contains("K007") && all.contains("tiles.bench"), "{all}");
    assert!(all.contains("skipped") && all.contains("shot.png"), "{all}");
    assert!(
        !all.contains("PackageDiagnostic") && !all.contains("severity:"),
        "{all}"
    );
    assert!(!page.exists());
}

#[test]
fn a_searching_model_declares_web_search_and_another_declares_sample_alone() {
    let wasm = scratch("core-search.wasm", &[0, 97, 115, 109]);
    let program = |search: bool| {
        format!(
            "bench 1\nuse host {{ Model, Tier, Ask, Answered }}\nlet ai: Model = Model(tier: .fast, search: {search})\nrecord St {{ n: int = 0 }}\npub builder B {{ x: int = 0 }}\npub language B {{\n  fn init(p: B) -> St {{ return St() }}\n  fn step(st: inout St, p: B, asks: inout [Ask max 1], got: [Answered max 1]) {{}}\n}}\npub let b = B()\n"
        )
    };
    for (search, sample) in [(true, "{\"webSearch\": true}"), (false, "{}")] {
        let root = fresh(&format!("search-{search}"));
        let main = root.join("w.bench");
        std::fs::write(&main, program(search)).expect("write");
        let page = root.join("page.html");
        let o = wb(&[
            "bundle",
            main.to_str().expect("path"),
            "--wasm",
            &wasm,
            "--out",
            page.to_str().expect("path"),
        ]);
        assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
        let want = format!("artifact declaration: {{\"downloads\": true, \"sample\": {sample}}}\n");
        assert!(out(&o).contains(&want), "{}", out(&o));
    }
}

#[test]
fn a_bundle_names_what_the_places_a_page_runs_in_refuse() {
    let wasm = scratch("core-places.wasm", &[0, 97, 115, 109]);
    let program = "bench 1\nuse host { Model, Ask, Answered }\nlet near: Model = Model(prefer: \"near\", fallback: .refuse)\nlet far: Model = Model(prefer: \"far\")\nrecord St { n: int = 0 }\npub builder B { x: int = 0 }\npub language B {\n  fn init(p: B) -> St { return St() }\n  fn step(st: inout St, p: B, asks: inout [Ask max 1], got: [Answered max 1]) {}\n}\npub let b = B()\n";
    let root = fresh("places");
    let main = root.join("w.bench");
    std::fs::write(&main, program).expect("write");
    let page = root.join("page.html");
    let o = wb(&[
        "bundle",
        main.to_str().expect("path"),
        "--wasm",
        &wasm,
        "--out",
        page.to_str().expect("path"),
    ]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    let want = "refused on a plain page: host.model\n\
                refused in a Claude artifact: host.model near only\n\
                in a Claude artifact its own model answers for far\n";
    assert!(out(&o).contains(want), "{}", out(&o));
    assert!(!out(&o).contains("wb run --live`:"), "{}", out(&o));
}
