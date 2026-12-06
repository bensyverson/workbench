//! The module's shape: section order and contents, the imports and exports, a whole small module
//! as hex, the round trip through the test decoder, and the refusals.

use crate::common;

use bench_lir::*;
use bench_wasm::{BLOCK, ENV, EncodeError, MEMORY, encode};
use common::decode::{self, ImportKind};
use common::*;

fn twice() -> Program {
    let mut b = FuncBuilder::new("twice", &[I32], &[I32], false);
    let s = b.let_(I32, Op::Bin(BinKind::Add, I32, l(0), l(0)));
    b.emit(Stmt::Return(vec![s.into()]));
    single(b.finish())
}

#[test]
fn a_small_module_is_these_bytes() {
    let bytes = encode_ok(&twice(), &[FuncId(0)]);
    let want = "00 61 73 6d 01 00 00 00 \
        01 06 01 60 01 7f 01 7f \
        02 1c 02 03 65 6e 76 06 6d 65 6d 6f 72 79 02 00 00 03 65 6e 76 05 62 6c 6f 63 6b 03 7f 00 \
        03 02 01 00 \
        07 09 01 05 74 77 69 63 65 00 00 \
        0a 11 01 0f 01 01 7f 20 00 20 00 6a 21 01 20 01 0f 00 0b";
    assert_eq!(hex(&bytes), want);
}

#[test]
fn an_empty_program_is_the_header_and_the_two_imports() {
    let m = decode::decode(&encode_ok(&Program::default(), &[]));
    assert_eq!(m.sections, vec![2]);
    assert_eq!(m.imports.len(), 2);
}

#[test]
fn sections_come_in_the_standard_order_and_only_the_ones_used() {
    let m = decode::decode(&encode_ok(&twice(), &[FuncId(0)]));
    assert_eq!(m.sections, vec![1, 2, 3, 7, 10]);
    // No entries, no export section.
    let m = decode::decode(&encode_ok(&twice(), &[]));
    assert_eq!(m.sections, vec![1, 2, 3, 10]);
    for own in [4u8, 5, 6, 8, 9, 11, 12] {
        assert!(
            !m.sections.contains(&own),
            "section {own}: a table, memory, global, start, element or data"
        );
    }
}

#[test]
fn the_module_owns_no_memory_table_global_data_or_start() {
    let mut p = Program::default();
    let mut b = FuncBuilder::new("f", &[], &[], false);
    b.emit(Stmt::Fill {
        dst: Const::I32(16).into(),
        byte: Const::I32(0).into(),
        len: Const::I32(4).into(),
    });
    p.add_func(b.finish());
    let bytes = encode_ok(&p, &[FuncId(0)]);
    let m = decode::decode(&bytes);
    assert!(m.sections.iter().all(|s| [1, 2, 3, 7, 10].contains(s)));
}

#[test]
fn imports_are_memory_block_then_each_import_under_its_own_names() {
    let mut p = twice();
    p.add_import(Import {
        module: "env".into(),
        name: "bm_sin".into(),
        params: vec![F64],
        results: vec![F64],
        status: false,
    });
    p.add_import(Import {
        module: "env".into(),
        name: "rt_chunk".into(),
        params: vec![I32],
        results: vec![I32],
        status: false,
    });
    let m = decode::decode(&encode_ok(&p, &[]));
    let names: Vec<(&str, &str)> = m.imports.iter().map(|i| (i.module.as_str(), i.name.as_str())).collect();
    assert_eq!(
        names,
        [(ENV, MEMORY), (ENV, BLOCK), ("env", "bm_sin"), ("env", "rt_chunk")]
    );
    assert_eq!(m.imports[0].kind, ImportKind::Memory { min: 0, max: None });
    assert_eq!(
        m.imports[1].kind,
        ImportKind::Global {
            ty: 0x7f,
            mutable: false
        }
    );
    assert!(matches!(m.imports[2].kind, ImportKind::Func(_)));
    // An import's function type is its own.
    let ImportKind::Func(t) = m.imports[2].kind else {
        unreachable!()
    };
    assert_eq!(m.types[t as usize], (vec![0x7c], vec![0x7c]));
}

