//! `wb bench run --stats`, the `--json` envelope and the budget trap line's spent count
//! (leaf BXKq5q): a successful run can say the steps and cells it used against the budgets in
//! force, one stderr line for a person, two JSON fields for a script; a `trap steps` or
//! `trap cells` line says how many were spent. Every engine counts the same (probed 2026-12-11,
//! and the parity suites hold it), so the line is the same on each.

use super::play::{all, code, dir, out, put};
use std::path::Path;

/// One call with a loop, a call and a list: 31 steps, 10 cells on every engine (probed).
const SOURCE: &str = r#"bench 1
fn add2(x: int) -> int { return x + 2 }
fn main() -> int {
  var xs = [int]()
  var i = 0
  while i < 10 { xs.push(add2(i))
    i += 1 }
  var s = 0
  for x in xs { s += x }
  return s
}
fn greet(who: String) -> String { return "hello {who}" }
fn half(x: int) -> int fails { if x % 2 != 0 { fail("odd") }
  return x / 2 }
fn bad(z: int) -> int { return 10 / z }
"#;

const STATS: &str = "steps 31 of 10,000,000 \u{00b7} cells 10 of 10,000,000\n";

/// `wb bench run <file> <func>` with the extra args, from the test's folder.
fn run(d: &Path, func: &str, extra: &[&str]) -> std::process::Output {
    let file = d.join("f.bench").to_string_lossy().into_owned();
    let mut args = vec!["bench", "run", &file, func];
    args.extend(extra);
    std::process::Command::new(env!("CARGO_BIN_EXE_wb"))
        .args(&args)
        .current_dir(d)
        .output()
        .expect("run wb")
}

fn setup(name: &str) -> std::path::PathBuf {
    let d = dir(&format!("bench-stats-{name}"));
    put(&d.join("f.bench"), SOURCE);
    d
}

