//! Probes from review 53c of the bench-lir commit: each one tries to break the layout, the
//! allocator, copy-on-write, growth, the budgets or the verifier against the interpreter. A
//! probe for a finding left open is `red_probe_*` and ignored.

use crate::common;

use bench_check::{DeclRef, FileId};
use bench_ir::{Case, Field, FloatTy, IntTy, SrcSpan, TypeId, TypeTable};
use bench_lir::*;
use bench_rt::{Budget, Meter, TrapKind};
use common::*;

fn with_prelude(heaps: Vec<Heap>, funcs: Vec<Func>) -> Program {
    let mut p = program(funcs);
    p.heaps = heaps;
    add_prelude(&mut p).unwrap();
    p
}

fn store(b: &mut FuncBuilder, mem: Mem, addr: LocalId, offset: u32, v: impl Into<Operand>) {
    b.emit(Stmt::Store {
        mem,
        addr: addr.into(),
        offset,
        value: v.into(),
    });
}

fn load(b: &mut FuncBuilder, mem: Mem, addr: LocalId, offset: u32) -> LocalId {
    b.let_(
        mem.ty(),
        Op::Load {
            mem,
            addr: addr.into(),
            offset,
        },
    )
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

fn decl(i: u32) -> DeclRef {
    DeclRef {
        file: FileId(0),
        index: i,
    }
}

// ---------------------------------------------------------------- layout

fn random_type(t: &mut TypeTable, r: &mut Rng, depth: u32, next_decl: &mut u32) -> TypeId {
    let pick = if depth == 0 { r.below(9) } else { r.below(15) };
    match pick {
        0 => t.int(IntTy::U8),
        1 => t.int(IntTy::I16),
        2 => t.int(IntTy::U32),
        3 => t.bool_(),
        4 => t.float(FloatTy::F64),
        5 => t.float(FloatTy::F32),
        6 => t.char_(),
        7 => t.str_(),
        8 => t.unit(),
        9 => {
            let n = r.below(4);
            let items = (0..n).map(|_| random_type(t, r, depth - 1, next_decl)).collect();
            t.tuple(items)
        }
        10 => {
            let inner = random_type(t, r, depth - 1, next_decl);
            t.opt(inner)
        }
        11 => {
            let n = r.below(4);
            let id = t.declare_record(decl(*next_decl), &format!("R{next_decl}"));
            *next_decl += 1;
            let fields = (0..n)
                .map(|i| Field::new(&format!("f{i}"), random_type(t, r, depth - 1, next_decl)))
                .collect();
            t.define_record(id, fields);
            id
        }
        12 => {
            let n = 1 + r.below(4);
            let id = t.declare_union(decl(*next_decl), &format!("U{next_decl}"));
            *next_decl += 1;
            let cases = (0..n)
                .map(|c| {
                    let k = r.below(3);
                    Case::new(
                        &format!("c{c}"),
                        (0..k)
                            .map(|i| Field::new(&format!("f{i}"), random_type(t, r, depth - 1, next_decl)))
                            .collect(),
                    )
                })
                .collect();
            t.define_cases(id, cases);
            id
        }
        13 => {
            let e = random_type(t, r, depth - 1, next_decl);
            t.list(e, None)
        }
        _ => t.vec(
            2 + r.below(3) as u8,
            if r.below(2) == 0 { FloatTy::F64 } else { FloatTy::F32 },
        ),
    }
}

/// The bytes and slots a shape uses; panics (the test fails) on overlap, misalignment or a slot
/// of the wrong type.
fn used(s: &Shape, flat: &[ScalarTy], size: u32) -> (Vec<(u32, u32)>, Vec<u32>) {
    let leaf = |slot: u32, offset: u32, mem: Mem| {
        assert_eq!(offset % mem.bytes(), 0, "misaligned {mem:?} at {offset}");
        assert!(offset + mem.bytes() <= size, "past the size");
        assert_eq!(flat.get(slot as usize), Some(&mem.ty()), "slot {slot} is not {mem:?}");
        ((offset, mem.bytes()), slot)
    };
    let disjoint = |ranges: &[(u32, u32)], slots: &[u32]| {
        for (i, a) in ranges.iter().enumerate() {
            for b in &ranges[i + 1..] {
                assert!(a.0 + a.1 <= b.0 || b.0 + b.1 <= a.0, "bytes overlap: {a:?} {b:?}");
            }
        }
        let mut s = slots.to_vec();
        s.sort_unstable();
        s.dedup();
        assert_eq!(s.len(), slots.len(), "a slot used twice");
    };
    match s {
        Shape::Scalar { slot, offset, mem } => {
            let (r, sl) = leaf(*slot, *offset, *mem);
            (vec![r], vec![sl])
        }
        Shape::Pointer { slot, offset, .. } => {
            let (r, sl) = leaf(*slot, *offset, Mem::I32);
            (vec![r], vec![sl])
        }
        Shape::Fields(parts) => {
            let (mut rs, mut ss) = (vec![], vec![]);
            for p in parts {
                let (r, s) = used(p, flat, size);
                rs.extend(r);
                ss.extend(s);
            }
            disjoint(&rs, &ss);
            (rs, ss)
        }
        Shape::Opt { slot, offset, inner } => {
            let (r, sl) = leaf(*slot, *offset, Mem::I8U);
            let (mut rs, mut ss) = used(inner, flat, size);
            rs.push(r);
            ss.push(sl);
            disjoint(&rs, &ss);
            (rs, ss)
        }
        Shape::Union {
            slot,
            offset,
            mem,
            cases,
            ..
        } => {
            let (tr, ts) = leaf(*slot, *offset, *mem);
            let (mut all_r, mut all_s) = (vec![tr], vec![ts]);
            for c in cases {
                let (mut rs, mut ss) = (vec![tr], vec![ts]);
                for p in c {
                    let (r, s) = used(p, flat, size);
                    rs.extend(r.clone());
                    ss.extend(s.clone());
                    all_r.extend(r);
                    all_s.extend(s);
                }
                disjoint(&rs, &ss);
            }
            all_s.sort_unstable();
            all_s.dedup();
            // The cases overlay one another: report the tag and the payload's bounding bytes.
            let lo = all_r.iter().skip(1).map(|r| r.0).min();
            let hi = all_r.iter().skip(1).map(|r| r.0 + r.1).max();
            let mut out = vec![tr];
            if let (Some(lo), Some(hi)) = (lo, hi) {
                out.push((lo, hi - lo));
            }
            (out, all_s)
        }
    }
}

#[test]
fn random_types_lay_out_without_overlap_or_misalignment() {
    let mut r = Rng(0x1234_5678_9abc_def1);
    for round in 0..400 {
        let mut t = TypeTable::new();
        let mut next = 0;
        let ty = random_type(&mut t, &mut r, 4, &mut next);
        let l = layout(&t, ty).unwrap_or_else(|e| panic!("round {round}: {e:?}"));
        assert_eq!(l.size % l.align, 0, "{}", t.show(ty));
        used(&l.shape, &l.flat, l.size);
        // A list of it: the heap table's stride is the layout's size, items start aligned.
        let list = t.list(ty, None);
        let heaps = heap_table(&t, &[list]).unwrap();
        let HeapKind::List { items_at, stride, .. } = &heaps[0].kind else {
            panic!()
        };
        assert_eq!(*stride, l.size);
        assert!(*items_at >= 12 && items_at % l.align == 0 && items_at - 12 < l.align.max(1));
    }
}

/// A type that doubles at every level: a tuple of the last twice. Its layout visits 2^n nodes.
fn doubling(n: u32) -> (TypeTable, TypeId) {
    let mut t = TypeTable::new();
    let mut ty = t.int(IntTy::I32);
    for _ in 0..n {
        ty = t.tuple(vec![ty, ty]);
    }
    (t, ty)
}

#[test]
fn a_doubling_tuple_lays_out_correctly_at_small_depth() {
    let (t, ty) = doubling(10);
    assert_eq!(layout(&t, ty).unwrap().size, 4 << 10);
}

/// FINDING (to file): `layout` has no memo and no size limit. Depth 40 is 2^40 visits and a size
/// of 2^42 bytes, which overflows `u32` (a debug panic, a silent wrap in release).
#[test]
fn red_probe_layout_of_a_doubling_tuple_must_refuse() {
    let (t, ty) = doubling(40);
    assert!(layout(&t, ty).is_err());
}

// ---------------------------------------------------------------- allocator

fn class_bytes(size: u32) -> u32 {
    if size <= 16 { 16 } else { size.next_power_of_two() }
}

#[test]
fn every_size_class_boundary_gives_disjoint_in_chunk_aligned_blocks() {
    let sizes: Vec<u32> = vec![
        4,
        15,
        16,
        17,
        31,
        32,
        33,
        48,
        64,
        65,
        127,
        128,
        129,
        1000,
        1024,
        1025,
        4096,
        4097,
        65_535,
        65_536,
        65_537,
        100_000,
        1 << 17,
        (1 << 17) + 1,
        1 << 20,
        (1 << 20) + 1,
        1 << 24,
        1 << 26,
    ];
    let heaps: Vec<Heap> = sizes
        .iter()
        .enumerate()
        .map(|(i, s)| Heap {
            ty: TypeId(i as u32),
            kind: HeapKind::Box {
                at: 4,
                size: s - 4,
                value: Shape::Fields(vec![]),
            },
        })
        .collect();
    // allocs: every size twice; then drops of all; then every size again (reuse).
    let mut b = FuncBuilder::new("go", &[], &[I32], false);
    let table = b.local(I32);
    b.emit(Stmt::Alloc {
        dst: table,
        size: i32c(4 * 3 * sizes.len() as i32),
    });
    let mut ptrs = Vec::new();
    for round in 0..2 {
        for (i, s) in sizes.iter().enumerate() {
            let p = b.local(I32);
            b.emit(Stmt::Alloc {
                dst: p,
                size: i32c(*s as i32),
            });
            store(&mut b, Mem::I32, table, (4 * (round * sizes.len() + i)) as u32, p);
            ptrs.push((p, i));
        }
    }
    for (p, i) in ptrs.iter().rev() {
        b.emit(Stmt::Drop {
            value: (*p).into(),
            heap: HeapId(*i as u32),
        });
    }
    // Reallocate each size: must come back from its own class's free list or fresh, and be disjoint
    // from the others still live.
    for (i, s) in sizes.iter().enumerate() {
        let p = b.local(I32);
        b.emit(Stmt::Alloc {
            dst: p,
            size: i32c(*s as i32),
        });
        store(&mut b, Mem::I32, table, (4 * (2 * sizes.len() + i)) as u32, p);
    }
    b.emit(Stmt::Return(vec![table.into()]));
    let p = with_prelude(heaps, vec![b.finish()]);
    let mut m = Machine::new(&p).with_memory_limit(900 << 20);
    let f = p.find_func("go").unwrap();
    let r = m.run(f, &[], big(), &mut NoImports);
    let Ok(Returned::Value(v)) = r.result else {
        panic!("{:?}", r.result)
    };
    let Const::I32(table) = v[0] else { panic!() };
    let mut blocks: Vec<(u32, u32)> = Vec::new();
    let n = sizes.len();
    for k in 0..3 * n {
        let ptr = m.region().read_u32(table as u32 + 4 * k as u32);
        let s = sizes[k % n];
        assert_eq!(ptr % 16, 0, "size {s} at {ptr} is not 16-aligned");
        let cb = class_bytes(s);
        // inside one chunk
        assert!(
            m.region()
                .chunks()
                .iter()
                .any(|(at, len)| ptr >= *at && ptr + cb <= at + len),
            "size {s} (class {cb}) at {ptr} leaves its chunk"
        );
        // Blocks of the first and third rounds are live together (the second round was dropped).
        if k < n || k >= 2 * n {
            blocks.push((ptr, cb));
        }
    }
    // The first-round blocks were dropped before the third-round allocs, so only the table and the
    // third round are live; but the first two rounds' blocks, while both live, must not overlap.
    let first_two: Vec<(u32, u32)> = (0..2 * n)
        .map(|k| {
            (
                m.region().read_u32(table as u32 + 4 * k as u32),
                class_bytes(sizes[k % n]),
            )
        })
        .collect();
    for (i, a) in first_two.iter().enumerate() {
        for b in &first_two[i + 1..] {
            assert!(a.0 + a.1 <= b.0 || b.0 + b.1 <= a.0, "live blocks overlap: {a:?} {b:?}");
        }
    }
    assert_eq!(m.region().live_blocks(), 1 + n as u32, "the table and the third round");
}

/// FINDING 1: `rt_grow`'s `newcap * stride` wraps in 32 bits, so a request for a huge capacity
/// allocates a tiny block and then copies the old list's bytes past it.
fn grow_program(need: i32, stride: i32, items_at: i32) -> Program {
    let mut t = TypeTable::new();
    let f = t.float(FloatTy::F64);
    let list = t.list(f, None);
    let heaps = heap_table(&t, &[list]).unwrap();
    let mut p = with_prelude(heaps, vec![]);
    let grow = p.runtime.as_ref().unwrap().grow;
    let mut b = FuncBuilder::new("go", &[], &[I32], false);
    let l = b.local(I32);
    b.emit(Stmt::Alloc { dst: l, size: i32c(48) });
    store(&mut b, Mem::I32, l, 4, i32c(4));
    store(&mut b, Mem::I32, l, 8, i32c(4));
    b.emit(Stmt::Fill {
        dst: Operand::Local(l),
        byte: i32c(0x55),
        len: i32c(48),
    });
    store(&mut b, Mem::I32, l, 4, i32c(4));
    store(&mut b, Mem::I32, l, 8, i32c(4));
    let q = b.local(I32);
    b.emit(Stmt::Call {
        dsts: vec![q],
        callee: Callee::Func(grow),
        args: vec![l.into(), i32c(need), i32c(items_at), i32c(stride)],
    });
    // Whatever the new block's class, the byte at q + 36 is outside a 32-byte block.
    let v = load(&mut b, Mem::I32, q, 36);
    b.emit(Stmt::Return(vec![v.into()]));
    p.add_func(b.finish());
    p
}

#[test]
fn growth_to_a_capacity_whose_byte_size_overflows_is_refused_not_corrupting() {
    let p = grow_program(0x2000_0001, 8, 16);
    let r = run(&p, "go", &[]);
    // A refusal (an internal error: the region cannot give that much) is fine; a returned list
    // whose block is 32 bytes but whose copy ran to byte 48 is the corruption.
    assert!(
        matches!(r.result, Err(LirError::Internal(_))),
        "grew to a wrapped size: {:?}",
        r.result
    );
}

#[test]
fn ordinary_growth_still_works() {
    let p = grow_program(9, 8, 16);
    let r = run(&p, "go", &[]);
    // The new block is 16 + 9..=16 items; byte 36 is inside the copied items: 0x55555555.
    assert_eq!(values(&r), vec![c32(0x5555_5555)]);
}

#[test]
fn a_list_grown_many_times_then_dropped_leaves_no_block_and_keeps_its_items() {
    let mut t = TypeTable::new();
    let s = t.str_();
    let list = t.list(s, None);
    let heaps = heap_table(&t, &[list]).unwrap();
    let mut p = with_prelude(heaps, vec![]);
    let grow = p.runtime.as_ref().unwrap().grow;
    let mut b = FuncBuilder::new("go", &[], &[I32], false);
    let (l, i, sum) = (b.local(I32), b.local(I32), b.local(I32));
    b.emit(Stmt::Alloc { dst: l, size: i32c(12) });
    b.block(|b, out| {
        b.loop_(|b, top| {
            let done = b.let_(I32, Op::Bin(BinKind::GeS, I32, i.into(), i32c(20_000)));
            b.emit(Stmt::BrIf {
                cond: done.into(),
                label: out,
            });
            let need = b.let_(I32, Op::Bin(BinKind::Add, I32, i.into(), i32c(1)));
            b.emit(Stmt::Call {
                dsts: vec![l],
                callee: Callee::Func(grow),
                args: vec![l.into(), need.into(), i32c(12), i32c(4)],
            });
            let s = b.local(I32);
            b.emit(Stmt::Alloc { dst: s, size: i32c(16) });
            store(b, Mem::I32, s, 4, i);
            let off = b.let_(I32, Op::Bin(BinKind::Shl, I32, i.into(), i32c(2)));
            let at = b.let_(I32, Op::Bin(BinKind::Add, I32, l.into(), off.into()));
            store(b, Mem::I32, at, 12, s);
            store(b, Mem::I32, l, 4, need);
            b.set(i, Op::Move(need.into()));
            b.emit(Stmt::Br(top));
        });
    });
    // Read every item's number back through the list.
    let j = b.local(I32);
    b.block(|b, out| {
        b.loop_(|b, top| {
            let done = b.let_(I32, Op::Bin(BinKind::GeS, I32, j.into(), i32c(20_000)));
            b.emit(Stmt::BrIf {
                cond: done.into(),
                label: out,
            });
            let off = b.let_(I32, Op::Bin(BinKind::Shl, I32, j.into(), i32c(2)));
            let at = b.let_(I32, Op::Bin(BinKind::Add, I32, l.into(), off.into()));
            let s = load(b, Mem::I32, at, 12);
            let n = load(b, Mem::I32, s, 4);
            b.set(sum, Op::Bin(BinKind::Add, I32, sum.into(), n.into()));
            b.set(j, Op::Bin(BinKind::Add, I32, j.into(), i32c(1)));
            b.emit(Stmt::Br(top));
        });
    });
    b.emit(Stmt::Drop {
        value: l.into(),
        heap: HeapId(0),
    });
    b.emit(Stmt::Return(vec![sum.into()]));
    p.add_func(b.finish());
    let mut m = Machine::new(&p);
    let f = p.find_func("go").unwrap();
    let r = m.run(
        f,
        &[],
        Budget {
            steps: 1,
            depth: 1,
            cells: 1,
        },
        &mut NoImports,
    );
    assert_eq!(values(&r), vec![c32((0..20_000).sum())]);
    assert_eq!(m.region().live_blocks(), 0);
}

// ---------------------------------------------------------------- unique and drop

#[test]
fn unique_of_an_immortal_list_copies_and_leaves_the_original_immortal() {
    let mut t = TypeTable::new();
    let s = t.str_();
    let list = t.list(s, None);
    let heaps = heap_table(&t, &[list]).unwrap();
    let mut p = with_prelude(heaps, vec![]);
    let mut b = FuncBuilder::new("go", &[], &[I32, I32, I32, I32, I32], false);
    let (l, str_) = (b.local(I32), b.local(I32));
    b.emit(Stmt::Alloc {
        dst: str_,
        size: i32c(16),
    });
    b.emit(Stmt::Alloc { dst: l, size: i32c(16) });
    store(&mut b, Mem::I32, l, 0, i32c(0)); // immortal
    store(&mut b, Mem::I32, l, 4, i32c(1));
    store(&mut b, Mem::I32, l, 8, i32c(1));
    store(&mut b, Mem::I32, l, 12, str_);
    let q = b.local(I32);
    b.emit(Stmt::Unique {
        dst: q,
        value: l.into(),
        heap: HeapId(0),
    });
    let differs = b.let_(I32, Op::Bin(BinKind::Ne, I32, q.into(), l.into()));
    let orig = load(&mut b, Mem::I32, l, 0);
    let copy = load(&mut b, Mem::I32, q, 0);
    let kid = load(&mut b, Mem::I32, str_, 0);
    b.emit(Stmt::Drop {
        value: q.into(),
        heap: HeapId(0),
    });
    let kid_after = load(&mut b, Mem::I32, str_, 0);
    b.emit(Stmt::Return(vec![
        differs.into(),
        orig.into(),
        copy.into(),
        kid.into(),
        kid_after.into(),
    ]));
    p.add_func(b.finish());
    let mut m = Machine::new(&p);
    let f = p.find_func("go").unwrap();
    let r = m.run(f, &[], big(), &mut NoImports);
    assert_eq!(values(&r), vec![c32(1), c32(0), c32(1), c32(2), c32(1)]);
    // The immortal list and its string stay live; the copy is gone.
    assert_eq!((m.region().live_blocks(), m.region().copies()), (2, 1));
}

#[test]
fn unique_on_a_shared_recursive_box_chain_then_drops_leave_nothing() {
    let mut t = TypeTable::new();
    let i32_ = t.int(IntTy::I32);
    let chain = t.declare_union(decl(0), "Chain");
    t.define_cases(
        chain,
        vec![
            Case::new("end", vec![]),
            Case::new("link", vec![Field::new("n", i32_), Field::new("next", chain)]),
        ],
    );
    let heaps = heap_table(&t, &[chain]).unwrap();
    let mut p = with_prelude(heaps, vec![]);
    let mut b = FuncBuilder::new("go", &[], &[I32, I32], false);
    let mut prev: Option<LocalId> = None;
    for n in 0..3 {
        let node = b.local(I32);
        b.emit(Stmt::Alloc {
            dst: node,
            size: i32c(16),
        });
        match prev {
            None => store(&mut b, Mem::I8U, node, 4, i32c(0)),
            Some(pn) => {
                store(&mut b, Mem::I8U, node, 4, i32c(1));
                store(&mut b, Mem::I32, node, 8, i32c(n));
                store(&mut b, Mem::I32, node, 12, pn);
            }
        }
        prev = Some(node);
    }
    let head = prev.unwrap();
    b.emit(Stmt::Dup(head.into()));
    let q = b.local(I32);
    b.emit(Stmt::Unique {
        dst: q,
        value: head.into(),
        heap: HeapId(0),
    });
    let next = load(&mut b, Mem::I32, q, 12);
    let next_count = load(&mut b, Mem::I32, next, 0);
    b.emit(Stmt::Drop {
        value: q.into(),
        heap: HeapId(0),
    });
    b.emit(Stmt::Drop {
        value: head.into(),
        heap: HeapId(0),
    });
    b.emit(Stmt::Return(vec![next_count.into(), i32c(0)]));
    p.add_func(b.finish());
    let mut m = Machine::new(&p);
    let f = p.find_func("go").unwrap();
    let r = m.run(f, &[], big(), &mut NoImports);
    assert_eq!(values(&r)[0], c32(2));
    assert_eq!(m.region().live_blocks(), 0);
}

#[test]
fn a_union_payload_that_looks_like_a_pointer_is_not_released_unless_its_tag_says_so() {
    let mut t = TypeTable::new();
    let f = t.float(FloatTy::F64);
    let s = t.str_();
    let u = t.declare_union(decl(0), "U");
    t.define_cases(
        u,
        vec![
            Case::new("num", vec![Field::new("x", f)]),
            Case::new("text", vec![Field::new("s", s)]),
        ],
    );
    let list = t.list(u, None);
    let heaps = heap_table(&t, &[list]).unwrap();
    let HeapKind::List { items_at, stride, item } = &heaps[0].kind else {
        panic!()
    };
    let Shape::Union { cases, offset, .. } = item else {
        panic!()
    };
    let Shape::Pointer { offset: ptr_at, .. } = &cases[1][0] else {
        panic!()
    };
    let (items_at, stride, ptr_at, tag_at) = (*items_at, *stride, *ptr_at, *offset);
    // The two cases overlay one payload offset.
    let Shape::Scalar { offset: num_at, .. } = &cases[0][0] else {
        panic!()
    };
    assert_eq!(*num_at, ptr_at);
    let mut p = with_prelude(heaps, vec![]);
    let mut b = FuncBuilder::new("go", &[], &[I32, I32], false);
    let (str_, l) = (b.local(I32), b.local(I32));
    b.emit(Stmt::Alloc {
        dst: str_,
        size: i32c(16),
    });
    b.emit(Stmt::Dup(str_.into())); // count 2
    b.emit(Stmt::Alloc {
        dst: l,
        size: i32c((items_at + 2 * stride) as i32),
    });
    store(&mut b, Mem::I32, l, 4, i32c(2));
    store(&mut b, Mem::I32, l, 8, i32c(2));
    // item 0: tag 0 (num), the str's address in the payload's low word; item 1: tag 1 (text).
    store(&mut b, Mem::I8U, l, items_at + tag_at, i32c(0));
    store(&mut b, Mem::I32, l, items_at + ptr_at, str_);
    store(&mut b, Mem::I8U, l, items_at + stride + tag_at, i32c(1));
    store(&mut b, Mem::I32, l, items_at + stride + ptr_at, str_);
    b.emit(Stmt::Drop {
        value: l.into(),
        heap: HeapId(0),
    });
    // Only item 1 released it: 2 -> 1.
    let c = load(&mut b, Mem::I32, str_, 0);
    b.emit(Stmt::Return(vec![c.into(), i32c(0)]));
    p.add_func(b.finish());
    let mut m = Machine::new(&p);
    let f = p.find_func("go").unwrap();
    let r = m.run(f, &[], big(), &mut NoImports);
    assert_eq!(values(&r)[0], c32(1));
    assert_eq!(m.region().live_blocks(), 1, "the string, still held once");
}

// ---------------------------------------------------------------- budgets

/// A reference model: bench-rt's `Meter`, with the hold of bench-ir's interpreter.
#[derive(Clone, Copy, Debug)]
enum Step {
    Tick,
    Enter,
    Leave,
    Charge(u32),
    Reserve(u32),
    Hold,
    Settle,
}

#[test]
fn counts_and_traps_equal_bench_rts_meter_over_random_sequences() {
    let mut r = Rng(0xdead_beef_cafe_f00d);
    for round in 0..600 {
        let budget = Budget {
            steps: r.below(12),
            depth: r.below(5) as u32,
            cells: r.below(30),
        };
        // Build a sequence the model can run, tracking depth so Leave is never below 0.
        let mut depth = 0u32;
        let steps: Vec<Step> = (0..r.below(40))
            .map(|_| match r.below(8) {
                0 | 1 => Step::Tick,
                2 => {
                    depth += 1;
                    Step::Enter
                }
                3 if depth > 0 => {
                    depth -= 1;
                    Step::Leave
                }
                4 => Step::Charge(r.below(6) as u32),
                5 => Step::Reserve(r.below(10) as u32),
                6 => Step::Hold,
                _ => Step::Settle,
            })
            .collect();
        // The model.
        let mut meter = Meter::new(budget);
        let mut held: Option<usize> = None;
        let mut expect: Option<(TrapKind, usize)> = None;
        for (i, s) in steps.iter().enumerate() {
            let res = match *s {
                Step::Tick => meter.tick(),
                Step::Enter => meter.enter(),
                Step::Leave => {
                    meter.leave();
                    Ok(())
                }
                Step::Charge(n) => match &mut held {
                    Some(h) => {
                        *h += n as usize;
                        Ok(())
                    }
                    None => meter.charge(n as usize),
                },
                Step::Reserve(n) => meter.guard(n as usize),
                Step::Hold => {
                    held = Some(0);
                    Ok(())
                }
                Step::Settle => {
                    let n = held.take().unwrap_or(0);
                    meter.charge(n)
                }
            };
            if let Err(k) = res {
                expect = Some((k, i));
                break;
            }
        }
        // The program.
        let mut p = Program::default();
        let mut b = FuncBuilder::new("f", &[], &[], true);
        for (i, s) in steps.iter().enumerate() {
            let site = p.add_site(Site {
                kinds: vec![TrapKind::Steps, TrapKind::Depth, TrapKind::Cells],
                at: SrcSpan::new(0, i, i + 1),
                function: format!("s{i}"),
            });
            b.emit(match *s {
                Step::Tick => Stmt::Tick(site),
                Step::Enter => Stmt::Enter(site),
                Step::Leave => Stmt::Leave,
                Step::Charge(n) => Stmt::Charge {
                    n: i32c(n as i32),
                    site,
                },
                Step::Reserve(n) => Stmt::Reserve {
                    n: i32c(n as i32),
                    site,
                },
                Step::Hold => Stmt::Hold,
                Step::Settle => Stmt::Settle(site),
            });
        }
        p.add_func(b.finish());
        let run = run_with(&p, "f", &[], budget);
        match (&run.result, expect) {
            (Ok(_), None) => {}
            (Err(LirError::Trap(t)), Some((k, i))) => {
                assert_eq!(
                    (t.kind, t.function.as_str()),
                    (k, format!("s{i}").as_str()),
                    "round {round} {steps:?}"
                );
            }
            (got, want) => panic!("round {round}: got {got:?}, want {want:?}\n{steps:?}"),
        }
        assert_eq!(run.counts, meter.counts(), "round {round} {budget:?} {steps:?}");
    }
}

#[test]
fn depth_at_exactly_its_limit_passes_and_one_more_traps() {
    let mut p = Program::default();
    let s = site(&mut p, &[TrapKind::Depth], 0, "f");
    let mut b = FuncBuilder::new("f", &[], &[], true);
    for _ in 0..3 {
        b.emit(Stmt::Enter(s));
    }
    for _ in 0..3 {
        b.emit(Stmt::Leave);
    }
    p.add_func(b.finish());
    let ok = run_with(
        &p,
        "f",
        &[],
        Budget {
            steps: 9,
            depth: 3,
            cells: 9,
        },
    );
    assert!(ok.result.is_ok());
    assert_eq!(ok.counts.depth, 3);
    let over = run_with(
        &p,
        "f",
        &[],
        Budget {
            steps: 9,
            depth: 2,
            cells: 9,
        },
    );
    assert!(matches!(over.result, Err(LirError::Trap(ref t)) if t.kind == TrapKind::Depth));
    assert_eq!(over.counts.depth, 2);
}

// ---------------------------------------------------------------- verifier and interpreter

/// FINDING 2: a function declaring more parameters than locals passes the verifier and fails in
/// the interpreter (an internal error, never a panic).
#[test]
fn a_function_with_more_parameters_than_locals_is_a_finding() {
    let mut p = Program::default();
    p.add_func(Func {
        name: "bad".into(),
        params: 3,
        locals: vec![],
        results: vec![],
        status: false,
        blocks: vec![vec![]],
        body: BlockId(0),
    });
    assert!(!verify::verify(&p).is_empty(), "the verifier accepted it");
    let r = run(&p, "bad", &[]);
    assert!(matches!(r.result, Err(LirError::Internal(_))));
}

/// A counted recursion under a depth budget past `MAX_FRAMES`: within the engine's ceiling it
/// finishes; past it, it traps `depth` at the ceiling (the engine's own limit, so the count may
/// differ from bench-eval's), never an internal error. Decision: the README's "Depth ceiling".
fn counted_recursion(n: i32, extra_locals: usize) -> Run {
    let mut p = Program::default();
    let s = site(&mut p, &[TrapKind::Depth, TrapKind::Steps], 0, "rec");
    let mut b = FuncBuilder::new("rec", &[I32], &[], true);
    let n_ = b.param(0);
    for _ in 0..extra_locals {
        b.local(I32);
    }
    b.emit(Stmt::Enter(s));
    let more = b.let_(I32, Op::Bin(BinKind::GtS, I32, n_.into(), i32c(0)));
    let id = FuncId(0);
    b.if_(more, |b| {
        let m = b.let_(I32, Op::Bin(BinKind::Sub, I32, n_.into(), i32c(1)));
        let st = b.local(I32);
        b.emit(Stmt::Call {
            dsts: vec![st],
            callee: Callee::Func(id),
            args: vec![m.into()],
        });
    });
    b.emit(Stmt::Leave);
    p.add_func(b.finish());
    run_with(
        &p,
        "rec",
        &[c32(n)],
        Budget {
            steps: 10_000_000,
            depth: 400_000,
            cells: 10,
        },
    )
}

#[test]
fn a_recursion_inside_a_large_depth_budget_and_the_ceiling_finishes() {
    let r = counted_recursion(200_000, 0);
    assert!(r.result.is_ok(), "{:?}", r.result);
}

#[test]
fn frames_with_many_locals_trap_depth_at_the_stack_word_ceiling() {
    // 100,000 frames of 2,000 locals would be 1.6 GiB of locals, outside the region limit.
    let r = counted_recursion(100_000, 2_000);
    match r.result {
        Err(LirError::Trap(t)) => assert_eq!(t.kind, TrapKind::Depth),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_recursion_past_the_frame_ceiling_traps_depth() {
    let r = counted_recursion(300_000, 0);
    match r.result {
        Err(LirError::Trap(t)) => assert_eq!(t.kind, TrapKind::Depth),
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_region_never_panics_on_extreme_addresses_and_sizes() {
    let mut reg = Region::default().with_limit(1 << 20);
    for addr in [0u32, 15, 16, 200, u32::MAX, u32::MAX - 3, 1 << 31] {
        for mem in [Mem::I8S, Mem::I64, Mem::F64] {
            let _ = reg.load(mem, addr);
            let _ = reg.store(mem, addr, 7);
        }
        for len in [0u32, 1, u32::MAX] {
            let _ = reg.bytes(addr, len);
            let _ = reg.copy(addr, 16, len);
            let _ = reg.fill(addr, 1, len);
        }
    }
    assert_eq!(reg.chunk(u32::MAX), None);
    assert_eq!(reg.chunk(u32::MAX - 15), None);
    assert!(reg.chunk(1 << 21).is_none());
    assert!(reg.chunk(100).is_some());
}
