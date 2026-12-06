//! Memory operations and the prelude (allocator, dup, drop, unique, growth) run by the
//! interpreter, with the live-block counter back at zero after each run.

use crate::common;

use bench_check::{DeclRef, FileId};
use bench_ir::{Case, Field, IntTy, TypeId, TypeTable};
use bench_lir::*;
use common::*;

/// Runs `f` (a function of the program) and returns its values and the live-block count.
fn run_live(p: &Program, name: &str, args: &[Const]) -> (Vec<Const>, u32, u32) {
    let mut m = Machine::new(p);
    let f = p.find_func(name).unwrap();
    let r = m.run(f, args, big(), &mut NoImports);
    (values(&r), m.region().live_blocks(), m.region().copies())
}

fn with_prelude(heaps: Vec<Heap>, funcs: Vec<Func>) -> Program {
    let mut p = program(funcs);
    p.heaps = heaps;
    add_prelude(&mut p).unwrap();
    p
}

/// A raw 32-byte box with no heap fields.
fn plain_box() -> Heap {
    Heap {
        ty: TypeId(0),
        kind: HeapKind::Box {
            at: 8,
            size: 24,
            value: Shape::Fields(vec![]),
        },
    }
}

#[test]
fn loads_stores_copy_and_fill() {
    let mut b = FuncBuilder::new("mem", &[], &[I32, I32, I32, I64, F64, I32, I32], false);
    let p = b.local(I32);
    b.emit(Stmt::Alloc { dst: p, size: i32c(32) });
    let st = |b: &mut FuncBuilder, mem: Mem, off: u32, v: Const| {
        b.emit(Stmt::Store {
            mem,
            addr: p.into(),
            offset: off,
            value: v.into(),
        })
    };
    st(&mut b, Mem::I8S, 4, Const::I32(-1));
    st(&mut b, Mem::I16U, 6, Const::I32(-1));
    st(&mut b, Mem::I64, 8, Const::I64(-5));
    st(&mut b, Mem::F64, 16, Const::F64(2.5));
    let ld = |b: &mut FuncBuilder, mem: Mem, off: u32| {
        b.let_(
            mem.ty(),
            Op::Load {
                mem,
                addr: p.into(),
                offset: off,
            },
        )
    };
    let a = ld(&mut b, Mem::I8S, 4);
    let a2 = ld(&mut b, Mem::I8U, 4);
    let c = ld(&mut b, Mem::I16U, 6);
    let d = ld(&mut b, Mem::I64, 8);
    let e = ld(&mut b, Mem::F64, 16);
    // copy bytes 4..8 over 24..28, then fill 25..27 with 7.
    let at = |b: &mut FuncBuilder, n| b.let_(I32, Op::Bin(BinKind::Add, I32, p.into(), i32c(n)));
    let (d24, s4, d25) = (at(&mut b, 24), at(&mut b, 4), at(&mut b, 25));
    b.emit(Stmt::Copy {
        dst: d24.into(),
        src: s4.into(),
        len: i32c(4),
    });
    b.emit(Stmt::Fill {
        dst: d25.into(),
        byte: i32c(7),
        len: i32c(2),
    });
    let g = ld(&mut b, Mem::I32, 24);
    let h = ld(&mut b, Mem::I32, 28);
    b.emit(Stmt::Drop {
        value: p.into(),
        heap: HeapId(0),
    });
    let out = [a, a2, c, d, e, g, h].map(Operand::from).to_vec();
    b.emit(Stmt::Return(out));
    let prog = with_prelude(vec![plain_box()], vec![b.finish()]);
    let (v, live, _) = run_live(&prog, "mem", &[]);
    assert_eq!(
        v,
        vec![
            c32(-1),
            c32(255),
            c32(0xffff),
            Const::I64(-5),
            Const::F64(2.5),
            c32(i32::from_le_bytes([0xff, 7, 7, 0xff])),
            c32(0)
        ]
    );
    assert_eq!(live, 0);
}

