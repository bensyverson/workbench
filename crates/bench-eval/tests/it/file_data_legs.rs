//! The trial's data legs (`scripts/bench-lang-trial/checked/modules{4..7}/data-*`) through the build:
//! each leg's `data.bench` and `sales.bench`, given its `data/` files, `csv.bench` and `stats.bench`
//! as the packages `csv` and `stats`. A leg is a sketch, not an oracle (see `bench-check`'s
//! `tests/modules_legs.rs`): the test body says what building each one does today and why.

use bench_check::{MemorySources, check};
use bench_eval::{Budget, BuildError, Program, RunError};
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/bench-lang-trial/checked")
}

/// Every `data-*` leg directory of rounds 4 to 7, sorted, as `modulesN/data-x`.
fn legs() -> Vec<String> {
    let mut out = Vec::new();
    for round in 4..=7 {
        let dir = root().join(format!("modules{round}"));
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for e in rd {
            let p = e.expect("entry").path();
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("").to_string();
            if p.is_dir() && name.starts_with("data-") {
                out.push(format!("modules{round}/{name}"));
            }
        }
    }
    out.sort();
    out
}

/// Checks `entry` of the leg and builds it; one line saying what happened.
fn build(leg: &str, entry: &str) -> String {
    let dir = root().join(leg);
    let mut m = MemorySources::new();
    let mut names: Vec<PathBuf> = std::fs::read_dir(&dir)
        .expect("leg")
        .map(|e| e.expect("entry").path())
        .collect();
    names.sort();
    for p in names {
        let name = p.file_name().and_then(|n| n.to_str()).expect("name").to_string();
        if p.extension().is_some_and(|x| x == "bench") {
            let text = std::fs::read_to_string(&p).expect("read");
            m = m.with_file(&name, &text);
            let stem = p.file_stem().and_then(|n| n.to_str()).expect("stem");
            if stem == "csvrows" || stem == "stats" {
                m = m.with_package(stem, &text);
            }
        }
    }
    let mut data: Vec<PathBuf> = std::fs::read_dir(dir.join("data"))
        .expect("data dir")
        .map(|e| e.expect("entry").path())
        .collect();
    data.sort();
    for p in data {
        let name = p.file_name().and_then(|n| n.to_str()).expect("name");
        m = m.with_data_file(&format!("data/{name}"), &std::fs::read(&p).expect("read"));
    }
    let src = std::fs::read_to_string(dir.join(entry)).expect("read");
    let ck = check(entry, &src, &m);
    if !ck.ok() {
        let mut codes = ck.codes();
        codes.dedup();
        return format!("refused:{}", codes.join(","));
    }
    let ck = Box::leak(Box::new(ck));
    match Program::build(ck, Budget::default()) {
        Ok(b) => format!("built:{} programs", b.program.programs().len()),
        Err(BuildError::Run(RunError::Trap(t))) => format!("trap:{}", t.kind.code()),
        Err(BuildError::Run(RunError::Internal(i))) => {
            let f = ck.file(i.file);
            let text = std::fs::read_to_string(dir.join(&f.path)).unwrap_or_default();
            format!(
                "internal at {} `{}`",
                f.path,
                text.get(i.span.start..i.span.end).unwrap_or("?")
            )
        }
        Err(BuildError::Run(e)) => format!("error:{e:?}"),
        Err(BuildError::Problems(ps)) => format!(
            "problems:{}",
            ps.iter()
                .map(|p| format!("{} {}", p.code, p.message))
                .collect::<Vec<_>>()
                .join(" | ")
        ),
    }
}

/// What building each leg's two files gives, with the reason where it is not `built`.
#[test]
fn the_data_legs_build_as_recorded() {
    let mut got = Vec::new();
    for leg in legs() {
        for entry in ["data.bench", "sales.bench"] {
            got.push(format!("{leg}/{entry}: {}", build(&leg, entry)));
        }
    }
    let shown = got.join("\n");
    eprintln!("{shown}");
    assert_eq!(got.len(), 16, "{shown}");
    for line in &got {
        let (what, said) = line.split_once(": ").expect("line");
        let want = if what == "modules7/data-haiku/data.bench" || what == "modules7/data-haiku/sales.bench" {
            "refused:A048"
        } else if what.ends_with("/sales.bench") {
            "problems:"
        } else {
            "built:"
        };
        assert!(said.starts_with(want), "{line}\n(expected {want})\n{shown}");
    }
}

// The 14 legs that check build their `file` constants and run their `check` over the data they read
// (`.entry` of a data name included). Each `sales.bench` ends in `problems:`, every one a missing
// column: the corrected copies' `csv.bench` is a stub (`parseCsv` returns `[[String]]()`), so no
// header is ever found, which is the library's gap and no fault of the data path. The one leg that
// does not check, `modules7/data-haiku`, waits on `[decide.plain-read]` (bench-check's
// `CHECKED_REFUSED`).
