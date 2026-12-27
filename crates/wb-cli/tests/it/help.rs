//! `wb help`: the guide's pages and the code catalog, served by the binary with no file and no network.

use std::path::Path;
use std::process::{Command, Output};

const WB: &str = env!("CARGO_BIN_EXE_wb");

fn wb(args: &[&str]) -> Output {
    // from an empty folder: help has no preconditions
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("wb-help-empty");
    std::fs::create_dir_all(&dir).expect("mkdir");
    Command::new(WB).current_dir(dir).args(args).output().expect("run wb")
}

fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

#[test]
fn a_topic_prints_the_guide_page_it_was_built_from() {
    let o = wb(&["help", "start"]);
    assert_eq!(o.status.code(), Some(0));
    let page =
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../guide/start.md")).expect("page");
    assert_eq!(out(&o), page);
}

#[test]
fn the_primer_and_the_topics_point_at_help() {
    let primer = out(&wb(&[]));
    assert!(primer.contains("wb help"), "{primer}");
    assert_eq!(out(&wb(&["help"])), primer);
    let topics = out(&wb(&["help", "topics"]));
    for t in ["start", "shell", "traps", "recipes", "views-and-controls"] {
        assert!(topics.contains(t), "{topics}");
    }
}

#[test]
fn limits_says_what_is_out_and_what_to_offer_instead() {
    let o = wb(&["help", "limits"]);
    assert_eq!(o.status.code(), Some(0));
    let text = out(&o);
    assert!(
        text.contains("no server") && text.contains("about"),
        "what is out, and the workbench about the domain: {text}"
    );
    // a page calls a service itself, so the network is not what it lacks
    assert!(
        !text.contains("no network") && text.contains("outside.md"),
        "calling out is in, and its page is named: {text}"
    );
    assert!(
        out(&wb(&["help", "start"])).contains("wb help limits"),
        "the first read points at it"
    );
}

#[test]
fn a_code_prints_its_meaning_cause_and_fix() {
    let o = wb(&["help", "A056"]);
    assert_eq!(o.status.code(), Some(0));
    let text = out(&o);
    assert!(text.starts_with("A056  error\n"), "{text}");
    assert!(
        text.contains("cause") && text.contains("fix") && text.contains("clamped"),
        "{text}"
    );
}

#[test]
fn a_recipe_and_a_trap_by_word() {
    let r = out(&wb(&["help", "recipes", "pick"]));
    assert!(r.starts_with("## pick, drag, mistake"), "{r}");
    let t = out(&wb(&["help", "traps", "clock"]));
    assert!(t.contains("A run that never steps"), "{t}");
}

#[test]
fn a_kit_package_prints_its_signatures_from_its_docs() {
    let o = wb(&["help", "package", "csv"]);
    assert_eq!(o.status.code(), Some(0));
    let text = out(&o);
    assert!(text.contains("kit package csv"), "{text}");
    assert!(
        text.contains("export fn parse(text: String) -> [[String]] fails"),
        "{text}"
    );
    let topics = out(&wb(&["help", "topics"]));
    assert!(topics.contains("package <name>"), "{topics}");
    let s = wb(&["help", "package", "tiles"]);
    assert_eq!(s.status.code(), Some(2));
    let e = String::from_utf8_lossy(&s.stderr).into_owned();
    assert!(e.contains("wb help package") && e.contains("csv"), "{e}");
}

#[test]
fn an_unknown_word_is_a_usage_error_that_names_the_way_on() {
    let o = wb(&["help", "recipez"]);
    assert_eq!(o.status.code(), Some(2));
    let e = String::from_utf8_lossy(&o.stderr).into_owned();
    assert!(
        e.contains("Did you mean `wb help recipes`?") && e.contains("wb help topics"),
        "{e}"
    );
    let c = wb(&["help", "Z999"]);
    assert_eq!(c.status.code(), Some(2));
}

#[test]
fn a_kit_package_named_alone_points_at_help_package() {
    let o = wb(&["help", "png"]);
    assert_eq!(o.status.code(), Some(2));
    let e = String::from_utf8_lossy(&o.stderr).into_owned();
    assert!(e.contains("`wb help package png`"), "{e}");
    // a topic that shares a package's name is still the topic
    assert_eq!(wb(&["help", "regex"]).status.code(), Some(0));
}

/// K3 (project/2026-12-11-stage-3-dogfood-findings.md): the verb help names the C cache where it
/// offers `--engine c`, and K4: `wb bench run --help` does not say wasm runs only in the page's core.
#[test]
fn the_help_of_each_c_engine_verb_names_the_cache_and_bench_run_does_not_misplace_wasm() {
    let verbs: &[&[&str]] = &[
        &["bench", "run", "--help"],
        &["bench", "play", "--help"],
        &["run", "--help"],
        &["play", "--help"],
    ];
    for verb in verbs {
        let o = wb(verb);
        assert_eq!(o.status.code(), Some(0), "{verb:?}");
        let text = out(&o);
        assert!(text.contains("WB_C_CACHE"), "{verb:?} never names the C cache");
    }
    let text = out(&wb(&["bench", "run", "--help"]));
    assert!(
        !text.contains("only where the host can instantiate"),
        "the native wb runs wasm itself: {text}"
    );
}

/// The example of `wb bench run --help` is pasted from the repo's root: the file it names exists
/// there, and the call answers.
#[test]
fn the_bench_run_example_names_a_file_of_the_repo_and_runs() {
    let help = out(&wb(&["bench", "run", "--help"]));
    let line = help
        .lines()
        .skip_while(|l| *l != "example")
        .nth(1)
        .expect("an example line")
        .trim();
    let mut words = line.split_whitespace();
    assert_eq!(
        (words.next(), words.next(), words.next()),
        (Some("wb"), Some("bench"), Some("run")),
        "{line}"
    );
    let file = words.next().expect("a file");
    let function = words.next().expect("a function");
    let args = line
        .split_once('\'')
        .map(|(_, rest)| rest.trim_end_matches('\''))
        .expect("quoted args");
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    assert!(
        root.join(file).is_file(),
        "the example's file is not in the repo: {file}"
    );
    let o = Command::new(WB)
        .current_dir(root)
        .args(["bench", "run", file, function, args, "--steps", "1000000"])
        .output()
        .expect("run wb");
    assert_eq!(o.status.code(), Some(0), "{}", String::from_utf8_lossy(&o.stderr));
}
