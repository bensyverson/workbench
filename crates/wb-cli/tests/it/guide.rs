//! The agent guide (`guide/`) checks: every ```bench block in `guide/**/*.md` is a whole file that `wb bench check`
//! accepts, and the skeleton package under `guide/skeleton/` checks, plays, previews and bundles.
//!
//! How a block is checked: it is written into a scratch folder beside a copy of `guide/skeleton/packages/`, so a block may
//! `use starter`. A block that holds `export` is a package module: it becomes `packages/<snip>/<snip>.bench` with a
//! hashed manifest, and an entry file that `use`s it is checked. A block that `use`s `"workbench"` is also composed with
//! `wb check`. A placeholder shape that is not code is fenced ```bench-shape and skipped. There is no exceptions list:
//! a block that cannot check is a shape, or a bug in the guide.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const WB: &str = env!("CARGO_BIN_EXE_wb");

fn guide() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../guide")
}

fn wb_in(dir: &Path, args: &[&str]) -> Output {
    Command::new(WB).current_dir(dir).args(args).output().expect("run wb")
}

fn all(o: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    )
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("mkdir");
    for entry in std::fs::read_dir(from).expect("read_dir") {
        let entry = entry.expect("entry");
        let path = entry.path();
        let dest = to.join(entry.file_name());
        if path.is_dir() {
            copy_dir(&path, &dest);
        } else {
            std::fs::copy(&path, &dest).expect("copy");
        }
    }
}

fn markdown_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .expect("read_dir")
        .map(|e| e.expect("entry").path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            markdown_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "md") {
            out.push(path);
        }
    }
}

/// One fenced block: the file it is in, the line its fence opens on, and its text.
struct Block {
    file: PathBuf,
    line: usize,
    text: String,
}

/// The ```bench blocks of a Markdown text (```bench-shape and every other fence are skipped).
fn bench_blocks(file: &Path, md: &str) -> Vec<Block> {
    let mut blocks = Vec::new();
    let mut open: Option<(usize, bool, String)> = None;
    for (i, line) in md.lines().enumerate() {
        let trimmed = line.trim_start();
        match &mut open {
            None => {
                if let Some(info) = trimmed.strip_prefix("```") {
                    let checked = info.trim() == "bench";
                    open = Some((i + 1, checked, String::new()));
                }
            }
            Some((start, checked, text)) => {
                if trimmed.starts_with("```") {
                    if *checked {
                        blocks.push(Block {
                            file: file.to_path_buf(),
                            line: *start,
                            text: std::mem::take(text),
                        });
                    }
                    open = None;
                } else {
                    text.push_str(line);
                    text.push('\n');
                }
            }
        }
    }
    blocks
}

fn write_package(dir: &Path, name: &str, module: &str) {
    std::fs::create_dir_all(dir).expect("mkdir");
    let file = format!("{name}.bench");
    std::fs::write(dir.join(&file), module).expect("write module");
    let hash = wb_package::hash_bytes(module.as_bytes());
    let manifest = format!(
        "{{\"name\": \"{name}\", \"version\": \"0.1.0\", \"modules\": [\"{file}\"], \"files\": {{\"{file}\": \"{hash}\"}}}}\n"
    );
    std::fs::write(dir.join("wb-package.json"), manifest).expect("write manifest");
}

/// Checks one block in `dir`; `None` when it checks, else why not.
fn check_block(dir: &Path, n: usize, block: &Block) -> Option<String> {
    let place = format!("{}:{}", block.file.display(), block.line);
    if !block.text.starts_with("bench 1\n") {
        return Some(format!(
            "{place}: a ```bench block is a whole file and starts with `bench 1`; fence a fragment ```bench-shape"
        ));
    }
    let entry = if block.text.contains("export ") {
        let name = format!("snip{n}");
        write_package(&dir.join("packages").join(&name), &name, &block.text);
        let entry = format!("{name}-entry.bench");
        std::fs::write(dir.join(&entry), format!("bench 1\nuse {name}\n")).expect("write entry");
        entry
    } else {
        let entry = format!("snip{n}.bench");
        std::fs::write(dir.join(&entry), &block.text).expect("write block");
        entry
    };
    let o = wb_in(dir, &["bench", "check", &entry]);
    if o.status.code() != Some(0) {
        return Some(format!(
            "{place}: `wb bench check` refused it:\n{}\n{}",
            all(&o),
            block.text
        ));
    }
    if block.text.contains("use workbench") {
        let o = wb_in(dir, &["check", &entry]);
        if o.status.code() != Some(0) {
            return Some(format!("{place}: `wb check` refused it:\n{}\n{}", all(&o), block.text));
        }
    }
    None
}

