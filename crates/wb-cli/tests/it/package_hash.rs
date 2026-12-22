//! `wb package hash <dir>`: fills a package manifest's `files` with each file's sha256. Every case
//! runs the binary on temp folders.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use wb_package::{Files, check_package, hash_bytes};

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
        .join("wb-package-hash-tests")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    dir
}

fn put(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
    std::fs::write(path, text).expect("write");
}

const MODULE: &str = "bench 1\nexport fn one() -> int { return 1 }\n";

/// A package folder with a hand-written manifest (no hashes yet).
fn hand_written(name: &str) -> PathBuf {
    let d = root(name);
    put(&d.join("tiles.bench"), MODULE);
    put(&d.join("data/names.json"), "[\"grass\"]");
    put(
        &d.join("wb-package.json"),
        "{\"name\": \"tiles\", \"version\": \"1.0.0\", \"modules\": [\"tiles.bench\"]}",
    );
    d
}

fn read_files(dir: &Path) -> Files {
    let mut files = Files::new();
    for p in ["tiles.bench", "data/names.json", "wb-package.json"] {
        if let Ok(b) = std::fs::read(dir.join(p)) {
            files.insert(p.to_string(), b);
        }
    }
    files
}

#[test]
fn hash_fills_the_manifests_files_so_the_package_checks() {
    let d = hand_written("fills");
    let dir = d.display().to_string();
    let o = wb(&["package", "hash", &dir]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    let files = read_files(&d);
    let checked = check_package(&files);
    assert!(checked.diagnostics.is_empty(), "{:?}", checked.diagnostics);
    // What it wrote is printed: each file with its hash.
    let said = out(&o);
    assert!(
        said.contains("tiles.bench") && said.contains(&hash_bytes(MODULE.as_bytes())),
        "{said}"
    );
    assert!(said.contains("data/names.json"), "{said}");
    assert!(!said.contains("wb-package.json sha256"), "{said}");
    // The manifest's other keys survive.
    let text = String::from_utf8(files.get("wb-package.json").expect("manifest").clone()).expect("utf8");
    assert!(
        text.contains("\"version\": \"1.0.0\"") && text.contains("\"modules\""),
        "{text}"
    );
}

#[test]
fn a_non_text_file_is_skipped_and_said_so() {
    let d = hand_written("skip-binary");
    std::fs::write(d.join("shot.png"), [0x89u8, 0xff]).expect("write");
    let dir = d.display().to_string();
    let o = wb(&["package", "hash", &dir]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    let said = out(&o);
    assert!(said.contains("skipped") && said.contains("shot.png"), "{said}");
    let text = std::fs::read_to_string(d.join("wb-package.json")).expect("read");
    assert!(!text.contains("shot.png"), "{text}");
    assert!(d.join("shot.png").exists(), "the file is left on disk");
    // A second run is unchanged: the skip is stable and the manifest stays as written.
    let o = wb(&["package", "hash", &dir]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert!(out(&o).starts_with("unchanged"), "{}", out(&o));
}

#[test]
fn a_non_text_file_the_manifest_lists_is_hashed_and_kept_current() {
    let d = hand_written("listed-binary");
    let png = [0x89u8, 0xff, 0x00];
    std::fs::write(d.join("cat.png"), png).expect("write");
    put(
        &d.join("wb-package.json"),
        "{\"name\": \"tiles\", \"version\": \"1.0.0\", \"modules\": [\"tiles.bench\"], \"files\": {\"cat.png\": \"sha256-stale\"}}",
    );
    let dir = d.display().to_string();
    let o = wb(&["package", "hash", &dir]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert!(!out(&o).contains("skipped"), "{}", out(&o));
    let text = std::fs::read_to_string(d.join("wb-package.json")).expect("read");
    assert!(
        text.contains(&hash_bytes(&png)),
        "the picture's hash is written: {text}"
    );
    assert!(!text.contains("sha256-stale"), "{text}");
}

#[test]
fn a_second_run_changes_nothing() {
    let d = hand_written("again");
    let dir = d.display().to_string();
    assert_eq!(code(&wb(&["package", "hash", &dir])), 0);
    let before = std::fs::read(d.join("wb-package.json")).expect("read");
    let o = wb(&["package", "hash", &dir]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert!(out(&o).starts_with("unchanged"), "{}", out(&o));
    assert_eq!(std::fs::read(d.join("wb-package.json")).expect("read"), before);
}

#[test]
fn a_changed_file_is_rehashed_and_a_removed_one_dropped() {
    let d = hand_written("rehash");
    let dir = d.display().to_string();
    assert_eq!(code(&wb(&["package", "hash", &dir])), 0);
    put(&d.join("data/names.json"), "[\"grass\", \"rock\"]");
    std::fs::remove_file(d.join("tiles.bench")).expect("rm");
    put(&d.join("other.bench"), MODULE);
    let o = wb(&["package", "hash", &dir]);
    let said = all(&o);
    assert!(said.contains("changed data/names.json"), "{said}");
    assert!(said.contains("removed tiles.bench"), "{said}");
    assert!(said.contains("added other.bench"), "{said}");
    let text = std::fs::read_to_string(d.join("wb-package.json")).expect("read");
    assert!(!text.contains("\"tiles.bench\": \"sha256"), "{text}");
    assert!(text.contains(&hash_bytes(b"[\"grass\", \"rock\"]")), "{text}");
}

#[test]
fn dotfiles_are_not_listed() {
    let d = hand_written("dots");
    put(&d.join(".DS_Store"), "junk");
    let dir = d.display().to_string();
    let o = wb(&["package", "hash", &dir]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    let text = std::fs::read_to_string(d.join("wb-package.json")).expect("read");
    assert!(!text.contains("DS_Store"), "{text}");
}

#[test]
fn a_hashed_hand_written_package_is_found_by_use() {
    let d = root("use");
    let base = d.join("packages/tiles");
    put(&base.join("tiles.bench"), MODULE);
    put(
        &base.join("wb-package.json"),
        "{\"name\": \"tiles\", \"version\": \"1.0.0\", \"modules\": [\"tiles.bench\"]}",
    );
    let main = d.join("main.bench");
    put(&main, "bench 1\nuse tiles { one }\nfn f() -> int { return one() }\n");
    let m = main.display().to_string();
    // Unhashed, the package is refused; hashed, it loads.
    let o = wb(&["bench", "check", &m]);
    assert_eq!(code(&o), 1, "{}", all(&o));
    let o = wb(&["package", "hash", &base.display().to_string()]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    let o = wb(&["bench", "check", &m]);
    assert_eq!(code(&o), 0, "{}", all(&o));
}

#[test]
fn a_folder_without_a_manifest_is_a_target_failure_that_says_what_to_write() {
    let d = root("nomanifest");
    put(&d.join("a.bench"), MODULE);
    let o = wb(&["package", "hash", &d.display().to_string()]);
    assert_eq!(code(&o), 4, "{}", all(&o));
    assert!(
        err(&o).contains("wb-package.json") && err(&o).contains("modules"),
        "{}",
        err(&o)
    );
}

#[test]
fn a_missing_folder_is_a_target_failure() {
    let d = root("missing");
    let o = wb(&["package", "hash", &d.join("nope").display().to_string()]);
    assert_eq!(code(&o), 4, "{}", all(&o));
}

#[test]
fn a_manifest_that_is_not_a_json_object_is_left_alone() {
    let d = root("badjson");
    put(&d.join("a.bench"), MODULE);
    put(&d.join("wb-package.json"), "[1, 2");
    let o = wb(&["package", "hash", &d.display().to_string()]);
    assert_eq!(code(&o), 4, "{}", all(&o));
    assert_eq!(
        std::fs::read_to_string(d.join("wb-package.json")).expect("read"),
        "[1, 2"
    );
}

#[test]
fn a_manifest_the_hashes_cannot_complete_is_written_and_exits_1_with_what_is_wrong() {
    // No `modules`: the hashes are filled, and the package still does not check.
    let d = root("incomplete");
    put(&d.join("a.bench"), MODULE);
    put(&d.join("wb-package.json"), "{\"name\": \"a\", \"version\": \"1.0.0\"}");
    let o = wb(&["package", "hash", &d.display().to_string()]);
    assert_eq!(code(&o), 1, "{}", all(&o));
    assert!(out(&o).contains("a.bench"), "{}", all(&o));
    assert!(err(&o).contains("modules"), "{}", err(&o));
    let text = std::fs::read_to_string(d.join("wb-package.json")).expect("read");
    assert!(text.contains(&hash_bytes(MODULE.as_bytes())), "{text}");
}

#[test]
fn usage_and_help_work_without_a_folder() {
    let o = wb(&["package", "hash"]);
    assert_eq!(code(&o), 2, "{}", all(&o));
    assert!(err(&o).contains("wb package hash <dir>"), "{}", err(&o));
    let o = wb(&["package", "hash", "--help"]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert!(
        out(&o).contains("example") && out(&o).contains("Write verb"),
        "{}",
        out(&o)
    );
    let o = wb(&["package"]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert!(out(&o).contains("hash"), "{}", out(&o));
    let o = wb(&["package", "hsh", "x"]);
    assert_eq!(code(&o), 2, "{}", all(&o));
    assert!(err(&o).contains("Did you mean `wb package hash`"), "{}", err(&o));
    let o = wb(&["package", "hash", "--bogus", "x"]);
    assert_eq!(code(&o), 2, "{}", all(&o));
    let o = wb(&["help"]);
    assert!(out(&o).contains("wb package"), "{}", out(&o));
}

/// D6TArU: a `.bench` module that is not UTF-8 is one finding naming it (K007), as `wb check` words it, not a skip
/// line and then a K004 for the module the skip dropped.
#[test]
fn a_module_that_is_not_utf8_is_one_k007_finding() {
    let d = root("non-utf8-module");
    put(
        &d.join("wb-package.json"),
        r#"{"name": "pk", "version": "1.0.0", "modules": ["tiles.bench"], "files": {}}"#,
    );
    std::fs::write(d.join("tiles.bench"), b"bench 1\n\xff\n").expect("write");
    let o = wb(&["package", "hash", d.to_str().expect("path")]);
    assert_eq!(code(&o), 1, "{}", all(&o));
    assert!(
        all(&o).contains("K007") && all(&o).contains("tiles.bench"),
        "{}",
        all(&o)
    );
    assert!(!all(&o).contains("K004"), "{}", all(&o));
    assert!(!all(&o).contains("skipped tiles.bench"), "{}", all(&o));
}

#[test]
fn hashing_through_a_linked_folder_says_which_folder_was_written() {
    let d = hand_written("linked-real");
    let link = root("linked-from").join("here");
    std::os::unix::fs::symlink(&d, &link).expect("symlink");
    let dir = link.display().to_string();
    let real = d.canonicalize().expect("real").display().to_string();
    for arg in [dir.clone(), format!("{dir}/"), format!("{dir}/.")] {
        std::fs::write(d.join("data/names.json"), format!("[\"{}\"]", arg.len())).expect("write");
        let o = wb(&["package", "hash", &arg]);
        assert_eq!(code(&o), 0, "{}", all(&o));
        let said = out(&o);
        assert!(
            said.contains("is a link: the folder it names was changed") && said.contains(&real),
            "{arg}: {said}"
        );
    }
    // nothing written, nothing to say; and a folder that is no link draws no such line
    let o = wb(&["package", "hash", &dir]);
    assert!(
        out(&o).starts_with("unchanged") && !out(&o).contains("is a link"),
        "{}",
        out(&o)
    );
    let plain = hand_written("not-linked");
    let o = wb(&["package", "hash", &plain.display().to_string()]);
    assert!(!out(&o).contains("is a link"), "{}", out(&o));
}

#[test]
fn the_run_it_again_hints_quote_a_folder_a_shell_would_split() {
    let quoted = |d: &Path| format!("`wb package hash '{}'`", d.display());
    let run = |d: &Path| err(&wb(&["package", "hash", &d.display().to_string()]));
    let base = root("quoted hints");

    let gone = base.join("no such folder");
    assert!(run(&gone).contains(&quoted(&gone)), "{}", run(&gone));

    let bare = base.join("no manifest");
    put(&bare.join("a.bench"), MODULE);
    assert!(run(&bare).contains(&quoted(&bare)), "{}", run(&bare));

    let broken = base.join("bad json");
    put(&broken.join("wb-package.json"), "[1");
    assert!(run(&broken).contains(&quoted(&broken)), "{}", run(&broken));

    let invalid = base.join("not valid");
    put(&invalid.join("wb-package.json"), "{\"name\": \"tiles\"}");
    assert!(run(&invalid).contains(&quoted(&invalid)), "{}", run(&invalid));

    let linked = base.join("linked license");
    put(&linked.join("wb-package.json"), "{\"name\": \"tiles\"}");
    std::os::unix::fs::symlink(base.join("elsewhere"), linked.join("LICENSE")).expect("symlink");
    assert!(run(&linked).contains(&quoted(&linked)), "{}", run(&linked));

    let plain = root("plain-hint");
    let said = run(&plain);
    assert!(
        said.contains(&format!("`wb package hash {}`", plain.display())),
        "{said}"
    );
}
