//! The trial legs' module files (`legs/modules1` to `legs/modules7`) through the parser and the
//! checker. A leg is a sketch, not an oracle: where it differs from MODULES.md the spec wins, so
//! each file is either refused by the parser with a rule it breaks, or parses and is held by
//! the checker. No module leg checks clean yet: the builder and Program checks of the second half
//! of stage 2 are not built, so every file that parses is still refused (it is listed under
//! `STILL_REFUSED` and moves out of it when the checks land).

use bench_check::*;
use bench_syntax::parse;
use std::path::{Path, PathBuf};

fn legs() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/bench-lang-trial/legs")
}

fn module_files() -> Vec<String> {
    let mut out = Vec::new();
    for round in 1..=7 {
        let dir = legs().join(format!("modules{round}"));
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        let mut legs_dirs: Vec<PathBuf> = rd.map(|e| e.expect("entry").path()).collect();
        legs_dirs.sort();
        for leg in legs_dirs.iter().filter(|p| p.is_dir()) {
            let mut files: Vec<PathBuf> = std::fs::read_dir(leg)
                .expect("leg")
                .map(|e| e.expect("entry").path())
                .filter(|p| p.extension().is_some_and(|x| x == "bench"))
                .collect();
            files.sort();
            for f in files {
                out.push(
                    f.strip_prefix(legs())
                        .expect("under legs")
                        .to_string_lossy()
                        .to_string(),
                );
            }
        }
    }
    out
}

/// The files the parser refuses, each with the rule the leg breaks.
const PARSE_REFUSED: &[(&str, &str)] = &[
    (
        "modules1/fm-haiku/fm.bench",
        "[builder.list] limits go inside the brackets, `[T max 8]`, not after the type",
    ),
    (
        "modules1/fm-sonnet/fm.bench",
        "[builder.list] limits go inside the brackets",
    ),
    (
        "modules1/langplay-haiku/langplay.bench",
        "[port.events] a port's limit is inside the brackets, `[Rec max 8]`",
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
        "[fail.no-throw] `guard` is a refused word, not a parameter name",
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
fn the_module_legs_that_parse_are_still_refused_by_unbuilt_checks() {
    let listed: Vec<&str> = PARSE_REFUSED.iter().map(|(p, _)| *p).collect();
    let mut checked = 0;
    for f in module_files().iter().filter(|f| !listed.contains(&f.as_str())) {
        let path = legs().join(f);
        let src = std::fs::read_to_string(&path).expect("read");
        let dir = path.parent().expect("dir");
        let mut m = MemorySources::new();
        for e in std::fs::read_dir(dir).expect("dir") {
            let e = e.expect("entry").path();
            if e.extension().is_some_and(|x| x == "bench") {
                m = m.with_file(
                    e.file_name().and_then(|n| n.to_str()).expect("name"),
                    &std::fs::read_to_string(&e).expect("read"),
                );
            }
        }
        let c = check(path.file_name().and_then(|n| n.to_str()).expect("name"), &src, &m);
        assert!(
            !c.ok(),
            "{f} checks clean now: remove it from the pending list in the README and record it"
        );
        checked += 1;
    }
    assert_eq!(checked, 20);
}

/// What the checker says of each leg file that parses, by code set, and the first finding's text: the
/// legs are old drafts, so each refusal is the leg's own (a name the draft calls differently, a
/// constant written without a type, a step the builder lacks), not a gap in the checker, except as
/// noted in the report; the spec wins. `A059` (a stage 2 construct not built yet) and `A031` on a
/// Program's own `let` are checker gaps still to close.
const LEG_FINDINGS: &[(&str, &[&str])] = &[
    (
        "modules1/fm-haiku/epiano.bench",
        &["A001", "A005", "A034", "A036", "A059"],
    ),
    (
        "modules1/fm-sonnet/epiano.bench",
        &["A001", "A002", "A005", "A034", "A036", "A059"],
    ),
    ("modules1/langplay-haiku/playground.bench", &["A063"]),
    ("modules1/langplay-sonnet/playground.bench", &["A063"]),
    ("modules2/fm-haiku/epiano.bench", &["A001", "A005", "A034", "A036"]),
    ("modules2/fm-haiku/graph.bench", &["A033"]),
    (
        "modules2/fm-sonnet/epiano.bench",
        &["A001", "A005", "A034", "A036", "A057", "A059"],
    ),
    ("modules2/langplay-haiku/playground.bench", &["A031", "A063"]),
    ("modules2/langplay-sonnet/playground.bench", &["A031", "A063"]),
    (
        "modules4/data-haiku/sales.bench",
        &["A001", "A005", "A031", "A034", "A036", "A059"],
    ),
    (
        "modules4/data-sonnet/sales.bench",
        &["A001", "A031", "A034", "A036", "A063"],
    ),
    (
        "modules5/data-haiku/sales.bench",
        &["A001", "A005", "A031", "A034", "A036"],
    ),
    (
        "modules5/data-sonnet/data.bench",
        &["A001", "A005", "A010", "A024", "A033", "A034", "A048", "A059"],
    ),
    (
        "modules5/data-sonnet/sales.bench",
        &["A001", "A007", "A010", "A012", "A034", "A036", "A066"],
    ),
    (
        "modules6/data-haiku/sales.bench",
        &["A001", "A005", "A031", "A034", "A036"],
    ),
    (
        "modules6/data-sonnet/data.bench",
        &["A001", "A002", "A005", "A007", "A024", "A033", "A034", "A048", "A053"],
    ),
    (
        "modules6/data-sonnet/sales.bench",
        &["A001", "A007", "A010", "A034", "A036", "A066"],
    ),
    (
        "modules7/data-haiku/data.bench",
        &["A001", "A005", "A007", "A024", "A033", "A048"],
    ),
    (
        "modules7/data-haiku/sales.bench",
        &["A001", "A007", "A010", "A034", "A036", "A066"],
    ),
    (
        "modules7/data-sonnet/sales.bench",
        &["A001", "A031", "A034", "A036", "A063"],
    ),
];

#[test]
fn each_module_leg_that_parses_is_refused_with_the_listed_codes() {
    let listed: Vec<&str> = PARSE_REFUSED.iter().map(|(p, _)| *p).collect();
    let mut seen: Vec<(String, Vec<String>)> = Vec::new();
    for f in module_files().iter().filter(|f| !listed.contains(&f.as_str())) {
        let path = legs().join(f);
        let src = std::fs::read_to_string(&path).expect("read");
        let dir = path.parent().expect("dir");
        let mut m = MemorySources::new();
        for e in std::fs::read_dir(dir).expect("dir") {
            let e = e.expect("entry").path();
            if e.extension().is_some_and(|x| x == "bench") {
                m = m.with_file(
                    e.file_name().and_then(|n| n.to_str()).expect("name"),
                    &std::fs::read_to_string(&e).expect("read"),
                );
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
        seen.push((f.clone(), codes));
    }
    let want: Vec<(String, Vec<String>)> = LEG_FINDINGS
        .iter()
        .map(|(p, c)| (p.to_string(), c.iter().map(|x| x.to_string()).collect()))
        .collect();
    assert_eq!(
        seen, want,
        "a leg's refusals changed: update LEG_FINDINGS and the report"
    );
}
