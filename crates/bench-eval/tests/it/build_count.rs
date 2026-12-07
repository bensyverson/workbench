//! The build counter: how many times this thread has built a Program, which the render check's tests read to show
//! that checking a view builds nothing.

use bench_check::check_source;
use bench_eval::{Budget, Program, builds_on_this_thread};

const SOURCE: &str = "bench 1
record State { n: int }
pub builder Counter { size: int }
pub language Counter {
  fn init(p: Counter) -> State { return State(n: 0) }
}
pub let a = Counter().size(1)
";

#[test]
fn each_build_of_a_program_counts_once_on_the_thread_that_made_it() {
    let c = check_source(SOURCE);
    assert!(c.ok(), "{:?}", c.diagnostics);
    let before = builds_on_this_thread();
    let _ = Program::build(&c, Budget::default()).expect("builds");
    assert_eq!(builds_on_this_thread(), before + 1);
    let _ = Program::new(&c, Budget::default()).expect("builds");
    assert_eq!(builds_on_this_thread(), before + 2);
    let t = std::thread::spawn(builds_on_this_thread).join().expect("thread");
    assert_eq!(t, 0, "another thread's builds are its own");
}
