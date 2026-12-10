//! `wb bundle --loader`: the npm package of the page's runtime and the small loader page, written into a folder.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const WB: &str = env!("CARGO_BIN_EXE_wb");
const VERSION: &str = env!("CARGO_PKG_VERSION");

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

fn scratch_dir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("wb-bundle-loader-tests")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    dir
}
fn scratch(dir: &Path, name: &str, bytes: &[u8]) -> String {
    let p = dir.join(name);
    std::fs::write(&p, bytes).expect("write");
    p.to_string_lossy().into_owned()
}
fn s(p: &Path) -> &str {
    p.to_str().expect("utf-8 path")
}

const CORE: [u8; 12] = [0, 97, 115, 109, 1, 0, 0, 0, 9, 8, 7, 255];

#[test]
fn loader_writes_the_page_and_the_package_files_into_the_folder() {
    let dir = scratch_dir("files");
    let wasm = scratch(&dir, "in.wasm", &CORE);
    let doc = scratch(&dir, "pendulum.bench", b"bench 1\nfn one() -> int { return 1 }\n");
    let dest = dir.join("out");
    std::fs::create_dir_all(&dest).expect("mkdir");
    let o = wb(&["bundle", &doc, "--wasm", &wasm, "--loader", "--out", s(&dest)]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    for f in ["loader.html", "package.json", "page.js", "core.js"] {
        assert!(dest.join(f).is_file(), "{f} is written: {}", out(&o));
    }
    let html = std::fs::read_to_string(dest.join("loader.html")).expect("loader");
    assert!(html.contains("<title>pendulum</title>"));
    assert!(html.contains("fn one() -> int { return 1 }"), "the document is inline");
    let pin = format!("https://cdn.jsdelivr.net/npm/@bensyverson/wb@{VERSION}/");
    assert!(html.contains(&format!("src=\"{pin}core.js\"")), "{html}");
    assert!(html.contains(&format!("src=\"{pin}page.js\"")), "{html}");
    assert!(!html.contains("id=\"wb-wasm\""), "the loader holds no core");
    assert!(out(&o).contains("loader.html"), "{}", out(&o));
    assert!(
        out(&o).contains("@bensyverson/wb"),
        "it says which package to publish: {}",
        out(&o)
    );
}

#[test]
fn the_package_version_is_the_release_version_and_core_js_decodes_to_the_core() {
    let dir = scratch_dir("version");
    let wasm = scratch(&dir, "in.wasm", &CORE);
    let doc = scratch(&dir, "a.bench", b"bench 1\n");
    let dest = dir.join("out");
    std::fs::create_dir_all(&dest).expect("mkdir");
    let o = wb(&[
        "bundle",
        &doc,
        "--wasm",
        &wasm,
        "--loader",
        "--out",
        s(&dest),
        "--allow-errors",
    ]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    let json = std::fs::read_to_string(dest.join("package.json")).expect("package.json");
    assert!(json.contains(&format!("\"version\": \"{VERSION}\"")), "{json}");
    assert!(json.contains("\"name\": \"@bensyverson/wb\""), "{json}");
    let v = wb(&["--version"]);
    assert!(out(&v).contains(VERSION), "wb --version says {}: {}", VERSION, out(&v));
    let core_js = std::fs::read_to_string(dest.join("core.js")).expect("core.js");
    let b64 = core_js
        .strip_prefix("globalThis.wbCoreBase64 = \"")
        .and_then(|r| r.strip_suffix("\";\n"))
        .expect("one assignment");
    assert_eq!(wb_base::base64::decode(b64).expect("base64"), CORE);
}

#[test]
fn loader_checks_first_and_a_missing_folder_is_refused_with_nothing_written() {
    let dir = scratch_dir("refuse");
    let wasm = scratch(&dir, "in.wasm", &CORE);
    let bad = scratch(&dir, "bad.bench", b"bench 1\nfn one( -> int {\n");
    let dest = dir.join("out");
    std::fs::create_dir_all(&dest).expect("mkdir");
    let o = wb(&["bundle", &bad, "--wasm", &wasm, "--loader", "--out", s(&dest)]);
    assert_eq!(code(&o), 1, "{}{}", out(&o), err(&o));
    assert!(!dest.join("loader.html").exists(), "an error writes nothing");
    let good = scratch(&dir, "good.bench", b"bench 1\n");
    let o = wb(&[
        "bundle",
        &good,
        "--wasm",
        &wasm,
        "--loader",
        "--out",
        s(&dir.join("nowhere")),
    ]);
    assert_ne!(code(&o), 0);
    assert!(err(&o).contains("nowhere"), "{}", err(&o));
    let o = wb(&["bundle", &good, "--wasm", &wasm, "--loader"]);
    assert_eq!(code(&o), 2, "--out is still required: {}{}", out(&o), err(&o));
}

/// A workbench folder with a package (`packages/lang/`) and a book page, as `wb bundle` finds them beside the entry.
fn workbench(name: &str) -> (PathBuf, String) {
    let root = scratch_dir(name);
    let pkg = root.join("packages").join("lang");
    std::fs::create_dir_all(&pkg).expect("mkdir");
    std::fs::write(
        pkg.join("lang.bench"),
        "bench 1\nexport fn pi() -> f64 { return 3.0 }\n",
    )
    .expect("write");
    let manifest = r#"{"name": "lang", "version": "0.1.0", "modules": ["lang.bench"], "files": {"lang.bench": "sha256-poCJyz7xME01rnlyZDYSje9b9xJ/drhcWTvv/tr8Y8g="}}"#;
    std::fs::write(pkg.join("wb-package.json"), manifest).expect("write");
    std::fs::create_dir_all(root.join("book")).expect("mkdir");
    std::fs::write(
        root.join("book").join("quick-start.md"),
        "# Quick start\n\nA \"quoted\" <b>word</b> \\ here.\n",
    )
    .expect("write");
    let entry = scratch(
        &root,
        "w.bench",
        b"bench 1\nuse lang { pi }\n// a \"quote\" and a \\ slash and <angle> brackets\n",
    );
    (root, entry)
}

fn run_check(args: &[&str]) -> Option<Output> {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/loader-e2e/check.mjs");
    Command::new("node").arg(&script).args(args).output().ok()
}

fn assert_check_passes(run: &Output) {
    assert!(
        run.status.success(),
        "{}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
}

/// The loader page boots from the package files served as jsDelivr would, in node (`scripts/loader-e2e/check.mjs`), its
/// documents are the single-file page's `#wb-docs` for the same workbench (a package and a book page too), and its
/// Download offers the single-file page holding the core that core.js carried. Uses the core this `wb` holds.
#[test]
fn the_loader_page_boots_from_the_package_files_and_holds_the_single_file_pages_documents() {
    let (root, entry) = workbench("e2e");
    let dest = root.join("out");
    std::fs::create_dir_all(&dest).expect("mkdir");
    let o = wb(&["bundle", &entry, "--loader", "--out", s(&dest)]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    let single = root.join("single.html");
    let o = wb(&["bundle", &entry, "--out", s(&single)]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    let html = std::fs::read_to_string(dest.join("loader.html")).expect("loader");
    assert!(html.contains("data-wb-doc=\"packages/lang/lang.bench\""), "{html}");
    assert!(html.contains("data-wb-doc=\"book/quick-start.md\""), "{html}");
    let Some(run) = run_check(&[s(&dest), s(&single)]) else {
        return; // no node on this machine: the browser-less check cannot run
    };
    assert_check_passes(&run);
}

/// A loader as a person (or Claude) writes it: raw text, quotes and backslashes and angle brackets as they are, no
/// escaping, no `#wb-docs`. It boots over the same package files.
#[test]
fn a_hand_written_loader_with_no_escaping_boots() {
    let (root, entry) = workbench("hand");
    let dest = root.join("out");
    std::fs::create_dir_all(&dest).expect("mkdir");
    let o = wb(&["bundle", &entry, "--loader", "--out", s(&dest)]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    let pin = format!("https://cdn.jsdelivr.net/npm/@bensyverson/wb@{VERSION}");
    let hand = format!(
        r#"<!doctype html>
<title>Hand</title>
<div id="wb-root"></div>

<script type="text/plain" data-wb-doc="hand.bench">
bench 1
// a "quote", a \ slash, a <b> tag and a && b
fn one() -> int {{ return 1 }}
</script>

<script src="{pin}/core.js"></script>
<script type="module" src="{pin}/page.js"></script>
"#
    );
    std::fs::write(dest.join("loader.html"), hand).expect("write");
    let Some(run) = run_check(&[s(&dest)]) else { return };
    assert_check_passes(&run);
}

#[test]
fn a_file_holding_a_closing_script_tag_refuses_the_loader_by_name_and_writes_nothing() {
    let dir = scratch_dir("hazard");
    let wasm = scratch(&dir, "in.wasm", &CORE);
    let doc = scratch(&dir, "a.bench", b"bench 1\n// </script>\n");
    let dest = dir.join("out");
    std::fs::create_dir_all(&dest).expect("mkdir");
    let o = wb(&[
        "bundle",
        &doc,
        "--wasm",
        &wasm,
        "--loader",
        "--out",
        s(&dest),
        "--allow-errors",
    ]);
    assert_eq!(code(&o), 1, "{}{}", out(&o), err(&o));
    assert!(
        err(&o).contains("a.bench") && err(&o).contains("</script"),
        "{}",
        err(&o)
    );
    assert!(
        !dest.join("loader.html").exists() && !dest.join("core.js").exists(),
        "nothing is written"
    );
    let page = dir.join("page.html");
    let o = wb(&["bundle", &doc, "--wasm", &wasm, "--out", s(&page), "--allow-errors"]);
    assert_eq!(
        code(&o),
        0,
        "the single-file page still takes it: {}{}",
        out(&o),
        err(&o)
    );
}

#[test]
fn a_file_with_crlf_line_endings_rides_the_loader_as_base64_and_the_single_file_page_keeps_it_as_text() {
    // The browser's HTML parser turns CRLF into LF in a script's text, so the loader holds such a file as base64 in an
    // octet-stream element: the page holds the file's own bytes, never a rewrite.
    let dir = scratch_dir("crlf");
    let wasm = scratch(&dir, "in.wasm", &CORE);
    let bytes = b"bench 1\r\nfn one() -> int { return 1 }\r\n";
    let doc = scratch(&dir, "a.bench", bytes);
    let dest = dir.join("out");
    std::fs::create_dir_all(&dest).expect("mkdir");
    let o = wb(&["bundle", &doc, "--wasm", &wasm, "--loader", "--out", s(&dest)]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    let html = std::fs::read_to_string(dest.join("loader.html")).expect("the loader is written");
    assert!(
        html.contains(&format!(
            "<script type=\"application/octet-stream\" data-wb-doc=\"a.bench\" data-wb-encoding=\"base64\">\n{}\n</script>",
            wb_base::base64::encode(bytes)
        )),
        "the CRLF file rides as base64: {html}"
    );
    let page = dir.join("page.html");
    let o = wb(&["bundle", &doc, "--wasm", &wasm, "--out", s(&page)]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    let html = std::fs::read_to_string(&page).expect("page");
    assert!(html.contains("\\r\\nfn one()"), "the JSON keeps the CR as an escape");
}
