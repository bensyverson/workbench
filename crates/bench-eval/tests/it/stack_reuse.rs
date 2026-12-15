//! A call runs on the calling thread when that thread was made by `run_on_stack` and has the stack
//! the call needs left, and on a thread of its own otherwise (leaf hkJuRT: a headless run of
//! 100,000 steps made 300,000 threads). A host function answers on the thread the interpreter
//! runs on, so its thread id shows where a call ran.

use crate::common;

use bench_check::{MemorySources, check_with_core};
use bench_eval::{Budget, Engine, HostCalls, NATIVE_STACK_CAP, Program, RunError, TrapKind, Val, run_on_stack};

use std::cell::RefCell;
use std::rc::Rc;
use std::thread::ThreadId;

/// Records the thread each `here()` call was answered on.
#[derive(Default)]
struct Spy {
    seen: RefCell<Vec<ThreadId>>,
}

impl HostCalls for Spy {
    fn handles(&self, name: &str) -> bool {
        name == "here"
    }
    fn call(&self, _name: &str, _args: &[Val]) -> Val {
        self.seen.borrow_mut().push(std::thread::current().id());
        Val::Int(0)
    }
}

const DECLS: &str = "fn here() -> int {}\n";
const SOURCE: &str = "bench 1
pub fn main() -> int { return here() }
";

/// Calls `main` `calls` times and gives the threads it was answered on, and the thread it was asked on.
fn threads_of_calls(calls: usize) -> (ThreadId, Vec<ThreadId>) {
    let ck = check_with_core("main.bench", SOURCE, &MemorySources::new(), DECLS);
    assert!(ck.ok(), "{:?}", ck.diagnostics);
    let spy = Rc::new(Spy::default());
    let mut p = Program::new(&ck, Budget::default()).expect("builds");
    p.set_host(spy.clone());
    for _ in 0..calls {
        p.call("main", vec![]).expect("runs");
    }
    let seen = spy.seen.borrow().clone();
    (std::thread::current().id(), seen)
}

#[test]
fn calls_on_a_session_thread_run_in_place() {
    let seen = run_on_stack(NATIVE_STACK_CAP + (64 << 20), || {
        let (asked, seen) = threads_of_calls(50);
        seen.into_iter().map(|t| t == asked).collect::<Vec<_>>()
    });
    assert_eq!(seen.len(), 50);
    assert!(
        seen.iter().all(|in_place| *in_place),
        "every call ran on the session thread: {seen:?}"
    );
}

#[test]
fn calls_on_an_ordinary_thread_still_get_a_thread_of_their_own() {
    let (asked, seen) = threads_of_calls(5);
    assert_eq!(seen.len(), 5);
    assert!(
        seen.iter().all(|t| *t != asked),
        "an ordinary caller's stack is not trusted"
    );
}

#[test]
fn a_session_thread_too_small_for_the_call_does_not_run_it_in_place() {
    let (asked, seen) = run_on_stack(1 << 20, || threads_of_calls(5));
    assert_eq!(seen.len(), 5);
    assert!(
        seen.iter().all(|t| *t != asked),
        "1 MiB cannot hold the default budget's depth"
    );
}

#[test]
fn the_depth_trap_is_the_same_in_place_and_not() {
    let run = || {
        let c =
            common::checked("fn deep(n: int) -> int { return 1 + deep(n + 1) }\nfn main() -> int { return deep(0) }");
        let mut p = Program::new(&c, Budget::default()).unwrap();
        let r = p.execute("main", Vec::new(), Budget::default());
        match r.result {
            Err(RunError::Trap(t)) => (t.kind == TrapKind::Depth, r.counts),
            other => panic!("{other:?}"),
        }
    };
    let apart = run();
    let in_place = run_on_stack(NATIVE_STACK_CAP + (64 << 20), run);
    assert!(apart.0);
    assert_eq!(apart, in_place, "the same trap and the same counts");
    assert_eq!(apart.1.depth, 372);
}

#[test]
fn a_panic_in_an_in_place_call_reaches_the_caller() {
    struct Boom;
    impl HostCalls for Boom {
        fn handles(&self, name: &str) -> bool {
            name == "here"
        }
        fn call(&self, _: &str, _: &[Val]) -> Val {
            panic!("boom from the host")
        }
    }
    let msg = run_on_stack(NATIVE_STACK_CAP + (64 << 20), || {
        let ck = check_with_core("main.bench", SOURCE, &MemorySources::new(), DECLS);
        let mut p = Program::new(&ck, Budget::default()).unwrap();
        p.set_host(Rc::new(Boom));
        let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| p.call("main", vec![])));
        match caught {
            Err(e) => e.downcast_ref::<&str>().map(|s| s.to_string()).unwrap_or_default(),
            Ok(_) => String::new(),
        }
    });
    assert_eq!(msg, "boom from the host");
}
