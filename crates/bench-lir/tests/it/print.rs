//! The printer: a program using every node kind and the prelude against text goldens read by hand
//! (`BLESS_GOLDEN=1` rewrites them), and a bad id printed rather than a panic.

use crate::common;

use bench_ir::{IntTy, TypeTable};
use bench_lir::print::print_program;
use bench_lir::verify::verify;
use bench_lir::*;
use bench_rt::TrapKind;
use common::*;

fn golden(name: &str, text: &str) {
    let path = format!("{}/tests/golden/{name}", env!("CARGO_MANIFEST_DIR"));
    if std::env::var("BLESS_GOLDEN").is_ok() {
        std::fs::write(&path, text).unwrap();
    }
    let want = std::fs::read_to_string(&path).unwrap_or_default();
    assert_eq!(
        text, want,
        "{name} differs; read the new text by hand, then BLESS_GOLDEN=1"
    );
}

/// One function holding every statement and operation kind, on a program with the prelude.
fn every_node() -> Program {
    let mut t = TypeTable::new();
    let i32_ = t.int(IntTy::I32);
    let xs = t.list(i32_, None);
    let mut p = Program {
        heaps: heap_table(&t, &[xs]).unwrap(),
        ..Program::default()
    };
    let s = site(
        &mut p,
        &[
            TrapKind::Steps,
            TrapKind::Depth,
            TrapKind::Cells,
            TrapKind::Index,
            TrapKind::Memory,
        ],
        5,
        "every",
    );
    p.add_import(Import {
        module: "bench_math".into(),
        name: "sin".into(),
        params: vec![F64],
        results: vec![F64],
        status: false,
    });
    let mut b = FuncBuilder::new("every", &[I32, F64], &[I32], true);
    let (x, y) = (b.param(0), b.param(1));
    b.emit(Stmt::Tick(s));
    b.emit(Stmt::Enter(s));
    let a = b.let_(I32, Op::Bin(BinKind::Add, I32, x.into(), i32c(1)));
    let z = b.let_(I32, Op::Un(UnKind::Eqz, I32, a.into()));
    let f = b.let_(
        F32,
        Op::Convert {
            from: F64,
            to: F32,
            signed: true,
            a: y.into(),
        },
    );
    let r = b.let_(
        I64,
        Op::Reinterpret {
            from: F64,
            a: Operand::Const(Const::F64(f64::NAN)),
        },
    );
    let sel = b.let_(
        I32,
        Op::Select {
            cond: z.into(),
            a: a.into(),
            b: i32c(-2),
        },
    );
    let rbk = b.let_(I32, Op::RunBlock);
    let sn = b.local(F64);
    b.emit(Stmt::Call {
        dsts: vec![sn],
        callee: Callee::Import(ImportId(0)),
        args: vec![y.into()],
    });
    let p0 = b.local(I32);
    b.emit(Stmt::Alloc {
        dst: p0,
        size: i32c(16),
    });
    b.emit(Stmt::Store {
        mem: Mem::F32,
        addr: p0.into(),
        offset: 4,
        value: f.into(),
    });
    let ld = b.let_(
        I32,
        Op::Load {
            mem: Mem::I16S,
            addr: p0.into(),
            offset: 4,
        },
    );
    b.emit(Stmt::Copy {
        dst: p0.into(),
        src: rbk.into(),
        len: i32c(0),
    });
    b.emit(Stmt::Fill {
        dst: p0.into(),
        byte: i32c(0),
        len: i32c(0),
    });
    b.emit(Stmt::Dup(p0.into()));
    let q = b.local(I32);
    b.emit(Stmt::Unique {
        dst: q,
        value: p0.into(),
        heap: HeapId(0),
    });
    b.emit(Stmt::Drop {
        value: q.into(),
        heap: HeapId(0),
    });
    b.emit(Stmt::Drop {
        value: p0.into(),
        heap: HeapId(0),
    });
    b.emit(Stmt::Charge { n: i32c(2), site: s });
    b.emit(Stmt::Reserve { n: ld.into(), site: s });
    b.emit(Stmt::Hold);
    b.emit(Stmt::Settle(s));
    b.emit(Stmt::Site(s));
    b.emit(Stmt::TrapIf {
        cond: z.into(),
        kind: TrapKind::Index,
        site: s,
    });
    b.block(|b, out| {
        b.loop_(|b, top| {
            b.emit(Stmt::BrIf {
                cond: sel.into(),
                label: out,
            });
            b.emit(Stmt::BrTable {
                index: x.into(),
                labels: vec![out],
                default: top,
            });
        });
    });
    b.if_else(
        z,
        |b| {
            b.emit(Stmt::Leave);
            b.emit(Stmt::Fail(vec![i32c(7)]));
        },
        |b| {
            b.block(|b, l| b.emit(Stmt::Br(l)));
        },
    );
    let _ = r;
    b.emit(Stmt::Leave);
    b.emit(Stmt::Return(vec![sel.into()]));
    p.funcs.insert(0, b.finish());
    // The prelude's function ids follow the user's; added after so they are right.
    add_prelude(&mut p).unwrap();
    p
}

#[test]
fn every_node_kind_prints_to_its_golden_and_verifies() {
    let p = every_node();
    assert_eq!(verify(&p), vec![]);
    golden("every_node.txt", print_program(&p).split("fn f1 ").next().unwrap_or(""));
}

#[test]
fn the_prelude_prints_to_its_golden() {
    let mut t = TypeTable::new();
    let s = t.str_();
    let names = t.list(s, None);
    let opt = t.opt(names);
    let mut p = Program {
        heaps: heap_table(&t, &[opt]).unwrap(),
        ..Program::default()
    };
    add_prelude(&mut p).unwrap();
    golden("prelude.txt", &print_program(&p));
}

#[test]
fn printing_is_deterministic_and_never_panics() {
    let p = every_node();
    assert_eq!(print_program(&p), print_program(&p.clone()));
    let mut bad = p.clone();
    if let Some(Stmt::Block { body, .. }) = bad.funcs[0].blocks[0]
        .iter_mut()
        .find(|s| matches!(s, Stmt::Block { .. }))
    {
        *body = BlockId(999);
    }
    assert!(print_program(&bad).contains("b?999"));
}
