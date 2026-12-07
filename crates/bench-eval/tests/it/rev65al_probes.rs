//! Probes from the review of host functions (rev65al).

use bench_check::{MemorySources, check_with_core};
use bench_eval::{Budget, HostCalls, Program, Val};
use std::cell::Cell;
use std::rc::Rc;

struct Counter(Cell<usize>);

impl HostCalls for Counter {
    fn handles(&self, name: &str) -> bool {
        name == "poke"
    }
    fn call(&self, _name: &str, _args: &[Val]) -> Val {
        self.0.set(self.0.get() + 1);
        Val::Str(Rc::new("p".to_string()))
    }
}

const DECLS: &str = "fn poke() -> String {}\n";

/// A top-level constant runs in `Program::new`, before `set_host`: a host call there must not be an internal error
/// or a panic.
#[test]
fn a_constant_that_calls_a_host_function_is_refused_or_answered() {
    let src = "bench 1\nlet z = poke()\npub fn main() -> String { return z }\n";
    let ck = check_with_core("main.bench", src, &MemorySources::new(), DECLS);
    if !ck.ok() {
        return;
    }
    let r = Program::new(&ck, Budget::default());
    if let Err(e) = r {
        assert!(!format!("{e:?}").contains("Internal"), "{e:?}");
    }
}

/// A host function called in a lambda reaches the host once per call.
#[test]
fn a_host_call_in_a_lambda_reaches_the_host() {
    let src = "bench 1\npub fn main() -> String {\n let xs = [1, 2, 3].map((n) => poke())\n return xs.join(\"\")\n}\n";
    let ck = check_with_core("main.bench", src, &MemorySources::new(), DECLS);
    assert!(ck.ok(), "{:?}", ck.diagnostics);
    let h = Rc::new(Counter(Cell::new(0)));
    let mut p = Program::new(&ck, Budget::default()).unwrap();
    p.set_host(h.clone());
    let _ = p.call("main", vec![]);
    assert_eq!(h.0.get(), 3);
}
