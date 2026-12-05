//! The trial legs' module files (`legs/modules1` to `legs/modules7`) through the parser and the checker.
//! A leg is a sketch, not an oracle: where it differs from MODULES.md the spec wins.
//!
//! Each leg's original files stay as the trial recorded them. `ORIGINALS` lists, for every original, the
//! codes the checker gives it and the rules the leg breaks (or a checker gap that was fixed since, named
//! as such). Beside `legs/` is `checked/`, with a folder per leg: a corrected copy of every file, plus stubs for the
//! library files the task named but no leg had (`pitch.bench`, `analyze.bench`, `csv.bench` ...).
//! `CHECKED_REFUSED` lists the corrected copies that still do not check clean, each with the rule it
//! waits on; every other corrected copy checks clean. The sizes of the corrections are in
//! `scripts/bench-lang-trial/README.md`.

use bench_check::*;
use bench_syntax::parse;
use std::path::{Path, PathBuf};

fn legs() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/bench-lang-trial/legs")
}

/// The corrected copies live beside `legs/`, not in it: the corpus tests of the other crates read every
/// `.bench` file under `legs/`.
fn checked_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/bench-lang-trial/checked")
}

fn leg_dirs() -> Vec<PathBuf> {
    let mut out = Vec::new();
    for round in 1..=7 {
        let Ok(rd) = std::fs::read_dir(legs().join(format!("modules{round}"))) else {
            continue;
        };
        let mut dirs: Vec<PathBuf> = rd.map(|e| e.expect("entry").path()).filter(|p| p.is_dir()).collect();
        dirs.sort();
        out.extend(dirs);
    }
    out
}

fn bench_files(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .expect("leg")
        .map(|e| e.expect("entry").path())
        .filter(|p| p.extension().is_some_and(|x| x == "bench"))
        .collect();
    files.sort();
    files
}

fn rel(p: &Path) -> String {
    p.strip_prefix(legs())
        .expect("under legs")
        .to_string_lossy()
        .to_string()
}

fn rel_checked(p: &Path) -> String {
    p.strip_prefix(checked_root())
        .expect("under checked")
        .to_string_lossy()
        .to_string()
}

fn module_files() -> Vec<String> {
    leg_dirs()
        .iter()
        .flat_map(|d| bench_files(d))
        .map(|f| rel(&f))
        .collect()
}

fn checked_files() -> Vec<String> {
    leg_dirs()
        .iter()
        .flat_map(|d| bench_files(&checked_root().join(rel(d))))
        .map(|f| rel_checked(&f))
        // The package stubs `export`, which only a package's file may: they are checked through `use`.
        .filter(|f| !f.ends_with("/csv.bench") && !f.ends_with("/stats.bench"))
        .collect()
}

/// The codes of the entry file, sorted and de-duplicated; the files beside it answer its `use`s.
fn codes_of(root: &Path, f: &str) -> Vec<String> {
    let path = root.join(f);
    let src = std::fs::read_to_string(&path).expect("read");
    let mut m = MemorySources::new();
    for e in bench_files(path.parent().expect("dir")) {
        let text = std::fs::read_to_string(&e).expect("read");
        let name = e.file_name().and_then(|n| n.to_str()).expect("name");
        m = m.with_file(name, &text);
        let stem = e.file_stem().and_then(|n| n.to_str()).expect("stem");
        if stem == "csv" || stem == "stats" {
            m = m.with_package(stem, &text);
        }
    }
    let c = check(path.file_name().and_then(|n| n.to_str()).expect("name"), &src, &m);
    let mut codes: Vec<String> = c
        .diagnostics
        .iter()
        .filter(|d| d.file.0 == 0)
        .map(|d| d.diagnostic.code.to_string())
        .collect();
    codes.sort();
    codes.dedup();
    codes
}

