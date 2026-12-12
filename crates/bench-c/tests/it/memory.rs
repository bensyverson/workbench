//! Running out of linear memory is the trap `memory`, at the site of the Bench operation that needed
//! the memory (LANGUAGE.md `[decide.trap-names]`): a list that grows, and a string that grows, under a
//! memory limit small enough to reach, in the interpreter and as C. The two agree on the trap record,
//! its site, the counts and the memory hash. The tree walker and the IR interpreter have no memory
//! model, so they are excused from this one trap (decision 6 of
//! `project/2026-12-10-target-profiles-design.md`): the test says so where it runs them.

use crate::harness::{Case, End, interpret, parity};
use crate::run_common::{checked, ir, lowered, tree};
use bench_lir::run_block as rb;
use bench_rt::{Budget, TrapKind};

pub(crate) const B: Budget = Budget {
    steps: 10_000_000,
    depth: 60,
    cells: 10_000_000,
};

/// A limit past the run's fixed memory and its first chunks, short of what the loop wants.
pub(crate) const LIMIT: u32 = 48 << 10;

pub(crate) const LIST: &str =
    "fn main() -> int {\n  var xs: [int] = []\n  for i in 0 ..< 100000 {\n    xs.push(i)\n  }\n  return xs.count\n}\n";
pub(crate) const STRING: &str = "fn main() -> int {\n  var s = \"\"\n  for i in 0 ..< 10000 {\n    s = s + \"abcdefgh\"\n  }\n  return s.chars.count\n}\n";

/// The span of `needle` in `src`, as a site holds it.
pub(crate) fn span_of(src: &str, needle: &str) -> (usize, usize) {
    let start = src.find(needle).expect("needle");
    (start, start + needle.len())
}

fn check(src: &str, needle: &str) {
    let c = checked(src);
    let p = lowered(&c, "main").expect("lowers");
    let lir = bench_lir::lower::lower(&p, &["main"]).expect("compiles");
    let fid = p.entries.iter().find(|(n, _)| n == "main").expect("main").1;
    let abi = bench_lir::lower::entry_abi(&p, fid).expect("abi");
    let mut case = Case::new("entry$main", &[], B);
    case.entry = Some((abi.args_size.next_multiple_of(16), abi.result_size));
    case.limit = LIMIT;

    let want = interpret(&lir, &case);
    assert_eq!(want.end, End::Trap, "{needle}: the interpreter traps");
    let (kind, site) = want.trap.expect("a trap record");
    assert_eq!(rb::trap_kind(kind), Some(TrapKind::Memory), "{needle}: the trap's kind");
    let at = &lir.sites[site as usize].at;
    let (from, to) = span_of(&format!("bench 1\n{src}"), needle);
    assert_eq!((at.range.start, at.range.end), (from, to), "{needle}: the trap's site");
    assert!(
        want.counts.0 > 1000,
        "{needle}: it ran a while first: {:?}",
        want.counts
    );
    parity(&lir, std::slice::from_ref(&case), &["-O0"], true);

    // The exception, and only it: the tree walker and the IR interpreter have no memory model, so
    // the same program ends as it would with all the memory it wants.
    let roomy = tree(&c, "main", Vec::new(), B);
    assert!(
        roomy.result.is_ok(),
        "{needle}: bench-eval has no memory limit: {:?}",
        roomy.result
    );
    let roomy_ir = ir(&c, &p, "main", Vec::new(), B);
    assert!(
        roomy_ir.result.is_ok(),
        "{needle}: the IR interpreter has no memory limit: {:?}",
        roomy_ir.result
    );
    // Under the default limit the interpreter runs it to the end, as C does.
    let mut free = case.clone();
    free.limit = crate::harness::LIMIT;
    assert_eq!(interpret(&lir, &free).end, End::Value, "{needle}: room enough");
    parity(&lir, &[free], &["-O0"], true);
}

#[test]
fn a_list_that_outgrows_the_memory_limit_traps_memory_at_its_push_in_the_interpreter_and_in_c() {
    check(LIST, "xs.push(i)");
}

#[test]
fn a_string_that_outgrows_the_memory_limit_traps_memory_at_its_concatenation_in_the_interpreter_and_in_c() {
    check(STRING, "s + \"abcdefgh\"");
}
