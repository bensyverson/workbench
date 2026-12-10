//! A message the `wb` release prints may not send the reader to a path the release lacks. The release ships the
//! references as `reference/<NAME>.md` at its root (scripts/release-wb/assemble.sh), never `bench/`, and a
//! bare `VIEWS.md` names no place. Source lines that are comments are skipped: they speak to the repo's own readers.

use std::path::Path;

const REFERENCES: [&str; 7] = [
    "LANGUAGE.md",
    "MODULES.md",
    "VIEWS.md",
    "WORKBENCH.md",
    "VIEW-CODES.md",
    "BOOK.md",
    "HOST.md",
];

fn sources(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    for e in std::fs::read_dir(dir).expect("read_dir") {
        let p = e.expect("entry").path();
        if p.is_dir() {
            sources(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

#[test]
fn no_message_cites_a_path_the_release_does_not_have() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut bad = Vec::new();
    // the crates whose strings reach a `wb` user: the verbs, the render check, the GPU and IR messages
    // (the checker's code titles are what `wb help codes` prints, and its tips reach every `wb check`)
    for krate in [
        "wb-commands",
        "wb-cli",
        "wb-ui",
        "bench-gpu",
        "bench-ir",
        "wb-run",
        "bench-check",
        "bench-syntax",
        "wb-panel",
        "wb-package",
    ] {
        let mut files = Vec::new();
        sources(&crates.join(krate).join("src"), &mut files);
        for f in files {
            let text = std::fs::read_to_string(&f).expect("read");
            for (i, line) in text.lines().enumerate() {
                // a compile-time `include_str!` path is the repo's, not a message
                if line.trim_start().starts_with("//") || line.contains("include_str!") {
                    continue;
                }
                let bare = REFERENCES
                    .iter()
                    .any(|r| line.match_indices(r).any(|(at, _)| !line[..at].ends_with("reference/")));
                if line.contains("kit/") || bare {
                    bad.push(format!("{}:{}", f.display(), i + 1));
                }
            }
        }
    }
    assert!(bad.is_empty(), "paths the release lacks: {bad:#?}");
}
