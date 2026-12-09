//! `wb check` on a workbench whose package has views: the render check's remaining codes, each on a view of
//! `tests/fixtures/check/fm.bench` (an FM voice, no game and no shader) that breaks it, listed under the view's own
//! package file; and the clean views left unlisted.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use wb_package::hash_bytes;

const WB: &str = env!("CARGO_BIN_EXE_wb");

fn wb(dir: &Path, args: &[&str]) -> Output {
    Command::new(WB).current_dir(dir).args(args).output().expect("run wb")
}
fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}
fn code(o: &Output) -> i32 {
    o.status.code().expect("exit code")
}

fn here(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(rel)
}

/// `voice.bench` beside `packages/fm/` (the package's text with `edit` applied, and its manifest hashed).
fn setup(test: &str, edit: impl Fn(&str) -> String) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("wb-render-check")
        .join(test);
    let _ = std::fs::remove_dir_all(&dir);
    let pkg = dir.join("packages/fm");
    std::fs::create_dir_all(&pkg).expect("mkdir");
    std::fs::copy(here("tests/fixtures/check/voice.bench"), dir.join("voice.bench")).expect("copy");
    let text = edit(&std::fs::read_to_string(here("tests/fixtures/check/fm.bench")).expect("read"));
    std::fs::write(pkg.join("fm.bench"), &text).expect("write");
    let manifest = format!(
        "{{\"name\": \"fm\", \"version\": \"1.0.0\", \"modules\": [\"fm.bench\"], \"files\": {{\"fm.bench\": \"{}\"}}}}",
        hash_bytes(text.as_bytes())
    );
    std::fs::write(pkg.join("wb-package.json"), manifest).expect("write");
    dir
}

/// The rows of a view's findings: the line with its code.
fn rows<'a>(text: &'a str, code: &str) -> Vec<&'a str> {
    text.lines().filter(|l| l.contains(&format!(" {code} "))).collect()
}

#[test]
fn each_remaining_code_is_listed_under_the_views_package_file() {
    let dir = setup("codes", str::to_string);
    let o = wb(&dir, &["check", "voice.bench"]);
    let text = out(&o);
    assert_eq!(code(&o), 1, "{text}");
    for (c, view) in [
        ("W001", "heard"),
        ("W007", "stray"),
        ("G008", "twins"),
        ("W012", "lost"),
        ("W009", "wide"),
        ("W009", "reach"),
        ("W009", "hot"),
        ("G005", "loose"),
    ] {
        let found = rows(&text, c);
        assert!(!found.is_empty(), "{c} is not listed:\n{text}");
        assert!(
            found
                .iter()
                .any(|l| l.contains(&format!("view `{view}` of part `voice`"))),
            "{c} names no view `{view}`:\n{text}"
        );
        assert!(
            found.iter().all(|l| l.contains("fm.bench:")),
            "{c} is not under the package's file:\n{text}"
        );
    }
    assert!(!text.contains("view `dial`"), "the dial is clean:\n{text}");
    assert!(
        !text.contains("view `snug`"),
        "inputs inside their targets are clean:\n{text}"
    );
    assert!(!text.contains("view `panel`"), "the panel is clean:\n{text}");
}

#[test]
fn an_input_outside_its_targets_range_says_whose_range_it_is() {
    let dir = setup("bound", str::to_string);
    let text = out(&wb(&dir, &["check", "voice.bench"]));
    let on = |view: &str| -> String {
        rows(&text, "W009")
            .into_iter()
            .find(|l| l.contains(&format!("view `{view}` of part `voice`")))
            .unwrap_or_else(|| panic!("no W009 on `{view}`:\n{text}"))
            .to_string()
    };
    let reach = on("reach");
    assert!(
        reach.contains("voice.level[0]") && reach.contains("0...10"),
        "the type's range: {reach}"
    );
    let hot = on("hot");
    assert!(
        hot.contains("voice.drive[0].value") && hot.contains("0...5"),
        "the param's in: {hot}"
    );
}

#[test]
fn timed_a_dial_of_a_thousand_values_is_checked_with_no_build_for_each() {
    // the fixture's dial has 1,000 steps; the whole check takes one build of the file and one run of each part
    let dir = setup("dial", str::to_string);
    let started = std::time::Instant::now();
    let o = wb(&dir, &["check", "voice.bench"]);
    assert!(out(&o).contains("W001"), "{}", out(&o));
    assert!(
        started.elapsed().as_secs() < 20,
        "a build for each value would not finish so soon"
    );
}

#[test]
fn a_package_whose_views_are_all_clean_checks_clean() {
    let dir = setup("clean", |t| {
        let a = t.find("  /// An attribute no div takes.").expect("stray");
        let b = t.find("  fn panel(").expect("panel");
        t[..a].to_string() + &t[b..]
    });
    let o = wb(&dir, &["check", "voice.bench"]);
    assert_eq!(code(&o), 0, "{}", out(&o));
    assert!(out(&o).contains("checked voice.bench: workbench synth"), "{}", out(&o));
    assert!(rows(&out(&o), "W001").is_empty());
}

#[test]
fn json_carries_the_findings_with_their_workbench() {
    let dir = setup("json", str::to_string);
    let o = wb(&dir, &["check", "voice.bench", "--json"]);
    let text = out(&o);
    assert!(
        text.contains("\"code\":\"W007\"") && text.contains("\"workbench\":\"synth\""),
        "{text}"
    );
}
