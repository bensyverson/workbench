//! Review probes of the stripped budgets: a program that the cells budget stops at Keep for being too
//! big must still stop (as a memory trap, never a value or a crash) when the accounting is left out.

use crate::harness::{Case, End, interpret, stripped_runs};
use bench_rt::{Budget, TrapKind};

fn run_source(
    src: &str,
    func: &str,
    cells: u64,
    limit: u32,
) -> (crate::harness::Outcome, Vec<(String, Vec<crate::harness::Outcome>)>) {
    let c = crate::run_common::checked(src);
    let p = crate::run_common::lowered(&c, func).expect("lowers");
    let lir = bench_lir::lower::lower(&p, &[func]).expect("compiles");
    let fid = p.entries.iter().find(|(n, _)| n == func).expect("entry").1;
    let abi = bench_lir::lower::entry_abi(&p, fid).expect("abi");
    let mut case = Case::new(
        &format!("entry${func}"),
        &[],
        Budget {
            steps: 100_000_000,
            depth: 60,
            cells,
        },
    );
    case.entry = Some((abi.args_size.next_multiple_of(16), abi.result_size));
    case.limit = limit;
    let want = interpret(&lir, &case);
    let gots = stripped_runs(
        &lir,
        &[case],
        &["-O0", "-fsanitize=address,undefined", "-fno-sanitize-recover=all"],
    );
    (want, gots)
}

/// Sizes whose byte count wraps a u32 (n * 8 for n >= 2^29) or a u64 operand: the cells budget stops them
/// at Keep; stripped, the allocator's limit must.
#[test]
fn a_list_too_big_for_the_cells_budget_is_still_refused_when_the_budget_is_stripped() {
    for n in [
        1i64 << 20,
        1 << 28,
        1 << 29,
        (1 << 29) + 1,
        1 << 30,
        (1 << 31) - 1,
        (1 << 31) - 8,
        1_500_000_000,
    ] {
        let src = format!("fn main() -> int {{\n  let xs = List({n}, (i) => i)\n  return xs.count\n}}\n");
        let (want, gots) = run_source(&src, "main", 1_000_000, 48 << 10);
        assert_eq!(want.end, End::Trap, "n {n}: Keep traps");
        let (kind, _) = want.trap.expect("trap");
        assert_eq!(bench_lir::run_block::trap_kind(kind), Some(TrapKind::Cells), "n {n}");
        for (name, got) in gots {
            let g = &got[0];
            assert_eq!(
                g.end,
                End::Trap,
                "{name} n {n}: stripped must not return a value ({:?})",
                g.values
            );
            let (k, _) = g.trap.expect("trap record");
            assert_eq!(
                bench_lir::run_block::trap_kind(k),
                Some(TrapKind::Memory),
                "{name} n {n}: the memory trap"
            );
        }
    }
}

#[test]
fn a_string_or_list_sum_too_big_for_the_cells_budget_is_refused_stripped() {
    let src = "fn main() -> int {\n  var s = \"abcdefgh\"\n  for i in 0 ..< 40 {\n    s = s + s\n  }\n  return 1\n}\n";
    let (want, gots) = run_source(src, "main", 1_000_000, 48 << 10);
    assert_eq!(want.end, End::Trap);
    for (name, got) in gots {
        assert_eq!(got[0].end, End::Trap, "{name}: {:?}", got[0].values);
    }
}
