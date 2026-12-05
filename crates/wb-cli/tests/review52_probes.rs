//! Probes from the independent review of e9dce2bb and b1ad6d1d (rev52): `DiskHost` must not read a
//! data file outside the package, by a symlink either. The outside file holds invalid JSON, so
//! reading it would show as A075 ("is not JSON"). `[settle.file-paths]`: a path "may not leave the
//! package"; e9dce2bb refuses the textual cases, but `std::fs::read` and `Path::is_file` follow links.
//! Fix: in `DiskHost::data_file` and `data_glob`, canonicalize and refuse a path whose real location
//! is not under the entry file's folder (or do not follow links).

#![cfg(unix)]

use std::path::PathBuf;
use std::process::Command;

const WB: &str = env!("CARGO_BIN_EXE_wb");

fn dir(name: &str) -> PathBuf {
    let d = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("wb-review52")
        .join(name);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("pkg")).expect("mkdir");
    std::fs::write(d.join("outside.json"), "[\"a\"").expect("write");
    d
}

fn check(d: &std::path::Path, decl: &str) -> String {
    let m = d.join("pkg").join("m.bench");
    std::fs::write(
        &m,
        format!("bench 1\n{decl}\nname N from F[]\nfn f() -> N {{ return N.a }}\n"),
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
#[ignore = "az2Vcf"]
fn a_symlinked_data_file_pointing_outside_is_not_read() {
    let d = dir("link");
    std::os::unix::fs::symlink(d.join("outside.json"), d.join("pkg").join("link.json")).expect("symlink");
    let t = check(&d, "file F: [String] = \"link.json\"");
    assert!(!t.contains("not JSON"), "the file outside the package was read: {t}");
}

#[test]
#[ignore = "az2Vcf"]
fn a_symlinked_folder_pointing_outside_is_not_globbed() {
    let d = dir("linkdir");
    std::os::unix::fs::symlink(&d, d.join("pkg").join("up")).expect("symlink");
    let m = d.join("pkg").join("m.bench");
    std::fs::write(
        &m,
        "bench 1\nfile F: [String: String] = \"up/*.json\"\nname N from F\nfn f() -> N { return N.a }\n",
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
    assert!(!t.contains("outside"), "a file outside the package was listed: {t}");
}
