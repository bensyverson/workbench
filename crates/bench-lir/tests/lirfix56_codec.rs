//! lirfix56 (bYGEB0): the codec's write shares what the host shares. A host argument that is a
//! 40-level doubling DAG (each level holds the level below twice) is 41 values, and writing one
//! fresh block per reference would be 2^40 of them. Each shared block is written once and counted
//! once per reference, so dropping the root frees all of them.

use bench_check::{DeclRef, FileId};
use bench_ir::{Case, Field, Program, TypeId};
use bench_lir::codec::Codec;
use bench_lir::lower::probe_key_hash;
use bench_lir::{Const, Machine, NoImports, layout};
use bench_rt::{Budget, Rec, Val};
use std::rc::Rc;

const T: DeclRef = DeclRef {
    file: FileId(0),
    index: 3,
};

fn case(index: u32, fields: Vec<Val>) -> Val {
    Val::Case(Rc::new(Rec { decl: T, index, fields }))
}

/// `T { leaf, node(l: T, r: T) }`, a boxed type, and a machine over a program that has its heap.
fn setup() -> (Program, TypeId, bench_lir::Program) {
    let mut ir = Program::default();
    let u = ir.types.declare_union(T, "T");
    ir.types.define_cases(
        u,
        vec![
            Case::new("leaf", vec![]),
            Case::new("node", vec![Field::new("l", u), Field::new("r", u)]),
        ],
    );
    let (prog, _) = probe_key_hash(&ir, u).expect("a type that hashes");
    (ir, u, prog)
}

/// A value that shares each level twice, `n` levels deep.
fn doubling(n: usize) -> Val {
    let mut v = case(0, vec![]);
    for _ in 0..n {
        v = case(1, vec![v.clone(), v]);
    }
    v
}

#[test]
fn a_doubling_dag_written_by_the_host_is_written_once_per_level() {
    let (ir, ty, prog) = setup();
    let mut m = Machine::new(&prog).with_memory_limit(8 << 20);
    m.begin(Budget {
        steps: 100_000_000,
        depth: 100,
        cells: 100_000_000,
    });
    let size = layout(&ir.types, ty).unwrap().size;
    let at = m.region_mut().chunk(size + 16).unwrap();
    let codec = Codec {
        types: &ir.types,
        params: &[],
    };
    codec
        .write(&mut m, ty, &doubling(40), at)
        .expect("written within 8 MiB: one box per level, not per path");
    assert_eq!(m.region().live_blocks(), 41, "one box per level and the leaf");

    // Each reference counts: dropping the one the host holds frees every level.
    let root = m.region().load(bench_lir::Mem::I32, at).unwrap() as i32;
    let heap = prog.heaps.iter().position(|h| h.ty == ty).expect("T has a heap") as i32;
    let drop = m.runtime_ids().expect("prelude").drop;
    let r = m.call(drop, &[Const::I32(root), Const::I32(heap)], &mut NoImports);
    assert!(r.is_ok(), "{r:?}");
    assert_eq!(m.region().live_blocks(), 0, "a count was short or long");

    // What was written reads back with its sharing (and a small value as itself).
    let mut m = Machine::new(&prog).with_memory_limit(8 << 20);
    m.begin(Budget::default());
    let at = m.region_mut().chunk(size + 16).unwrap();
    let v = doubling(3);
    codec.write(&mut m, ty, &v, at).unwrap();
    let back = codec.read(&m, ty, at).expect("read");
    assert!(bench_rt::val_eq(&v, &back), "{v:?} != {back:?}");
}

#[test]
fn a_string_the_host_shares_is_one_block_counted_per_reference() {
    let mut ir = Program::default();
    let s = ir.types.str_();
    let list = ir.types.list(s, None);
    let (prog, _) = probe_key_hash(&ir, list).expect("a type that hashes");
    let mut m = Machine::new(&prog);
    m.begin(Budget::default());
    let at = m.region_mut().chunk(32).unwrap();
    let word = Val::str("shared");
    let v = Val::list(vec![word.clone(), word.clone(), Val::str("other"), word]);
    let codec = Codec {
        types: &ir.types,
        params: &[],
    };
    codec.write(&mut m, list, &v, at).expect("written");
    assert_eq!(m.region().live_blocks(), 3, "the list, `shared` once, `other`");
    let root = m.region().load(bench_lir::Mem::I32, at).unwrap() as i32;
    let back = codec.read(&m, list, at).expect("read");
    assert!(bench_rt::val_eq(&v, &back));
    let heap = prog.heaps.iter().position(|h| h.ty == list).expect("a heap") as i32;
    let drop = m.runtime_ids().expect("prelude").drop;
    m.call(drop, &[Const::I32(root), Const::I32(heap)], &mut NoImports)
        .unwrap();
    assert_eq!(m.region().live_blocks(), 0);
}
