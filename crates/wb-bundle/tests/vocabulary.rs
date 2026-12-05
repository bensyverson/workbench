//! The thin layer holds no workbench vocabulary: every branch in `web/` is about the browser,
//! never about what a workbench is for (the migration plan, "The thin layer"). A review greps
//! for these words; so does this test.

use std::path::Path;

/// Words that name a workbench, a founding example or a domain. Lowercase; matched on word
/// boundaries of the whole file, case-insensitively.
const BANNED: &[&str] = &[
    "workbench",
    "optics",
    "optic",
    "lens",
    "lenses",
    "ray",
    "rays",
    "glass",
    "spot",
    "aperture",
    "focal",
    "dmg",
    "gameboy",
    "sprite",
    "cartridge",
    "shader",
    "fields",
    "particle",
    "particles",
    "tracer",
    "sensor",
    "camera",
    "spectrum",
    "game",
    "hud",
    "joypad",
    "palette",
];

fn walk(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    for e in std::fs::read_dir(dir).expect("read web/") {
        let p = e.expect("entry").path();
        if p.is_dir() {
            walk(&p, out);
        } else if matches!(
            p.extension().and_then(|x| x.to_str()),
            Some("js" | "mjs" | "css" | "html")
        ) {
            out.push(p);
        }
    }
}

fn words(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_ascii_lowercase)
}

#[test]
fn web_holds_no_workbench_vocabulary() {
    let web = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web");
    let mut files = Vec::new();
    walk(&web, &mut files);
    assert!(files.len() >= 7, "found the page's files: {files:?}");
    let mut hits = Vec::new();
    for f in &files {
        let text = std::fs::read_to_string(f).expect("read");
        for w in words(&text) {
            if BANNED.contains(&w.as_str()) {
                hits.push(format!("{}: {w}", f.display()));
            }
        }
    }
    assert!(hits.is_empty(), "workbench vocabulary in web/:\n{}", hits.join("\n"));
}

#[test]
fn the_check_itself_catches_a_planted_word() {
    let planted = "const lens = 1; // a Spot diagram";
    let found: Vec<String> = words(planted).filter(|w| BANNED.contains(&w.as_str())).collect();
    assert_eq!(found, vec!["lens", "spot"]);
}
