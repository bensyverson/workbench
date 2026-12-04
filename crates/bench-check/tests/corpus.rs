//! The trial legs' Bench files through the checker. A file that bench-syntax parses cleanly also
//! checks, or each refusal is listed here with the rule it breaks. Legs of older rounds used
//! forms the spec changed since, so a refusal is the checker doing its job. A file the parser
//! refuses is the parser's (see bench-syntax's tests); it is counted, not checked.

mod common;

use bench_check::*;
use bench_syntax::parse;
use std::path::{Path, PathBuf};

fn legs() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/bench-lang-trial/legs")
}

fn find(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
        .expect("legs dir")
        .map(|e| e.expect("entry").path())
        .collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            find(&p, out);
        } else if p.extension().is_some_and(|x| x == "bench") {
            out.push(p);
        }
    }
}

/// The checker's findings in the entry file, as `(line, code)`; the files next to it are
/// available to `use`.
fn check_leg(path: &Path) -> (Checked, Vec<(usize, String)>) {
    let dir = path.parent().expect("dir");
    let mut m = MemorySources::new();
    let mut names: Vec<PathBuf> = std::fs::read_dir(dir)
        .expect("dir")
        .map(|e| e.expect("entry").path())
        .collect();
    names.sort();
    for e in names {
        if e.extension().is_some_and(|x| x == "bench") {
            m = m.with_file(
                e.file_name().and_then(|n| n.to_str()).expect("name"),
                &std::fs::read_to_string(&e).expect("read"),
            );
        }
    }
    let name = path.file_name().and_then(|n| n.to_str()).expect("name");
    let src = std::fs::read_to_string(path).expect("read");
    let c = check(name, &src, &m);
    let map = wb_base::OffsetMap::new(&src);
    let found = c
        .diagnostics
        .iter()
        .filter(|d| d.file == FileId(0))
        .map(|d| {
            (
                map.loc(d.diagnostic.range).map_or(0, |l| l.start.line as usize),
                d.diagnostic.code.clone(),
            )
        })
        .collect();
    (c, found)
}

