//! `wb run` on real files with a script on stdin (never a terminal here): the exit table, the batch rule's cascade,
//! the summary line, `--json`, the shorthands and the help.

use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

const WB: &str = env!("CARGO_BIN_EXE_wb");

fn counter() -> String {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/run/counter.bench")
        .to_string_lossy()
        .into_owned()
}

/// `wb run <args>` with `script` on a stdin that is a pipe.
fn run(args: &[&str], script: &str) -> Output {
    let mut child = Command::new(WB)
        .arg("run")
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn wb");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(script.as_bytes())
        .expect("write script");
    child.wait_with_output().expect("wait")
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

fn scratch(name: &str, text: &str) -> String {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("wb-run-tests");
    std::fs::create_dir_all(&dir).expect("mkdir");
    let p = dir.join(name);
    std::fs::write(&p, text).expect("write");
    p.to_string_lossy().into_owned()
}

#[test]
fn a_clean_script_prints_the_names_then_each_block_and_exits_0() {
    let f = counter();
    let o = run(&[&f], "wait for=0.5\nprint\n");
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    let text = out(&o);
    assert!(text.starts_with("> names\n"), "names first: {text}");
    assert!(text.contains("> wait for=0.5\n"), "{text}");
    assert!(text.contains("> print\n"), "{text}");
    assert!(text.ends_with("2 ok, 0 failed, 0 cascaded\n"), "{text}");
}

#[test]
fn comments_at_lines_and_a_wb_line_make_a_script() {
    let f = counter();
    let script =
        "# the counter, a second in\n\n@0.5 print # at a time\nwb:wait?for=0.25\n   # indented comment\nprint\n";
    let o = run(&[&f], script);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    let text = out(&o);
    assert!(text.contains("> @0.5 print\n"), "{text}");
    assert!(
        text.contains("> wait for=0.25\n"),
        "the wb: line runs as its line form: {text}"
    );
    assert!(
        text.ends_with("3 ok, 0 failed, 0 cascaded\n"),
        "comments make no block: {text}"
    );
}

#[test]
fn a_failed_assertion_exits_1_and_the_next_lines_run() {
    let f = counter();
    let o = run(&[&f], "expect text=counter has=\"zzz never\"\nprint\n");
    assert_eq!(code(&o), 1, "{}{}", out(&o), err(&o));
    let text = out(&o);
    assert!(
        text.contains("error WB026: text=counter reads \"n = ") && text.contains("not having \"zzz never\""),
        "a real mismatch, not a verb that is not built: {text}"
    );
    assert!(text.contains("> print\n"), "{text}");
    assert!(text.ends_with("1 ok, 1 failed, 0 cascaded\n"), "{text}");
}

#[test]
fn a_failed_act_cascades_the_later_acts_but_not_a_look() {
    let f = counter();
    let o = run(&[&f], "wait for=soon\nwait for=1\nprint\ndiagnostics\n");
    assert_eq!(code(&o), 1, "{}{}", out(&o), err(&o));
    let text = out(&o);
    assert!(
        text.contains("cascaded: not run (line 1 failed)"),
        "the later act is cascaded: {text}"
    );
    assert!(
        text.ends_with("1 ok, 1 failed, 2 cascaded\n"),
        "print runs (a look), `diagnostics` is an assertion and is cascaded: {text}"
    );
}

#[test]
fn a_line_that_does_not_parse_exits_2_by_line_number_and_cascades() {
    let f = counter();
    let o = run(&[&f], "print\nnot-a-verb\nwait for=1\n");
    assert_eq!(code(&o), 2, "{}{}", out(&o), err(&o));
    assert!(err(&o).contains("line 2"), "{}", err(&o));
    assert!(
        out(&o).ends_with("1 ok, 1 failed, 1 cascaded\n"),
        "it cascades like a failed act: {}",
        out(&o)
    );
}

#[test]
fn an_expect_refused_for_its_arguments_exits_1_and_cascades_nothing() {
    let f = counter();
    let o = run(
        &[&f],
        "expect text=counter changed=true\nexpect text=counter above=1 value=2\nwait for=1\nexpect text=counter has=\"n = \"\n",
    );
    assert_eq!(code(&o), 1, "{}{}", out(&o), err(&o));
    let text = out(&o);
    assert!(text.contains("error WB026: expect changed= is yes or no"), "{text}");
    assert!(
        text.ends_with("2 ok, 2 failed, 0 cascaded\n"),
        "the later lines ran: {text}"
    );
    assert!(err(&o).is_empty(), "no usage complaint: {}", err(&o));
}

#[test]
fn bad_grammar_beside_a_refused_expect_still_exits_2() {
    let f = counter();
    let o = run(&[&f], "expect text=counter changed=true\nnot-a-verb\n");
    assert_eq!(code(&o), 2, "{}{}", out(&o), err(&o));
    assert!(err(&o).contains("line 2"), "{}", err(&o));
}

#[test]
fn a_usage_error_in_the_script_wins_over_a_failed_command() {
    let f = counter();
    let o = run(&[&f], "wait for=soon\nnot-a-verb\n");
    assert_eq!(code(&o), 2, "{}{}", out(&o), err(&o));
}

#[test]
fn json_prints_an_object_a_command_then_the_summary() {
    let f = counter();
    let o = run(&[&f, "--json"], "wait for=0.5\nexpect text=counter has=\"zzz never\"\n");
    assert_eq!(code(&o), 1, "{}{}", out(&o), err(&o));
    let lines: Vec<wb_base::Value> = out(&o)
        .lines()
        .map(|l| wb_base::parse(l).unwrap_or_else(|e| panic!("{l}: {e:?}")))
        .collect();
    let commands: Vec<&str> = lines
        .iter()
        .filter_map(|v| v.get("command").and_then(|c| c.as_str()))
        .collect();
    assert_eq!(commands[0], "names", "{commands:?}");
    assert_eq!(commands[1], "wait for=0.5");
    let last = lines.last().expect("a summary");
    assert_eq!(last.get("ok").and_then(|n| n.as_f64()), Some(1.0));
    assert_eq!(last.get("failed").and_then(|n| n.as_f64()), Some(1.0));
    assert_eq!(last.get("cascaded").and_then(|n| n.as_f64()), Some(0.0));
}

#[test]
fn a_file_that_does_not_exist_exits_4() {
    let o = run(&["no/such/file.bench"], "print\n");
    assert_eq!(code(&o), 4, "{}{}", out(&o), err(&o));
    assert!(err(&o).contains("no/such/file.bench"), "{}", err(&o));
}

#[test]
fn a_file_that_does_not_check_exits_1_with_its_findings_first_and_runs_nothing() {
    let bad = scratch("bad.bench", "bench 1\nfn one() -> int { return nope }\n");
    let o = run(&[&bad], "print\n");
    assert_eq!(code(&o), 1, "{}{}", out(&o), err(&o));
    let text = out(&o);
    assert!(text.contains("bad.bench:2"), "the finding prints: {text}");
    assert!(!text.contains("> print"), "nothing runs: {text}");
}

#[test]
fn usage_errors_exit_2() {
    let f = counter();
    for args in [
        vec![],
        vec!["--json"],
        vec![f.as_str(), "--nope"],
        vec![f.as_str(), "--size", "10x10"],
        vec![f.as_str(), "--layouts", "--size", "wide"],
        vec![f.as_str(), "--layouts", "--size"],
        vec![f.as_str(), "other.bench"],
    ] {
        let o = run(&args, "");
        assert_eq!(code(&o), 2, "{args:?}: {}{}", out(&o), err(&o));
        assert!(err(&o).contains("wb run --help"), "{args:?}: {}", err(&o));
    }
}

#[test]
fn diagnostics_and_layouts_run_before_stdin_and_layout_findings_never_fail() {
    let f = counter();
    let o = run(&[&f, "--diagnostics", "--layouts", "--size", "320x200"], "print\n");
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    let text = out(&o);
    let at = |needle: &str| text.find(needle).unwrap_or_else(|| panic!("no {needle}: {text}"));
    assert!(at("> diagnostics") < at("> print"), "{text}");
    assert!(at("> layouts") < at("> print"), "{text}");
    assert!(text.contains("layouts size=320x200"), "{text}");
}

#[test]
fn an_empty_script_is_clean() {
    let f = counter();
    let o = run(&[&f], "");
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    assert!(out(&o).ends_with("0 ok, 0 failed, 0 cascaded\n"), "{}", out(&o));
}

#[test]
fn help_shows_an_example_script_and_the_exit_codes_and_the_primer_lists_run() {
    let o = Command::new(WB).args(["run", "--help"]).output().expect("run wb");
    assert_eq!(code(&o), 0);
    let help = out(&o);
    assert!(help.contains("example"), "{help}");
    assert!(help.contains("# "), "the example has comments: {help}");
    assert!(help.contains("\n  @"), "and an @T line: {help}");
    assert!(help.contains("\n  wb:"), "and a wb: line: {help}");
    assert!(help.contains("Exit 0"), "{help}");
    assert!(help.contains("4 the file"), "{help}");
    let via = Command::new(WB).args(["help", "run"]).output().expect("run wb");
    assert_eq!(out(&via), help, "wb help run is the same page");
    let primer = Command::new(WB).output().expect("run wb");
    assert!(out(&primer).contains("  wb run "), "{}", out(&primer));
}

#[test]
fn the_example_script_of_the_help_runs() {
    let help = out(&Command::new(WB).args(["run", "--help"]).output().expect("run wb"));
    let script: String = help
        .lines()
        .skip_while(|l| !l.starts_with("  # session.txt"))
        .skip(1)
        .map(|l| format!("{}\n", l.trim_start()))
        .collect();
    let o = run(&[&counter()], &script);
    assert_eq!(code(&o), 0, "the example passes: {script}\n{}{}", out(&o), err(&o));
    assert!(!out(&o).contains("cascaded:"), "{}", out(&o));
}

#[test]
fn a_package_folder_named_with_package_is_opened_as_wb_bundle_carries_it() {
    let main = scratch(
        "uses_lang.bench",
        "bench 1\nuse lang { pi }\nfn tau() -> f64 { return pi() }\n",
    );
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("wb-run-tests").join("lang");
    std::fs::create_dir_all(&dir).expect("mkdir");
    std::fs::write(
        dir.join("lang.bench"),
        "bench 1\nexport fn pi() -> f64 { return 3.0 }\n",
    )
    .expect("write");
    let manifest = r#"{"name": "lang", "version": "0.1.0", "modules": ["lang.bench"], "files": {"lang.bench": "sha256-poCJyz7xME01rnlyZDYSje9b9xJ/drhcWTvv/tr8Y8g="}}"#;
    std::fs::write(dir.join("wb-package.json"), manifest).expect("write");
    let folder = dir.to_str().expect("a path");
    let o = run(&[&main, "--package", folder], "");
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    let without = run(&[&main], "");
    assert_eq!(code(&without), 4, "no packages/lang/ is found: {}", err(&without));
    assert!(err(&without).contains("--package"), "{}", err(&without));
    let missing = run(&[&main, "--package", "/no/such/dir"], "");
    assert_eq!(code(&missing), 4, "{}", err(&missing));
    let bare = run(&[&main, "--package"], "");
    assert_eq!(code(&bare), 2, "{}", err(&bare));
}

/// Lens Bench, a workbench whose inputs are its sliders and Grips: a literal set at T = 2 is an edit the run takes in
/// place, so the next read shows the outputs moved, and the record `wb run` writes replays clean with `wb play`.
#[test]
fn a_literal_set_at_t_moves_a_slider_only_workbenchs_outputs_and_its_record_replays_clean() {
    let lens = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/lens-bench/lens-bench.bench")
        .to_string_lossy()
        .into_owned();
    let rec = scratch("slider_only_record.json", "");
    let _ = std::fs::remove_file(&rec);
    let script = format!(
        "@2 print pane=design\nset path=design.surface[0].radius value=70\n@3 print pane=design\nrecord file={rec}\n"
    );
    let o = run(&[&lens], &script);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    let text = out(&o);
    assert!(text.contains("EFL 99.91 mm"), "{text}");
    assert!(text.contains("EFL 96.54 mm"), "the outputs moved: {text}");
    assert!(
        text.contains("edit lens-bench.bench:") && text.contains("radius: 70.0"),
        "{text}"
    );
    assert!(
        std::fs::metadata(&rec).is_ok_and(|m| m.len() > 0),
        "the record was written: {text}"
    );
    let r = Command::new(WB)
        .args(["play", &lens, "--replay", &rec])
        .output()
        .expect("run wb play");
    assert_eq!(code(&r), 0, "{}{}", out(&r), err(&r));
    assert!(out(&r).contains("same part hashes"), "{}", out(&r));
}

/// `wb play --replay <record>` on Lens Bench.
fn replay_lens(rec: &str) -> Output {
    Command::new(WB)
        .args(["play", &lens_bench(), "--replay", rec])
        .output()
        .expect("run wb play")
}

fn lens_bench() -> String {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/lens-bench/lens-bench.bench")
        .to_string_lossy()
        .into_owned()
}

/// A record of an edit of a package file carries the file's text, so it replays with no other file than the workbench
/// (leaf CkayRv); a record that names a version of the package files and holds no text for it says what it lacks.
#[test]
fn a_record_that_edits_a_package_file_carries_its_text_and_replays_clean() {
    let rec = scratch("package_edit_record.json", "");
    let _ = std::fs::remove_file(&rec);
    let script = format!(
        "edit file=scene/scene.bench find=\"p.eye, p.backdrop)\" with=\"p.eye * 2.0, p.backdrop)\"\n@1 print pane=stage\nrecord file={rec}\n"
    );
    let o = run(&[&lens_bench()], &script);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    let r = replay_lens(&rec);
    assert_eq!(code(&r), 0, "{}{}", out(&r), err(&r));
    assert!(out(&r).contains("same part hashes"), "{}", out(&r));
    // the text the replay rebuilds on is the record's, not the folder's: another text there diverges
    let text = std::fs::read_to_string(&rec).expect("the record");
    assert!(text.contains("p.eye * 2.0"), "the record holds the edited file: {text}");
    let other = scratch("package_edit_other.json", &text.replace("p.eye * 2.0", "p.eye * 3.0"));
    let r = replay_lens(&other);
    assert_eq!(code(&r), 1, "{}{}", out(&r), err(&r));
    assert!(err(&r).contains("diverged"), "{}", err(&r));
    // a record from before records carried the texts names the version it lacks, not an input the source refuses
    let mut old = wb_base::parse(&text).expect("JSON");
    if let wb_base::Value::Object(fields) = &mut old {
        fields.remove("versions");
    }
    let old = scratch("package_edit_old.json", &wb_base::canonical(&old));
    let r = replay_lens(&old);
    assert_eq!(code(&r), 1, "{}{}", out(&r), err(&r));
    assert!(err(&r).contains("holds no text"), "{}", err(&r));
    assert!(!err(&r).contains("an input this source refuses"), "{}", err(&r));
}

#[test]
fn json_keeps_stdout_to_json_lines_when_the_check_has_warnings() {
    // the playground has no Quick Start: the check warns (M011), and the warning is not a JSON line
    let f = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/playground/playground.bench")
        .to_string_lossy()
        .into_owned();
    let o = run(&[&f, "--json"], "");
    for l in out(&o).lines() {
        assert!(wb_base::parse(l).is_ok(), "a stdout line that is not JSON: {l}");
    }
    assert!(err(&o).contains("M011"), "the warning is still said: {}", err(&o));
}

/// `wb run <args>` from `dir` as the working folder, with `script` on a piped stdin.
fn run_in(dir: &Path, args: &[&str], script: &str) -> Output {
    let mut child = Command::new(WB)
        .arg("run")
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn wb");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(script.as_bytes())
        .expect("write script");
    child.wait_with_output().expect("wait")
}

fn scratch_dir(name: &str) -> std::path::PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    dir
}

