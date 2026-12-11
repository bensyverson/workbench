//! Shared helpers: check a source (printing the checker's findings when it refuses), seconds, JSON.
#![allow(dead_code)]

use bench_check::{Checked, MemorySources, check};
use wb_base::Value;
use wb_run::Seconds;

/// The checked program of `main.bench` (the `bench 1` line added), leaked for the run's lifetime.
pub fn checked(src: &str) -> &'static Checked {
    checked_with(src, MemorySources::new())
}

pub fn checked_with(src: &str, sources: MemorySources) -> &'static Checked {
    let text = format!("bench 1\n{src}\n");
    let ck = check("main.bench", &text, &sources);
    assert!(ck.ok(), "the test program does not check: {:#?}", ck.diagnostics);
    Box::leak(Box::new(ck))
}

pub fn s(n: i64, d: i64) -> Seconds {
    Seconds::new(n, d).expect("seconds")
}

pub fn json(text: &str) -> Value {
    wb_base::parse(text).expect("json")
}

/// The C engine the parity suites hold against the others, on the compiler `WB_CC` names or the first found:
/// `WB_CC='clang -arch x86_64'` holds them on x86-64 under Rosetta, `WB_CC=gcc-14` on gcc.
#[allow(dead_code)]
pub fn c_backend() -> &'static dyn bench_lir::session::Backend {
    static C: std::sync::LazyLock<bench_child::CEngine> = std::sync::LazyLock::new(|| {
        bench_child::CEngine::discover()
            .unwrap_or_else(|e| panic!("{e}"))
            .cache_at(std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("wb-c"))
    });
    &*C
}