#[test]
fn the_allocator_reuses_a_freed_block_of_its_class() {
    let mut b = FuncBuilder::new("reuse", &[], &[I32, I32, I32], false);
    let (p, q, r) = (b.local(I32), b.local(I32), b.local(I32));
    b.emit(Stmt::Alloc { dst: p, size: i32c(20) });
    b.emit(Stmt::Drop {
        value: p.into(),
        heap: HeapId(0),
    });
    b.emit(Stmt::Alloc { dst: q, size: i32c(32) });
    b.emit(Stmt::Alloc {
        dst: r,
        size: i32c(100),
    });
    b.emit(Stmt::Drop {
        value: q.into(),
        heap: HeapId(0),
    });
    b.emit(Stmt::Drop {
        value: r.into(),
        heap: HeapId(1),
    });
    b.emit(Stmt::Return(vec![p.into(), q.into(), r.into()]));
    let big_box = Heap {
        ty: TypeId(1),
        kind: HeapKind::Box {
            at: 8,
            size: 92,
            value: Shape::Fields(vec![]),
        },
    };
    let prog = with_prelude(vec![plain_box(), big_box], vec![b.finish()]);
    let (v, live, _) = run_live(&prog, "reuse", &[]);
    assert_eq!(v[0], v[1], "a 20- and a 32-byte block share the 32-byte class");
    let (Const::I32(q), Const::I32(r)) = (v[1], v[2]) else {
        panic!()
    };
    // Bumped on past q's 32 bytes and the drop loop's pending stack (64 entries: 520 bytes, the
    // 1 KiB class), which the first drop made.
    assert_eq!(r - q, 32 + 1024);
    assert_eq!(live, 0);
}

fn types_with_strings() -> (TypeTable, TypeId) {
    let mut t = TypeTable::new();
    let s = t.str_();
    let names = t.list(s, None);
    (t, names)
}

/// Makes a list of `n` new 4-byte strings in `b`; returns the list's local.
fn list_of_strings(b: &mut FuncBuilder, n: i32, cap: i32) -> LocalId {
    let list = b.local(I32);
    b.emit(Stmt::Alloc {
        dst: list,
        size: i32c(12 + 4 * cap),
    });
    b.emit(Stmt::Store {
        mem: Mem::I32,
        addr: list.into(),
        offset: 4,
        value: i32c(n),
    });
    b.emit(Stmt::Store {
        mem: Mem::I32,
        addr: list.into(),
        offset: 8,
        value: i32c(cap),
    });
    for i in 0..n {
        let s = b.local(I32);
        b.emit(Stmt::Alloc { dst: s, size: i32c(16) });
        b.emit(Stmt::Store {
            mem: Mem::I32,
            addr: s.into(),
            offset: 4,
            value: i32c(4),
        });
        b.emit(Stmt::Store {
            mem: Mem::I32,
            addr: list.into(),
            offset: 12 + 4 * i as u32,
            value: s.into(),
        });
    }
    list
}

#[test]
fn dropping_a_list_drops_its_items_and_dup_keeps_one_alive() {
    let (t, names) = types_with_strings();
    let heaps = heap_table(&t, &[names]).unwrap();
    let mut b = FuncBuilder::new("f", &[], &[I32], false);
    let list = list_of_strings(&mut b, 3, 4);
    let first = b.let_(
        I32,
        Op::Load {
            mem: Mem::I32,
            addr: list.into(),
            offset: 12,
        },
    );
    b.emit(Stmt::Dup(first.into()));
    b.emit(Stmt::Drop {
        value: list.into(),
        heap: HeapId(0),
    });
    let count = b.let_(
        I32,
        Op::Load {
            mem: Mem::I32,
            addr: first.into(),
            offset: 0,
        },
    );
    b.emit(Stmt::Drop {
        value: first.into(),
        heap: HeapId(1),
    });
    // Dup and drop leave 0 and an immortal block (count 0) alone.
    b.emit(Stmt::Dup(i32c(0)));
    b.emit(Stmt::Drop {
        value: i32c(0),
        heap: HeapId(0),
    });
    b.emit(Stmt::Return(vec![count.into()]));
    let p = with_prelude(heaps, vec![b.finish()]);
    let (v, live, _) = run_live(&p, "f", &[]);
    assert_eq!(v, vec![c32(1)]);
    assert_eq!(live, 0);
}

