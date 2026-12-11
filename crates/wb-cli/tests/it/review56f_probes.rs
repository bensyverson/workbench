//! Probes from review 56f of `wb check`, `wb play` and `wb show` (commit 6296e4af), driving the binary
//! on a copy of the designed camera.

use std::path::{Path, PathBuf};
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

fn repo(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(rel)
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("mkdir");
    for e in std::fs::read_dir(from).expect("read_dir") {
        let e = e.expect("entry");
        let dest = to.join(e.file_name());
        if e.path().is_dir() {
            copy_dir(&e.path(), &dest);
        } else {
            std::fs::copy(e.path(), dest).expect("copy");
        }
    }
}

/// The camera beside its two packages, in a fresh folder: the entry file's path, and the folder.
fn camera(test: &str) -> (String, PathBuf) {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("wb-review56f").join(test);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    let file = "crates/bench-check/tests/fixtures/workbench/camera/camera.bench";
    std::fs::copy(repo(file), dir.join("camera.bench")).expect("copy entry");
    for p in ["lensbench", "scene"] {
        copy_dir(
            &repo(&format!("scripts/bench-wb-dogfood/kits/camera/packages/{p}")),
            &dir.join("packages").join(p),
        );
    }
    (dir.join("camera.bench").to_string_lossy().into_owned(), dir)
}

fn append(path: &str, text: &str) {
    let mut s = std::fs::read_to_string(path).expect("read");
    s.push_str(text);
    std::fs::write(path, s).expect("write");
}

/// The checker's own warning (W001, an `inout` that is never changed) is a finding the file passes
/// with, and every verb that reads the file shows it as `wb bench check` does.
#[test]
fn a_warning_the_checker_gives_the_file_is_shown_and_does_not_change_the_exit() {
    let (file, _) = camera("warning");
    append(&file, "fn f(a: inout int) -> int { return 1 }\n");
    for verb in ["check", "show", "play"] {
        let o = wb(&[verb, &file]);
        assert_eq!(code(&o), 0, "{verb}: {}{}", out(&o), err(&o));
        assert!(
            out(&o).contains("W001"),
            "{verb} dropped the checker's warning:\n{}",
            out(&o)
        );
    }
    let o = wb(&["check", &file, "--json"]);
    assert_eq!(code(&o), 0);
    assert!(out(&o).contains("W001"), "{}", out(&o));
}

/// A finding in a package's own file (on a disk host) names its line and column, and its JSON row is
/// a diagnostic, not `null`.
#[test]
fn a_finding_in_a_package_file_has_a_place_and_a_json_row() {
    let (file, dir) = camera("pkgfinding");
    let scene = dir.join("packages/scene/scene.bench");
    let src = std::fs::read_to_string(&scene).expect("read");
    std::fs::write(
        &scene,
        src.replace("let wanted = (t.x - 0.5) * 2", "let wanted = (t.x - 0.5) * 2 + int(1)"),
    )
    .expect("write");
    let pkg = dir.join("packages/scene");
    assert_eq!(code(&wb(&["package", "hash", &pkg.to_string_lossy()])), 0);
    let o = wb(&["check", &file]);
    assert_eq!(code(&o), 1, "{}{}", out(&o), err(&o));
    assert!(
        !out(&o).contains(":@"),
        "an offset stands for the line and column:\n{}",
        out(&o)
    );
    let j = wb(&["check", &file, "--json"]);
    assert_eq!(code(&j), 1);
    assert!(!out(&j).contains("null"), "{}", out(&j));
}

/// A run where the part `stage` traps at the first tap, and a log of two taps.
fn trapped(test: &str) -> (String, PathBuf) {
    let (file, dir) = camera(test);
    let scene = dir.join("packages/scene/scene.bench");
    let src = std::fs::read_to_string(&scene).expect("read");
    std::fs::write(
        &scene,
        src.replace(
            "let wanted = (t.x - 0.5) * 2",
            "let z = 1 / (p.shape.count - 3)\n      let wanted = (t.x - 0.5) * 2 + f64(0 * z)",
        ),
    )
    .expect("write");
    let pkg = dir.join("packages/scene");
    assert_eq!(code(&wb(&["package", "hash", &pkg.to_string_lossy()])), 0);
    std::fs::write(
        dir.join("log.json"),
        r#"{"format": "wb-run-log", "program": "camera", "seed": 7, "inputs": [
  {"T": "1", "kind": "event", "name": "stage.tap", "value": {"x": 0.2}},
  {"T": "2", "kind": "event", "name": "stage.tap", "value": {"x": 0.9}}]}"#,
    )
    .expect("log");
    (file, dir)
}

/// The play of a run in which a part traps exits 1; the replay of its record reproduces the trap (the
/// library compares where each part stopped) and says nothing of it.
#[test]
fn red_probe_a_replay_of_a_run_that_trapped_says_so() {
    let (file, dir) = trapped("trapreplay");
    let log = dir.join("log.json").to_string_lossy().into_owned();
    let rec = dir.join("rec.json").to_string_lossy().into_owned();
    let played = wb(&["play", &file, &log, "--record", &rec]);
    assert_eq!(code(&played), 1, "{}{}", out(&played), err(&played));
    let replayed = wb(&["play", &file, "--replay", &rec]);
    let said = format!("{}{}", out(&replayed), err(&replayed));
    assert!(said.contains("stopped"), "the replay hides the stopped part: {said}");
}

