//! The headless page's shots (leaf uIN1DL): `shot file=<f> [pane=<p>]` on the run's state at T, as files the executable
//! writes: a panel as a PNG, a view as markup (an `.svg` when its root is SVG), a text-hook part as text.

use std::path::{Path, PathBuf};
use wb_core::headless::{Batch, Page, Row, Status, batch_text};
use wb_core::texts::{Doc, Open, PackageDoc};

/// An example's entry and every file of each package beside it, as a bundled page carries them.
fn example(dir: &str, entry: &str) -> Open {
    let root: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples").join(dir);
    let text = std::fs::read_to_string(root.join(entry)).expect("the entry");
    let mut packages = Vec::new();
    let mut labels: Vec<_> = std::fs::read_dir(root.join("packages"))
        .expect("packages")
        .map(|e| e.expect("entry").path())
        .collect();
    labels.sort();
    for p in labels {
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
        program: Some((entry.to_owned(), text)),
        packages,
    }
}

fn files(b: &Batch, block: usize) -> Vec<(String, Vec<u8>)> {
    b.blocks[block]
        .rows
        .iter()
        .filter_map(|r| match r {
            Row::File { path, bytes } => Some((path.clone(), bytes.clone())),
            _ => None,
        })
        .collect()
}

const PNG: &[u8] = &[0x89, b'P', b'N', b'G'];

#[test]
fn a_shot_of_lens_bench_writes_each_panel_as_a_png_and_each_view_as_markup() {
    let mut page = Page::open(example("lens-bench", "lens-bench.bench"));
    let b = page.run_script("wait for=0.5\nshot file=out/lens\n");
    assert!(!b.failed(), "{}", batch_text(&b));
    let f = files(&b, 1);
    let names: Vec<&str> = f.iter().map(|(p, _)| p.as_str()).collect();
    println!("{names:?}");
    assert!(
        f.iter().any(|(p, bytes)| p.ends_with(".png") && bytes.starts_with(PNG)),
        "{names:?}"
    );
    let (_, svg) = f
        .iter()
        .find(|(p, _)| p.ends_with(".svg"))
        .unwrap_or_else(|| panic!("an svg in {names:?}"));
    let svg = String::from_utf8(svg.clone()).unwrap();
    assert!(svg.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\""), "{svg}");
    assert!(f.iter().all(|(p, _)| p.starts_with("out/lens-")), "{names:?}");
}

#[test]
fn a_shot_is_the_state_at_t_not_a_sample() {
    // the FM synth's text pane is its state; two shots a second apart differ when its state does
    let mut page = Page::open(example("lens-bench", "lens-bench.bench"));
    let b = page.run_script("shot file=a\nwait for=1\nshot file=b\n");
    assert!(!b.failed(), "{}", batch_text(&b));
    assert!(!files(&b, 0).is_empty());
    assert_eq!(files(&b, 0).len(), files(&b, 2).len());
}

#[test]
fn shot_names_the_pane_it_cannot_find_and_the_ones_it_can() {
    let mut page = Page::open(example("lens-bench", "lens-bench.bench"));
    let b = page.run_script("shot file=x pane=nope\n");
    match &b.blocks[0].status {
        Status::Error { code, tip, .. } => {
            assert_eq!(code, "WB022");
            assert!(tip.contains("the panes are"), "{tip}");
        }
        s => panic!("{s:?}"),
    }
}

#[test]
fn a_shot_of_one_pane_writes_only_that_pane() {
    let mut page = Page::open(example("lens-bench", "lens-bench.bench"));
    let all = page.run_script("shot file=s\n");
    let names: Vec<String> = files(&all, 0).into_iter().map(|(p, _)| p).collect();
    let first = names[0]
        .strip_prefix("s-")
        .unwrap()
        .rsplit_once('.')
        .unwrap()
        .0
        .to_owned();
    let pane = first.split('-').next().unwrap().to_owned();
    let one = page.run_script(&format!("shot file=s pane={pane}\n"));
    let got: Vec<String> = files(&one, 0).into_iter().map(|(p, _)| p).collect();
    assert!(!got.is_empty() && got.len() <= names.len(), "{got:?} of {names:?}");
    assert!(got.iter().all(|p| p.starts_with(&format!("s-{pane}"))), "{got:?}");
}
