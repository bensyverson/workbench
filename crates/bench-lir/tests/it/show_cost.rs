//! The cost of showing a structure against the size of what it holds (leaf 98NoBb): the parts'
//! texts go into one growing buffer, so showing a list of twice the items costs twice the time,
//! not four times.

use bench_lir::NoImports;
use bench_lir::codec::write_params;
use bench_lir::lir::Const;
use bench_lir::machine::Machine;
use bench_rt::Budget;
use std::time::Instant;

const B: Budget = Budget {
    steps: 1_000_000_000,
    depth: 100,
    cells: 1_000_000_000,
};

/// `over(xs)` of a list of `n` ints, built by a loop.
fn shown_list(n: usize) -> String {
    format!(
        "use view {{ over, Over }}\nfn main() -> Over {{\n  var xs: [int] = []\n  for i in 0 ..< {n} {{ xs.push(i) }}\n  return over(xs)\n}}\n"
    )
}

/// The wall time of the LIR engine's `main` over `shown_list(n)`.
fn show_time(n: usize) -> std::time::Duration {
    let full = format!("bench 1\n{}\n", shown_list(n));
    let c = bench_check::check_source(&full);
    assert!(c.ok(), "does not check");
    let ir = bench_ir::lower(&c, &["main"]).expect("the IR lowers");
    let lir = bench_lir::lower::lower(&ir, &["main"]).expect("the LIR lowers");
    let fid = ir.entries.iter().find(|(name, _)| name == "main").expect("main").1;
    let abi = bench_lir::lower::entry_abi(&ir, fid).expect("abi");
    let mut m = Machine::new(&lir);
    m.begin(B);
    assert!(write_params(&mut m, &lir, &[]).is_some());
    let res_off = abi.args_size.next_multiple_of(16);
    let base = m.region_mut().chunk(res_off + abi.result_size + 16).expect("a chunk");
    m.region_mut().write_u32(base, 0);
    let wrapper = lir.find_func("entry$main").expect("entry$main");
    let t = Instant::now();
    let run = m.call(
        wrapper,
        &[Const::I32(base as i32), Const::I32((base + res_off) as i32)],
        &mut NoImports,
    );
    let elapsed = t.elapsed();
    assert!(run.is_ok(), "{run:?}");
    elapsed
}

/// Twice the items costs at most a little over twice the time: a copy of the whole text per part
/// (the old `append`) makes the second doubling alone take 2.8 times the first at these sizes.
#[test]
fn timed_show_of_a_long_list_scales_linearly() {
    let small = show_time(16_000);
    let large = show_time(32_000);
    let ratio = large.as_secs_f64() / small.as_secs_f64().max(1e-9);
    assert!(
        ratio < 2.5,
        "showing 32,000 items took {large:?}, {ratio:.2} times 16,000's {small:?}"
    );
}

/// The text shown is the IR interpreter's, for a list far past one chunk.
#[test]
fn a_long_list_shows_as_the_interpreter_shows_it() {
    use crate::run_common::*;
    let src = shown_list(3_000);
    let c = bench_check::check_source(&format!("bench 1\n{src}\n"));
    assert!(c.ok(), "does not check");
    let p = lowered(&c, "main").unwrap_or_else(|e| panic!("{e}"));
    let want = ir(&c, &p, "main", Vec::new(), B);
    let got = crate::lir_common::lir_run(&c, &p, "main", Vec::new(), B).expect("compiles");
    assert!(
        crate::lir_common::agree_n(&want, &got),
        "  ir   {}\n  lir  {}",
        crate::lir_common::account_n(&want),
        crate::lir_common::account_n(&got)
    );
}
