//! `layouts` (leaf MkqxVX): the page laid out at several window sizes by the kit's own solver and chrome metrics, with no
//! browser. A layout finding is information; a warning only where the author wrote `.fit` or `.px(n)`; never a failure.

use std::path::{Path, PathBuf};
use wb_core::headless::{Page, Row, Status, batch_text};
use wb_core::texts::{Doc, Open, PackageDoc};

const LENS_LIVE: &str = include_str!("../../../../examples/lens-bench-live/lens.bench");

fn program(text: &str) -> Open {
    Open {
        book: Vec::new(),
        program: Some(("lens.bench".into(), text.into())),
        packages: Vec::new(),
    }
}

/// The prescription panel as a row of two long labels: it overflows a phone and fits a desktop.
fn row_text(width: &str) -> String {
    LENS_LIVE
        .replace(
            "col(.(gap: 2.0), [\n        field(",
            &format!("row(.(gap: 16.0{width}), [\n        field("),
        )
        .replace(
            "field(\"focal length\", label(if st.efl == 0 { \"none\" } else { \"{st.efl:.2}\" }, .())),",
            "label(\"focal length of the whole system\", .()),",
        )
        .replace(
            "field(\"back focus\", label(\"{st.bfl:.2}\", .())),",
            "label(\"back focus behind the last glass\", .()),",
        )
}

fn rows(text: &str, line: &str) -> Vec<Row> {
    let mut page = Page::open(program(text));
    let b = page.run_script(&format!("{line}\n"));
    assert!(!b.failed(), "{}", batch_text(&b));
    assert!(
        !matches!(b.blocks[0].status, Status::Error { .. }),
        "{}",
        batch_text(&b)
    );
    b.blocks[0].rows.clone()
}

fn texts(rows: &[Row], pick: fn(&Row) -> Option<&String>) -> Vec<String> {
    rows.iter().filter_map(pick).cloned().collect()
}
fn layout(r: &Row) -> Option<&String> {
    match r {
        Row::Layout(l) => Some(l),
        _ => None,
    }
}
fn note(r: &Row) -> Option<&String> {
    match r {
        Row::Note(l) => Some(l),
        _ => None,
    }
}
fn warn(r: &Row) -> Option<&String> {
    match r {
        Row::Warn(l) => Some(l),
        _ => None,
    }
}

fn examples() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples")
}

/// A workbench file and each package beside it, as a bundled page carries them.
fn lens_bench() -> Open {
    let root = examples().join("lens-bench");
    let text = std::fs::read_to_string(root.join("lens-bench.bench")).expect("the entry");
    let mut packages = Vec::new();
    let mut dirs: Vec<_> = std::fs::read_dir(root.join("packages"))
        .expect("packages")
        .map(|e| e.expect("entry").path())
        .collect();
    dirs.sort();
    for p in dirs {
        let mut files: Vec<_> = std::fs::read_dir(&p)
            .expect("a package")
            .map(|e| e.expect("entry").path())
            .filter(|f| f.is_file())
            .collect();
        files.sort();
        packages.push(PackageDoc {
            label: p.file_name().unwrap().to_string_lossy().into_owned(),
            files: files
                .iter()
                .map(|f| Doc {
                    path: f.file_name().unwrap().to_string_lossy().into_owned(),
                    bytes: std::fs::read(f).expect("a file"),
                })
                .collect(),
        });
    }
    Open {
        book: Vec::new(),
        program: Some(("lens-bench.bench".into(), text)),
        packages,
    }
}

#[test]
fn lens_bench_is_laid_out_at_the_three_default_sizes_with_the_dock_and_each_panes_size() {
    let mut page = Page::open(lens_bench());
    let b = page.run_script("layouts\n");
    assert!(!b.failed(), "{}", batch_text(&b));
    let rows = &b.blocks[0].rows;
    let lines = texts(rows, layout);
    let all = lines.join("\n");
    for size in ["390x844", "720x900", "1440x900"] {
        assert!(all.contains(&format!("window {size}")), "{size}: {all}");
    }
    assert!(all.contains("monospace upper bound"), "the header says so: {all}");
    // a phone and a 720 px pane are one column; a desktop has splits
    let at = |size: &str| -> Vec<&String> {
        let from = lines
            .iter()
            .position(|l| l.contains(&format!("window {size}")))
            .unwrap();
        let rest = &lines[from + 1..];
        let to = rest.iter().position(|l| l.contains("window ")).unwrap_or(rest.len());
        lines[from..=from + to].iter().collect()
    };
    assert!(at("390x844")[0].contains("one column"), "{:?}", at("390x844"));
    assert!(at("720x900")[0].contains("one column"), "{:?}", at("720x900"));
    assert!(at("1440x900")[0].contains("splits"), "{:?}", at("1440x900"));
    // each pane's pixel size: the editor is 60vh of the phone, and a desktop pane is a width by a height
    let phone = at("390x844").iter().map(|s| s.as_str()).collect::<Vec<_>>().join("\n");
    assert!(phone.contains("editor") && phone.contains("390x506"), "{phone}");
    let desk = at("1440x900").iter().map(|s| s.as_str()).collect::<Vec<_>>().join("\n");
    assert!(desk.contains("editor") && desk.contains("diagnostics"), "{desk}");
}

#[test]
fn a_size_argument_lays_the_page_out_at_that_size_alone() {
    let r = rows(&row_text(""), "layouts size=600x700");
    let all = texts(&r, layout).join("\n");
    assert!(all.contains("window 600x700"), "{all}");
    assert!(!all.contains("window 390x844"), "{all}");
}

#[test]
fn a_panel_that_overflows_a_phone_is_a_note_with_the_tried_fix_and_nothing_fails() {
    let r = rows(&row_text(""), "layouts");
    let notes = texts(&r, note).join("\n");
    assert!(notes.contains("prescription"), "names the panel: {notes}");
    assert!(notes.contains("overflow"), "{notes}");
    assert!(notes.contains("fix:"), "{notes}");
    assert!(
        texts(&r, warn).is_empty(),
        "nothing was declared: {:?}",
        texts(&r, warn)
    );
    // at 3000 px the same panel fits: its notes belong to the narrow sizes
    let desktop = rows(&row_text(""), "layouts size=3000x900");
    assert!(
        !texts(&desktop, note).join("\n").contains("overflow"),
        "{:?}",
        texts(&desktop, note)
    );
}

#[test]
fn the_same_panel_sized_fit_is_a_warning_and_still_no_failure() {
    let r = rows(&row_text(", width: .fit"), "layouts");
    let warns = texts(&r, warn).join("\n");
    assert!(warns.contains("prescription"), "{warns}");
    assert!(warns.contains("width .fit"), "names what the author wrote: {warns}");
}

#[test]
fn views_written_as_html_flow_are_listed_as_unmeasured_and_framed_ones_are_checked() {
    let r = rows(LENS_LIVE, "layouts size=390x844");
    let all = texts(&r, layout).join("\n");
    assert!(
        all.contains("unmeasured") || all.contains("framed"),
        "every view pane says what became of it: {all}"
    );
}

#[test]
fn a_bad_size_is_refused() {
    let mut page = Page::open(program(LENS_LIVE));
    let b = page.run_script("layouts size=wide\n");
    assert!(
        matches!(&b.blocks[0].status, Status::Error { code, tip, .. } if code == "WB022" && tip.contains("390x844")),
        "{}",
        batch_text(&b)
    );
    assert!(
        b.blocks[0].rows.is_empty(),
        "nothing is measured for a size that is not one"
    );
}
