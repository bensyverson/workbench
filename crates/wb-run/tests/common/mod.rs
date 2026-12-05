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