/// The files the parser refuses, each with the rule the leg breaks.
const PARSE_REFUSED: &[(&str, &str)] = &[
    (
        "modules1/fm-haiku/fm.bench",
        "[builder.list] limits go inside the brackets, `[T max 8]`",
    ),
    (
        "modules1/fm-sonnet/fm.bench",
        "[builder.list] limits go inside the brackets",
    ),
    (
        "modules1/langplay-haiku/langplay.bench",
        "[port.events] a port's limit is inside the brackets",
    ),
    (
        "modules1/langplay-sonnet/langplay.bench",
        "[port.events] a port's limit is inside the brackets",
    ),
    (
        "modules2/fm-haiku/fm.bench",
        "[builder.list] limits go inside the brackets",
    ),
    (
        "modules2/fm-sonnet/fm.bench",
        "[builder.map] limits go inside the brackets, `[Name: T max 8]`",
    ),
    (
        "modules2/langplay-haiku/langplay.bench",
        "[port.events] a port's limit is inside the brackets",
    ),
    (
        "modules2/langplay-sonnet/langplay.bench",
        "[port.events] a port's limit is inside the brackets",
    ),
    (
        "modules4/data-haiku/data.bench",
        "[typed.kind] a typed kind lists its types, `name Col<T in f64, String>`",
    ),
    (
        "modules4/data-sonnet/data.bench",
        "[typed.kind] as above; [lines.statements] no semicolons",
    ),
    (
        "modules5/data-haiku/data.bench",
        "[settle.parser-choices] fields are separated by commas",
    ),
    (
        "modules6/data-haiku/data.bench",
        "[settle.parser-choices] fields are separated by commas",
    ),
    (
        "modules7/data-sonnet/data.bench",
        "[settle.keywords] `guard` is a refused word, not a parameter name",
    ),
];