/// YJz224: the replay names the stopped part in text and JSON, and still exits 0 (it matched).
#[test]
fn a_replay_of_a_trapped_run_names_the_stopped_part_in_text_and_json_and_exits_0() {
    let (file, dir) = trapped("trapreplay2");
    let log = dir.join("log.json").to_string_lossy().into_owned();
    let rec = dir.join("rec.json").to_string_lossy().into_owned();
    let played = wb(&["play", &file, &log, "--record", &rec]);
    assert_eq!(code(&played), 1, "{}{}", out(&played), err(&played));
    let text = wb(&["play", &file, "--replay", &rec]);
    assert_eq!(code(&text), 0, "{}{}", out(&text), err(&text));
    let said = out(&text);
    assert!(said.contains("same part hashes") && said.contains("part `"), "{said}");
    assert!(said.contains(" stopped: "), "{said}");
    let json = wb(&["play", &file, "--replay", &rec, "--json"]);
    assert_eq!(code(&json), 0, "{}{}", out(&json), err(&json));
    let j = out(&json);
    assert!(j.contains("\"diverged\":null") && j.contains("\"stopped\":[{"), "{j}");
}

/// q93trap: the play of a run in which a part trapped names the source line the trap is at, in the
/// part's own package file, not only the hook and the instant.
#[test]
fn a_play_of_a_trapped_run_names_the_source_line() {
    let (file, dir) = trapped("trapline");
    let log = dir.join("log.json").to_string_lossy().into_owned();
    let o = wb(&["play", &file, &log]);
    assert_eq!(code(&o), 1, "{}{}", out(&o), err(&o));
    let scene = std::fs::read_to_string(dir.join("packages/scene/scene.bench")).expect("read");
    let want = format!(
        "scene/scene.bench:{}",
        super::play::place_of(&scene, "1 / (p.shape.count - 3)")
    );
    assert!(
        err(&o).contains(&want),
        "the trap row names no source line: {}",
        err(&o)
    );
    // and what must still work: the row names the part and the code as before
    assert!(
        err(&o).contains("N015") && err(&o).contains("part `stage`"),
        "{}",
        err(&o)
    );
}

/// Ntx2TB: a repeated flag is a usage error naming it (the last one used to win silently).
#[test]
fn a_repeated_flag_is_a_usage_error() {
    let (file, _) = camera("repeatflag");
    for args in [
        vec!["play", &file, "--seed", "1", "--seed", "2"],
        vec!["play", &file, "--json", "--json"],
        vec!["play", &file, "--engine", "ir", "--engine", "tree"],
        vec!["check", &file, "--workbench", "a", "--workbench", "b"],
    ] {
        let o = wb(&args);
        assert_eq!(code(&o), 2, "{args:?}: {}{}", out(&o), err(&o));
        assert!(err(&o).contains("twice"), "{args:?}: {}", err(&o));
    }
}

/// Ntx2TB: a single-dash word is an unknown flag, not a file name (exit 2, not 4).
#[test]
fn a_single_dash_word_is_an_unknown_flag() {
    let (file, _) = camera("dashword");
    for args in [
        vec!["play", &file, "-x"],
        vec!["play", "-x", &file],
        vec!["check", &file, "-q"],
    ] {
        let o = wb(&args);
        assert_eq!(code(&o), 2, "{args:?}: {}{}", out(&o), err(&o));
        assert!(err(&o).contains("is not a flag"), "{args:?}: {}", err(&o));
    }
}

/// Ntx2TB: `--help` wins over a bad value anywhere in the line.
#[test]
fn help_wins_over_a_bad_value() {
    let o = wb(&["play", "--seed", "x", "--help"]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    assert!(out(&o).contains("wb play"), "{}", out(&o));
    let o = wb(&["play", "--bogus", "--help"]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
}

/// What must still work: a replay of a clean run says nothing of stopped parts in text, and `[]` in JSON.
#[test]
fn a_replay_of_a_clean_run_has_no_stopped_part() {
    let (file, dir) = camera("cleanreplay");
    let log = dir.join("log.json").to_string_lossy().into_owned();
    let rec = dir.join("rec.json").to_string_lossy().into_owned();
    std::fs::write(
        &log,
        r#"{"format":"wb-run-log","version":1,"program":"camera","seed":7,"inputs":[]}"#,
    )
    .expect("log");
    let played = wb(&["play", &file, &log, "--record", &rec]);
    assert_eq!(code(&played), 0, "{}{}", out(&played), err(&played));
    let text = wb(&["play", &file, "--replay", &rec]);
    assert_eq!(code(&text), 0, "{}{}", out(&text), err(&text));
    assert!(!out(&text).contains("stopped"), "{}", out(&text));
    let json = wb(&["play", &file, "--replay", &rec, "--json"]);
    assert!(out(&json).contains("\"stopped\":[]"), "{}", out(&json));
}