#[test]
fn every_bench_block_in_the_guide_checks() {
    let mut files = Vec::new();
    markdown_files(&guide(), &mut files);
    let blocks: Vec<Block> = files
        .iter()
        .flat_map(|f| bench_blocks(f, &std::fs::read_to_string(f).expect("read guide page")))
        .collect();
    assert!(
        blocks.len() >= 8,
        "the guide teaches by checked blocks: found only {} ```bench blocks under guide/",
        blocks.len()
    );
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("wb-guide-blocks");
    let _ = std::fs::remove_dir_all(&dir);
    copy_dir(&guide().join("skeleton/packages"), &dir.join("packages"));
    let failures: Vec<String> = blocks
        .iter()
        .enumerate()
        .filter_map(|(n, b)| check_block(&dir, n, b))
        .collect();
    assert!(
        failures.is_empty(),
        "{} guide blocks do not check:\n\n{}",
        failures.len(),
        failures.join("\n\n")
    );
}

#[test]
fn a_whole_block_that_does_not_check_is_refused_as_file_and_package() {
    let md =
        "```bench\nbench 1\nlet x: int = 1.5\n```\n\n```bench\nbench 1\nexport fn f() -> int {\n  return 1.5\n}\n```\n";
    let blocks = bench_blocks(Path::new("t.md"), md);
    assert_eq!(blocks.len(), 2);
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("wb-guide-broken");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    for (n, b) in blocks.iter().enumerate() {
        let why = check_block(&dir, n, b).expect("a broken block is refused");
        assert!(why.contains("A009"), "{why}");
    }
}

// Token budgets (Ben, 2026-12-08): a reader of the guide is a model with a small context, and the retired JS kit's
// START.md and API.md together were 8,000 tokens. The per-page budgets are targets and only warn; the first read
// (SETUP.md, places/shell.md, start.md and the largest topic page) is held to FIRST_READ_BUDGET and fails. Tokens
// are estimated from bytes, each run of spaces counted as one (alignment costs few tokens), with BYTES_PER_TOKEN, set below the lowest ratio measured on these pages with
// scripts/count-tokens/count-tokens.js (claude-sonnet-5-5), so the estimate never under-counts: guide/README.md
// has the measured counts.
const BYTES_PER_TOKEN: f64 = 2.0;
const SETUP_BUDGET: usize = 600;
const START_BUDGET: usize = 3_000;
const PLACE_BUDGET: usize = 1_500;
const TOPIC_BUDGET: usize = 2_500;
// 8,100 since 2026-12-08 (leaf PnQ1lk): the first read was at 8,000 to within a line, and places/shell.md gained the one
// line for `wb bench at`, the verb that answers what a name is instead of a guess.
// 8,300 since 2026-12-14 (leaf xCjBMA): `topics/native.md`, the largest topic page, had two tokens to spare and gained
// the ESP32-C3 export (three sentences; the rest is `wb help export` and the folder's README).
// 8,800 since 2026-12-15 (leaves lEwTFu, 3wturo): `topics/native.md`, still the largest topic page, gained the macOS app
// (one paragraph; the flags, the seams and the keys are `wb help export`, wb_macos.h and the folder's README).
// 9,250 since 2026-12-26 (leaf CuJ2Jn): `topics/outside.md` is the largest topic page. Its one checked Program holds what a
// shape cannot show (one request at a time, a reply that lacks its field, an age, a retry), and paper legs got each wrong.
const FIRST_READ_BUDGET: usize = 9_250;

fn tokens(path: &Path) -> usize {
    let text = std::fs::read(path).expect("read guide page");
    let bytes = text
        .iter()
        .enumerate()
        .filter(|&(i, &b)| !(b == b' ' && i > 0 && text[i - 1] == b' '))
        .count() as f64;
    (bytes / BYTES_PER_TOKEN).ceil() as usize
}

