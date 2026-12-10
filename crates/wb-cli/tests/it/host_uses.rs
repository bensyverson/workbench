//! The host core on the command line (bench/HOST.md `[host.by-use]`, `[host.refuse-up-front]`, `[host.headless]`):
//! `wb check` prints what a workbench uses, `wb run --deny` takes a capability away, and `wb bundle` prints the artifact
//! declaration computed from that set. Every case runs the binary on temp folders.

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

const PLAIN: &str = "bench 1
record State { n: int }
export builder Plain { step: int in 1...5 = 1 }
pub language Plain {
  fn init(p: Plain) -> State { return State(n: 0) }
  fn step(st: inout State, p: Plain) { st.n += p.step }
}
";

/// A Program whose `step` takes the wall clock: it uses `host.date`.
const CLOCK: &str = "bench 1
use host { WallTime }
record State { day: i64 }
export builder Clock { step: int in 1...5 = 1 }
pub language Clock {
  fn init(p: Clock) -> State { return State(day: 0) }
  fn step(st: inout State, p: Clock, w: WallTime = WallTime(epochMs: 0, offsetMinutes: 0)) { st.day = w.epochMs }
}
";

fn root(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("wb-host-tests").join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    dir
}

fn put(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
    std::fs::write(path, text).expect("write");
}

/// `packages/<name>/` holding one module, its manifest hashed.
fn package(dir: &Path, name: &str, text: &str) {
    let file = format!("{name}.bench");
    let base = dir.join("packages").join(name);
    put(&base.join(&file), text);
    let manifest = format!(
        "{{\"name\": \"{name}\", \"version\": \"1.0.0\", \"modules\": [\"{file}\"], \"files\": {{\"{file}\": \"{}\"}}}}",
        hash_bytes(text.as_bytes())
    );
    put(&base.join("wb-package.json"), &manifest);
}

/// A workbench file over the parts `(let name, package, builder)`, shown as its state.
fn workbench(dir: &Path, parts: &[(&str, &str, &str)]) -> String {
    let mut text = String::from("bench 1\nuse workbench { Workbench }\n");
    for (_, pkg, builder) in parts {
        text.push_str(&format!("use {pkg} {{ {builder} }}\n"));
    }
    for (name, _, builder) in parts {
        text.push_str(&format!("let {name} = {builder}()\n"));
    }
    text.push_str("pub let w = Workbench()\n");
    for (name, ..) in parts {
        text.push_str(&format!("  .part({name})\n"));
    }
    text.push_str("  .show(.state)\n");
    let path = dir.join("w.bench");
    put(&path, &text);
    path.to_string_lossy().into_owned()
}

