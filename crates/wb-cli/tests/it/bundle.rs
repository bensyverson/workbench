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
    assert!(html.contains("AGFzbQEAAAA="), "the wasm, as base64");
    assert!(html.contains("fn one() -> int { return 1 }"));
    assert!(
        html.contains("\"name\":\"a.bench\""),
        "documents are named by their file name"
    );
    assert!(!html.contains("<!--wb:"));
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
    let wasm = scratch("core3.wasm", &[0]);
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
    let main = scratch("w.bench", b"bench 1\nuse \"lang\" { pi }\n");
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
