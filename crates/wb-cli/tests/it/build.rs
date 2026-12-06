//! `wb bench build`: build time on real files (every top-level `let` once, then each Program's
//! `check` and `describe`), driving the binary.

use std::path::PathBuf;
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
fn all(o: &Output) -> String {
    format!("{}{}", out(o), err(o))
}

/// A fresh folder holding `files`; the path of its `main.bench`.
fn package(name: &str, files: &[(&str, &str)]) -> String {
    let dir: PathBuf = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("wb-build-tests")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    for (p, t) in files {
        let f = dir.join(p);
        std::fs::create_dir_all(f.parent().expect("parent")).expect("mkdir");
        std::fs::write(f, t).expect("write");
    }
    dir.join("main.bench").to_string_lossy().into_owned()
}

/// A language whose `check` warns on a loud gain and refuses an empty title.
const LANG: &str = r#"bench 1
union Problem { loud(at: Site), empty(at: Site) }
pub builder Patch { title: String, gain: f64 = 0.5 }
pub language Patch {
  fn check(p: Patch) -> [Problem] {
    var found: [Problem] = []
    if p.gain > 8.0 { found.push(.loud(at: site(p))) }
    if p.title == "" { found.push(.empty(at: site(p))) }
    return found
  }
  fn describe(e: Problem) -> Report {
    return match e {
      .loud(at) => Report(level: .warning, message: "gain is loud", tip: "lower it", at: at)
      .empty(at) => Report(message: "no title", tip: "name the patch", at: at)
    }
  }
}
"#;

const USE: &str = "bench 1\nuse \"lang.bench\" { Patch }\n";

fn built(name: &str, body: &str) -> String {
    package(name, &[("lang.bench", LANG), ("main.bench", &format!("{USE}{body}\n"))])
}

const TRAP: &str = "bench 1\nlet zero: int = 0\nlet bad: int = 1 / zero\nfn f() -> int { return bad }\n";
const DATA: &str = "bench 1\nfile CAT: [String] = \"names.json\"\nlet n: int = CAT.count\n";