/// What each parseable file gives, with the rule behind every refusal. A file not listed must
/// check clean.
/// A file, the `(line, code)` findings in it, and the rules they cite.
type Refusal = (&'static str, &'static [(usize, &'static str)], &'static str);

const REFUSED: &[Refusal] = &[
    // The playgrounds import a file written in stage-2 module syntax (`language`, `builder`:
    // E006), so the names they import do not exist; `let lisp = ...` also has no type.
    (
        "modules1/langplay-haiku/playground.bench",
        &[(2, "A005"), (4, "A034"), (4, "A001")],
        "[settle.namespace] the import names a stage-2 declaration; [lines.constants] a constant declares its type",
    ),
    (
        "modules1/langplay-sonnet/playground.bench",
        &[(2, "A005"), (4, "A034"), (4, "A001")],
        "[settle.namespace] the import names a stage-2 declaration; [lines.constants] a constant declares its type",
    ),
    (
        "modules2/fm-haiku/graph.bench",
        &[
            (2, "A005"),
            (2, "A005"),
            (5, "A002"),
            (5, "A002"),
            (5, "A002"),
            (6, "A002"),
            (6, "A034"),
            (9, "A034"),
            (9, "A034"),
        ],
        "[lines.imports] it imports types from `fm.bench`, which is stage-2 module syntax and cycles back; the lambdas then have no types",
    ),
    (
        "modules2/langplay-haiku/playground.bench",
        &[(2, "A005"), (6, "A031"), (6, "A002"), (6, "A001")],
        "[lines.imports] the import names a stage-2 declaration; [settle.constant-order] its constant is built from itself",
    ),
    (
        "modules2/langplay-sonnet/playground.bench",
        &[(2, "A005"), (4, "A034"), (4, "A031"), (4, "A001")],
        "[lines.imports], [lines.constants], [settle.constant-order]",
    ),
    // PEG, round 5 (haiku): `Char(<n>)` gives `Char?` ([decide.conversions]), so `String([Char(13)])`
    // has no form; a pattern binds a case's field by name ([rec.pattern-binding]), and `.ref(name)`
    // names no field of `ref(n: String)`, so `name` is undefined in the arm (written `.ref(n: name)`).
    (
        "round5/bench-haiku/peg.bench",
        &[
            (7, "A007"),
            (244, "A037"),
            (246, "A001"),
            (247, "A001"),
            (248, "A001"),
            (250, "A001"),
            (255, "A001"),
            (256, "A001"),
            (262, "A001"),
            (267, "A001"),
            (268, "A001"),
            (271, "A001"),
            (275, "A001"),
            (354, "A007"),
        ],
        "[decide.conversions] Char(n) is Char?; [rec.pattern-binding] a binder names a field",
    ),
];

#[test]
fn corpus_files_that_parse_also_check_or_are_listed_with_their_rule() {
    let mut files = Vec::new();
    find(&legs(), &mut files);
    assert_eq!(files.len(), 61, "the corpus changed: update this test and the README");
    let (mut parsed, mut clean, mut refused, mut unparsed) = (0, 0, 0, 0);
    for f in &files {
        let rel = f
            .strip_prefix(legs())
            .expect("under legs")
            .to_str()
            .expect("utf8")
            .to_string();
        let src = std::fs::read_to_string(f).expect("read");
        if !parse(&src).ok() {
            unparsed += 1;
            continue;
        }
        parsed += 1;
        let (c, found) = check_leg(f);
        match REFUSED.iter().find(|(p, _, _)| *p == rel) {
            Some((_, expected, _)) => {
                let want: Vec<(usize, String)> = expected.iter().map(|(l, code)| (*l, code.to_string())).collect();
                assert_eq!(found, want, "{rel}: the refusals changed");
                refused += 1;
            }
            None => {
                assert!(
                    found.is_empty(),
                    "{rel} should check clean, got {found:?}\n{}",
                    common::describe(&c)
                );
                common::assert_complete(&c);
                clean += 1;
            }
        }
    }
    assert_eq!(
        (parsed, clean, refused, unparsed),
        (11, 5, 6, 50),
        "the outcome counts in the README"
    );
    for (p, _, _) in REFUSED {
        assert!(files.iter().any(|f| f.ends_with(p)), "{p} is listed but missing");
    }
}

#[test]
fn optics_corpus_files_check_clean_with_a_complete_tree() {
    for rel in [
        "round6/optics-haiku/optics.bench",
        "round6/optics-sonnet/optics.bench",
        "round7/optics-haiku/optics.bench",
        "round7/optics-sonnet/optics.bench",
    ] {
        let (c, found) = check_leg(&legs().join(rel));
        assert!(found.is_empty(), "{rel}: {found:?}\n{}", common::describe(&c));
        common::assert_complete(&c);
        // Lens Bench: f64 arithmetic with literals in float places, vec3, records and `with`.
        assert!(c.file(FileId(0)).decls.len() > 10, "{rel} has its functions");
    }
}

#[test]
fn calc_corpus_file_checks_clean() {
    let (c, found) = check_leg(&legs().join("round4/bench-sonnet/calc.bench"));
    assert!(found.is_empty(), "{found:?}\n{}", common::describe(&c));
    common::assert_complete(&c);
}

/// The PEG leg's three refusals are each a one-line rewrite; with them the whole file checks.
/// The size of the massage is the finding: three lines of 500.
#[test]
fn peg_corpus_file_checks_after_three_one_line_rewrites() {
    let rel = "round5/bench-haiku/peg.bench";
    let src = std::fs::read_to_string(legs().join(rel)).expect("read");
    let fixed = src
        .replace("String([Char(13)])", "\"\\r\"")
        .replace("    .ref(name) => {", "    .ref(n: name) => {")
        .replace(
            "String([Char(codeAt(units, idx))])",
            "String([Char(codeAt(units, idx)) ?? ' '])",
        );
    assert_ne!(fixed, src);
    let c = check(rel, &fixed, &MemorySources::new());
    assert!(c.ok(), "{}", common::describe(&c));
    common::assert_complete(&c);
    // The PEG runner's shapes: recursive unions, maps of records, strings, and failure data.
    let file = c.file(FileId(0));
    let unions = file
        .parsed
        .file
        .decls
        .iter()
        .filter(|d| matches!(d, bench_syntax::ast::Decl::Union { .. }))
        .count();
    let map_fields = file
        .decls
        .iter()
        .filter_map(|d| match d {
            DeclInfo::Record { fields } => Some(fields),
            _ => None,
        })
        .flatten()
        .filter(|f| matches!(c.types.kind(f.ty), TyKind::Map(..)))
        .count();
    assert!(
        unions >= 1 && map_fields >= 1,
        "unions {unions}, record fields that are maps {map_fields}"
    );
}
