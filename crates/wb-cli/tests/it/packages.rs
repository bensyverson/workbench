//! `use <name>` on the command line: the disk host finds `packages/<name>/wb-package.json`
//! from the entry file's folder upward, validates the package (`wb-package`'s `check_package`) and
//! serves its modules to the checker. Every case runs the binary on temp folders.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use wb_package::hash_bytes;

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
fn all(o: &Output) -> String {
    format!("{}{}", out(o), err(o))
}

fn root(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("wb-package-tests")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    dir
}

fn put(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
    std::fs::write(path, text).expect("write");
}

/// The manifest text of a package of `files` (path, text) whose modules are `modules`, hashes right.
fn manifest(name: &str, modules: &[&str], files: &[(&str, &str)]) -> String {
    let list = |xs: Vec<String>| xs.join(", ");
    let hashes = list(
        files
            .iter()
            .map(|(p, t)| format!("\"{p}\": \"{}\"", hash_bytes(t.as_bytes())))
            .collect(),
    );
    let mods = list(modules.iter().map(|m| format!("\"{m}\"")).collect());
    format!("{{\"name\": \"{name}\", \"version\": \"1.0.0\", \"modules\": [{mods}], \"files\": {{{hashes}}}}}")
}

/// Writes `packages/<folder>/` under `dir`, with a manifest naming it `name`.
fn package_as(dir: &Path, folder: &str, name: &str, modules: &[&str], files: &[(&str, &str)]) {
    let base = dir.join("packages").join(folder);
    for (p, t) in files {
        put(&base.join(p), t);
    }
    put(&base.join("wb-package.json"), &manifest(name, modules, files));
}

fn package(dir: &Path, name: &str, modules: &[&str], files: &[(&str, &str)]) {
    package_as(dir, name, name, modules, files);
}

fn program(dir: &Path, rel: &str, text: &str) -> String {
    let p = dir.join(rel);
    put(&p, text);
    p.to_string_lossy().into_owned()
}

const GEO: &[(&str, &str)] = &[
    (
        "geo.bench",
        "bench 1\nuse \"pt.bench\" { Pt }\nexport fn dist(p: Pt) -> f64 { return p.x }\n",
    ),
    ("pt.bench", "bench 1\nexport record Pt { x: f64, y: f64 }\n"),
];

