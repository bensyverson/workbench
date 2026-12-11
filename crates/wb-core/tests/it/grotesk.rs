//! Grotesk in Bench (examples/grotesk/), opened by the page's own core. Each test names the item of
//! `examples/gallery/grotesk/COMPLETE.md` it holds. They read what a person gets: the `.glyphs` file and what the page
//! draws. The items that need a person's eyes (whether each letter is its letter) are held by screenshots.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use bench_check::MemorySources;
use wb_core::actions::{Gives, Step};
use wb_core::live::Live;
use wb_core::package_tests::PackageTests;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/grotesk")
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The `.bench` files at the package's root: its modules.
fn modules() -> Vec<(String, String)> {
    let dir = root().join("packages/grotesk");
    let mut files = Vec::new();
    for e in std::fs::read_dir(&dir).expect("the package folder") {
        let path = e.expect("an entry").path();
        if path.extension().is_some_and(|x| x == "bench") {
            let name = path.file_name().expect("a name").to_string_lossy().into_owned();
            files.push((name, read(&path)));
        }
    }
    files
}

fn entry() -> String {
    read(&root().join("grotesk.bench"))
}

fn open(text: &str) -> Live {
    let files = modules();
    let list: Vec<(&str, &str)> = files.iter().map(|(n, t)| (n.as_str(), t.as_str())).collect();
    let sources = MemorySources::new().with_package_files("grotesk", &list);
    Live::open_in("grotesk.bench", text, sources)
        .unwrap_or_else(|e| panic!("the Program does not open: {e}"))
        .expect("a Program with views")
}

/// The entry with one step rewritten; the step must be there.
fn with(text: &str, old: &str, new: &str) -> String {
    assert!(text.contains(old), "the Program writes {old}");
    text.replacen(old, new, 1)
}

/// The `.glyphs` file the export action gives.
fn export(text: &str) -> String {
    let (step, _) = open(text).action_slice("glyphs", None).expect("the action runs");
    let Step::Finished(Gives::Text { name, text, .. }) = step else {
        panic!("a text file: {step:?}")
    };
    assert_eq!(name, "regular.glyphs");
    text
}

/// Each glyph's block of a `.glyphs` file, by name.
fn glyphs(file: &str) -> BTreeMap<String, String> {
    let body = file.split("glyphs = (\n").nth(1).expect("a glyph list");
    let body = body.split("kerning = {").next().expect("before the kerning");
    body.split("glyphname = ")
        .skip(1)
        .map(|block| {
            let (name, rest) = block.split_once(";\n").expect("a name line");
            (name.trim_matches('"').to_owned(), rest.to_owned())
        })
        .collect()
}

fn changed(a: &BTreeMap<String, String>, b: &BTreeMap<String, String>) -> Vec<String> {
    assert_eq!(a.len(), b.len());
    a.iter()
        .filter(|(name, block)| b.get(*name) != Some(*block))
        .map(|(name, _)| name.clone())
        .collect()
}

fn width_of(block: &str) -> f64 {
    let after = block.split("width = ").nth(1).expect("a width");
    after.split(';').next().and_then(|n| n.parse().ok()).expect("a number")
}

#[test]
fn it_opens_with_no_findings() {
    let live = open(&entry());
    assert!(live.findings().is_empty(), "{:?}", live.findings());
    assert!(live.stopped().is_none(), "{:?}", live.stopped());
}

#[test]
fn the_face_has_every_letter_digit_and_mark_and_exports_them() {
    // COMPLETE 1 to 4 and 23
    let file = export(&entry());
    let all = glyphs(&file);
    for c in ('a'..='z').chain('A'..='Z') {
        assert!(all.contains_key(&c.to_string()), "{c}");
    }
    for name in [
        "zero",
        "one",
        "two",
        "three",
        "four",
        "five",
        "six",
        "seven",
        "eight",
        "nine",
        "space",
        "period",
        "comma",
        "hyphen",
        "colon",
        "exclam",
        "quotesingle",
        ".notdef",
        "pipe",
        "underscore",
    ] {
        assert!(all.contains_key(name), "{name}");
    }
    assert_eq!(all.len(), 72, "70 glyphs of the face and the Program's two");
    assert!(file.contains("unicode = 0041;"));
    assert!(file.contains("unitsPerEm = 1000;"));
}

