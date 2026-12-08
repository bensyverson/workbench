//! `wb bench at`: what is at a place, as rows a model reads, on the three example workbenches and a fixture.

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
fn path(rel: &str) -> String {
    let p: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join(rel);
    p.to_string_lossy().into_owned()
}
fn fm() -> String {
    path("../../examples/fm-synth/fm-synth.bench")
}
fn kit() -> String {
    path("tests/fixtures/at/kit.bench")
}
fn row<'a>(s: &'a str, key: &str) -> &'a str {
    s.lines()
        .find(|l| l.starts_with(&format!("{key} ")))
        .unwrap_or_else(|| panic!("no `{key}` row in:\n{s}"))
}

#[test]
fn a_step_value_answers_its_field_range_doc_and_step() {
    let f = fm();
    let o = wb(&["bench", "at", &f, "19:17"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let s = out(&o);
    assert_eq!(row(&s, "at"), format!("at {f}:19:17  literal  14.0"));
    assert_eq!(row(&s, "type"), "type f64");
    assert_eq!(row(&s, "slot"), "slot OpSpec.ratio: f64 in 0...24 = 1.0");
    assert_eq!(row(&s, "range"), "range 0...24");
    assert!(row(&s, "doc").starts_with("doc (OpSpec) One operator"), "{s}");
    assert!(row(&s, "declared").ends_with("types.bench:23:3  ratio"), "{s}");
    assert!(
        row(&s, "step").ends_with("fm.bench:22:3  Fm.op: [Op: OpSpec max 8]"),
        "{s}"
    );
    assert!(
        s.contains("fits fields of OpSpec\n  fixed  f64 in 1...12000? = none\n"),
        "{s}"
    );
}

#[test]
fn a_let_by_name_has_its_unit_range_and_doc() {
    let f = path("../../examples/lens-bench/lens-bench.bench");
    let o = wb(&["bench", "at", &f, "objdist"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let s = out(&o);
    assert!(row(&s, "at").contains("  let  objdist"), "{s}");
    assert_eq!(row(&s, "unit"), "unit mm");
    assert_eq!(row(&s, "range"), "range 150...1000000");
    assert!(s.contains("doc Object distance\n    How far in front"), "{s}");
}

#[test]
fn an_enum_case_lands_in_the_kit_and_lists_its_members() {
    let f = path("../../examples/playground/playground.bench");
    let o = wb(&["bench", "at", &f, "16:11"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let s = out(&o);
    assert!(row(&s, "at").ends_with("  case  .none"), "{s}");
    let declared = row(&s, "declared");
    assert!(
        declared.starts_with("declared kit:workbench.bench:") && declared.ends_with("  none"),
        "{declared}"
    );
    assert!(s.contains("\n  none\n") && s.contains("\n  display\n"), "{s}");
}

#[test]
fn a_kit_function_and_its_parameter() {
    let f = kit();
    let o = wb(&["bench", "at", &f, "6:11"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let s = out(&o);
    // a kit package is built into `wb`: no path the release lacks
    assert!(row(&s, "declared").starts_with("declared kit:shade.bench:34:"), "{s}");
    assert!(row(&s, "declared").ends_with("  smoothstep"), "{s}");
    let arg = out(&wb(&["bench", "at", &f, "6:26"]));
    assert_eq!(row(&arg, "slot"), "slot smoothstep.edge1: f32");
}

#[test]
fn the_findings_at_a_place_print_with_their_edits() {
    let f = kit();
    let o = wb(&["bench", "at", &f, "10:13"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let s = out(&o);
    assert!(row(&s, "finding").starts_with("finding A018 error "), "{s}");
    assert!(s.contains("\n  edit 10:18-10:20 \"\"  safe\n"), "{s}");
}

#[test]
fn json_carries_the_same_facts_and_the_findings_edits() {
    let f = kit();
    let o = wb(&["bench", "at", &f, "10:13", "--json"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let v = wb_base::parse(out(&o).trim()).expect("one JSON line");
    assert_eq!(v.get("kind").and_then(|k| k.as_str()), Some("member"));
    let finding = &v.get("findings").and_then(|f| f.as_array()).expect("findings")[0];
    assert_eq!(finding.get("code").and_then(|c| c.as_str()), Some("A018"));
    assert_eq!(finding.get("applicability").and_then(|a| a.as_str()), Some("safe"));
    let slot = out(&wb(&["bench", "at", &fm(), "19:17", "--json"]));
    let v = wb_base::parse(slot.trim()).expect("JSON");
    let s = v.get("slot").expect("a slot");
    assert_eq!(s.get("owner").and_then(|o| o.as_str()), Some("OpSpec"));
    assert_eq!(v.get("range").and_then(|r| r.as_array()).map(|r| r.len()), Some(2));
}

#[test]
fn a_place_in_a_package_file_by_the_path_a_finding_prints() {
    let o = wb(&["bench", "at", &fm(), "types.bench:23:3"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let s = out(&o);
    assert!(row(&s, "at").ends_with("types.bench:23:3  field  ratio"), "{s}");
    assert_eq!(row(&s, "type"), "type f64 in 0...24");
}

#[test]
fn nothing_there_a_typo_past_the_end_and_usage() {
    let f = kit();
    let blank = wb(&["bench", "at", &f, "3:1"]);
    assert_eq!(code(&blank), 1);
    assert!(err(&blank).contains("nothing at"), "{}", err(&blank));
    let typo = wb(&["bench", "at", &f, "smoothstp"]);
    assert_eq!(code(&typo), 1);
    assert!(err(&typo).contains("`smoothstep`"), "names the nearest: {}", err(&typo));
    let past = wb(&["bench", "at", &f, "99:1"]);
    assert_eq!(code(&past), 2);
    assert!(err(&past).contains("11 lines"), "{}", err(&past));
    let none = wb(&["bench", "at", &f]);
    assert_eq!(code(&none), 2);
    assert!(err(&none).contains("usage: wb bench at"), "{}", err(&none));
    let missing = wb(&["bench", "at", "no-such.bench", "1:1"]);
    assert_eq!(code(&missing), 4);
    let help = wb(&["bench", "at", "--help"]);
    assert_eq!(code(&help), 0);
    assert!(out(&help).contains("example"), "{}", out(&help));
}

fn fixture(name: &str) -> String {
    path(&format!("tests/fixtures/at/{name}"))
}

#[test]
fn a_column_inside_a_two_unit_character_is_not_called_past_the_end() {
    // line 2 is `let s: String = "a<emoji>b"`: the emoji takes columns 19 and 20
    let f = fixture("emoji.bench");
    let on = wb(&["bench", "at", &f, "2:19"]);
    assert_eq!(code(&on), 0, "{}", err(&on));
    let mid = wb(&["bench", "at", &f, "2:20"]);
    assert_eq!(code(&mid), 2);
    assert!(!err(&mid).contains("past the end"), "{}", err(&mid));
    assert!(err(&mid).contains("middle of a character"), "{}", err(&mid));
    let past = wb(&["bench", "at", &f, "2:40"]);
    assert_eq!(code(&past), 2);
    assert!(err(&past).contains("past the end"), "{}", err(&past));
}

#[test]
fn a_name_declared_twice_in_one_file_does_not_ask_for_a_path_that_cannot_help() {
    let f = fixture("dup.bench");
    let o = wb(&["bench", "at", &f, "dup"]);
    assert_eq!(code(&o), 2);
    let e = err(&o);
    assert!(!e.contains("several files"), "{e}");
    assert!(!e.contains(":dup:"), "no path tells these apart: {e}");
    assert!(e.contains("dup.bench:2:4") && e.contains("dup.bench:3:4"), "{e}");
}

#[test]
fn a_param_of_a_file_that_does_not_parse_is_answered_from_the_parse_and_marked_degraded() {
    // Once a miss that suggested the name asked for (`f.a`): the checker has no signature here, so the answer is
    // the parse's, a name and a place with no type.
    let f = fixture("pe.bench");
    let o = wb(&["bench", "at", &f, "f.a"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let s = out(&o);
    assert!(
        s.contains("param  a") && row(&s, "degraded").contains("does not parse"),
        "{s}"
    );
    assert!(!s.contains("\ntype "), "no type is invented: {s}");
    let o = wb(&["bench", "at", &f, "2:6", "--json"]);
    assert!(
        out(&o).contains("\"degraded\":\"the file does not parse"),
        "{}",
        out(&o)
    );
    let miss = wb(&["bench", "at", &f, "f.zz"]);
    assert_eq!(code(&miss), 1);
}

#[test]
fn the_place_printed_for_a_kit_package_can_be_given_back() {
    let f = kit();
    let first = wb(&["bench", "at", &f, "smoothstep"]);
    assert_eq!(code(&first), 0, "{}", err(&first));
    let s = out(&first);
    let at = row(&s, "declared")
        .trim_start_matches("declared ")
        .split_whitespace()
        .next()
        .expect("a place")
        .to_owned();
    assert!(at.starts_with("kit:shade.bench:"), "{at}");
    let back = wb(&["bench", "at", &f, &at]);
    assert_eq!(code(&back), 0, "{}", err(&back));
    assert!(out(&back).contains("smoothstep"), "{}", out(&back));
    let by_name = wb(&["bench", "at", &f, "kit:shade.bench:smoothstep"]);
    assert_eq!(code(&by_name), 0, "{}", err(&by_name));
}

/// A scratch folder holding one file.
fn scratch(test: &str, name: &str, text: &str) -> String {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join("wb-at").join(test);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("mkdir");
    let f = d.join(name);
    std::fs::write(&f, text).expect("write");
    f.to_string_lossy().into_owned()
}

#[test]
fn the_gpu_findings_check_lists_are_at_their_place_too() {
    let text = std::fs::read_to_string(path("../../examples/fields-live/fields.bench"))
        .expect("read")
        .replace("let dist = length(d)", "let dist = length(d) + f32(int(uv.x) + 1)");
    let f = scratch("gpu", "fields.bench", &text);
    let checked = out(&wb(&["bench", "check", &f]));
    assert!(checked.contains(" R007 "), "{checked}");
    let s = out(&wb(&["bench", "at", &f, "72:30"]));
    assert!(s.contains("finding R007 error"), "{s}");
}

#[test]
fn in_a_file_that_does_not_parse_a_param_still_answers_from_the_parse() {
    let f = scratch(
        "noparse",
        "broken.bench",
        "bench 1\nfn go(width: f64, depth: i32) -> f64 {\n  return width +\n}\n",
    );
    let o = wb(&["bench", "at", &f, "go.width"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let s = out(&o);
    assert!(s.contains("does not parse"), "{s}");
    let o = wb(&["bench", "at", &f, "2:7"]);
    let s = out(&o);
    assert!(s.contains("param  width") && s.contains("does not parse"), "{s}");
}