/// Every original file: the codes it is refused with (its own file only), then the rules it breaks. A
/// cascade (an import of a refused file, a name its builder never declared) is named as such.
const ORIGINALS: &[(&str, &[&str], &str)] = &[
    (
        "modules1/fm-haiku/epiano.bench",
        &["A001", "A005", "A034", "A036"],
        "cascade of fm.bench; [settle.param-call] `param(1, ...)` is a Param<int>, a Param<f64> field wants `1.0`",
    ),
    (
        "modules1/fm-haiku/fm.bench",
        &["A005", "E001"],
        "[builder.list], [builder.map], [port.events] limits; [settle.hook-shapes] `text` takes `p`; [decide.file-imports] graph.bench uses fm.bench back; the task's pitch.bench and graph.bench were never written",
    ),
    (
        "modules1/fm-sonnet/epiano.bench",
        &["A001", "A002", "A005", "A034", "A036", "A057"],
        "cascade of fm.bench; [settle.param-call] as above",
    ),
    (
        "modules1/fm-sonnet/fm.bench",
        &["A005", "E001"],
        "same rules as modules1/fm-haiku/fm.bench",
    ),
    (
        "modules1/langplay-haiku/langplay.bench",
        &["A005", "E001"],
        "[port.events] limit; [settle.hook-shapes] `text` takes `p`; [decide.file-imports] Query declared here while analyze.bench takes it; analyze.bench never written",
    ),
    (
        "modules1/langplay-haiku/playground.bench",
        &["A063"],
        "cascade of langplay.bench",
    ),
    (
        "modules1/langplay-sonnet/langplay.bench",
        &["A005", "E001"],
        "same rules as modules1/langplay-haiku/langplay.bench",
    ),
    (
        "modules1/langplay-sonnet/playground.bench",
        &["A063"],
        "cascade of langplay.bench",
    ),
    (
        "modules2/fm-haiku/epiano.bench",
        &["A001", "A005", "A034"],
        "cascade of fm.bench",
    ),
    (
        "modules2/fm-haiku/fm.bench",
        &["A005", "E001"],
        "[builder.list], [builder.map], [port.events] limits; [decide.file-imports] graph.bench and fm.bench import each other",
    ),
    (
        "modules2/fm-haiku/graph.bench",
        &["A033"],
        "cascade of the import cycle with fm.bench ([decide.file-imports])",
    ),
    (
        "modules2/fm-sonnet/epiano.bench",
        &["A001", "A005", "A034", "A036", "A057"],
        "cascade of fm.bench; [settle.param-call]",
    ),
    (
        "modules2/fm-sonnet/fm.bench",
        &["A005", "E001"],
        "[builder.map], [port.events] limits; [decide.file-imports] graph.bench takes Cable from here",
    ),
    (
        "modules2/langplay-haiku/langplay.bench",
        &["A005", "E001"],
        "[port.events] limit; [settle.hook-shapes]; [decide.file-imports] Query; after those, [name.text] `String(p.language)` after a `!= none` test was refused (checker gap, fixed)",
    ),
    (
        "modules2/langplay-haiku/playground.bench",
        &["A031", "A063"],
        "cascade of langplay.bench",
    ),
    (
        "modules2/langplay-sonnet/langplay.bench",
        &["A005", "E001"],
        "[port.events] limit; [decide.file-imports] Query",
    ),
    (
        "modules2/langplay-sonnet/playground.bench",
        &["A031", "A063"],
        "cascade of langplay.bench",
    ),
    (
        "modules4/data-haiku/data.bench",
        &["A005", "E001", "E013"],
        "[typed.kind]; [settle.parser-choices] commas; [lines.statements] semicolons; [rec.construct] one-field case keeps its label; [decide.plain-read] read before the language block (checker gap, fixed); `name from` before its `file` (checker gap, fixed); for over a typed-name map gave untyped names (checker gap, fixed)",
    ),
    (
        "modules4/data-haiku/sales.bench",
        &["A001", "A005", "A031", "A034"],
        "cascade of data.bench; [arg.one-field] `.source(orders, file: sales)`; [arg.name-union] `.start(.source(orders))`; [case.new-name] a case with a name and a field labels the field; [rec.construct]",
    ),
    (
        "modules4/data-sonnet/data.bench",
        &["A005", "E001", "E013"],
        "[typed.kind]; [lines.statements]; [map.type] `Row()` of an alias, write `[Col<T>: T]()`; [absent.narrowing-places] `contains` does not narrow a read; `[Name<T>: (P) -> T?]` and core calls on a per-entry map were refused (checker gaps, fixed)",
    ),
    (
        "modules4/data-sonnet/sales.bench",
        &["A001", "A031", "A034", "A063"],
        "cascade of data.bench; [arg.one-field] labels on `filter` and `limit`; [arg.name-union]; [settle.param-call]",
    ),
    (
        "modules5/data-haiku/data.bench",
        &["A005", "E001"],
        "[settle.parser-choices] commas; [rec.match-assign] an arm `=> return ...` needs braces; reads of a typed `[new Col<f64>]` list were untyped (checker gap, fixed)",
    ),
    (
        "modules5/data-haiku/sales.bench",
        &["A001", "A005", "A031", "A034"],
        "cascade of data.bench; [arg.one-field] labels on `filter` and `limit`",
    ),
    (
        "modules5/data-sonnet/data.bench",
        &["A001", "A005", "A010", "A034"],
        "[map.type] `Row()` of an alias; cascade of the missing csv.bench",
    ),
    (
        "modules5/data-sonnet/sales.bench",
        &["A007", "A010", "A012", "A036", "A066"],
        "[arg.one-field] labels on `filter` and `limit`; waits on [settle.data-checked] (data names) and [typed.read] in a Program (below)",
    ),
    (
        "modules6/data-haiku/data.bench",
        &["A005", "E001"],
        "[settle.parser-choices] commas; [typed.value] `cells[c] = members[0][c]` copies an optional read, test it first",
    ),
    (
        "modules6/data-haiku/sales.bench",
        &["A001", "A005", "A031", "A034"],
        "cascade of data.bench",
    ),
    (
        "modules6/data-sonnet/data.bench",
        &["A001", "A002", "A005", "A034", "A053"],
        "[settle.definite] a `let`/`var` with no value assigned inside a loop; [typed.generic] and [typed.per-entry] gaps, fixed",
    ),
    (
        "modules6/data-sonnet/sales.bench",
        &["A007", "A010", "A036", "A066"],
        "cascade; waits on [settle.data-checked] and [typed.read] in a Program",
    ),
    (
        "modules7/data-haiku/data.bench",
        &["A001", "A005", "A048"],
        "[decide.plain-read] `Table` is declared by two fields (`source` and `table`), so a read by a name is `T?`: test it; the correction is not done",
    ),
    (
        "modules7/data-haiku/sales.bench",
        &["A007", "A010", "A036", "A066"],
        "waits on [settle.data-checked] and [typed.read] in a Program",
    ),
    (
        "modules7/data-sonnet/data.bench",
        &["A005", "E001"],
        "[settle.keywords] `guard` as a parameter name",
    ),
    (
        "modules7/data-sonnet/sales.bench",
        &["A001", "A031", "A034", "A063"],
        "cascade of data.bench; waits on [settle.data-checked] and [typed.read]",
    ),
];

