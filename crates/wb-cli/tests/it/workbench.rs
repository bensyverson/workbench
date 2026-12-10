//! `wb check`, `wb play` and `wb show` over a Bench workbench file, driving the binary on copies of
//! the designed camera and the survey (bench-check's fixtures over the stage 4 dogfood's packages).
//! Neither is a founding example. The run's hashes are held to wb-run's goldens, so the command line
//! and the library play the same run.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const WB: &str = env!("CARGO_BIN_EXE_wb");

pub(super) fn wb(args: &[&str]) -> Output {
    Command::new(WB).args(args).output().expect("run wb")
}
pub(super) fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}
pub(super) fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}
pub(super) fn code(o: &Output) -> i32 {
    o.status.code().expect("exit code")
}
pub(super) fn all(o: &Output) -> String {
    format!("{}{}", out(o), err(o))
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

/// A workbench file copied beside its packages: `<dir>/<file>` and `<dir>/packages/<name>/`.
fn setup(test: &str, file: &str, kit: &str, packages: &[&str]) -> (PathBuf, String) {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("wb-workbench-tests")
        .join(test);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    std::fs::copy(repo(file), dir.join(Path::new(file).file_name().expect("name"))).expect("copy entry");
    for p in packages {
        copy_dir(
            &repo(&format!("scripts/bench-wb-dogfood/kits/{kit}/packages/{p}")),
            &dir.join("packages").join(p),
        );
    }
    let entry = dir.join(Path::new(file).file_name().expect("name"));
    (dir, entry.to_string_lossy().into_owned())
}

const CAMERA_FILE: &str = "crates/bench-check/tests/fixtures/workbench/camera/camera.bench";
const SURVEY_FILE: &str = "crates/bench-check/tests/fixtures/workbench/survey/survey.bench";

pub(super) fn camera(test: &str) -> (PathBuf, String) {
    setup(test, CAMERA_FILE, "camera", &["lensbench", "scene"])
}
fn survey(test: &str) -> (PathBuf, String) {
    setup(test, SURVEY_FILE, "survey", &["site", "rover", "tally"])
}

pub(super) fn put(dir: &Path, name: &str, text: &str) -> String {
    let p = dir.join(name);
    std::fs::write(&p, text).expect("write");
    p.to_string_lossy().into_owned()
}

/// The scenarios wb-run's goldens pin (`crates/wb-run/tests/composed/mod.rs`), as logs.
pub(super) const CAMERA_LOG: &str = r#"{"format": "wb-run-log", "program": "camera", "seed": 7, "inputs": [
  {"T": "0", "kind": "param", "name": "objdist", "value": 2000},
  {"T": "1", "kind": "event", "name": "stage.tap", "value": {"x": 0.2}},
  {"T": "2", "kind": "event", "name": "stage.tap", "value": {"x": 0.9}}]}"#;