#[test]
fn check_prints_none_for_a_workbench_that_uses_nothing() {
    let dir = root("none");
    package(&dir, "plain", PLAIN);
    let file = workbench(&dir, &[("a", "plain", "Plain")]);
    let o = wb(&["check", &file]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    assert!(out(&o).contains("\nuses: none\n"), "{}", out(&o));
}

#[test]
fn check_prints_the_capability_one_part_uses() {
    let dir = root("one");
    package(&dir, "clock", CLOCK);
    let file = workbench(&dir, &[("c", "clock", "Clock")]);
    let o = wb(&["check", &file]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    assert!(out(&o).contains("\nuses: host.date\n"), "{}", out(&o));
}

#[test]
fn a_workbench_has_the_union_of_its_parts_and_json_carries_it_by_workbench() {
    let dir = root("two");
    package(&dir, "plain", PLAIN);
    package(&dir, "clock", CLOCK);
    let file = workbench(&dir, &[("a", "plain", "Plain"), ("c", "clock", "Clock")]);
    let o = wb(&["check", &file]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    assert!(
        out(&o).contains("\nuses: host.date\n"),
        "a part's capabilities belong to the workbench: {}",
        out(&o)
    );
    let j = wb(&["check", "--json", &file]);
    assert!(out(&j).contains("\"uses\":{\"w\":[\"host.date\"]}"), "{}", out(&j));
}

#[test]
fn run_deny_takes_a_capability_away_and_the_run_goes_on_without_it() {
    let dir = root("deny");
    package(&dir, "clock", CLOCK);
    let file = workbench(&dir, &[("c", "clock", "Clock")]);
    // the headless place follows `--deny`: an input it lacks is not a refusal, the Program runs on its default
    let o = Command::new(WB)
        .args(["run", &file, "--deny", "host.date", "--diagnostics"])
        .stdin(std::process::Stdio::null())
        .output()
        .expect("run wb");
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    assert!(out(&o).contains("host.date is not offered here"), "{}", out(&o));
    let plain = Command::new(WB)
        .args(["run", &file, "--diagnostics"])
        .stdin(std::process::Stdio::null())
        .output()
        .expect("run wb");
    assert_eq!(code(&plain), 0);
    assert!(!out(&plain).contains("not offered here"), "{}", out(&plain));
}

#[test]
fn run_deny_names_the_capabilities_when_it_is_given_a_wrong_one() {
    let dir = root("deny-bad");
    package(&dir, "plain", PLAIN);
    let file = workbench(&dir, &[("a", "plain", "Plain")]);
    let o = wb(&["run", &file, "--deny", "host.nope"]);
    assert_eq!(code(&o), 2);
    assert!(
        err(&o).contains("host.nope") && err(&o).contains("host.file.save"),
        "{}",
        err(&o)
    );
}

// ---- the wall clock: `--now` and `now at=` (bench/HOST.md `[host.date]`) ----

/// A Program that keeps the local day it read.
const DAYS: &str = "bench 1
use host { WallTime, localDay }
record State { day: i64 = 0 }
export builder Days { step: int in 1...5 = 1 }
pub language Days {
  fn clock(p: Days) -> Clock { return .tick(seconds: 0.1) }
  fn init(p: Days) -> State { return State() }
  fn step(st: inout State, p: Days, w: WallTime) { st.day = localDay(w) }
}
";

/// `wb run <file> <flags>` with `script` on stdin.
fn run_script(file: &str, flags: &[&str], script: &str) -> Output {
    use std::io::Write;
    let mut child = Command::new(WB)
        .args(["run", file])
        .args(flags)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("run wb");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(script.as_bytes())
        .expect("write the script");
    child.wait_with_output().expect("wait")
}

#[test]
fn run_starts_the_clock_at_the_default_and_now_moves_it() {
    let dir = root("now");
    package(&dir, "days", DAYS);
    let file = workbench(&dir, &[("d", "days", "Days")]);
    // 2026-01-01 is day 20454; 2026-03-01 is day 20513
    let o = run_script(
        &file,
        &[],
        "wait for=0.2\nexpect state=d.day value=20454\nnow at=2026-03-01T12:00:00Z\nwait for=0.1\nexpect state=d.day value=20513\n",
    );
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    assert!(out(&o).contains("wall 2026-03-01T12:00:00Z"), "{}", out(&o));
}

#[test]
fn run_now_flag_sets_the_start_and_its_zone_decides_the_local_day() {
    let dir = root("now-flag");
    package(&dir, "days", DAYS);
    let file = workbench(&dir, &[("d", "days", "Days")]);
    // 23:30 on the 1st in New York is the 2nd in UTC: the person's day is the 1st
    let o = run_script(
        &file,
        &["--now", "2026-03-01T23:30:00-05:00"],
        "wait for=0.2\nexpect state=d.day value=20513\n",
    );
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    let utc = run_script(
        &file,
        &["--now", "2026-03-02T04:30:00Z"],
        "wait for=0.2\nexpect state=d.day value=20514\n",
    );
    assert_eq!(code(&utc), 0, "{}{}", out(&utc), err(&utc));
}

#[test]
fn run_now_flag_refuses_a_text_that_is_no_instant() {
    let dir = root("now-bad");
    package(&dir, "days", DAYS);
    let file = workbench(&dir, &[("d", "days", "Days")]);
    let o = wb(&["run", &file, "--now", "tomorrow"]);
    assert_eq!(code(&o), 2);
    assert!(err(&o).contains("yyyy-mm-ddThh:mm:ss"), "{}", err(&o));
    let missing = wb(&["run", &file, "--now"]);
    assert_eq!(code(&missing), 2);
}
