//! The porting list: every primitive and type combination the lowering still hands to the bridge
//! over the corpus (`cargo test -p bench-lir --test it porting_list -- --nocapture` prints it).
//! The test holds the list to what `crates/bench-lir/README.md` ("The porting list") names.

use crate::run_common;

use bench_check::FileId;
use bench_lir::lower::LirEngine;
use run_common::*;
use std::collections::BTreeMap;

/// `name(arg types) -> type` of each bridged primitive, with the number of corpus programs.
fn bridged_over_corpus() -> BTreeMap<String, usize> {
    let mut found: BTreeMap<String, usize> = BTreeMap::new();
    for Case { src, .. } in corpus() {
        let c = bench_check::check_source(&format!("bench 1\n{src}\n"));
        let has_main = c.ok()
            && c.file(FileId(0))
                .parsed
                .file
                .decls
                .iter()
                .any(|d| matches!(d, bench_syntax::ast::Decl::Fn(f) if f.head.name == "main"));
        if !has_main {
            continue;
        }
        let Ok(p) = lowered(&c, "main") else { continue };
        let Ok(e) = LirEngine::new(&p, &["main"]) else { continue };
        for e in &e.lir().prims {
            let args: Vec<String> = e.args.iter().map(|(t, _)| p.types.show(*t)).collect();
            *found
                .entry(format!("{}({}) -> {}", e.name, args.join(", "), p.types.show(e.result)))
                .or_default() += 1;
        }
    }
    found
}

/// The primitives still on the bridge, by name (README, "The porting list"): the leaf `czgkt5`
/// ports them and deletes the bridge, which makes this list empty.
const LEFT: &[&str] = &["charsOf", "format", "joinChars", "max", "min", "startsWith"];

#[test]
fn porting_list() {
    let found = bridged_over_corpus();
    for (k, n) in &found {
        println!("{n:4}  {k}");
    }
    let new: Vec<&String> = found
        .keys()
        .filter(|k| !LEFT.iter().any(|n| k.starts_with(&format!("{n}("))))
        .collect();
    assert!(new.is_empty(), "bridged and not on the porting list: {new:?}");
}
