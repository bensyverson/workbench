//! Target profiles on the command line (`bench_ir::profile`, bench/MODULES.md "Target profiles"): `wb check` prints a
//! Program's needs, `--target <profile>` holds what its hooks run to a profile, and a package manifest's `targets` is a
//! promise `wb check` holds it to. The workbench they must serve is a sensor logger: a non-game that samples on a timer
//! and writes a CSV, checked against `full` and `esp32-c3` (whose limits print the memory and stack a run needs).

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

/// Samples on a timer, keeps its readings (an unbounded list of `f64`) and writes them as CSV text.
const LOGGER: &str = "bench 1
record State { n: int, readings: [f64], label: String }
export builder Logger { every: int in 1...10 = 1 }
fn scale(x: f64) -> f64 { return x * 0.5 }
pub language Logger {
  fn clock(p: Logger) -> Clock { return .tick(seconds: 1.0) }
  fn init(p: Logger) -> State { return State(n: 0, readings: [f64](), label: \"sensor\") }
  fn step(st: inout State, p: Logger, t: Time) {
    st.n += p.every
    st.readings.push(scale(f64(st.n)))
  }
  fn text(st: State, p: Logger) -> String {
    var csv = \"n,value\\n\"
    for r in st.readings { csv = csv + \"{r}\\n\" }
    return csv
  }
}
";

/// A Program that does nothing the target could lack.
const IDLE: &str = "bench 1
record State { n: int }
export builder Idle { x: int in 1...5 = 1 }
pub language Idle {
  fn init(p: Idle) -> State { return State(n: 0) }
  fn step(st: inout State, p: Idle) { }
}
";

fn root(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("wb-target-tests")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    dir
}

fn put(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
    std::fs::write(path, text).expect("write");
}

/// `packages/<name>/` holding one module, its manifest hashed; `targets` is the manifest's promise.
fn package(dir: &Path, name: &str, text: &str, targets: Option<&str>) {
    let file = format!("{name}.bench");
    let base = dir.join("packages").join(name);
    put(&base.join(&file), text);
    let targets = targets.map_or(String::new(), |t| format!(", \"targets\": {t}"));
    let manifest = format!(
        "{{\"name\": \"{name}\", \"version\": \"1.0.0\", \"modules\": [\"{file}\"]{targets}, \"files\": {{\"{file}\": \"{}\"}}}}",
        hash_bytes(text.as_bytes())
    );
    put(&base.join("wb-package.json"), &manifest);
}

/// A workbench file over one part of `pkg`, shown as its state.
fn workbench(dir: &Path, pkg: &str, builder: &str) -> String {
    let text = format!(
        "bench 1\nuse workbench {{ Workbench }}\nuse {pkg} {{ {builder} }}\nlet part = {builder}()\npub let w = Workbench()\n  .part(part)\n  .show(.state)\n"
    );
    let path = dir.join("w.bench");
    put(&path, &text);
    path.to_string_lossy().into_owned()
}

fn logger(name: &str, targets: Option<&str>) -> String {
    let dir = root(name);
    package(&dir, "logger", LOGGER, targets);
    workbench(&dir, "logger", "Logger")
}

#[test]
fn check_prints_the_programs_needs_beside_its_uses() {
    let file = logger("needs", None);
    let o = wb(&["check", &file]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    let text = out(&o);
    let line = text
        .lines()
        .find(|l| l.starts_with("needs: "))
        .unwrap_or_else(|| panic!("{text}"));
    for need in ["f32", "f64", "heap", "text", "trap"] {
        assert!(line.contains(need), "{line}");
    }
    let (uses, needs) = (text.find("\nuses: "), text.find("\nneeds: "));
    assert!(uses.is_some() && needs > uses, "needs follows uses: {text}");
    let j = wb(&["check", "--json", &file]);
    assert!(out(&j).contains("\"needs\":{\"w\":["), "{}", out(&j));
}

#[test]
fn check_says_needs_none_for_a_program_that_asks_nothing() {
    let dir = root("needs-none");
    package(&dir, "idle", IDLE, None);
    let file = workbench(&dir, "idle", "Idle");
    let o = wb(&["check", &file]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    assert!(out(&o).contains("\nneeds: none\n"), "{}", out(&o));
    // a Program that needs nothing still gives an empty list, not null
    let j = wb(&["check", "--json", &file]);
    assert!(out(&j).contains("\"needs\":{\"w\":[]}"), "{}", out(&j));
}

/// A Program whose `step` calls `scale`, which converts text to a name the Program declares:
/// it checks and runs on the tree walker but the IR lowering does not lower it, so its needs are
/// unknown (`needs: unknown (...)`, `--json` `null`).
const UNLOWERED: &str = "bench 1
record State { n: int, u: f64 }
name Op
fn scale() -> f64 {
  let o = Op(\"add\")
  return 1.0
}
export builder Unlowered { x: int in 1...5 = 1 }
pub language Unlowered {
  fn init(p: Unlowered) -> State { return State(n: 0, u: 0.0) }
  fn step(st: inout State, p: Unlowered) {
    st.u = scale()
  }
}
";

#[test]
fn check_json_says_needs_null_when_the_needs_are_unknown() {
    let dir = root("needs-unknown");
    package(&dir, "unlowered", UNLOWERED, None);
    let file = workbench(&dir, "unlowered", "Unlowered");
    let o = wb(&["check", &file]);
    assert!(out(&o).contains("needs: unknown ("), "{}{}", out(&o), err(&o));
    let j = wb(&["check", "--json", &file]);
    assert!(out(&j).contains("\"needs\":{\"w\":null}"), "{}", out(&j));
}

#[test]
fn the_sensor_logger_passes_target_full() {
    let file = logger("full", None);
    let o = wb(&["check", &file, "--target", "full"]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    assert!(!out(&o).contains(" R0"), "{}", out(&o));
}

#[test]
fn target_gpu_refuses_f64_text_and_a_heap_list_each_with_its_code_and_a_tip() {
    let file = logger("gpu", None);
    let o = wb(&["check", &file, "--target", "gpu"]);
    assert_eq!(code(&o), 1, "{}{}", out(&o), err(&o));
    let text = out(&o);
    assert!(text.contains(" R001 "), "{text}");
    assert!(text.contains(" R002 "), "{text}");
    assert!(text.contains(" R007 "), "{text}");
    assert!(text.contains("`gpu` target"), "{text}");
    assert!(text.contains("tip: A GPU has no `f64`"), "{text}");
}

/// A Program whose only need beyond the integers is a trap behind a call.
const STAMPED: &str = "bench 1
record State { n: int }
fn stamp(x: int) -> int { return x + 1 }
export builder Stamped { x: int in 1...5 = 1 }
pub language Stamped {
  fn init(p: Stamped) -> State { return State(n: 0) }
  fn step(st: inout State, p: Stamped) { st.n = stamp(st.n) }
}
";

#[test]
fn a_refusal_names_the_call_chain_to_its_cause() {
    let dir = root("chain");
    package(&dir, "stamped", STAMPED, None);
    let file = workbench(&dir, "stamped", "Stamped");
    let o = wb(&["check", &file, "--target", "gpu"]);
    assert_eq!(code(&o), 1, "{}{}", out(&o), err(&o));
    assert!(out(&o).contains(" R007 "), "{}", out(&o));
    assert!(out(&o).contains("through `stamp`"), "{}", out(&o));
    assert!(out(&o).contains("(`x + 1`)"), "the cause's span: {}", out(&o));
}

#[test]
fn target_may_repeat_and_unknown_names_are_refused_with_the_known_ones() {
    let file = logger("repeat", None);
    let o = wb(&["check", &file, "--target", "full", "--target", "gpu"]);
    assert_eq!(code(&o), 1, "{}{}", out(&o), err(&o));
    let o = wb(&["check", &file, "--target", "esp32"]);
    assert_eq!(code(&o), 2, "{}{}", out(&o), err(&o));
    assert!(err(&o).contains("esp32"), "{}", err(&o));
    assert!(err(&o).contains("full") && err(&o).contains("gpu"), "{}", err(&o));
    let o = wb(&["check", &file, "--target"]);
    assert_eq!(code(&o), 2, "{}{}", out(&o), err(&o));
}

#[test]
fn two_parts_in_different_files_with_the_same_cause_range_are_each_reported() {
    let dir = root("two-parts-gpu");
    package(&dir, "loga", LOGGER, None);
    package(&dir, "logb", &LOGGER.replace("Logger", "Logge2"), None);
    let text = "bench 1\nuse workbench { Workbench }\nuse loga { Logger }\nuse logb { Logge2 }\nlet pa = Logger()\nlet pb = Logge2()\npub let w = Workbench()\n  .part(pa)\n  .part(pb)\n  .show(.state)\n";
    put(&dir.join("w.bench"), text);
    let file = dir.join("w.bench").to_string_lossy().into_owned();
    let o = wb(&["check", &file, "--target", "gpu"]);
    let text = out(&o);
    let n = text.lines().filter(|l| l.contains(" R001 ")).count();
    assert_eq!(n, 2, "one R001 per part: {text}");
}

#[test]
fn the_help_lists_the_profiles() {
    let o = wb(&["check", "--help"]);
    assert_eq!(code(&o), 0);
    assert!(out(&o).contains("--target"), "{}", out(&o));
    assert!(out(&o).contains("full") && out(&o).contains("gpu"), "{}", out(&o));
}

#[test]
fn a_manifest_promise_is_held_by_wb_check() {
    let file = logger("promise-gpu", Some("[\"gpu\"]"));
    let o = wb(&["check", &file]);
    assert_eq!(code(&o), 1, "{}{}", out(&o), err(&o));
    assert!(out(&o).contains(" R001 "), "{}", out(&o));
    assert!(
        out(&o).contains("`logger`") && out(&o).contains("gpu"),
        "names the package: {}",
        out(&o)
    );
    let file = logger("promise-full", Some("[\"full\"]"));
    let o = wb(&["check", &file]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
}

#[test]
fn a_manifest_promise_of_an_unknown_profile_is_an_error() {
    let file = logger("promise-unknown", Some("[\"esp32\"]"));
    let o = wb(&["check", &file]);
    assert_ne!(code(&o), 0, "{}{}", out(&o), err(&o));
    let all = format!("{}{}", out(&o), err(&o));
    assert!(all.contains("esp32") && all.contains("full, gpu"), "{all}");
}

/// The sensor logger the ESP32 must serve: samples on a timer into a bounded list of readings and
/// writes them as CSV text (project/2026-12-10-target-profiles-design.md).
const BOUNDED_LOGGER: &str = "bench 1
record State { n: int, readings: [f64 max 64], label: String }
export builder Logger { every: int in 1...10 = 1 }
pub language Logger {
  fn clock(p: Logger) -> Clock { return .tick(seconds: 1.0) }
  fn init(p: Logger) -> State { return State(n: 0, readings: [], label: \"sensor\") }
  fn step(st: inout State, p: Logger, t: Time) {
    st.n += p.every
    if st.readings.count < 64 { st.readings.push(f64(st.n) * 0.5) }
  }
  fn text(st: State, p: Logger) -> String {
    var csv = \"n,value\\n\"
    for r in st.readings { csv = csv + \"{r}\\n\" }
    return csv
  }
}
";

/// The line `--target <profile>` prints for a profile with limits.
fn limits_line(text: &str, profile: &str) -> String {
    text.lines()
        .find(|l| l.starts_with(&format!("target {profile}")))
        .unwrap_or_else(|| panic!("no `target {profile}` line: {text}"))
        .to_string()
}

/// The first number after `word` in `line`.
fn number_after(line: &str, word: &str) -> u64 {
    let at = line.find(word).unwrap_or_else(|| panic!("no `{word}` in {line}")) + word.len();
    line[at..]
        .trim_start()
        .split(|c: char| !c.is_ascii_digit())
        .next()
        .and_then(|n| n.parse().ok())
        .unwrap_or_else(|| panic!("no number after `{word}` in {line}"))
}

#[test]
fn the_sensor_logger_fits_the_esp32_c3_with_emulated_float_warnings_and_its_figures() {
    let dir = root("esp32-c3");
    package(&dir, "logger", BOUNDED_LOGGER, None);
    let file = workbench(&dir, "logger", "Logger");
    let o = wb(&["check", &file, "--target", "esp32-c3"]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    let text = out(&o);
    // floats run in software there: warnings that name the cost, never errors
    assert!(text.contains(" R010 "), "{text}");
    assert!(text.contains("instructions"), "the cost: {text}");
    assert!(!text.contains(" R011 ") && !text.contains(" R00"), "{text}");
    // one line of figures: the memory the run needs at least, against the chip's one block, and the stack
    let line = limits_line(&text, "esp32-c3");
    let least = number_after(&line, "memory at least");
    assert!(least > 0 && least < 155_648, "{line}");
    assert!(line.contains("of 155648 bytes"), "{line}");
    assert_eq!(number_after(&line, "at depth"), 372, "{line}");
    assert!(number_after(&line, "stack about") > 0, "{line}");
    // the JSON says the same
    let j = out(&wb(&["check", "--json", &file, "--target", "esp32-c3"]));
    assert!(j.contains("\"limits\":{\"w\":[{"), "{j}");
    assert!(j.contains(&format!("\"memory\":{least}")), "{j}");
    assert!(j.contains("\"memoryLimit\":155648"), "{j}");
}

#[test]
fn a_profile_with_no_limits_prints_no_figures() {
    let file = logger("no-figures", None);
    let o = wb(&["check", &file, "--target", "full"]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    assert!(!out(&o).contains("\ntarget "), "{}", out(&o));
}

/// A Program that carries a 160 KB text table as a constant: more than the chip's one block before
/// it has run a step. (A list's items are a heap block whatever its `max`, so only constants and the
/// state's inline fields make the minimum large.)
fn hoarder() -> String {
    let table = "0123456789abcdef".repeat(10_000);
    format!(
        "bench 1
record State {{ n: int, table: String }}
export builder Hoarder {{ every: int in 1...10 = 1 }}
pub language Hoarder {{
  fn init(p: Hoarder) -> State {{ return State(n: 0, table: \"{table}\") }}
  fn step(st: inout State, p: Hoarder) {{ st.n += p.every }}
}}
"
    )
}

#[test]
fn a_program_whose_constants_cannot_fit_the_esp32_c3_is_refused_r011_and_fits_full() {
    let dir = root("esp32-c3-over");
    package(&dir, "hoarder", &hoarder(), None);
    let file = workbench(&dir, "hoarder", "Hoarder");
    let o = wb(&["check", &file, "--target", "esp32-c3"]);
    assert_eq!(code(&o), 1, "{}{}", out(&o), err(&o));
    let text = out(&o);
    assert!(text.contains(" R011 "), "{text}");
    assert!(text.contains("155648"), "{text}");
    let line = limits_line(&text, "esp32-c3");
    assert!(number_after(&line, "memory at least") > 155_648, "{line}");
    // the same Program is fine where memory is not limited
    let o = wb(&["check", &file, "--target", "full"]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
}

// ---- `wb bench check --target`: the check the ESP32 docs name on the Program file the export takes ----

/// A sensor logger as a Program file (not a workbench): what the export takes and `wb bench check` reads.
fn program_logger() -> String {
    [
        "bench 1",
        "record State { n: int = 0, readings: [f64 max 64] = [] }",
        "pub builder Logger {}",
        "pub language Logger {",
        "  fn clock(p: Logger) -> Clock { return .tick(seconds: 1.0) }",
        "  fn init(p: Logger) -> State { return State() }",
        "  fn step(st: inout State, p: Logger) {",
        "    st.n += 1",
        "    if st.readings.count < 64 { st.readings.push(f64(st.n) * 0.5) }",
        "  }",
        "  fn text(st: State, p: Logger) -> String { return \"{st.n} readings\" }",
        "}",
        "pub let logger = Logger()",
        "",
    ]
    .join("\n")
}

/// A Program that carries a 160 KB text table as a constant: more than the chip's one block before it
/// has run a step (as in `export_esp32.rs`).
fn hoarder_program() -> String {
    let table = "0123456789abcdef".repeat(10_000);
    let mut s = String::from("bench 1\n");
    s.push_str("record State { n: int, table: String }\n");
    s.push_str("pub builder Hoarder { every: int in 1...10 = 1 }\n");
    s.push_str("pub language Hoarder {\n");
    s.push_str(&format!(
        "  fn init(p: Hoarder) -> State {{ return State(n: 0, table: \"{table}\") }}\n"
    ));
    s.push_str("  fn step(st: inout State, p: Hoarder) { st.n += p.every }\n");
    s.push_str("}\n");
    s.push_str("pub let hoard = Hoarder()\n");
    s
}

fn program_file(tag: &str, text: &str) -> String {
    let dir = root(tag);
    let path = dir.join("p.bench");
    put(&path, text);
    path.to_string_lossy().into_owned()
}

#[test]
fn bench_check_target_passes_a_program_the_profile_accepts() {
    let file = program_file("bench-check-pass", &program_logger());
    let o = wb(&["bench", "check", &file, "--target", "esp32-c3"]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
}

#[test]
fn bench_check_target_refuses_what_the_export_refuses_in_the_same_code() {
    let dir = root("bench-check-refuse");
    let path = dir.join("p.bench");
    put(&path, &hoarder_program());
    let file = path.to_string_lossy().into_owned();
    let o = wb(&["bench", "check", &file, "--target", "esp32-c3"]);
    assert_eq!(code(&o), 1, "{}{}", out(&o), err(&o));
    let text = format!("{}{}", out(&o), err(&o));
    assert!(text.contains(" R011 ") && text.contains("155648"), "{text}");
    // the export refuses the same file with the same code
    let folder = dir.join("folder");
    let folder = folder.to_string_lossy().into_owned();
    let e = wb(&["export", "c", &file, "--platform", "esp32-c3", "--out", &folder]);
    assert_eq!(code(&e), 1, "{}{}", out(&e), err(&e));
    assert!(
        format!("{}{}", out(&e), err(&e)).contains(" R011 "),
        "the export refuses the same file"
    );
    assert!(
        !std::path::Path::new(&folder).exists(),
        "nothing is written for a refused export"
    );
}

#[test]
fn bench_check_target_refuses_an_unknown_name_with_the_known_ones() {
    let file = program_file("bench-check-unknown", &program_logger());
    let o = wb(&["bench", "check", &file, "--target", "esp32"]);
    assert_eq!(code(&o), 2, "{}{}", out(&o), err(&o));
    let e = err(&o);
    assert!(e.contains("esp32") && e.contains("full") && e.contains("gpu"), "{e}");
}

#[test]
fn bench_check_target_needs_a_value() {
    let file = program_file("bench-check-no-value", &program_logger());
    let o = wb(&["bench", "check", &file, "--target"]);
    assert_eq!(code(&o), 2, "{}{}", out(&o), err(&o));
    let e = err(&o);
    // a missing value, not an unknown flag: the refusal names what --target wants
    assert!(e.contains("--target") && !e.contains("not a flag"), "{e}");
}

#[test]
fn bench_check_target_on_a_file_that_holds_no_program_is_refused() {
    let file = program_file(
        "bench-check-no-program",
        "bench 1\nrecord Point { x: int, y: int }\nfn mid(p: Point) -> Point { return p }\n",
    );
    let o = wb(&["bench", "check", &file, "--target", "esp32-c3"]);
    assert_eq!(code(&o), 2, "{}{}", out(&o), err(&o));
    assert!(err(&o).contains("Program"), "{}", err(&o));
}

#[test]
fn bench_check_target_on_a_file_with_two_programs_is_refused_with_their_names() {
    let dir = root("bench-check-two");
    // a workbench file holds its parts and the workbench as Programs; --target checks one Program's
    // run and says what the file holds rather than picking one
    // the package modules, as `LOGGER` is: the builder exported, the language pub, no top-level let
    let one = program_logger()
        .replace("pub builder", "export builder")
        .replace("pub let logger = Logger()\n", "");
    let two = one.replace("Logger", "Twin").replace("logger", "twin");
    package(&dir, "logger", &one, None);
    package(&dir, "twin", &two, None);
    let text = "bench 1\nuse workbench { Workbench }\nuse logger { Logger }\nuse twin { Twin }\nlet a = Logger()\nlet b = Twin()\npub let w = Workbench()\n  .part(a)\n  .part(b)\n  .show(.state)\n";
    let path = dir.join("w.bench");
    put(&path, text);
    let file = path.to_string_lossy().into_owned();
    let o = wb(&["bench", "check", &file, "--target", "esp32-c3"]);
    assert_eq!(code(&o), 2, "{}{}", out(&o), err(&o));
    let e = err(&o);
    assert!(e.contains("`a`") && e.contains("`b`") && e.contains("`w`"), "{e}");
}

#[test]
fn a_promise_is_held_when_the_authors_manifest_only_warns() {
    let dir = root("promise-warned");
    // a declared license with no LICENSE file is a warning (K004) for a package found on disk, and the package loads
    package(&dir, "logger", LOGGER, Some("[\"nope\"], \"license\": \"MIT\""));
    let file = workbench(&dir, "logger", "Logger");
    let o = wb(&["check", &file]);
    assert!(out(&o).contains("K026"), "{}{}", out(&o), err(&o));
}