#[test]
fn types_are_shared_and_a_status_function_returns_the_status_first() {
    let mut p = Program::default();
    for (name, status) in [("a", false), ("b", false), ("c", true)] {
        let mut b = FuncBuilder::new(name, &[I32, F64], &[I64], status);
        b.emit(Stmt::Return(vec![Const::I64(1).into()]));
        p.add_func(b.finish());
    }
    let m = decode::decode(&encode_ok(&p, &[]));
    assert_eq!(
        m.types,
        vec![(vec![0x7f, 0x7c], vec![0x7e]), (vec![0x7f, 0x7c], vec![0x7f, 0x7e])]
    );
    assert_eq!(m.funcs, vec![0, 0, 1]);
}

#[test]
fn exports_are_the_entries_by_name_in_order() {
    let mut p = twice();
    let mut b = FuncBuilder::new("other", &[], &[], false);
    b.emit(Stmt::Return(vec![]));
    p.add_func(b.finish());
    let m = decode::decode(&encode_ok(&p, &[FuncId(1), FuncId(0)]));
    assert_eq!(m.exports, vec![("other".into(), 0, 1), ("twice".into(), 0, 0)]);
}

#[test]
fn function_indices_follow_the_function_imports() {
    let mut p = twice();
    p.add_import(Import {
        module: "env".into(),
        name: "g".into(),
        params: vec![],
        results: vec![],
        status: false,
    });
    let m = decode::decode(&encode_ok(&p, &[FuncId(0)]));
    // One function import, so function 0 is index 1.
    assert_eq!(m.exports, vec![("twice".into(), 0, 1)]);
}

#[test]
fn a_status_import_returns_its_status_first_and_a_call_passes_a_trap_up() {
    let mut p = Program::default();
    let imp = p.add_import(Import {
        module: "env".into(),
        name: "rt_prim".into(),
        params: vec![I32],
        results: vec![],
        status: true,
    });
    let mut b = FuncBuilder::new("f", &[I32], &[I32], true);
    let st = b.local(I32);
    b.emit(Stmt::Call {
        dsts: vec![st],
        callee: Callee::Import(imp),
        args: vec![l(0)],
    });
    b.emit(Stmt::Return(vec![st.into()]));
    p.add_func(b.finish());
    let m = decode::decode(&encode_ok(&p, &[FuncId(0)]));
    let ImportKind::Func(t) = m.imports[2].kind else {
        panic!("{:?}", m.imports[2].kind)
    };
    assert_eq!(m.types[t as usize], (vec![0x7f], vec![0x7f]), "(i32) -> (i32 status)");
    let ops: Vec<u16> = decode::instrs(&m.bodies[0].code).iter().map(|i| i.op).collect();
    // call, local.set status, then: local.get status, i32.const 2, i32.eq, if ... return.
    let at = ops.iter().position(|o| *o == 0x10).expect("a call");
    assert_eq!(&ops[at..at + 6], &[0x10, 0x21, 0x20, 0x41, 0x46, 0x04], "{ops:x?}");
}

#[test]
fn what_the_encoder_wrote_decodes_and_re_encodes_to_the_same_bytes() {
    let mut p = twice();
    let mut b = FuncBuilder::new("g", &[I32, F64], &[F64], false);
    b.block(|b, out| {
        b.loop_(|b, top| {
            b.emit(Stmt::BrIf { cond: l(0), label: out });
            b.emit(Stmt::BrTable {
                index: l(0),
                labels: vec![top, out],
                default: out,
            });
        });
    });
    b.emit(Stmt::Return(vec![Const::F64(0.5).into()]));
    p.add_func(b.finish());
    let m = decode::decode(&encode_ok(&p, &[]));
    for body in &m.bodies {
        let is = decode::instrs(&body.code);
        assert_eq!(decode::bytes_of(&is), body.code);
        assert_eq!(is.last().map(|i| i.op), Some(0x0b));
    }
}

