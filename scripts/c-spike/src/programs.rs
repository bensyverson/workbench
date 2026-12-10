//! The two Programs the spike holds to the LIR interpreter, and how each is lowered.

use bench_check::check_source;
use bench_ir::{Program as Ir, lower};
use bench_lir::lir::Program as Lir;
use std::path::{Path, PathBuf};

/// The repository root, from this crate's manifest (`scripts/c-spike`).
pub fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// One Program: its source, its entries, and the calls that exercise it.
pub struct Prog {
    pub name: &'static str,
    pub entries: &'static [&'static str],
    pub source: String,
}

pub fn fm() -> Prog {
    let text = std::fs::read_to_string(repo().join("scripts/interp-speed/fm.bench")).expect("fm.bench");
    Prog {
        name: "fm",
        entries: &["voice"],
        source: text,
    }
}

pub fn optics() -> Prog {
    let r = repo();
    let read = |p: &str| std::fs::read_to_string(r.join(p)).unwrap_or_else(|e| panic!("{p}: {e}"));
    let port = read("crates/bench-eval/tests/ports/optics.bench");
    let driver = read("scripts/interp-speed/optics-driver.bench");
    let entries = read("scripts/c-spike/optics-entries.bench");
    Prog {
        name: "optics",
        entries: &["dgBuild", "dgSpot", "dgRaw", "bridgeOne", "bridgeNone"],
        source: format!("{port}\n{driver}\n{entries}"),
    }
}

pub fn by_name(name: &str) -> Prog {
    match name {
        "fm" => fm(),
        "optics" => optics(),
        other => panic!("no program {other}: fm or optics"),
    }
}

/// A program after the front end: the IR and its LIR, verified.
pub struct Lowered {
    pub ir: Ir,
    pub lir: Lir,
}

pub fn lowered(p: &Prog) -> Result<Lowered, String> {
    let c = check_source(&p.source);
    if !c.ok() {
        return Err(format!("{}: does not check: {:?}", p.name, c.diagnostics));
    }
    let ir = lower(&c, p.entries).map_err(|e| format!("{}: bench-ir refuses: {e:?}", p.name))?;
    let lir = bench_lir::lower::lower(&ir, p.entries).map_err(|e| format!("{}: {e}", p.name))?;
    let found = bench_lir::verify::verify(&lir);
    if !found.is_empty() {
        return Err(format!("{}: the LIR does not verify: {found:?}", p.name));
    }
    Ok(Lowered { ir, lir })
}