#[test]
fn stats_prints_one_line_after_a_successful_run() {
    let d = setup("line");
    let o = run(&d, "main", &["--stats"]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    // stdout is the result as it always was; the one line goes to stderr
    assert_eq!(out(&o), "65\n", "{}", out(&o));
    let e = String::from_utf8_lossy(&o.stderr).into_owned();
    assert_eq!(e, STATS, "{e}");
}

#[test]
fn quiet_without_the_flag() {
    let d = setup("quiet");
    let o = run(&d, "main", &[]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert!(o.stderr.is_empty(), "stderr holds: {:?}", o.stderr);
}

#[test]
fn stats_names_the_budgets_in_force() {
    let d = setup("budgets");
    let o = run(&d, "main", &["--stats", "--steps", "5000000", "--cells", "1000"]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    let e = String::from_utf8_lossy(&o.stderr).into_owned();
    assert_eq!(e, "steps 31 of 5,000,000 \u{00b7} cells 10 of 1,000\n", "{e}");
}

#[test]
fn stats_with_out_leaves_stdout_and_the_file_unchanged() {
    let d = setup("out");
    let target = d.join("greet.txt").to_string_lossy().into_owned();
    let o = run(&d, "greet", &[r#"["Ada"]"#, "--out", &target, "--stats"]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert_eq!(out(&o), format!("wrote {target}\n"), "{}", out(&o));
    assert_eq!(std::fs::read(&target).expect("the file"), "hello Ada".as_bytes());
    let e = String::from_utf8_lossy(&o.stderr).into_owned();
    assert!(e.starts_with("steps "), "{e}");
    assert!(e.contains("cells "), "{e}");
}

#[test]
fn no_stats_line_on_a_failed_call() {
    let d = setup("failed");
    let o = run(&d, "half", &["[1]", "--stats"]);
    assert_eq!(code(&o), 1, "{}", all(&o));
    assert_eq!(out(&o).trim(), "{\"failed\":\"odd\"}");
    assert!(
        o.stderr.is_empty(),
        "a failed call is no successful run: {:?}",
        o.stderr
    );
}

#[test]
fn a_steps_trap_says_what_it_spent() {
    let d = setup("steps-trap");
    let o = run(&d, "main", &["--steps", "20"]);
    assert_eq!(code(&o), 3, "{}", all(&o));
    assert_eq!(out(&o), "", "a trap prints nothing on stdout");
    let e = String::from_utf8_lossy(&o.stderr).into_owned();
    assert!(e.contains("trap steps"), "{e}");
    // the run counted the step past the budget: 21 of 20
    assert!(e.contains("(spent 21 of 20)"), "{e}");
    assert!(e.contains("f.bench:"), "the place: {e}");
}

#[test]
fn a_cells_trap_says_what_it_spent() {
    let d = setup("cells-trap");
    let o = run(&d, "main", &["--cells", "5"]);
    assert_eq!(code(&o), 3, "{}", all(&o));
    let e = String::from_utf8_lossy(&o.stderr).into_owned();
    assert!(e.contains("trap cells"), "{e}");
    // the pushes charge cells as they are made: the run held 6 when the 6th passed 5
    assert!(e.contains("(spent 6 of 5)"), "{e}");
}

#[test]
fn a_zero_step_budget_traps_at_one() {
    let d = setup("zero");
    let o = run(&d, "main", &["--steps", "0"]);
    assert_eq!(code(&o), 3, "{}", all(&o));
    let e = String::from_utf8_lossy(&o.stderr).into_owned();
    assert!(e.contains("trap steps"), "{e}");
    assert!(e.contains("(spent 1 of 0)"), "{e}");
}

#[test]
fn a_trap_that_is_not_a_budget_says_nothing_extra() {
    let d = setup("not-a-budget");
    let o = run(&d, "bad", &["[0]"]);
    assert_eq!(code(&o), 1, "{}", all(&o));
    let e = String::from_utf8_lossy(&o.stderr).into_owned();
    assert!(e.contains("trap division-by-zero"), "{e}");
    assert!(!e.contains("spent"), "a non-budget trap is unchanged: {e}");
}

#[test]
fn json_prints_the_result_and_the_counts() {
    let d = setup("json");
    let o = run(&d, "main", &["--json"]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    // one canonical object: the result under its name, the two counts beside it
    assert_eq!(out(&o), "{\"cells\":10,\"result\":65,\"steps\":31}\n", "{}", out(&o));
}

#[test]
fn json_on_a_failure_carries_the_counts() {
    let d = setup("json-failed");
    let o = run(&d, "half", &["[1]", "--json"]);
    assert_eq!(code(&o), 1, "{}", all(&o));
    let said = out(&o).trim().to_string();
    let v: wb_base::Value = wb_base::parse(&said).expect("json");
    let wb_base::Value::Object(m) = &v else {
        panic!("an object: {said}")
    };
    assert_eq!(m.get("failed"), Some(&wb_base::Value::string("odd")), "{said}");
    assert!(matches!(m.get("steps"), Some(wb_base::Value::Number(_))), "{said}");
    assert!(matches!(m.get("cells"), Some(wb_base::Value::Number(_))), "{said}");
}

#[test]
fn json_and_out_together_are_a_usage_error() {
    let d = setup("json-out");
    let target = d.join("greet.txt").to_string_lossy().into_owned();
    let o = run(&d, "greet", &[r#"["Ada"]"#, "--out", &target, "--json"]);
    assert_eq!(code(&o), 2, "{}", all(&o));
    let said = all(&o);
    assert!(said.contains("--out") && said.contains("--json"), "{said}");
    assert!(!Path::new(&target).exists(), "no file is made");
}

#[test]
fn a_trap_under_json_prints_as_it_does_today() {
    let d = setup("json-trap");
    let o = run(&d, "main", &["--steps", "20", "--json"]);
    assert_eq!(code(&o), 3, "{}", all(&o));
    assert_eq!(out(&o), "", "a trap prints nothing on stdout, --json or not");
    let e = String::from_utf8_lossy(&o.stderr).into_owned();
    assert!(e.contains("trap steps") && e.contains("(spent 21 of 20)"), "{e}");
}

#[test]
fn every_engine_reports_the_same_counts() {
    let d = setup("engines");
    for engine in ["tree", "ir", "lir", "wasm", "c"] {
        let o = run(&d, "main", &["--stats", "--engine", engine]);
        assert_eq!(code(&o), 0, "{engine}: {}", all(&o));
        assert_eq!(out(&o).trim(), "65", "{engine}");
        let e = String::from_utf8_lossy(&o.stderr).into_owned();
        assert_eq!(e, STATS, "{engine}: {e}");
    }
}

#[test]
fn stats_is_not_a_flag_of_another_verb() {
    let d = setup("other-verb");
    let file = d.join("f.bench").to_string_lossy().into_owned();
    let o = std::process::Command::new(env!("CARGO_BIN_EXE_wb"))
        .args(["bench", "check", &file, "--stats"])
        .current_dir(&d)
        .output()
        .expect("run wb");
    assert_eq!(code(&o), 2, "{}", all(&o));
    assert!(all(&o).contains("--stats"), "{}", all(&o));
}

#[test]
fn stats_and_json_are_named_in_the_help() {
    let o = std::process::Command::new(env!("CARGO_BIN_EXE_wb"))
        .args(["bench", "run", "--help"])
        .output()
        .expect("run wb");
    assert_eq!(code(&o), 0, "{}", all(&o));
    let text = out(&o);
    assert!(text.contains("--stats"), "{text}");
    assert!(text.contains("--json"), "{text}");
    // every engine counts the same, so the help says the stats line is the same on each
    assert!(text.contains("counts a step the same way"), "{text}");
}

#[test]
fn a_ui_entry_reports_its_counts_too() {
    let d = dir("bench-stats-ui");
    // the kit's `view` fixture with a `ui` block: `use view` finds `packages/` beside the entry
    super::kit_packages::copy_dir(&super::kit_packages::kit_packages(), &d.join("packages"));
    put(&d.join("f.bench"), super::kit_packages::VIEW_FIXTURE);
    let o = run(&d, "ui:tree", &["fixtureState", "sample", "fixtureView", "--stats"]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    let e = String::from_utf8_lossy(&o.stderr).into_owned();
    assert!(e.starts_with("steps "), "{e}");
    assert!(e.contains("of 10,000,000"), "{e}");
    // and its nodes as the envelope the plain call gets
    let o = run(&d, "ui:tree", &["fixtureState", "sample", "fixtureView", "--json"]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    let v: wb_base::Value = wb_base::parse(out(&o).trim()).expect("json");
    let wb_base::Value::Object(m) = &v else {
        panic!("an object")
    };
    assert!(
        m.contains_key("result") && m.contains_key("steps") && m.contains_key("cells"),
        "{m:?}"
    );
}

/// A late tuple's component read before any assignment is refused (A052, as for a name binder;
/// leaf IbJsym): the checker's refusal is every engine's answer. This was a red probe of the
/// review of 1fef26ef, where the tree answered null and the lowered engines internal-errored
/// (V205 unset-local) on the same checker-legal program.
#[test]
fn a_late_tuple_read_before_assignment_gives_the_trees_answer() {
    const SOURCE: &str = r#"bench 1
fn early() -> int {
  var (a, b): (int, int)
  return a
}
"#;
    let d = dir("bench-stats-tuple-early");
    put(&d.join("f.bench"), SOURCE);
    let tree = run(&d, "early", &["--engine", "tree"]);
    // The settled rule: the checker refuses the read, so no engine runs it (findings on
    // stdout, the "does not check" line on stderr, exit 1 — probed 2026-12-15).
    assert_ne!(code(&tree), 0, "{}", all(&tree));
    assert!(out(&tree).contains("A052"), "{}", all(&tree));
    for engine in ["ir", "lir", "wasm", "c"] {
        let o = run(&d, "early", &["--engine", engine]);
        assert_eq!(code(&o), code(&tree), "{engine}: {}", all(&o));
        assert_eq!(out(&o), out(&tree), "{engine}: {}", all(&o));
    }
}

/// A late tuple `let` is assigned once per component (`[settle.definite]`, leaf UcfHXp): the
/// checker accepts it (it refused with A026 before) and every engine runs it to the same answer.
#[test]
fn a_late_tuple_let_is_assigned_once_and_runs_on_every_engine() {
    const SOURCE: &str = r#"bench 1
fn pick() -> int {
  let (a, b): (int, int)
  a = 1
  b = 2
  return a + b
}
"#;
    let d = dir("bench-stats-tuple-let");
    put(&d.join("f.bench"), SOURCE);
    for engine in ["tree", "ir", "lir", "wasm", "c"] {
        let o = run(&d, "pick", &["--engine", engine]);
        assert_eq!(code(&o), 0, "{engine}: {}", all(&o));
        assert_eq!(out(&o), "3\n", "{engine}: {}", all(&o));
    }
}