#[test]
fn the_prelude_encodes_and_its_functions_decode() {
    let mut p = Program {
        heaps: vec![Heap {
            ty: bench_ir::TypeId(0),
            kind: HeapKind::Box {
                at: 8,
                size: 24,
                value: Shape::Fields(vec![]),
            },
        }],
        ..Program::default()
    };
    add_prelude(&mut p).unwrap();
    let m = decode::decode(&encode_ok(&p, &[]));
    assert_eq!(m.bodies.len(), p.funcs.len());
    for body in &m.bodies {
        assert_eq!(decode::bytes_of(&decode::instrs(&body.code)), body.code);
    }
    // The prelude's own import is the only function import.
    assert_eq!(m.imports.len(), 3);
}

#[test]
fn a_function_with_no_locals_beyond_params_has_an_empty_local_vector() {
    let m = decode::decode(&encode_ok(&twice(), &[]));
    assert_eq!(m.bodies[0].locals, vec![(1, 0x7f)]);
    let mut b = FuncBuilder::new("f", &[I32], &[], false);
    b.emit(Stmt::Return(vec![]));
    let m = decode::decode(&encode_ok(&single(b.finish()), &[]));
    assert!(m.bodies[0].locals.is_empty());
}

#[test]
fn an_unverified_program_is_refused_with_its_findings() {
    let mut b = FuncBuilder::new("f", &[I32], &[I32], false);
    b.emit(Stmt::Return(vec![Const::F64(1.0).into()]));
    match encode(&single(b.finish()), &[]) {
        Err(EncodeError::Unverified(f)) => assert!(!f.is_empty()),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_missing_entry_or_a_duplicate_export_is_refused() {
    let p = twice();
    assert_eq!(encode(&p, &[FuncId(9)]), Err(EncodeError::BadEntry(FuncId(9))));
    assert_eq!(
        encode(&p, &[FuncId(0), FuncId(0)]),
        Err(EncodeError::DuplicateExport("twice".into()))
    );
}

#[test]
fn control_nested_to_the_limit_encodes_on_a_small_stack_and_past_it_is_refused() {
    fn nested(depth: usize) -> Program {
        let mut b = FuncBuilder::new("f", &[], &[], false);
        fn go(b: &mut FuncBuilder, n: usize) {
            if n > 0 {
                b.block(|b, _| go(b, n - 1));
            }
        }
        go(&mut b, depth);
        single(b.finish())
    }
    // Building the program recurses too, so it runs on a big stack; the encoder runs on 512 KiB,
    // in an unoptimized build: its recursion is bounded by MAX_NEST and must fit.
    let (deep, too_deep) = std::thread::Builder::new()
        .stack_size(64 << 20)
        .spawn(|| (nested(MAX_NEST), nested(MAX_NEST + 1)))
        .unwrap()
        .join()
        .unwrap();
    let r = std::thread::Builder::new()
        .stack_size(512 << 10)
        .spawn(move || {
            (
                encode(&deep, &[]).is_ok(),
                matches!(encode(&too_deep, &[]), Err(EncodeError::Unverified(_))),
            )
        })
        .unwrap()
        .join()
        .unwrap();
    assert_eq!(r, (true, true));
}

#[test]
fn a_large_program_has_multi_byte_counts_and_indices() {
    let mut p = Program::default();
    for i in 0..300 {
        let mut b = FuncBuilder::new(&format!("f{i}"), &[], &[], false);
        for _ in 0..3 {
            b.let_(I32, Op::Move(Const::I32(70_000).into()));
        }
        p.add_func(b.finish());
    }
    let entries: Vec<FuncId> = (0..300).map(FuncId).collect();
    let m = decode::decode(&encode_ok(&p, &entries));
    assert_eq!(m.funcs.len(), 300);
    assert_eq!(m.bodies.len(), 300);
    assert_eq!(m.exports[299], ("f299".into(), 0, 299));
    // i32.const 70000 is three bytes of LEB.
    assert_eq!(m.bodies[0].code[..5], [0x41, 0xf0, 0xa2, 0x04, 0x21]);
}