#[test]
fn unique_copies_a_shared_list_once_and_keeps_an_unshared_one() {
    let (t, names) = types_with_strings();
    let heaps = heap_table(&t, &[names]).unwrap();
    let mut b = FuncBuilder::new("f", &[], &[I32, I32, I32, I32], false);
    let list = list_of_strings(&mut b, 2, 2);
    let same = b.local(I32);
    b.emit(Stmt::Unique {
        dst: same,
        value: list.into(),
        heap: HeapId(0),
    });
    let kept = b.let_(I32, Op::Bin(BinKind::Eq, I32, same.into(), list.into()));
    b.emit(Stmt::Dup(list.into()));
    let copy = b.local(I32);
    b.emit(Stmt::Unique {
        dst: copy,
        value: list.into(),
        heap: HeapId(0),
    });
    let moved = b.let_(I32, Op::Bin(BinKind::Ne, I32, copy.into(), list.into()));
    let item = b.let_(
        I32,
        Op::Load {
            mem: Mem::I32,
            addr: copy.into(),
            offset: 12,
        },
    );
    let item_count = b.let_(
        I32,
        Op::Load {
            mem: Mem::I32,
            addr: item.into(),
            offset: 0,
        },
    );
    let list_count = b.let_(
        I32,
        Op::Load {
            mem: Mem::I32,
            addr: list.into(),
            offset: 0,
        },
    );
    for v in [list, copy] {
        b.emit(Stmt::Drop {
            value: v.into(),
            heap: HeapId(0),
        });
    }
    b.emit(Stmt::Return(vec![
        kept.into(),
        moved.into(),
        item_count.into(),
        list_count.into(),
    ]));
    let p = with_prelude(heaps, vec![b.finish()]);
    let (v, live, copies) = run_live(&p, "f", &[]);
    assert_eq!(v, vec![c32(1), c32(1), c32(2), c32(1)]);
    assert_eq!((live, copies), (0, 1));
}

#[test]
fn growth_raises_a_lists_capacity_and_moves_its_items() {
    let (t, names) = types_with_strings();
    let heaps = heap_table(&t, &[names]).unwrap();
    let mut b = FuncBuilder::new("f", &[], &[I32, I32, I32], false);
    let list = list_of_strings(&mut b, 1, 1);
    let first = b.let_(
        I32,
        Op::Load {
            mem: Mem::I32,
            addr: list.into(),
            offset: 12,
        },
    );
    let grown = b.local(I32);
    b.emit(Stmt::Call {
        dsts: vec![grown],
        callee: Callee::Func(FuncId(1)), // placeholder, fixed below
        args: vec![list.into(), i32c(10), i32c(12), i32c(4)],
    });
    let cap = b.let_(
        I32,
        Op::Load {
            mem: Mem::I32,
            addr: grown.into(),
            offset: 8,
        },
    );
    let again = b.let_(
        I32,
        Op::Load {
            mem: Mem::I32,
            addr: grown.into(),
            offset: 12,
        },
    );
    let same = b.let_(I32, Op::Bin(BinKind::Eq, I32, again.into(), first.into()));
    let len = b.let_(
        I32,
        Op::Load {
            mem: Mem::I32,
            addr: grown.into(),
            offset: 4,
        },
    );
    b.emit(Stmt::Drop {
        value: grown.into(),
        heap: HeapId(0),
    });
    b.emit(Stmt::Return(vec![cap.into(), same.into(), len.into()]));
    let mut p = with_prelude(heaps, vec![b.finish()]);
    let grow = p.runtime.as_ref().unwrap().grow;
    if let Some(Stmt::Call { callee, .. }) = p.funcs[0].blocks[0].iter_mut().find(|s| matches!(s, Stmt::Call { .. })) {
        *callee = Callee::Func(grow);
    }
    let (v, live, _) = run_live(&p, "f", &[]);
    assert_eq!(v, vec![c32(10), c32(1), c32(1)]);
    assert_eq!(live, 0);
}

/// Chain = end | link(n: i32, next: Chain): boxed, since it holds itself.
fn chain_types() -> (TypeTable, TypeId) {
    let mut t = TypeTable::new();
    let i32_ = t.int(IntTy::I32);
    let chain = t.declare_union(
        DeclRef {
            file: FileId(0),
            index: 0,
        },
        "Chain",
    );
    t.define_cases(
        chain,
        vec![
            Case::new("end", vec![]),
            Case::new("link", vec![Field::new("n", i32_), Field::new("next", chain)]),
        ],
    );
    (t, chain)
}

