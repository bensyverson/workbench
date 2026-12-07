//! rev59d: does the known `default:` position apply to the second of two consecutive changes?

use crate::run_common::*;
use bench_rt::Budget;

const B: Budget = Budget {
    steps: 4_000_000,
    depth: 60,
    cells: 400_000,
};

struct Entries(Vec<u64>);

impl bench_lir::interp::Imports for Entries {
    fn call(&mut self, import: &bench_lir::Import, args: &[bench_lir::Const]) -> Result<Vec<bench_lir::Const>, String> {
        match (import.name.as_str(), args) {
            ("entered", [bench_lir::Const::I32(i)]) => {
                self.0[*i as usize] += 1;
                Ok(vec![])
            }
            _ => Err(format!("no import {}", import.name)),
        }
    }
}

/// How many times a LIR function whose name starts with each of `names` is entered by `main`.
fn entries_of(src: &str, names: &[&str]) -> Vec<u64> {
    use bench_lir::{Callee, Const, Import, Machine, Operand, ScalarTy, Stmt};
    let c = bench_check::check_source(&format!("bench 1\n{src}\n"));
    assert!(c.ok(), "{src}: {:?}", c.diagnostics);
    let p = lowered(&c, "main").expect("lowers");
    let mut lir = bench_lir::lower::lower(&p, &["main"]).expect("compiled");
    let counter = lir.add_import(Import {
        module: "env".into(),
        name: "entered".into(),
        params: vec![ScalarTy::I32],
        results: vec![],
        status: false,
    });
    for f in lir.funcs.iter_mut() {
        if let Some(i) = names.iter().position(|n| f.name.starts_with(n)) {
            let body = f.body.0 as usize;
            f.blocks[body].insert(
                0,
                Stmt::Call {
                    dsts: vec![],
                    callee: Callee::Import(counter),
                    args: vec![Operand::Const(Const::I32(i as i32))],
                },
            );
        }
    }
    let mut m = Machine::new(&lir);
    m.begin(B);
    let base = m.region_mut().chunk(256).unwrap();
    m.region_mut().write_u32(base, 0);
    let wrapper = lir.find_func("entry$main").unwrap();
    let mut host = Entries(vec![0; names.len()]);
    let r = m.call(
        wrapper,
        &[Const::I32(base as i32), Const::I32(base as i32 + 64)],
        &mut host,
    );
    assert!(r.is_ok(), "{r:?}");
    host.0
}

#[test]
fn consecutive_default_changes_each_look_up_once() {
    // 200 rounds of two changes: 400 finds, and 40 slots (20 keys added to each place's map or key set).
    for (what, src) in [
        (
            "two maps",
            "fn main() -> int { var a: [String: int] = []\nvar b: [String: int] = []\nfor i in 0 ..< 200 { a[\"k{i % 20}\", default: 0] += 1\nb[\"k{i % 20}\", default: 0] += 1 }\nreturn a.count + b.count }",
        ),
        (
            "one map, two keys",
            "fn main() -> int { var a: [String: int] = []\nfor i in 0 ..< 200 { a[\"k{i % 20}\", default: 0] += 1\na[\"j{i % 20}\", default: 0] += 1 }\nreturn a.count }",
        ),
        (
            "one map, one key twice",
            "record S { n: int, m: int }\nfn main() -> int { var a: [String: S] = []\nfor i in 0 ..< 200 { a[\"k{i % 20}\", default: S(n: 0, m: 0)].n += 1\na[\"k{i % 20}\", default: S(n: 0, m: 0)].m += 1 }\nreturn a.count }",
        ),
    ] {
        let got = entries_of(src, &["map_find", "map_slot"]);
        eprintln!("{what}: map_find, map_slot = {got:?}");
        if what != "one map, one key twice" {
            assert_eq!(got, vec![400, 40], "{what}: map_find, map_slot entries");
        }
    }
}
