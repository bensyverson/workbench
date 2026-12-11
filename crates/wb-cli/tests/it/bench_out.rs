//! `wb bench run --out <file>` (leaf qxWfzS): a `String` or `Bytes` result written raw, so a
//! sweep or a render lands in a file without unwrapping the JSON; any other result is a usage
//! error that says what `--out` accepts. A `ui:` entry never returns `String` or `Bytes`, so
//! `--out` on one is a usage error too, raised before the entry runs (leaf FjlPL9).

use super::play::{all, code, dir, out, put};
use std::path::Path;

const SOURCE: &str = "bench 1\nfile blob: Bytes = \"data/blob.bin\"\n\
fn greet(who: String) -> String { return \"hello {who}\\n\" }\n\
fn all() -> Bytes { return blob }\n\
fn num() -> int { return 7 }\n\
fn half(x: int) -> String fails { if x % 2 != 0 { fail(\"odd\") }\n  return \"even\" }\n";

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
    let d = dir(&format!("bench-out-{name}"));
    put(&d.join("f.bench"), SOURCE);
    std::fs::create_dir_all(d.join("data")).expect("mkdir data");
    let blob: Vec<u8> = (0..=255u8).collect();
    std::fs::write(d.join("data/blob.bin"), &blob).expect("write blob");
    d
}

#[test]
fn a_string_result_goes_to_the_file_raw_and_is_not_also_printed() {
    let d = setup("string");
    let target = d.join("greet.txt").to_string_lossy().into_owned();
    let o = run(&d, "greet", &[r#"["Ada Löwe"]"#, "--out", &target]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    // the raw UTF-8 in the file, and stdout holds only the note, not the result
    assert_eq!(out(&o), format!("wrote {target}\n"), "{}", out(&o));
    assert_eq!(std::fs::read(&target).expect("the file"), "hello Ada Löwe\n".as_bytes());
}

#[test]
fn a_bytes_result_goes_to_the_file_byte_for_byte() {
    let d = setup("bytes");
    let target = d.join("blob.bin").to_string_lossy().into_owned();
    let o = run(&d, "all", &["--out", &target]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert_eq!(out(&o), format!("wrote {target}\n"));
    let blob: Vec<u8> = (0..=255u8).collect();
    assert_eq!(std::fs::read(&target).expect("the file"), blob);
}

#[test]
fn another_result_type_is_a_usage_error_that_names_what_out_accepts() {
    let d = setup("int");
    let target = d.join("num.txt").to_string_lossy().into_owned();
    let o = run(&d, "num", &["--out", &target]);
    assert_eq!(code(&o), 2, "{}", all(&o));
    let said = all(&o);
    for part in ["--out", "String", "Bytes", "int"] {
        assert!(said.contains(part), "{part}: {said}");
    }
    assert!(!Path::new(&target).exists(), "no file is made");
}

#[test]
fn a_failed_call_writes_no_file_and_reports_as_it_does_today() {
    let d = setup("fails");
    let target = d.join("half.txt").to_string_lossy().into_owned();
    let o = run(&d, "half", &["[1]", "--out", &target]);
    assert_eq!(code(&o), 1, "{}", all(&o));
    assert_eq!(out(&o).trim(), "{\"failed\":\"odd\"}");
    assert!(!Path::new(&target).exists(), "a failure writes nothing");
}

#[test]
fn a_file_that_cannot_be_written_is_said_as_such() {
    let d = setup("unwritable");
    // a path under a file: no folder can be made there
    let blocker = put(&d.join("a-file"), "");
    let target = format!("{blocker}/out.txt");
    let o = run(&d, "greet", &[r#"["Ada"]"#, "--out", &target]);
    assert_eq!(code(&o), 4, "{}", all(&o));
    assert!(all(&o).contains(&target), "{}", all(&o));
}

#[test]
fn out_without_a_file_is_a_usage_error() {
    let d = setup("no-value");
    let o = run(&d, "num", &["--out"]);
    assert_eq!(code(&o), 2, "{}", all(&o));
    assert!(all(&o).contains("--out"), "{}", all(&o));
}

/// A `ui:` entry answers with a view's nodes as JSON, never a `String` or `Bytes`, so `--out` on
/// one is a usage error before the entry runs; the entry without `--out` and a plain String
/// entry's `--out` are unchanged (leaf FjlPL9).
#[test]
fn out_on_a_ui_entry_is_a_usage_error() {
    let d = dir("bench-out-ui-entry");
    // the kit's `view` fixture with a `ui` block: `use view` finds `packages/` beside the entry
    super::kit_packages::copy_dir(&super::kit_packages::kit_packages(), &d.join("packages"));
    put(&d.join("f.bench"), super::kit_packages::VIEW_FIXTURE);
    let target = d.join("ui.json").to_string_lossy().into_owned();
    let o = run(
        &d,
        "ui:tree",
        &["fixtureState", "sample", "fixtureView", "--out", &target],
    );
    assert_eq!(code(&o), 2, "{}", all(&o));
    let said = all(&o);
    assert!(said.contains("--out"), "{said}");
    assert!(!Path::new(&target).exists(), "no file is made");
    // unchanged: the entry without `--out` still answers with its nodes
    let o = run(&d, "ui:tree", &["fixtureState", "sample", "fixtureView"]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert!(out(&o).contains(r#""tag":"li""#), "{}", out(&o));
    // unchanged: `--out` on a plain String entry still writes the raw text
    let p = setup("ui-entry-plain");
    let plain = p.join("greet.txt").to_string_lossy().into_owned();
    let o = run(&p, "greet", &[r#"["Ada"]"#, "--out", &plain]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert_eq!(std::fs::read(&plain).expect("the file"), "hello Ada\n".as_bytes());
}

/// Without `--out` a `String` or `Bytes` result prints as its JSON, as it always has.
#[test]
fn without_out_the_result_prints_as_json() {
    let d = setup("plain");
    let o = run(&d, "greet", &[r#"["Ada"]"#]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    // the JSON string as it always printed: quoted, its newline escaped
    assert_eq!(out(&o).trim(), r#""hello Ada\n""#, "{}", out(&o));
    let o = run(&d, "all", &[]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert!(out(&o).starts_with("[0,1,2,"), "{}", out(&o));
}