#[test]
fn a_program_without_problems_builds() {
    let f = built(
        "clean",
        "pub let bell = Patch().title(\"bell\")\npub let gong = Patch().title(\"gong\")",
    );
    let o = wb(&["bench", "build", &f]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert_eq!(out(&o), format!("built {f}: 2 Programs (bell, gong)\n"));
    assert_eq!(err(&o), "");
}

#[test]
fn one_program_is_singular() {
    let f = built("one", "pub let bell = Patch().title(\"bell\")");
    let o = wb(&["bench", "build", &f]);
    assert_eq!(out(&o), format!("built {f}: 1 Program (bell)\n"));
}

#[test]
fn a_file_with_no_program_still_builds() {
    let f = package(
        "none",
        &[(
            "main.bench",
            "bench 1\nlet x: int = 1 + 2\nfn f() -> int { return x }\n",
        )],
    );
    let o = wb(&["bench", "build", &f]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert_eq!(out(&o), format!("built {f}: no Programs\n"));
}

#[test]
fn a_warning_prints_its_row_and_tip_and_the_exit_stays_zero() {
    let f = built("warn", "pub let bell = Patch().title(\"bell\").gain(9.0)");
    let o = wb(&["bench", "build", &f]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    let s = out(&o);
    let row = format!("{f}:3:16 warning loud gain is loud\n  tip: lower it\n");
    assert!(s.starts_with(&row), "{s}");
    assert!(s.ends_with(&format!("built {f}: 1 Program (bell), 1 warning\n")), "{s}");
}

#[test]
fn an_error_problem_prints_its_row_and_exits_one() {
    let f = built(
        "error",
        "pub let ok = Patch().title(\"ok\")\npub let quiet = Patch().title(\"\")",
    );
    let o = wb(&["bench", "build", &f]);
    assert_eq!(code(&o), 1, "{}", all(&o));
    assert_eq!(
        out(&o),
        format!("{f}:4:17 error empty no title\n  tip: name the patch\n1 problem in {f}\n")
    );
}

#[test]
fn an_error_and_a_warning_are_both_listed_and_counted_in_program_order() {
    let f = built(
        "mixed",
        "pub let loud = Patch().title(\"l\").gain(9.0)\npub let quiet = Patch().title(\"\")",
    );
    let o = wb(&["bench", "build", &f]);
    assert_eq!(code(&o), 1, "{}", all(&o));
    let s = out(&o);
    let loud = s.find("warning loud").expect("warning row");
    let empty = s.find("error empty").expect("error row");
    assert!(loud < empty, "Program order: {s}");
    assert!(s.ends_with(&format!("1 problem in {f}, 1 warning\n")), "{s}");
}

#[test]
fn a_file_that_does_not_check_prints_the_check_rows_and_exits_one() {
    let f = package(
        "nocheck",
        &[("main.bench", "bench 1\nfn f() -> int { return missing }\n")],
    );
    let o = wb(&["bench", "build", &f]);
    assert_eq!(code(&o), 1, "{}", all(&o));
    assert_eq!(out(&o), out(&wb(&["bench", "check", &f])));
    assert!(
        err(&o).contains("does not check") && err(&o).contains("wb bench check"),
        "{}",
        err(&o)
    );
}

#[test]
fn a_trap_in_a_let_is_reported_as_run_does() {
    let f = package("trap", &[("main.bench", TRAP)]);
    let o = wb(&["bench", "build", &f]);
    assert_eq!(code(&o), 1, "{}", all(&o));
    assert!(err(&o).starts_with("trap "), "{}", err(&o));
    assert!(err(&o).contains(&format!("at {f}:3:")), "{}", err(&o));
    assert_eq!(out(&o), "");
}

#[test]
fn a_budget_trap_exits_three() {
    let f = package(
        "budget",
        &[(
            "main.bench",
            "bench 1\nfn spin(n: int) -> int { return spin(n + 1) }\nlet bad: int = spin(0)\n",
        )],
    );
    let o = wb(&["bench", "build", &f]);
    assert_eq!(code(&o), 3, "{}", all(&o));
    assert!(err(&o).starts_with("trap "), "{}", err(&o));
}

#[test]
fn a_data_file_the_host_cannot_read_names_the_declaration_and_the_next_step() {
    let f = package("data", &[("main.bench", DATA)]);
    let o = wb(&["bench", "build", &f]);
    assert_eq!(code(&o), 1, "{}", all(&o));
    let e = err(&o);
    assert!(e.contains("CAT") && e.contains("names.json"), "{e}");
    assert!(e.contains("Fix the file"), "next step: {e}");
}

#[test]
fn a_data_file_that_does_not_decode_is_refused_by_the_check_before_the_build() {
    let f = package("data-bad", &[("names.json", "[\"a\", ]"), ("main.bench", DATA)]);
    let o = wb(&["bench", "build", &f]);
    assert_eq!(code(&o), 1, "{}", all(&o));
    assert!(out(&o).contains("A075"), "{}", all(&o));
    assert!(err(&o).contains("does not check"), "{}", err(&o));
}

#[test]
fn a_data_file_beside_the_program_is_read() {
    let f = package("data-ok", &[("names.json", "[\"a\", \"b\"]"), ("main.bench", DATA)]);
    let o = wb(&["bench", "build", &f]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert_eq!(out(&o), format!("built {f}: no Programs\n"));
}

#[test]
fn json_for_a_clean_build() {
    let f = built("json-ok", "pub let bell = Patch().title(\"bell\")");
    let o = wb(&["bench", "build", &f, "--json"]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert_eq!(out(&o), "{\"ok\":true,\"problems\":[],\"programs\":[\"bell\"]}\n");
}

#[test]
fn json_for_problems_carries_the_place() {
    let f = built("json-bad", "pub let quiet = Patch().title(\"\")");
    let o = wb(&["bench", "build", &f, "--json"]);
    assert_eq!(code(&o), 1, "{}", all(&o));
    let want = format!(
        "{{\"ok\":false,\"problems\":[{{\"code\":\"empty\",\"column\":17,\"file\":{},\"level\":\"error\",\"line\":3,\"message\":\"no title\",\"program\":\"quiet\",\"tip\":\"name the patch\"}}],\"programs\":[\"quiet\"]}}\n",
        json_str(&f)
    );
    assert_eq!(out(&o), want);
}

#[test]
fn json_for_a_warning_is_ok() {
    let f = built("json-warn", "pub let bell = Patch().title(\"b\").gain(9.0)");
    let o = wb(&["bench", "build", &f, "--json"]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert!(out(&o).starts_with("{\"ok\":true,\"problems\":[{"), "{}", out(&o));
    assert!(out(&o).contains("\"level\":\"warning\""), "{}", out(&o));
}

#[test]
fn json_for_a_trap_carries_a_trap_object() {
    let f = package("json-trap", &[("main.bench", TRAP)]);
    let o = wb(&["bench", "build", &f, "--json"]);
    assert_eq!(code(&o), 1, "{}", all(&o));
    let s = out(&o);
    assert!(s.starts_with("{\"ok\":false,"), "{s}");
    assert!(
        s.contains("\"trap\":{") && s.contains("\"kind\":") && s.contains("\"line\":3"),
        "{s}"
    );
}

#[test]
fn json_for_a_data_file_error_carries_an_error_object() {
    let f = package("json-data", &[("main.bench", DATA)]);
    let o = wb(&["bench", "build", &f, "--json"]);
    assert_eq!(code(&o), 1, "{}", all(&o));
    let s = out(&o);
    assert!(s.contains("\"error\":{") && s.contains("\"name\":\"CAT\""), "{s}");
}

#[test]
fn json_for_a_file_that_does_not_check_is_the_check_json() {
    let f = package(
        "json-nocheck",
        &[("main.bench", "bench 1\nfn f() -> int { return missing }\n")],
    );
    let o = wb(&["bench", "build", &f, "--json"]);
    assert_eq!(code(&o), 1, "{}", all(&o));
    assert_eq!(out(&o), out(&wb(&["bench", "check", &f, "--json"])));
}

#[test]
fn an_unreadable_file_is_exit_four() {
    let o = wb(&["bench", "build", "/nonexistent/x.bench"]);
    assert_eq!(code(&o), 4, "{}", all(&o));
    assert!(err(&o).contains("wb bench build"), "{}", err(&o));
}

#[test]
fn usage_errors_exit_two_and_say_the_next_step() {
    for args in [
        vec!["bench", "build"],
        vec!["bench", "build", "a.bench", "b.bench"],
        vec!["bench", "build", "a.bench", "--bogus"],
        vec!["bench", "build", "a.bench", "--deny-warnings"],
    ] {
        let o = wb(&args);
        assert_eq!(code(&o), 2, "{args:?}: {}", all(&o));
        assert!(err(&o).contains("wb bench build --help"), "{args:?}: {}", err(&o));
    }
}

#[test]
fn help_works_without_a_file_and_the_primer_lists_the_verb() {
    let o = wb(&["bench", "build", "--help"]);
    assert_eq!(code(&o), 0);
    assert!(
        out(&o).contains("wb bench build <file> [--json]") && out(&o).contains("example"),
        "{}",
        out(&o)
    );
    let p = wb(&["bench"]);
    assert!(out(&p).contains("wb bench build <file>"), "{}", out(&p));
    let near = wb(&["bench", "bild"]);
    assert_eq!(code(&near), 2);
    assert!(err(&near).contains("Did you mean `wb bench build`?"), "{}", err(&near));
}

fn json_str(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}