#[test]
fn a_height_is_one_number_every_glyph_reads() {
    // COMPLETE 6
    let before = glyphs(&export(&entry()));
    let after = glyphs(&export(&with(&entry(), ".xHeight(500.0)", ".xHeight(560.0)")));
    let moved = changed(&before, &after);
    for name in ["a", "e", "n", "o", "r", "s", "u"] {
        assert!(
            moved.iter().any(|m| m == name),
            "{name} follows the x-height: {moved:?}"
        );
    }
    for name in ["H", "I", "zero"] {
        assert!(!moved.iter().any(|m| m == name), "{name} does not read it");
    }
}

#[test]
fn width_narrows_the_letters_without_thickening_a_stem() {
    // COMPLETE 7 and 10
    let before = glyphs(&export(&entry()));
    let after = glyphs(&export(&with(&entry(), ".width(1.0)", ".width(1.3)")));
    assert_eq!(width_of(&before["l"]), width_of(&after["l"]), "a stem alone");
    assert!(width_of(&after["n"]) > width_of(&before["n"]) + 50.0);
    let heavy = glyphs(&export(&with(&entry(), ".stem(84.0)", ".stem(120.0)")));
    assert_eq!(width_of(&heavy["l"]) - width_of(&before["l"]), 36.0);
}

#[test]
fn the_storeys_change_a_and_g_and_nothing_else() {
    // COMPLETE 5
    let before = glyphs(&export(&entry()));
    let a = glyphs(&export(&with(&entry(), ".aStorey(.double)", ".aStorey(.single)")));
    assert_eq!(changed(&before, &a), ["a"]);
    let g = glyphs(&export(&with(&entry(), ".gStorey(.single)", ".gStorey(.double)")));
    assert_eq!(changed(&before, &g), ["g"]);
}

#[test]
fn kerning_is_at_least_twenty_pairs_and_goes_into_the_file() {
    // COMPLETE 15 and 23
    assert!(entry().matches(".kern(pair:").count() >= 20);
    let file = export(&entry());
    let kerning = file.split("kerning = {").nth(1).expect("a kerning block");
    assert!(kerning.contains("\nA = {\nV = -70;"), "{kerning}");
}

#[test]
fn a_character_the_face_lacks_is_said_on_the_page() {
    // COMPLETE 22
    let mut live = open(&with(&entry(), "\"Hamburgefonstiv\"", "\"AV?é\""));
    let drawn = format!("{:?}", live.show(0));
    assert!(drawn.contains("Not in this face, drawn as red boxes: ? é"), "{drawn}");
    assert!(live.stopped().is_none());
    let mut clean = open(&entry());
    assert!(!format!("{:?}", clean.show(0)).contains("Not in this face"));
}

#[test]
fn the_extremes_still_draw() {
    // COMPLETE 25
    let mut text = entry();
    for (old, new) in [
        (".stem(84.0)", ".stem(200.0)"),
        (".contrast(0.12)", ".contrast(0.7)"),
        (".width(1.0)", ".width(0.6)"),
        (".slant(0.0)", ".slant(20.0)"),
        (".serif(0.0)", ".serif(1.0)"),
        ("\"Hamburgefonstiv\"", "\"\""),
    ] {
        text = with(&text, old, new);
    }
    let file = export(&text);
    assert_eq!(glyphs(&file).len(), 72);
    assert!(
        !file.contains("nan") && !file.contains("inf "),
        "every coordinate is a number"
    );
    assert!(open(&text).stopped().is_none());
}

#[test]
fn every_preset_checks_and_every_mistake_is_refused_with_its_code() {
    // COMPLETE 21 and 24
    let dir = root().join("packages/grotesk");
    let mut files = vec![("wb-package.json".to_owned(), read(&dir.join("wb-package.json")))];
    files.extend(modules());
    for folder in ["examples", "refusals"] {
        for e in std::fs::read_dir(dir.join(folder)).expect("a folder") {
            let path = e.expect("an entry").path();
            let name = path.file_name().expect("a name").to_string_lossy().into_owned();
            files.push((format!("{folder}/{name}"), read(&path)));
        }
    }
    let mut tests = PackageTests::plan("grotesk", &files).expect("examples and refusals");
    let mut steps = 0;
    while tests.pending() {
        tests.step();
        steps += 1;
        assert!(steps < 100, "a case per step ends");
    }
    assert_eq!(tests.presets().len(), 10);
    assert!(tests.failures().is_empty(), "{:?}", tests.failures());
}