/// `chain(n)`: builds an n-deep chain and drops it; returns the sum of its `n`s read on the way.
fn chain_program() -> Program {
    let (t, chain) = chain_types();
    let heaps = heap_table(&t, &[chain]).unwrap();
    let HeapKind::Box { at, size, .. } = heaps[0].kind.clone() else {
        panic!()
    };
    assert_eq!((at, size), (4, 12));
    let mut b = FuncBuilder::new("chain", &[I32], &[I32], false);
    let n = b.param(0);
    let (head, i) = (b.local(I32), b.local(I32));
    b.emit(Stmt::Alloc {
        dst: head,
        size: i32c(16),
    });
    b.emit(Stmt::Store {
        mem: Mem::I8U,
        addr: head.into(),
        offset: 4,
        value: i32c(0),
    });
    b.block(|b, out| {
        b.loop_(|b, top| {
            let done = b.let_(I32, Op::Bin(BinKind::GeS, I32, i.into(), n.into()));
            b.emit(Stmt::BrIf {
                cond: done.into(),
                label: out,
            });
            let q = b.local(I32);
            b.emit(Stmt::Alloc { dst: q, size: i32c(16) });
            for (mem, off, v) in [
                (Mem::I8U, 4, i32c(1)),
                (Mem::I32, 8, i.into()),
                (Mem::I32, 12, head.into()),
            ] {
                b.emit(Stmt::Store {
                    mem,
                    addr: q.into(),
                    offset: off,
                    value: v,
                });
            }
            b.set(head, Op::Move(q.into()));
            b.set(i, Op::Bin(BinKind::Add, I32, i.into(), i32c(1)));
            b.emit(Stmt::Br(top));
        });
    });
    b.emit(Stmt::Drop {
        value: head.into(),
        heap: HeapId(0),
    });
    b.emit(Stmt::Return(vec![i.into()]));
    with_prelude(heaps, vec![b.finish()])
}

#[test]
fn a_100000_deep_chain_drops_on_a_256_kib_stack() {
    let p = chain_program();
    let out = std::thread::Builder::new()
        .stack_size(256 << 10)
        .spawn(move || run_live(&p, "chain", &[c32(100_000)]))
        .unwrap()
        .join()
        .unwrap();
    assert_eq!(out.0, vec![c32(100_000)]);
    assert_eq!(out.1, 0, "every block freed");
}

#[test]
fn the_prelude_refuses_a_shape_naming_a_missing_heap() {
    let (t, names) = types_with_strings();
    let mut heaps = heap_table(&t, &[names]).unwrap();
    heaps.truncate(1);
    let mut p = program(vec![]);
    p.heaps = heaps;
    assert!(matches!(add_prelude(&mut p), Err(PreludeError::MissingHeap(_))));
    let mut p = program(vec![]);
    add_prelude(&mut p).unwrap();
    assert_eq!(add_prelude(&mut p), Err(PreludeError::Twice));
}

#[test]
fn the_prelude_on_garbage_arguments_never_panics() {
    let p = chain_program();
    let mut seed: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    // The prelude's functions only: `chain` itself would build a chain as long as its argument.
    for (i, f) in p.funcs.iter().enumerate().skip(1) {
        for _ in 0..40 {
            let args: Vec<Const> = f
                .param_tys()
                .iter()
                .map(|_| {
                    let r = next();
                    // Mostly small numbers and nearby addresses, sometimes anything.
                    Const::I32(match r % 3 {
                        0 => (r >> 8) as i32 % 64,
                        1 => 200 + ((r >> 8) % 4096) as i32,
                        _ => (r >> 16) as i32,
                    })
                })
                .collect();
            let r = Machine::new(&p)
                .with_memory_limit(4 << 20)
                .run(FuncId(i as u32), &args, big(), &mut NoImports);
            assert!(!matches!(r.result, Err(LirError::Trap(_))), "{}", f.name);
        }
    }
}
