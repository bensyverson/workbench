//! Temp packages for the package verbs' tests, and running `wb`.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const WB: &str = env!("CARGO_BIN_EXE_wb");

pub fn wb(args: &[&str]) -> Output {
    Command::new(WB).args(args).output().expect("run wb")
}
pub fn wb_in(dir: &Path, args: &[&str]) -> Output {
    Command::new(WB).args(args).current_dir(dir).output().expect("run wb")
}
pub fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}
pub fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}
pub fn code(o: &Output) -> i32 {
    o.status.code().expect("exit code")
}
pub fn all(o: &Output) -> String {
    format!("{}{}", out(o), err(o))
}

pub fn s(p: &Path) -> String {
    p.to_str().expect("utf-8").to_owned()
}

/// A fresh scratch folder.
pub fn root(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("wb-package-origin-tests")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    dir.canonicalize().expect("real")
}

pub fn put(path: &Path, bytes: impl AsRef<[u8]>) {
    std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
    std::fs::write(path, bytes).expect("write");
}

pub fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// Every path under `dir`, dotfiles included, sorted.
pub fn listing(dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            if e.file_type().is_ok_and(|t| t.is_dir()) {
                todo.push(e.path());
            }
            out.push(s(e.path().strip_prefix(dir).expect("under")));
        }
    }
    out.sort();
    out
}

/// A package folder `dir` named `name` with a data dashboard's module and CSV, `extra` files and `license`, hashed.
pub fn package(dir: &Path, name: &str, license: Option<&str>, extra: &[(&str, &str)]) {
    put(
        &dir.join(format!("{name}.bench")),
        "bench 1\nexport record Row { total: f64 }\nexport fn total(r: Row) -> f64 { return r.total }\n",
    );
    put(&dir.join("rows.csv"), "total\n1\n2\n");
    for (p, t) in extra {
        put(&dir.join(p), t);
    }
    let license = license.map_or(String::new(), |l| format!("\"license\": \"{l}\", "));
    put(
        &dir.join("wb-package.json"),
        format!("{{\"name\": \"{name}\", \"version\": \"1.0.0\", {license}\"modules\": [\"{name}.bench\"]}}"),
    );
    rehash(dir);
}

pub fn rehash(dir: &Path) {
    let o = wb(&["package", "hash", &s(dir)]);
    assert_eq!(code(&o), 0, "{}", all(&o));
}

/// A Program using `packages`, written at `dir/main.bench`.
pub fn program(dir: &Path, packages: &[&str]) -> String {
    let uses: String = packages.iter().map(|p| format!("use {p}\n")).collect();
    let calls: String = packages
        .iter()
        .map(|p| format!("fn f_{p}() -> f64 {{ return {p}.total({p}.Row(total: 1.0)) }}\n"))
        .collect();
    let path = dir.join("main.bench");
    put(&path, format!("bench 1\n{uses}{calls}"));
    s(&path)
}

/// A character that could end, overwrite or reorder a terminal's line, the newline and tab aside.
pub fn hidden(c: char) -> bool {
    matches!(c, '\u{0}'..='\u{8}' | '\u{b}'..='\u{1f}' | '\u{7f}'..='\u{9f}' | '\u{61c}' | '\u{200e}' | '\u{200f}'
        | '\u{2028}' | '\u{2029}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}
