//! Probes from the review of ace7bb6a: a trap in user code leaves a `HeldProgram` usable (it is an `Err`, not a panic,
//! so `with` puts the machine back), and a program kept across a trap keeps its constants.

use bench_check::check_source;
use bench_eval::{Budget, HeldProgram, Outcome, Val};

const SOURCE: &str = "bench 1
let base: int = 40
pub fn main(n: int) -> int { return base + n }
pub fn deep(n: int) -> int { return deep(n + 1) }
pub fn zero(n: int) -> int { return 1 / n }
";

#[test]
fn a_trap_in_user_code_leaves_the_held_program_usable() {
    let held = HeldProgram::new(check_source(SOURCE), Budget::default()).expect("builds");
    for hook in ["deep", "zero"] {
        let r = held.with(|p| p.call(hook, vec![Val::Int(0)]));
        assert!(!matches!(r, Ok(Outcome::Value(_))), "{hook} traps: {r:?}");
        match held.with(|p| p.call("main", vec![Val::Int(2)])) {
            Ok(Outcome::Value(v)) => assert_eq!(v.show(), "42", "after {hook}"),
            other => panic!("after {hook}: {other:?}"),
        }
    }
}
