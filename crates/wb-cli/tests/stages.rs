//! `wb bench ir` and `wb bench lir`: the compiler's stages as text, for a function and what it
//! reaches. The binary run on temp files and on a corpus port.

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

fn temp(name: &str, text: &str) -> String {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("wb-cli-stages");
    std::fs::create_dir_all(&dir).expect("mkdir");
    let p = dir.join(name);
    std::fs::write(&p, text).expect("write");
    p.to_string_lossy().into_owned()
}

const SRC: &str = "bench 1\n\
fn helper(x: int) -> int { return x * 2 }\n\
fn main(x: int) -> int { return helper(x) + 1 }\n\
fn lonely() -> int { return 7 }\n";

fn corpus(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(rel)
}

#[test]
fn ir_prints_the_function_and_what_it_reaches_with_each_local_count() {
    let f = temp("ir.bench", SRC);
    let o = wb(&["bench", "ir", &f, "main"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let s = out(&o);
    assert!(s.contains("# f0 main: "), "{s}");
    assert!(s.contains(" local, 1 param"), "{s}");
    assert!(s.contains("fn f0 main("), "the IR printer's own text follows: {s}");
    assert!(s.contains("helper"), "a callee is printed: {s}");
    assert!(!s.contains("lonely"), "what main does not reach is not: {s}");
}

#[test]
fn lir_prints_the_lowered_functions_with_each_local_count() {
    let f = temp("lir.bench", SRC);
    let o = wb(&["bench", "lir", &f, "main"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let s = out(&o);
    assert!(s.contains("# f0 main#0: "), "{s}");
    assert!(s.contains("fn f0 main#0("), "the LIR printer's text follows: {s}");
    assert!(s.contains("helper"), "{s}");
    assert!(!s.contains("lonely"), "{s}");
}

#[test]
fn the_local_count_is_the_printed_functions_own() {
    let f = temp("count.bench", SRC);
    let o = wb(&["bench", "lir", &f, "main", "--json"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let s = out(&o);
    // Keys are sorted: {"id":0,"locals":N,"name":"main","params":P}.
    let after = |s: &str, key: &str| -> usize {
        let at = s.find(key).unwrap_or_else(|| panic!("{key} in {s}")) + key.len();
        s[at..]
            .chars()
            .take_while(char::is_ascii_digit)
            .collect::<String>()
            .parse()
            .unwrap()
    };
    let row = &s[s.find("{\"id\":0,").expect("main's row")..];
    assert!(row.contains("\"name\":\"main#0\""), "{s}");
    let (locals, params) = (after(row, "\"locals\":"), after(row, "\"params\":"));
    // The text's `main`: its parameters are not declared as `local` rows, the rest are.
    let text = &s[s.find("\"text\":").expect("text")..];
    let main = &text[text.find("fn f0 main#0").expect("main printed")..];
    let main = &main[..main.find("\\nfn f").unwrap_or(main.len())];
    assert_eq!(locals, main.matches("\\n  local ").count() + params, "{main}");
}

#[test]
fn json_has_the_stage_entry_functions_and_text() {
    for stage in ["ir", "lir"] {
        let f = temp("json.bench", SRC);
        let o = wb(&["bench", stage, &f, "main", "--json"]);
        assert_eq!(code(&o), 0, "{}", err(&o));
        let s = out(&o);
        assert!(s.starts_with("{\"entry\":\"main\""), "{s}");
        assert!(s.contains(&format!("\"stage\":\"{stage}\"")), "{s}");
        assert!(s.contains("\"functions\":[{"), "{s}");
        assert!(s.contains("\"text\":\""), "{s}");
        assert_eq!(s.matches('\n').count(), 1, "one line: {s}");
    }
}

#[test]
fn a_corpus_port_function_prints_at_both_stages() {
    let optics = corpus("crates/bench-eval/tests/ports/optics.bench");
    let f = optics.to_string_lossy();
    for stage in ["ir", "lir"] {
        let o = wb(&["bench", stage, &f, "sag"]);
        assert_eq!(code(&o), 0, "{stage}: {}", err(&o));
        assert!(out(&o).contains("sag"), "{stage}: {}", out(&o));
    }
}

#[test]
fn the_output_is_deterministic() {
    let f = temp("det.bench", SRC);
    for stage in ["ir", "lir"] {
        assert_eq!(
            out(&wb(&["bench", stage, &f, "main"])),
            out(&wb(&["bench", stage, &f, "main"]))
        );
    }
}

#[test]
fn an_unknown_function_is_a_usage_error_listing_the_functions() {
    let f = temp("unknown.bench", SRC);
    for stage in ["ir", "lir"] {
        let o = wb(&["bench", stage, &f, "mian"]);
        assert_eq!(code(&o), 2);
        assert!(err(&o).contains("no function `mian`"), "{}", err(&o));
        assert!(err(&o).contains("main") && err(&o).contains("helper"), "{}", err(&o));
    }
}

#[test]
fn missing_words_and_bad_flags_are_usage_errors_that_name_the_next_command() {
    let f = temp("usage.bench", SRC);
    for stage in ["ir", "lir"] {
        let o = wb(&["bench", stage, &f]);
        assert_eq!(code(&o), 2);
        assert!(err(&o).contains(&format!("wb bench {stage} --help")), "{}", err(&o));
        let o = wb(&["bench", stage, &f, "main", "extra"]);
        assert_eq!(code(&o), 2);
        let o = wb(&["bench", stage, &f, "main", "--steps", "5"]);
        assert_eq!(code(&o), 2);
        assert!(err(&o).contains("not a flag"), "{}", err(&o));
    }
}

#[test]
fn a_missing_file_is_exit_4_and_a_file_that_does_not_check_is_exit_1() {
    for stage in ["ir", "lir"] {
        let o = wb(&["bench", stage, "/nonexistent/see57.bench", "main"]);
        assert_eq!(code(&o), 4);
        assert!(err(&o).contains("cannot read"), "{}", err(&o));
        let bad = temp("bad.bench", "bench 1\nfn main() -> int { return nope }\n");
        let o = wb(&["bench", stage, &bad, "main"]);
        assert_eq!(code(&o), 1);
        assert!(out(&o).contains("A001"), "{}", out(&o));
        assert!(err(&o).contains("wb bench check"), "{}", err(&o));
    }
}

#[test]
fn help_has_an_example_and_the_primer_lists_both_verbs() {
    for stage in ["ir", "lir"] {
        let o = wb(&["bench", stage, "--help"]);
        assert_eq!(code(&o), 0);
        assert!(out(&o).contains("example"), "{}", out(&o));
        assert!(
            out(&o).contains(&format!("wb bench {stage} <file> <function>")),
            "{}",
            out(&o)
        );
    }
    let o = wb(&["bench"]);
    assert!(
        out(&o).contains("wb bench ir") && out(&o).contains("wb bench lir"),
        "{}",
        out(&o)
    );
}

#[test]
fn a_verb_that_changes_nothing_leaves_the_file_alone() {
    let f = temp("readonly.bench", SRC);
    let _ = wb(&["bench", "lir", &f, "main"]);
    assert_eq!(std::fs::read_to_string(&f).unwrap(), SRC);
}
