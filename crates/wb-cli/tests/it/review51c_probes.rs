//! Probes from the independent review of 406ee631 (rev51c): `DiskHost` must not read a data file
//! outside the package. The outside file holds invalid JSON, so reading it would show as A075.

use std::path::PathBuf;
use std::process::Command;

const WB: &str = env!("CARGO_BIN_EXE_wb");

fn dir(name: &str) -> PathBuf {
    let d = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("wb-review51c")
        .join(name);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("pkg")).expect("mkdir");
    d
}

fn check(d: &std::path::Path, decl_path: &str) -> String {
    std::fs::write(d.join("outside.json"), "[\"a\"").expect("write");
    let m = d.join("pkg").join("m.bench");
    std::fs::write(
        &m,
        format!("bench 1\nfile F: [String] = \"{decl_path}\"\nname N from F[]\nfn f() -> N {{ return N.a }}\n"),
    )
    .expect("write");
    let o = Command::new(WB)
        .args(["bench", "check"])
        .arg(&m)
        .output()
        .expect("run wb");
    format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    )
}

#[test]
fn a_parent_path_is_not_read() {
    let d = dir("parent");
    let t = check(&d, "../outside.json");
    assert!(!t.contains("not JSON"), "the outside file was read: {t}");
    assert!(
        t.contains("leaves the package") || t.contains("not a path inside"),
        "{t}"
    );
}

#[test]
fn a_hidden_parent_path_is_not_read() {
    let d = dir("hidden");
    let t = check(&d, "sub/../../outside.json");
    assert!(!t.contains("not JSON"), "the outside file was read: {t}");
}

#[test]
fn an_absolute_path_is_not_read() {
    let d = dir("absolute");
    let abs = d.join("outside.json").to_string_lossy().into_owned();
    let t = check(&d, &abs);
    assert!(!t.contains("not JSON"), "the outside file was read: {t}");
}

#[test]
fn a_glob_does_not_list_outside() {
    let d = dir("glob");
    std::fs::write(d.join("outside.json"), "[\"a\"").expect("write");
    let m = d.join("pkg").join("m.bench");
    std::fs::write(
        &m,
        "bench 1\nfile F: [String: String] = \"../*.json\"\nname N from F\nfn f() -> N { return N.a }\n",
    )
    .expect("write");
    let o = Command::new(WB)
        .args(["bench", "check"])
        .arg(&m)
        .output()
        .expect("run wb");
    let t = format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    );
    assert!(!t.contains("outside.json"), "the outside folder was listed: {t}");
}