/// The corrected copies that still do not check clean, each with the codes and the rule it waits on.
const CHECKED_REFUSED: &[(&str, &[&str], &str)] = &[
    (
        "modules2/langplay-haiku/playground.bench",
        &["A066"],
        "[settle.data-checked], [dataname.typo]: data names in a Program wait on the data-file leg (GXtglV)",
    ),
    (
        "modules2/langplay-sonnet/playground.bench",
        &["A066"],
        "[settle.data-checked], [dataname.typo] (GXtglV)",
    ),
    (
        "modules4/data-haiku/sales.bench",
        &["A066"],
        "[settle.data-checked], [dataname.typo] (GXtglV)",
    ),
    (
        "modules4/data-sonnet/sales.bench",
        &["A007", "A066"],
        "[settle.data-checked] (GXtglV); [typed.read]: `r[units]` in a Program lambda is a `Column.Value?`, not an `f64?` (spec question)",
    ),
    (
        "modules5/data-haiku/sales.bench",
        &["A007", "A036", "A066"],
        "[settle.data-checked] (GXtglV); [typed.read] in a Program (spec question)",
    ),
    (
        "modules5/data-sonnet/sales.bench",
        &["A007", "A010", "A036", "A066"],
        "[settle.data-checked] (GXtglV); [typed.read] in a Program (spec question)",
    ),
    (
        "modules6/data-haiku/sales.bench",
        &["A007", "A010", "A036", "A066"],
        "[settle.data-checked] (GXtglV); [typed.read] in a Program (spec question)",
    ),
    (
        "modules6/data-sonnet/sales.bench",
        &["A007", "A010", "A036", "A066"],
        "[settle.data-checked] (GXtglV); [typed.read] in a Program (spec question)",
    ),
    (
        "modules7/data-haiku/data.bench",
        &["A048"],
        "[decide.plain-read]: the leg declares `Table` in two fields; the correction (a test at nine reads) is not done",
    ),
    (
        "modules7/data-haiku/sales.bench",
        &["A007", "A010", "A036", "A066"],
        "[settle.data-checked] (GXtglV); [typed.read] in a Program (spec question)",
    ),
    (
        "modules7/data-sonnet/sales.bench",
        &["A007", "A010", "A036", "A066"],
        "[settle.data-checked] (GXtglV); [typed.read] in a Program (spec question)",
    ),
];

#[test]
fn the_parser_refuses_exactly_the_listed_module_legs() {
    let files = module_files();
    assert_eq!(files.len(), 33, "the module legs changed: update this test");
    let refused: Vec<&str> = files
        .iter()
        .filter(|f| !parse(&std::fs::read_to_string(legs().join(f)).expect("read")).ok())
        .map(String::as_str)
        .collect();
    let listed: Vec<&str> = PARSE_REFUSED.iter().map(|(p, _)| *p).collect();
    assert_eq!(refused, listed);
}

#[test]
fn every_original_is_refused_with_the_listed_codes_and_rules() {
    let files = module_files();
    let listed: Vec<&str> = ORIGINALS.iter().map(|(p, _, _)| *p).collect();
    assert_eq!(files.iter().map(String::as_str).collect::<Vec<_>>(), listed);
    for (f, codes, rules) in ORIGINALS {
        assert!(!rules.is_empty(), "{f}: name the rule it breaks");
        assert_eq!(
            codes_of(&legs(), f),
            codes.iter().map(|c| c.to_string()).collect::<Vec<_>>(),
            "{f}: its refusals changed: update ORIGINALS and the README's table"
        );
    }
}

#[test]
fn every_original_has_a_corrected_copy() {
    for f in module_files() {
        let (dir, name) = f.rsplit_once('/').expect("path");
        assert!(
            checked_root().join(dir).join(name).exists(),
            "{f} has no corrected copy"
        );
    }
}

#[test]
fn every_corrected_copy_checks_clean_except_the_listed_ones() {
    let mut clean = 0;
    for f in checked_files() {
        match CHECKED_REFUSED.iter().find(|(p, _, _)| *p == f) {
            Some((_, codes, why)) => {
                assert!(!why.is_empty());
                assert_eq!(
                    codes_of(&checked_root(), &f),
                    codes.iter().map(|c| c.to_string()).collect::<Vec<_>>(),
                    "{f}: its refusals changed: update CHECKED_REFUSED"
                );
            }
            None => {
                assert_eq!(
                    codes_of(&checked_root(), &f),
                    Vec::<String>::new(),
                    "{f} no longer checks clean"
                );
                clean += 1;
            }
        }
    }
    assert!(clean >= 26, "fewer corrected copies check clean than before: {clean}");
    for (p, _, _) in CHECKED_REFUSED {
        assert!(checked_files().iter().any(|f| f == p), "{p} is listed but missing");
    }
}
