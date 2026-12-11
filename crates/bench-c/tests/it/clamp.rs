//! `.clamped()` (the IR's `Clamp`) as emitted C: every operand type the checker lets one take
//! (`int in`, `f64 in`, `f32 in` ranges) at the operand values that are the edges — the bounds
//! themselves, one either side, `nan`, both infinities and `-0.0` — run in the LIR interpreter and
//! as C, at the default budget and with steps and cells cut one short; the two agree exactly, on
//! value bits and memory alike.

use crate::harness::{Case, parity};
use crate::run_common::{checked, lowered, tree};
use bench_rt::Budget;

const B: Budget = Budget {
    steps: 100_000,
    depth: 60,
    cells: 100_000,
};

/// `fn main() -> <range> { let a: <ty> = <v>\nreturn a.clamped() }`, the checker's own shape.
fn program(range: &str, ty: &str, v: &str) -> String {
    format!("fn main() -> {range} {{ let a: {ty} = {v}\nreturn a.clamped() }}")
}

#[test]
fn a_clamped_value_runs_in_c_exactly_as_the_interpreter_runs_it() {
    let mut srcs: Vec<String> = Vec::new();
    for range in ["int in -2147483648...2147483647", "int in -10...10", "int in 3...3"] {
        for x in [
            "-2147483648",
            "-1000",
            "-11",
            "-10",
            "0",
            "10",
            "11",
            "1000",
            "2147483647",
        ] {
            srcs.push(program(range, "int", x));
        }
    }
    for range in ["f64 in 0.0...1.0", "f64 in -2.5...2.5", "f64 in 0.0...0.0"] {
        for x in [
            "nan", "inf", "-inf", "-100.0", "-0.0", "0.0", "0.5", "1.0", "2.5", "100.0",
        ] {
            srcs.push(program(range, "f64", x));
        }
    }
    for range in ["f32 in -2.5...2.5", "f32 in 0.0...1.0"] {
        for x in ["nan", "inf", "-inf", "-3.0", "-0.0", "0.0", "0.25", "1.0", "2.5", "3.0"] {
            srcs.push(program(range, "f32", &format!("f32({x})")));
        }
    }
    // The per-frame shape: a clamp of a computed value inside a loop.
    srcs.push(
        "fn main() -> f64 in 0.0...100.0 { var s = 0.0\nvar k = 1.0\nfor i in 0 ..< 5 { k = k * 3.0 - 2.5\ns = s + f64(i) }\nreturn (k + s).clamped() }"
            .to_string(),
    );
    let mut run = 0;
    for src in &srcs {
        let c = checked(src);
        let ir = lowered(&c, "main").expect("lowers to the IR");
        let lir = bench_lir::lower::lower(&ir, &["main"]).expect("the clamp compiles");
        let fid = ir.entries.iter().find(|(n, _)| n == "main").expect("main").1;
        let abi = bench_lir::lower::entry_abi(&ir, fid).expect("abi");
        let res = (abi.args_size.next_multiple_of(16), abi.result_size);
        let counts = tree(&c, "main", Vec::new(), B).counts;
        let budgets = [
            B,
            Budget {
                steps: counts.steps.saturating_sub(1),
                ..B
            },
            Budget {
                cells: counts.cells.saturating_sub(1),
                ..B
            },
        ];
        let cases: Vec<Case> = budgets
            .iter()
            .map(|b| {
                let mut case = Case::new("entry$main", &[], *b);
                case.entry = Some(res);
                case
            })
            .collect();
        parity(&lir, &cases, &["-O0"], true);
        run += 1;
    }
    println!("{run} programs agree");
    assert_eq!(run, 78, "{run}");
}