/// `--out` gathers the files a command makes (`shot`, `record`) into its folder, made if it is not there,
/// and the block names them where they landed (finding, stage 2 dogfood: `shot` wrote beside the working folder).
#[test]
fn with_out_a_shot_and_a_record_land_inside_the_out_folder() {
    let dir = scratch_dir("wb-run-out");
    let f = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/run/image.bench")
        .to_string_lossy()
        .into_owned();
    let o = run_in(
        &dir,
        &[&f, "--out", "out"],
        "wait for=0.2\nshot file=shot.png\nrecord file=rec.json\n",
    );
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    let text = out(&o);
    assert!(
        text.contains("wrote out/shot-picture.html"),
        "the shot is named where it landed: {text}"
    );
    assert!(
        dir.join("out/shot-picture.html").is_file(),
        "the view's markup is in out"
    );
    assert!(
        dir.join("out/shot-picture-image1.png").is_file(),
        "the image node is in out"
    );
    assert!(dir.join("out/rec.json").is_file(), "the record is in out");
    assert!(
        !dir.join("shot-picture.html").exists() && !dir.join("rec.json").exists(),
        "nothing is left beside the folder: {text}"
    );
}

/// A file name that holds a folder goes under `--out`, its folders made.
#[test]
fn with_out_a_shot_file_name_with_a_folder_goes_under_it() {
    let dir = scratch_dir("wb-run-out-sub");
    let f = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/run/image.bench")
        .to_string_lossy()
        .into_owned();
    let o = run_in(&dir, &[&f, "--out", "out"], "wait for=0.2\nshot file=sub/shot.png\n");
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    assert!(dir.join("out/sub/shot-picture.html").is_file(), "{}", out(&o));
}

/// Without `--out` the file a command makes is written at the path as named, beside the working folder.
#[test]
fn without_out_a_shot_lands_beside_the_working_folder() {
    let dir = scratch_dir("wb-run-no-out");
    let f = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/run/image.bench")
        .to_string_lossy()
        .into_owned();
    let o = run_in(&dir, &[&f], "wait for=0.2\nshot file=shot.png\n");
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    assert!(out(&o).contains("wrote shot-picture.html"), "{}", out(&o));
    assert!(dir.join("shot-picture.html").is_file());
}

#[test]
fn a_file_a_command_made_that_cannot_be_written_is_a_failed_block_and_exit_4() {
    let f = counter();
    let o = run(&[&f], "record file=/no-such-folder-for-wb-run/x.json\n");
    assert_eq!(code(&o), 4, "{}{}", out(&o), err(&o));
    let text = out(&o);
    assert!(!text.contains("wrote /no-such-folder"), "it did not write: {text}");
    assert!(text.ends_with("0 ok, 1 failed, 0 cascaded\n"), "{text}");
}
