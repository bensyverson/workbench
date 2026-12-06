//! The measurement-only emitter switch (`Strip`): it drops the checked-arithmetic traps or the
//! budget charges so a timing can price them (interp-speed). Never a product mode.

use crate::common;

use bench_ir::SrcSpan;
use bench_lir::*;
use bench_rt::TrapKind;
use bench_wasm::{Strip, encode, encode_with};
use common::*;

/// A status function: a charge of a step, a checked add that traps on overflow, an index check.
fn program(with_ticks: bool, with_overflow: bool) -> Program {
    let mut p = Program::default();
    let site = p.add_site(Site {
        kinds: vec![TrapKind::Steps, TrapKind::Depth, TrapKind::Overflow, TrapKind::Index],
        at: SrcSpan::new(0, 0, 1),
        function: "f".into(),
    });
    let mut b = FuncBuilder::new("f", &[ScalarTy::I32], &[ScalarTy::I32], true);
    if with_ticks {
        b.emit(Stmt::Tick(site));
        b.emit(Stmt::Enter(site));
    }
    let sum = b.let_(ScalarTy::I32, Op::Bin(BinKind::Add, ScalarTy::I32, l(0), l(0)));
    if with_overflow {
        b.emit(Stmt::TrapIf {
            cond: sum.into(),
            kind: TrapKind::Overflow,
            site,
        });
    }
    b.emit(Stmt::TrapIf {
        cond: sum.into(),
        kind: TrapKind::Index,
        site,
    });
    if with_ticks {
        b.emit(Stmt::Leave);
    }
    b.emit(Stmt::Return(vec![sum.into()]));
    p.add_func(b.finish());
    p
}

const F: &[FuncId] = &[FuncId(0)];

#[test]
fn no_strip_is_the_plain_encoding() {
    let p = program(true, true);
    assert_eq!(encode_with(&p, F, Strip::NONE).unwrap(), encode(&p, F).unwrap());
}

#[test]
fn stripping_checks_drops_the_arithmetic_traps_and_keeps_the_rest() {
    let want = encode(&program(true, false), F).unwrap();
    let got = encode_with(&program(true, true), F, Strip::CHECKS).unwrap();
    assert_eq!(got, want);
    assert_ne!(
        got,
        encode(&program(true, true), F).unwrap(),
        "the switch changed something"
    );
}

#[test]
fn stripping_charges_drops_ticks_enters_and_leaves_and_keeps_the_checks() {
    let want = encode(&program(false, true), F).unwrap();
    let got = encode_with(&program(true, true), F, Strip::CHARGES).unwrap();
    assert_eq!(got, want);
}

#[test]
fn stripping_both_leaves_only_the_index_check() {
    let want = encode(&program(false, false), F).unwrap();
    assert_eq!(encode_with(&program(true, true), F, Strip::BOTH).unwrap(), want);
}