fn survey_log() -> String {
    let ne = r#"{"up": true, "down": false, "left": false, "right": true}"#;
    let east = r#"{"up": false, "down": false, "left": false, "right": true}"#;
    let mut inputs: Vec<String> = (2..8)
        .map(|k| format!(r#"{{"T": "{k}/20", "kind": "event", "name": "scout.drive", "value": {ne}}}"#))
        .collect();
    inputs.push(r#"{"T": "1", "kind": "param", "name": "reachSlider", "value": 12}"#.to_string());
    inputs.extend(
        (24..30).map(|k| format!(r#"{{"T": "{k}/20", "kind": "event", "name": "scout.drive", "value": {east}}}"#)),
    );
    format!(
        r#"{{"format": "wb-run-log", "program": "survey", "seed": 7, "inputs": [{}]}}"#,
        inputs.join(",\n")
    )
}

fn is_hash(w: &str) -> bool {
    w.len() == 64 && w.bytes().all(|b| b.is_ascii_hexdigit())
}

/// The 64-hex words of a text, in order.
fn hashes(text: &str) -> Vec<String> {
    text.split_whitespace()
        .filter(|w| is_hash(w))
        .map(String::from)
        .collect()
}

fn golden_hashes(name: &str) -> Vec<String> {
    let text = std::fs::read_to_string(repo(&format!("crates/wb-run/tests/golden/{name}"))).expect("golden");
    // The `text` and `replay` lines carry no hashes; the rest is `init <part> <hash>` and `@ <T> <part> <hash>`.
    hashes(&text)
}

// ---- wb check ----

#[test]
fn check_the_designed_camera_composes() {
    let (_, file) = camera("check-camera");
    let o = wb(&["check", &file]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    let s = out(&o);
    // the fixture has no book: its one finding is the missing Quick Start's warning (M011), which does not fail the check
    assert!(s.contains("workbench camera: 2 parts, 2 wires"), "{s}");
    assert!(
        s.lines().filter(|l| l.contains(" M0")).all(|l| l.contains("M011")),
        "{s}"
    );
    assert!(err(&o).is_empty(), "{}", err(&o));
}

#[test]
fn check_the_survey_composes() {
    let (_, file) = survey("check-survey");
    let o = wb(&["check", &file]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert!(out(&o).contains("workbench survey: 3 parts, 3 wires"), "{}", out(&o));
}

#[test]
fn check_json_names_the_workbench_and_has_no_findings() {
    let (_, file) = camera("check-json");
    let o = wb(&["check", &file, "--json"]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    // the fixture has no book, so the one finding is the missing Quick Start's warning (M011)
    let doc = out(&o);
    assert!(
        doc.starts_with("{\"book\":[{\"code\":\"M011\"")
            && doc.ends_with("],\"diagnostics\":[],\"limits\":{},\"needs\":{\"camera\":[\"f32\",\"f64\",\"heap\",\"text\",\"trap\"]},\"ok\":true,\"problems\":[],\"uses\":{\"camera\":[]},\"workbenches\":[\"camera\"]}\n"),
        "{doc}"
    );
}

#[test]
fn check_a_missing_edge_is_a_finding_at_its_wire() {
    let (dir, _) = camera("check-no-edge");
    let text = std::fs::read_to_string(repo(CAMERA_FILE)).expect("read");
    let broken: String = text
        .lines()
        .filter(|l| !l.contains(".edge(from: design.frame.ahead"))
        .map(|l| format!("{l}\n"))
        .collect();
    let file = put(&dir, "camera.bench", &broken);
    let o = wb(&["check", &file]);
    assert_eq!(code(&o), 1, "{}", all(&o));
    let s = out(&o);
    assert!(s.contains(" S251 "), "{s}");
    assert!(s.contains("camera.bench:"), "{s}");
    assert!(s.contains("  tip: "), "{s}");
    assert!(s.trim_end().lines().last().expect("a line").contains("finding"), "{s}");
}

#[test]
fn check_a_file_that_does_not_check_prints_the_checkers_rows() {
    let (dir, _) = camera("check-bad-file");
    let file = put(&dir, "bad.bench", "bench 1\nlet x: int = \"a\"\n");
    let o = wb(&["check", &file]);
    assert_eq!(code(&o), 1, "{}", all(&o));
    assert!(out(&o).contains("bad.bench:2"), "{}", out(&o));
    assert!(err(&o).contains("wb bench check"), "the remedy: {}", err(&o));
}

#[test]
fn check_a_file_with_no_workbench_says_so_with_the_way_to_make_one() {
    let (dir, _) = camera("check-none");
    let file = put(&dir, "plain.bench", "bench 1\npub fn one() -> int {\n  return 1\n}\n");
    let o = wb(&["check", &file]);
    assert_eq!(code(&o), 1, "{}", all(&o));
    assert!(err(&o).contains("no workbench"), "{}", err(&o));
    assert!(err(&o).contains("Workbench()"), "{}", err(&o));
}

#[test]
fn check_a_missing_file_is_exit_4() {
    let o = wb(&["check", "/nonexistent/none.bench"]);
    assert_eq!(code(&o), 4, "{}", all(&o));
    assert!(err(&o).contains("cannot read"), "{}", err(&o));
}

#[test]
fn check_names_the_workbench_it_is_asked_for_and_refuses_one_the_file_lacks() {
    let (_, file) = camera("check-named");
    let o = wb(&["check", &file, "--workbench", "camera"]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    let o = wb(&["check", &file, "--workbench", "cmaera"]);
    assert_eq!(code(&o), 2, "{}", all(&o));
    assert!(
        err(&o).contains("camera"),
        "the file's workbenches are listed: {}",
        err(&o)
    );
}

#[test]
fn check_with_two_workbenches_checks_each() {
    let (dir, _) = camera("check-two");
    let text = std::fs::read_to_string(repo(CAMERA_FILE)).expect("read");
    // The second wires the stage to itself: refused (S114), while the first is fine.
    let twice = format!(
        "{text}\npub let second = Workbench()\n  .part(stage)\n  .wire(from: stage.out.focusRequest, to: stage.in.tap)\n  .show(stage)\n"
    );
    let file = put(&dir, "camera.bench", &twice);
    let o = wb(&["check", &file]);
    assert_eq!(code(&o), 1, "{}", all(&o));
    let s = out(&o);
    assert!(s.contains(" S114 "), "{s}");
    assert!(s.contains("workbench camera: 2 parts"), "the first still reports: {s}");
    let o = wb(&["check", &file, "--workbench", "camera"]);
    assert_eq!(code(&o), 0, "{}", all(&o));
}

// ---- wb show ----

#[test]
fn show_the_camera_lists_parts_ports_wires_conversions_params_and_edges() {
    let (_, file) = camera("show-camera");
    let o = wb(&["show", &file]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    let s = out(&o);
    assert!(s.starts_with("workbench camera"), "{s}");
    assert!(s.contains("part design  lensbench"), "{s}");
    assert!(s.contains("part stage  scene"), "{s}");
    assert!(s.contains("  out design.out.camera  value  Camera"), "{s}");
    assert!(s.contains("  in stage.in.lens  value  Lens"), "{s}");
    assert!(s.contains("wire design.out.camera -> stage.in.lens  value"), "{s}");
    assert!(
        s.contains("  convert focus: design.ahead -> stage.depth, point, x0.001 +0"),
        "{s}"
    );
    assert!(
        s.contains("wire stage.out.focusRequest -> design.in.focusAt  event  delay"),
        "{s}"
    );
    assert!(s.contains("  rename distance -> to"), "{s}");
    assert!(s.contains("param objdist  f64  read by design"), "{s}");
    assert!(s.contains("edge design.ahead -> stage.depth  scale [0.001]"), "{s}");
    assert!(s.contains("clock none"), "{s}");
}

#[test]
fn show_the_survey_lists_its_three_parts_and_queue() {
    let (_, file) = survey("show-survey");
    let o = wb(&["show", &file]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    let s = out(&o);
    for part in ["part ground  site", "part scout  rover", "part log  tally"] {
        assert!(s.contains(part), "{part}: {s}");
    }
    assert!(s.contains("wire scout.out.at -> ground.in.probe.scout"), "{s}");
    assert!(s.contains("queue bound 4, the consumer takes 4 a step"), "{s}");
    assert!(s.contains("param reachSlider"), "{s}");
}

#[test]
fn show_json_is_the_composed_record_the_composition_goldens_pin() {
    let (_, file) = camera("show-json-camera");
    let o = wb(&["show", &file, "--json"]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    let golden = std::fs::read_to_string(repo("crates/wb-workbench/tests/golden/camera.json")).expect("golden");
    assert_eq!(out(&o), golden);
    let (_, file) = survey("show-json-survey");
    let o = wb(&["show", &file, "--json"]);
    let golden = std::fs::read_to_string(repo("crates/wb-workbench/tests/golden/survey.json")).expect("golden");
    assert_eq!(out(&o), golden);
}

#[test]
fn show_a_workbench_that_does_not_compose_prints_the_findings_and_exits_1() {
    let (dir, _) = camera("show-broken");
    let text = std::fs::read_to_string(repo(CAMERA_FILE)).expect("read");
    let broken = text.replace("scale: [0.001]", "scale: [0.0]");
    let file = put(&dir, "camera.bench", &broken);
    let o = wb(&["show", &file]);
    assert_eq!(code(&o), 1, "{}", all(&o));
    assert!(out(&o).contains(" S257 "), "{}", out(&o));
    assert!(err(&o).contains("wb check"), "{}", err(&o));
}

// ---- wb play ----

#[test]
fn play_the_camera_runs_the_goldens_scenario() {
    let (dir, file) = camera("play-camera");
    let log = put(&dir, "log.json", CAMERA_LOG);
    let o = wb(&["play", &file, &log, "--until", "3"]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    let s = out(&o);
    assert!(s.starts_with("play "), "{s}");
    assert!(s.contains("workbench `camera`, clock none, seed 7, engine tree"), "{s}");
    assert!(s.contains("\ninit\n  design  hash "), "{s}");
    assert!(s.contains("\n@ 1001/1000\n"), "{s}");
    assert!(s.contains("    text\n      stage: 3 shapes, focus 2.40 m"), "{s}");
    assert!(s.contains("ran to 3/1: "), "{s}");
    assert_eq!(hashes(&s), golden_hashes("workbench-camera.txt"));
}

#[test]
fn play_the_survey_runs_the_goldens_scenario_with_its_wires_carrying() {
    let (dir, file) = survey("play-survey");
    let log = put(&dir, "log.json", &survey_log());
    let o = wb(&["play", &file, &log, "--until", "2"]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    let s = out(&o);
    assert!(s.contains("workbench `survey`"), "{s}");
    assert!(
        s.contains("  emit taken "),
        "the site's samples are sent to the tally: {s}"
    );
    assert_eq!(hashes(&s), golden_hashes("workbench-survey.txt"));
}

#[test]
fn play_with_no_log_runs_the_instant_at_zero_and_ends() {
    let (_, file) = camera("play-nolog");
    let o = wb(&["play", &file]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    let s = out(&o);
    assert!(s.contains("@ 0/1\n"), "{s}");
    assert!(s.contains("ran to 0/1: "), "{s}");
    assert_eq!(hashes(&s).len(), 4, "two parts' init and instant 0: {s}");
}

#[test]
fn play_last_keeps_init_and_the_final_instant() {
    let (dir, file) = camera("play-last");
    let log = put(&dir, "log.json", CAMERA_LOG);
    let o = wb(&["play", &file, &log, "--until", "3", "--last"]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    let s = out(&o);
    assert!(s.contains("earlier instants not shown"), "{s}");
    assert!(s.contains("@ 2001/1000"), "{s}");
    assert!(!s.contains("@ 1/1"), "{s}");
}

#[test]
fn play_json_is_one_line() {
    let (dir, file) = camera("play-json");
    let log = put(&dir, "log.json", CAMERA_LOG);
    let o = wb(&["play", &file, &log, "--until", "3", "--json"]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    let s = out(&o);
    assert_eq!(s.lines().count(), 1, "{s}");
    assert!(s.starts_with("{\"T\":\"3/1\""), "{s}");
    assert!(s.contains("\"workbench\":\"camera\""), "{s}");
    assert!(s.contains("\"ok\":true"), "{s}");
}

#[test]
fn play_records_and_replays_the_same_run_and_a_changed_hash_diverges() {
    let (dir, file) = camera("play-replay");
    let log = put(&dir, "log.json", CAMERA_LOG);
    let rec = dir.join("run.json").to_string_lossy().into_owned();
    let o = wb(&["play", &file, &log, "--until", "3", "--record", &rec]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert!(out(&o).contains(&format!("wrote {rec}")), "{}", out(&o));
    let o = wb(&["play", &file, "--replay", &rec]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert!(out(&o).contains("same part hashes"), "{}", out(&o));
    // One hash changed: the replay says where.
    let text = std::fs::read_to_string(&rec).expect("record");
    let first = text.split('"').find(|w| is_hash(w)).expect("a hash").to_string();
    let tampered = put(&dir, "tampered.json", &text.replacen(&first, &"0".repeat(64), 1));
    let o = wb(&["play", &file, "--replay", &tampered]);
    assert_eq!(code(&o), 1, "{}", all(&o));
    assert!(err(&o).contains("N005"), "{}", err(&o));
}

#[test]
fn play_hash_every_writes_a_sparse_record_that_replays_and_bisect_reruns_the_interval() {
    let (dir, file) = camera("play-hash-every");
    let log = put(&dir, "log.json", CAMERA_LOG);
    let rec = dir.join("run.json").to_string_lossy().into_owned();
    let o = wb(&[
        "play",
        &file,
        &log,
        "--until",
        "3",
        "--hash-every",
        "end",
        "--record",
        &rec,
    ]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    let text = std::fs::read_to_string(&rec).expect("record");
    assert!(text.contains("\"hashEvery\":\"end\""), "{text}");
    let o = wb(&["play", &file, "--replay", &rec]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    // the end's hash of a part changed: the replay names the part, and --bisect reruns what led to it
    let last = text.rsplit('"').collect::<Vec<_>>();
    let end_hash = last.iter().find(|w| is_hash(w)).expect("a hash").to_string();
    assert_eq!(text.matches(&end_hash).count(), 1);
    let tampered = put(&dir, "tampered.json", &text.replacen(&end_hash, &"0".repeat(64), 1));
    let o = wb(&["play", &file, "--replay", &tampered, "--bisect"]);
    assert_eq!(code(&o), 1, "{}", all(&o));
    assert!(err(&o).contains("N005") && err(&o).contains("bisect:"), "{}", all(&o));
    let o = wb(&["play", &file, "--replay", &rec, "--hash-every", "end"]);
    assert_eq!(code(&o), 2, "{}", all(&o));
}

#[test]
fn play_an_input_a_wire_feeds_is_refused_with_the_wire() {
    let (dir, file) = camera("play-wired");
    let log = put(
        &dir,
        "log.json",
        r#"{"format": "wb-run-log", "program": "camera", "seed": 0, "inputs": [
          {"T": "1", "kind": "value", "name": "stage.lens", "value": {}}]}"#,
    );
    let o = wb(&["play", &file, &log]);
    assert_eq!(code(&o), 1, "{}", all(&o));
    assert!(err(&o).contains("N011"), "{}", err(&o));
    assert!(err(&o).contains("fed by the wire"), "{}", err(&o));
    assert!(err(&o).contains("input 0"), "{}", err(&o));
}

#[test]
fn play_a_log_for_another_workbench_is_refused_with_the_files_list() {
    let (dir, file) = camera("play-other");
    let log = put(
        &dir,
        "log.json",
        r#"{"format": "wb-run-log", "program": "elsewhere", "seed": 0, "inputs": []}"#,
    );
    let o = wb(&["play", &file, &log]);
    assert_eq!(code(&o), 1, "{}", all(&o));
    assert!(err(&o).contains("N009"), "{}", err(&o));
    assert!(err(&o).contains("camera"), "{}", err(&o));
}

#[test]
fn play_usage_errors_say_what_to_pass() {
    let (dir, file) = camera("play-usage");
    let log = put(&dir, "log.json", CAMERA_LOG);
    for args in [
        vec!["play"],
        vec!["play", &file, &log, "--seed", "3"],
        vec!["play", &file, &log, "--workbench", "camera"],
        vec!["play", &file, "--until", "abc"],
        vec!["play", &file, "--bogus"],
        vec!["play", &file, "--replay", "r.json", "--until", "1"],
    ] {
        let o = wb(&args);
        assert_eq!(code(&o), 2, "{args:?}: {}", all(&o));
        assert!(err(&o).contains("wb play"), "{args:?}: {}", err(&o));
    }
}

#[test]
fn play_an_unreadable_log_is_exit_4() {
    let (_, file) = camera("play-nolog-file");
    let o = wb(&["play", &file, "/nonexistent/log.json"]);
    assert_eq!(code(&o), 4, "{}", all(&o));
}

#[test]
fn play_a_file_that_does_not_compose_does_not_play() {
    let (dir, _) = camera("play-broken");
    let text = std::fs::read_to_string(repo(CAMERA_FILE)).expect("read");
    let file = put(&dir, "camera.bench", &text.replace("scale: [0.001]", "scale: [0.0]"));
    let o = wb(&["play", &file]);
    assert_eq!(code(&o), 1, "{}", all(&o));
    assert!(out(&o).contains(" S257 "), "{}", out(&o));
    assert!(err(&o).contains("does not play"), "{}", err(&o));
}

// ---- help ----

#[test]
fn each_verb_has_help_with_an_example_and_the_primer_lists_them() {
    for verb in ["check", "play", "show"] {
        let o = wb(&[verb, "--help"]);
        assert_eq!(code(&o), 0, "{verb}: {}", all(&o));
        let s = out(&o);
        assert!(s.contains(&format!("wb {verb} ")), "{verb}: {s}");
        assert!(s.contains("\nexample\n  wb "), "{verb}: {s}");
    }
    let o = wb(&[]);
    for verb in ["wb check", "wb play", "wb show"] {
        assert!(out(&o).contains(verb), "{verb}: {}", out(&o));
    }
}
