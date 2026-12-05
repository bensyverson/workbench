//! rev47 (leaf nyE9h1): the cell budget has to stop an operation before it allocates what it
//! would charge, not after. One test, in its own binary, so the allocator's peak is this run's.

// A counting allocator is the only way to see peak memory without a platform call; it forwards
// to `System` and does nothing else.
#![allow(unsafe_code)]

use bench_check::check_source;
use bench_eval::{Budget, Outcome, Program, RunError};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

struct Peak;
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

// SAFETY: forwards to the system allocator and only counts bytes.
unsafe impl GlobalAlloc for Peak {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let now = LIVE.fetch_add(l.size(), Ordering::SeqCst) + l.size();
        PEAK.fetch_max(now, Ordering::SeqCst);
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size(), Ordering::SeqCst);
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, new: usize) -> *mut u8 {
        if new > l.size() {
            let now = LIVE.fetch_add(new - l.size(), Ordering::SeqCst) + new - l.size();
            PEAK.fetch_max(now, Ordering::SeqCst);
        } else {
            LIVE.fetch_sub(l.size() - new, Ordering::SeqCst);
        }
        unsafe { System.realloc(p, l, new) }
    }
}

#[global_allocator]
static A: Peak = Peak;

/// Runs `main` under a 1,000,000-cell budget; returns the trap code and the extra bytes the run
/// held at its peak.
fn run(src: &str) -> (String, usize) {
    let c = check_source(&format!("bench 1\n{src}\n"));
    assert!(c.ok(), "does not check: {:?}", c.diagnostics);
    let budget = Budget {
        cells: 1_000_000,
        ..Budget::default()
    };
    let mut p = Program::new(&c, budget).unwrap();
    let base = LIVE.load(Ordering::SeqCst);
    PEAK.store(base, Ordering::SeqCst);
    let r = p.call("main", Vec::new());
    let extra = PEAK.load(Ordering::SeqCst).saturating_sub(base);
    match r {
        Err(RunError::Trap(t)) => (t.kind.code().to_string(), extra),
        Ok(Outcome::Value(v)) => (format!("value {}", v.show()), extra),
        other => (format!("{other:?}"), extra),
    }
}

#[test]
fn an_operation_over_the_cell_budget_stops_before_it_allocates_the_result() {
    // Each would make ~100M items or code points (hundreds of MB to GB) if it ran to its charge.
    let cases = [
        (
            "replace",
            "fn main() -> int { let s = \"a\".repeat(100000)\nlet t = \"b\".repeat(1000)\nreturn s.replace(\"a\", t).chars.count }",
        ),
        (
            "join",
            "fn main() -> int { let sep = \"b\".repeat(1000)\nlet xs = List(100000, (i) => \"a\")\nreturn xs.join(sep).chars.count }",
        ),
        (
            "flatMap",
            "fn main() -> int { let big = List(1000, (i) => i)\nlet xs = List(100000, (i) => i)\nreturn xs.flatMap((x) => big).count }",
        ),
    ];
    let mut report = Vec::new();
    for (name, src) in cases {
        let (code, extra) = run(src);
        report.push(format!("{name}: {code}, {} MB", extra >> 20));
        assert_eq!(code, "cells", "{name}");
        assert!(extra < (48 << 20), "{name} held {} MB before it trapped", extra >> 20);
    }
    println!("{}", report.join("\n"));
}
