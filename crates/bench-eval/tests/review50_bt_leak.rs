//! rev50-bt: a chain evaluated at run time must not leave anything behind. Own binary, so the
//! counting allocator sees only this run.
#![allow(unsafe_code)]

use bench_check::{MemorySources, check};
use bench_eval::{Budget, Program, Val};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

struct Count;
static LIVE: AtomicUsize = AtomicUsize::new(0);

// SAFETY: forwards to the system allocator and only counts bytes.
unsafe impl GlobalAlloc for Count {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        LIVE.fetch_add(l.size(), Ordering::SeqCst);
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size(), Ordering::SeqCst);
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, new: usize) -> *mut u8 {
        if new > l.size() {
            LIVE.fetch_add(new - l.size(), Ordering::SeqCst);
        } else {
            LIVE.fetch_sub(l.size() - new, Ordering::SeqCst);
        }
        unsafe { System.realloc(p, l, new) }
    }
}

#[global_allocator]
static A: Count = Count;

const M: &str = "bench 1
pub builder Strip { level: f64 = 1.0, mute: bool = false, tag: [String] }
pub builder Mix { title: String }
record State { n: int }
pub language Mix {
  fn init(p: Mix) -> State { return State(n: 0) }
  fn text(st: State, p: Mix) -> String {
    let s = Strip().level(2.0).mute(true).tag(\"a\").tag(\"b\")
    return \"{s.tag.count}\"
  }
}
";

const MAIN: &str = "bench 1
use \"m.bench\" { Mix }
pub let a = Mix().title(\"a\")
";

/// Each `text` call builds a four-step chain and drops it: live bytes after 20,000 calls must not
/// grow with the calls (the site table of `Machine` keeps one entry per step, forever).
#[test]
#[ignore = "red probe: SAyiir"]
fn red_probe_run_time_chain_does_not_leak() {
    let sources = MemorySources::new().with_file("m.bench", M);
    let ck = check("main.bench", MAIN, &sources);
    assert!(ck.ok(), "{:?}", ck.diagnostics);
    let ck = Box::leak(Box::new(ck));
    let built = Program::build(ck, Budget::default()).ok().unwrap();
    let mut program = built.program;
    let p = program.program_value("a").cloned().unwrap();
    let st = bench_eval::Outcome::Value(Val::Unit);
    let _ = st;
    let st = match program.hook("init", vec![p.clone()]).unwrap().outcome {
        bench_eval::Outcome::Value(v) => v,
        _ => panic!("init failed"),
    };
    program.hook("text", vec![st.clone(), p.clone()]).unwrap();
    let before = LIVE.load(Ordering::SeqCst);
    for _ in 0..20_000 {
        program.hook("text", vec![st.clone(), p.clone()]).unwrap();
    }
    let grew = LIVE.load(Ordering::SeqCst) as i64 - before as i64;
    let _ = Val::Unit;
    assert!(grew < 64 * 1024, "live bytes grew by {grew} over 20000 calls");
}