#[test]
fn a_two_file_package_beside_the_program_is_used() {
    let d = root("two-file");
    package(&d, "geo", &["geo.bench", "pt.bench"], GEO);
    let f = program(
        &d,
        "main.bench",
        "bench 1\nuse geo\nfn f() -> f64 { return geo.dist(geo.Pt(x: 3.0, y: 4.0)) }\n",
    );
    let o = wb(&["bench", "check", &f]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert_eq!(out(&o), format!("ok {f}\n"));
    let r = wb(&["bench", "run", &f, "f"]);
    assert_eq!(code(&r), 0, "{}", all(&r));
    assert_eq!(out(&r), "3\n");
}

#[test]
fn the_search_goes_upward_and_the_nearest_package_wins() {
    let d = root("upward");
    package(&d, "geo", &["geo.bench", "pt.bench"], GEO);
    let f = program(
        &d,
        "app/deep/main.bench",
        "bench 1\nuse geo\nfn f() -> f64 { return geo.dist(geo.Pt(x: 3.0, y: 4.0)) }\n",
    );
    let o = wb(&["bench", "run", &f, "f"]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert_eq!(out(&o), "3\n");
    // A nearer copy shadows the outer one, as node_modules does.
    package(
        &d.join("app"),
        "geo",
        &["geo.bench", "pt.bench"],
        &[
            (
                "geo.bench",
                "bench 1\nuse \"pt.bench\" { Pt }\nexport fn dist(p: Pt) -> f64 { return p.y }\n",
            ),
            GEO[1],
        ],
    );
    let o = wb(&["bench", "run", &f, "f"]);
    assert_eq!(out(&o), "4\n", "{}", all(&o));
}

#[test]
fn two_packages_with_one_export_name_are_told_apart_by_their_qualifier() {
    let d = root("clash");
    for n in ["alpha", "beta"] {
        let text = format!("bench 1\nexport fn size() -> int {{ return {} }}\n", n.len());
        let file = format!("{n}.bench");
        package(&d, n, &[&file], &[(&file, &text)]);
    }
    let f = program(
        &d,
        "main.bench",
        "bench 1\nuse alpha\nuse beta\nfn f() -> int { return alpha.size() * 10 + beta.size() }\n",
    );
    let o = wb(&["bench", "run", &f, "f"]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert_eq!(out(&o), "54\n");
}

#[test]
fn a_missing_package_is_a005_and_names_where_it_looked() {
    let d = root("missing");
    let f = program(&d, "sub/main.bench", "bench 1\nuse nothere\nfn f() {}\n");
    let o = wb(&["bench", "check", &f]);
    assert_eq!(code(&o), 1, "{}", all(&o));
    let s = out(&o);
    assert!(s.contains("A005") && s.contains("nothere"), "{s}");
    assert!(s.contains("packages/nothere/wb-package.json"), "{s}");
    assert!(s.contains(&format!("{}/sub", d.display())), "the folders searched: {s}");
}

#[test]
fn an_edited_package_on_disk_checks_with_a_k006_warning_naming_the_fix() {
    let d = root("bad-hash");
    package(&d, "geo", &["geo.bench", "pt.bench"], GEO);
    put(
        &d.join("packages/geo/pt.bench"),
        "bench 1\nexport record Pt { x: f64, y: f64, z: f64 }\n",
    );
    let f = program(&d, "main.bench", "bench 1\nuse geo\nfn f() {}\n");
    let o = wb(&["bench", "check", &f]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    let s = out(&o);
    assert!(s.contains("K006") && s.contains("pt.bench"), "{s}");
    assert!(s.contains("wb package hash"), "{s}");
    assert!(!s.contains("A005"), "{s}");
    let j = wb(&["bench", "check", &f, "--json"]);
    assert_eq!(code(&j), 0, "{}", out(&j));
    assert!(out(&j).contains("\"code\":\"K006\""), "{}", out(&j));
    let strict = wb(&["bench", "check", "--deny-warnings", &f]);
    assert_eq!(code(&strict), 1, "{}", all(&strict));
    // The author's fix clears it.
    let h = wb(&["package", "hash", d.join("packages/geo").to_str().expect("utf-8")]);
    assert_eq!(code(&h), 0, "{}", all(&h));
    let o = wb(&["bench", "check", "--deny-warnings", &f]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert!(!all(&o).contains("K006"), "{}", all(&o));
}

#[test]
fn an_unlisted_file_in_an_own_package_is_a_k005_warning() {
    let d = root("own-extra");
    package(&d, "geo", &["geo.bench", "pt.bench"], GEO);
    put(&d.join("packages/geo/notes.txt"), "scratch");
    let f = program(&d, "main.bench", "bench 1\nuse geo\nfn f() {}\n");
    let o = wb(&["bench", "check", &f]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert!(out(&o).contains("K005") && out(&o).contains("notes.txt"), "{}", out(&o));
}

#[test]
fn a_bad_manifest_is_a_finding_not_a_silent_skip() {
    let d = root("bad-manifest");
    package(&d, "geo", &["geo.bench", "pt.bench"], GEO);
    put(&d.join("packages/geo/wb-package.json"), "{\"name\": \"geo\"}");
    let f = program(&d, "main.bench", "bench 1\nuse geo\nfn f() {}\n");
    let o = wb(&["bench", "check", &f]);
    assert_eq!(code(&o), 1, "{}", all(&o));
    let s = out(&o);
    assert!(s.contains("K002") || s.contains("K004"), "{s}");
    assert!(s.contains("geo"), "{s}");
}

#[test]
fn a_folder_without_a_manifest_is_k001() {
    let d = root("no-manifest");
    put(&d.join("packages/geo/geo.bench"), "bench 1\nexport fn d() {}\n");
    let f = program(&d, "main.bench", "bench 1\nuse geo\nfn f() {}\n");
    let o = wb(&["bench", "check", &f]);
    assert_eq!(code(&o), 1, "{}", all(&o));
    assert!(out(&o).contains("K001"), "{}", out(&o));
}

#[test]
fn a_manifest_named_differently_from_its_folder_is_refused() {
    let d = root("renamed");
    package_as(&d, "geo", "other", &["geo.bench", "pt.bench"], GEO);
    let f = program(&d, "main.bench", "bench 1\nuse geo\nfn f() {}\n");
    let o = wb(&["bench", "check", &f]);
    assert_eq!(code(&o), 1, "{}", all(&o));
    let s = out(&o);
    assert!(s.contains("K002") && s.contains("other") && s.contains("geo"), "{s}");
}

#[test]
fn the_refusal_reaches_run_and_build_too() {
    let d = root("refusal-everywhere");
    package_as(&d, "geo", "other", &["geo.bench", "pt.bench"], GEO);
    let f = program(&d, "main.bench", "bench 1\nuse geo\nfn f() -> int { return 1 }\n");
    let r = wb(&["bench", "run", &f, "f"]);
    assert_eq!(code(&r), 1, "{}", all(&r));
    assert!(out(&r).contains("K002"), "{}", all(&r));
    let b = wb(&["bench", "build", &f]);
    assert_eq!(code(&b), 1, "{}", all(&b));
    assert!(out(&b).contains("K002"), "{}", all(&b));
}

#[test]
fn a_packages_data_file_is_read_from_the_package_folder() {
    let d = root("pkg-data");
    let files = [
        (
            "tiles.bench",
            "bench 1\nfile NAMES: [String] = \"data/names.json\"\nname Tile from NAMES[]\nexport fn first() -> Tile { return Tile.grass }\n",
        ),
        ("data/names.json", "[\"grass\", \"rock\"]"),
    ];
    package(&d, "tiles", &["tiles.bench"], &files);
    let f = program(&d, "main.bench", "bench 1\nuse tiles\nfn f() -> int { return 1 }\n");
    let o = wb(&["bench", "check", &f]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    // The package's own `file` is checked against its own data: a typo there is refused.
    let bad = [
        (
            "tiles.bench",
            "bench 1\nfile NAMES: [String] = \"data/names.json\"\nname Tile from NAMES[]\nexport fn first() -> Tile { return Tile.gras }\n",
        ),
        files[1],
    ];
    let d2 = root("pkg-data-typo");
    package(&d2, "tiles", &["tiles.bench"], &bad);
    let f2 = program(&d2, "main.bench", "bench 1\nuse tiles\nfn f() -> int { return 1 }\n");
    let o = wb(&["bench", "check", &f2]);
    assert_eq!(code(&o), 1, "{}", all(&o));
    assert!(out(&o).contains("A066"), "{}", out(&o));
}

#[test]
fn one_relative_data_path_in_two_packages_gives_each_package_its_own_file() {
    let d = root("pkg-data-clash");
    for (n, names) in [("aa", "[\"x\"]"), ("bb", "[\"y\", \"z\"]")] {
        let src = "bench 1\nfile N: [String] = \"data/n.json\"\nexport let size: int = N.count\n";
        let file = format!("{n}.bench");
        package(&d, n, &[&file], &[(&file, src), ("data/n.json", names)]);
    }
    let f = program(
        &d,
        "main.bench",
        "bench 1\nuse aa\nuse bb\nfn a() -> int { return aa.size }\nfn b() -> int { return bb.size }\n",
    );
    let o = wb(&["bench", "run", &f, "a"]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert_eq!(out(&o).trim(), "1", "{}", all(&o));
    let o = wb(&["bench", "run", &f, "b"]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert_eq!(out(&o).trim(), "2", "{}", all(&o));
}

#[test]
fn a_package_and_the_entry_folder_each_read_their_own_file_at_one_path() {
    let d = root("pkg-data-entry");
    let src = "bench 1\nfile N: [String] = \"data/n.json\"\nexport let size: int = N.count\n";
    package(
        &d,
        "aa",
        &["aa.bench"],
        &[("aa.bench", src), ("data/n.json", "[\"x\"]")],
    );
    let f = program(
        &d,
        "main.bench",
        "bench 1\nuse aa\nfile M: [String] = \"data/n.json\"\nfn f() -> int { return aa.size * 10 + M.count }\n",
    );
    put(&d.join("data/n.json"), "[\"p\", \"q\", \"r\"]");
    let o = wb(&["bench", "run", &f, "f"]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert_eq!(out(&o).trim(), "13", "{}", all(&o));
}

/// A Program and a package module of one name (`geo.bench`) with one error each.
fn same_named(name: &str) -> PathBuf {
    let d = root(name);
    let bad = "bench 1\nexport fn dist() -> f64 { return true }\n";
    package(&d, "geo", &["geo.bench"], &[("geo.bench", bad)]);
    put(
        &d.join("geo.bench"),
        "bench 1\nuse geo\nfn f() -> f64 { return true }\n",
    );
    d
}

fn wb_in(dir: &Path, args: &[&str]) -> Output {
    Command::new(WB).current_dir(dir).args(args).output().expect("run wb")
}

#[test]
fn a_diagnostic_in_a_package_file_names_the_path_from_the_working_folder() {
    let d = same_named("diag-path");
    let text = out(&wb_in(&d, &["bench", "check", "geo.bench"]));
    assert!(text.lines().any(|l| l.starts_with("packages/geo/geo.bench:")), "{text}");
    assert!(
        text.lines().any(|l| l.starts_with("geo.bench:")),
        "the Program keeps its own name: {text}"
    );
    let json = out(&wb_in(&d, &["bench", "check", "geo.bench", "--json"]));
    assert!(json.contains("\"file\":\"packages/geo/geo.bench\""), "{json}");
    assert!(json.contains("\"file\":\"geo.bench\""), "{json}");
}

#[test]
fn a_package_file_checked_from_inside_its_own_folder_is_not_named_with_a_leading_slash() {
    let d = same_named("diag-path-inside");
    let entry = d.join("geo.bench").canonicalize().expect("entry");
    let cwd = d.join("packages/geo").canonicalize().expect("cwd");
    let o = wb_in(&cwd, &["bench", "check", entry.to_str().expect("utf8")]);
    let text = format!("{}{}", out(&o), String::from_utf8_lossy(&o.stderr));
    assert!(text.contains("A007"), "{text}");
    assert!(
        !text.lines().any(|l| l.starts_with("/geo.bench:")),
        "a package under the working folder printed as `/geo.bench`: {text}"
    );
}
