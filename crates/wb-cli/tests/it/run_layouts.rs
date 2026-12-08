//! `wb run --layouts` on a file whose panel overflows a phone: a note, or a warning where the author wrote `.fit`, and
//! the exit is 0 either way (Ben, 2026-12-08).

use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

const WB: &str = env!("CARGO_BIN_EXE_wb");
const LENS_LIVE: &str = include_str!("../../../../examples/lens-bench-live/lens.bench");

/// The prescription panel as a row of two long labels, the row's extra props as written.
fn panel_file(name: &str, row_props: &str) -> String {
    let text = LENS_LIVE
        .replace(
            "col(.(gap: 2.0), [\n        field(",
            &format!("row(.(gap: 16.0{row_props}), [\n        field("),
        )
        .replace(
            "field(\"focal length\", label(if st.efl == 0 { \"none\" } else { \"{st.efl:.2}\" }, .())),",
            "label(\"focal length of the whole system\", .()),",
        )
        .replace(
            "field(\"back focus\", label(\"{st.bfl:.2}\", .())),",
            "label(\"back focus behind the last glass\", .()),",
        );
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("wb-run-layouts-tests");
    std::fs::create_dir_all(&dir).expect("mkdir");
    let p = dir.join(name);
    std::fs::write(&p, text).expect("write");
    p.to_string_lossy().into_owned()
}

fn run(args: &[&str]) -> Output {
    let mut child = Command::new(WB)
        .arg("run")
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn wb");
    child.stdin.take().expect("stdin").write_all(b"").expect("write");
    child.wait_with_output().expect("wait")
}

fn text(o: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    )
}

#[test]
fn a_panel_overflowing_at_390_px_prints_a_note_and_exits_0() {
    let f = panel_file("overflow.bench", "");
    let o = run(&[&f, "--layouts", "--size", "390x844"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o));
    let t = text(&o);
    assert!(t.contains("window 390x844"), "{t}");
    assert!(t.contains("  note 390x844 prescription"), "{t}");
    assert!(!t.contains("  warn "), "nothing was declared: {t}");
}

#[test]
fn the_same_panel_with_a_fit_box_prints_a_warning_and_still_exits_0() {
    let f = panel_file("fit.bench", ", width: .fit");
    let o = run(&[&f, "--layouts", "--size", "390x844"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o));
    let t = text(&o);
    assert!(t.contains("  warn 390x844 prescription"), "{t}");
    assert!(t.contains("width .fit"), "{t}");
}

#[test]
fn layouts_without_a_size_lays_out_the_three_defaults() {
    let f = panel_file("defaults.bench", "");
    let o = run(&[&f, "--layouts"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o));
    let t = text(&o);
    for size in ["390x844", "720x900", "1440x900"] {
        assert!(t.contains(&format!("window {size}")), "{size}: {t}");
    }
}
