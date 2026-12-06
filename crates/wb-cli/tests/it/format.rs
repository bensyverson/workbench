//! `wb bench format` on real files: the in-place write, `--check` and its exit codes, the refusals.

use std::path::Path;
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

fn scratch(name: &str, text: &str) -> String {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("wb-format-tests");
    std::fs::create_dir_all(&dir).expect("mkdir");
    let p = dir.join(name);
    std::fs::write(&p, text).expect("write");
    p.to_string_lossy().into_owned()
}

const MESSY: &str = "bench 1\nfn f(a:int)->int{return a+1} // add\n";
const NEAT: &str = "bench 1\n\nfn f(a: int) -> int {\n  return a + 1\n} // add\n";

#[test]
fn format_rewrites_the_file_in_place_and_says_so() {
    let f = scratch("inplace.bench", MESSY);
    let o = wb(&["bench", "format", &f]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    assert_eq!(std::fs::read_to_string(&f).unwrap(), NEAT);
    assert!(out(&o).starts_with("formatted "), "{}", out(&o));
}

#[test]
fn format_leaves_a_formatted_file_byte_for_byte_and_says_so() {
    let f = scratch("neat.bench", NEAT);
    let o = wb(&["bench", "format", &f]);
    assert_eq!(code(&o), 0);
    assert_eq!(std::fs::read_to_string(&f).unwrap(), NEAT);
    assert!(out(&o).starts_with("unchanged "), "{}", out(&o));
}

#[test]
fn check_exits_1_for_a_file_that_would_change_and_prints_nothing_and_writes_nothing() {
    let f = scratch("check-messy.bench", MESSY);
    let o = wb(&["bench", "format", "--check", &f]);
    assert_eq!(code(&o), 1);
    assert_eq!((out(&o), err(&o)), (String::new(), String::new()));
    assert_eq!(std::fs::read_to_string(&f).unwrap(), MESSY);
}

#[test]
fn check_exits_0_for_a_formatted_file_and_prints_nothing() {
    let f = scratch("check-neat.bench", NEAT);
    let o = wb(&["bench", "format", &f, "--check"]);
    assert_eq!(code(&o), 0);
    assert_eq!((out(&o), err(&o)), (String::new(), String::new()));
}

#[test]
fn a_file_that_does_not_parse_is_refused_with_its_diagnostics_and_left_untouched() {
    let broken = "bench 1\nfn f( {\n";
    for flags in [&["bench", "format"][..], &["bench", "format", "--check"][..]] {
        let f = scratch("broken.bench", broken);
        let mut args = flags.to_vec();
        args.push(&f);
        let o = wb(&args);
        assert_eq!(
            code(&o),
            4,
            "{args:?}: a file that does not parse is a target failure, not a would-change"
        );
        assert!(out(&o).contains("broken.bench:2:"), "{}", out(&o));
        assert!(err(&o).contains("not formatted"), "{}", err(&o));
        assert_eq!(std::fs::read_to_string(&f).unwrap(), broken);
    }
}

#[test]
fn a_missing_file_is_exit_4_and_the_usage_errors_are_exit_2() {
    assert_eq!(code(&wb(&["bench", "format", "no/such/file.bench"])), 4);
    assert_eq!(code(&wb(&["bench", "format"])), 2);
    assert_eq!(code(&wb(&["bench", "format", "--nope", "x.bench"])), 2);
    assert_eq!(code(&wb(&["bench", "format", "a.bench", "b.bench"])), 2);
}

#[test]
fn help_needs_no_file_and_the_primers_list_the_verb() {
    let o = wb(&["bench", "format", "--help"]);
    assert_eq!(code(&o), 0);
    assert!(out(&o).contains("--check"), "{}", out(&o));
    assert!(out(&wb(&["bench"])).contains("wb bench format"));
}

#[test]
fn format_is_idempotent_on_a_trial_leg_and_keeps_the_program_checking() {
    let src = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../scripts/bench-lang-trial/legs/round7/optics-sonnet/optics.bench"),
    )
    .expect("read a trial leg");
    let f = scratch("optics.bench", &src);
    assert_eq!(code(&wb(&["bench", "format", &f])), 0);
    let once = std::fs::read_to_string(&f).unwrap();
    assert_eq!(code(&wb(&["bench", "format", "--check", &f])), 0, "not idempotent");
    assert_eq!(
        code(&wb(&["bench", "check", &f])),
        0,
        "{}",
        out(&wb(&["bench", "check", &f]))
    );
    assert!(once.contains("// REWRITE:"), "comments kept");
}

#[test]
fn crlf_becomes_lf_and_the_help_and_check_agree_it_is_a_change() {
    let f = scratch("crlf.bench", &NEAT.replace('\n', "\r\n"));
    assert_eq!(
        code(&wb(&["bench", "format", "--check", &f])),
        1,
        "CRLF text would change"
    );
    assert_eq!(code(&wb(&["bench", "format", &f])), 0);
    assert_eq!(std::fs::read_to_string(&f).unwrap(), NEAT);
    assert!(out(&wb(&["bench", "format", "--help"])).contains("CRLF"));
}

#[cfg(unix)]
#[test]
fn a_write_replaces_the_file_whole_through_a_rename_and_leaves_no_temp_file() {
    use std::os::unix::fs::MetadataExt;
    let f = scratch("atomic.bench", MESSY);
    let before = std::fs::metadata(&f).unwrap().ino();
    assert_eq!(code(&wb(&["bench", "format", &f])), 0);
    assert_ne!(
        std::fs::metadata(&f).unwrap().ino(),
        before,
        "written in place, not renamed over"
    );
    let dir = Path::new(&f).parent().unwrap();
    let strays: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .filter_map(|e| e.ok().map(|e| e.file_name().to_string_lossy().into_owned()))
        .filter(|n| n.contains("atomic.bench") && n != "atomic.bench")
        .collect();
    assert!(strays.is_empty(), "{strays:?}");
}