fn pages_in(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    markdown_files(dir, &mut out);
    out
}

#[test]
fn the_first_read_fits_its_budget_and_each_page_is_held_to_its_target() {
    let g = guide();
    let mut budgets: Vec<(PathBuf, usize)> =
        vec![(g.join("SETUP.md"), SETUP_BUDGET), (g.join("start.md"), START_BUDGET)];
    budgets.extend(pages_in(&g.join("places")).into_iter().map(|p| (p, PLACE_BUDGET)));
    let topics = pages_in(&g.join("topics"));
    budgets.extend(topics.iter().map(|p| (p.clone(), TOPIC_BUDGET)));
    for (page, budget) in &budgets {
        let t = tokens(page);
        if t > *budget {
            eprintln!(
                "warning: {} is about {t} tokens, over its target of {budget} (guide/README.md, Budgets)",
                page.display()
            );
        }
    }
    let largest = topics.iter().map(|p| tokens(p)).max().expect("topic pages");
    let first =
        tokens(&g.join("SETUP.md")) + tokens(&g.join("places/shell.md")) + tokens(&g.join("start.md")) + largest;
    assert!(
        first <= FIRST_READ_BUDGET,
        "the first read (SETUP.md, places/shell.md, start.md and the largest topic page) is about {first} tokens, \
         {} over FIRST_READ_BUDGET ({FIRST_READ_BUDGET}): cut, or raise the constant with a why",
        first - FIRST_READ_BUDGET
    );
}

#[test]
fn a_fragment_fenced_as_bench_is_refused_and_a_shape_is_skipped() {
    let md = "```bench\nlet x = 1\n```\n\n```bench-shape\n<anything>\n```\n";
    let blocks = bench_blocks(Path::new("t.md"), md);
    assert_eq!(blocks.len(), 1, "the shape is skipped");
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("wb-guide-fragment");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    let why = check_block(&dir, 0, &blocks[0]).expect("a fragment is refused");
    assert!(why.contains("bench-shape"), "{why}");
}

fn skeleton_copy(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    copy_dir(&guide().join("skeleton"), &dir);
    dir
}

#[test]
fn the_skeleton_checks_with_warnings_denied_and_previews_clean() {
    let dir = skeleton_copy("wb-guide-skeleton-check");
    let o = wb_in(&dir, &["bench", "check", "--deny-warnings", "program.bench"]);
    assert_eq!(o.status.code(), Some(0), "{}", all(&o));
    let o = wb_in(&dir, &["bench", "build", "program.bench"]);
    assert_eq!(o.status.code(), Some(0), "{}", all(&o));
    let o = wb_in(&dir, &["preview", "program.bench"]);
    assert_eq!(o.status.code(), Some(0), "{}", all(&o));
    assert!(all(&o).contains("problems: none"), "{}", all(&o));
}

#[test]
fn the_skeleton_plays_its_log() {
    let dir = skeleton_copy("wb-guide-skeleton-play");
    let o = wb_in(&dir, &["bench", "play", "program.bench", "log.json"]);
    assert_eq!(o.status.code(), Some(0), "{}", all(&o));
    let out = all(&o);
    assert!(out.contains("picked three"), "the pick reached the step:\n{out}");
    assert!(out.contains("total 270.0"), "the gain reached the step:\n{out}");
}

#[test]
fn the_skeleton_bundles_into_one_page() {
    let dir = skeleton_copy("wb-guide-skeleton-bundle");
    std::fs::write(dir.join("core.wasm"), [0u8, 97, 115, 109, 1, 0, 0, 0]).expect("write wasm");
    let o = wb_in(
        &dir,
        &["bundle", "program.bench", "--wasm", "core.wasm", "--out", "page.html"],
    );
    assert_eq!(o.status.code(), Some(0), "{}", all(&o));
    let html = std::fs::read_to_string(dir.join("page.html")).expect("read page");
    assert!(html.contains("Starter()"), "the Program is in the page");
    assert!(html.contains("pub language Starter"), "the package is in the page");
}
