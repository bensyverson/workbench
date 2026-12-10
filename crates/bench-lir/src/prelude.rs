//! The runtime prelude, written in LIR and generated from the program's heap table: the
//! size-class allocator, dup, the iterative drop, unique (copy-on-write) and list growth. The
//! named heap statements expand to calls of these functions (the interpreter does exactly that;
//! the wasm and C backends may inline `dup`), so every backend runs the same code.

use std::collections::BTreeMap;

use bench_ir::TypeId;

use crate::interp::RT_CHUNK;
use crate::layout::{MAP_INDEX_AT, Shape, pointers_of};
use crate::lir::{
    BinKind, Callee, FuncBuilder, FuncId, HeapId, HeapKind, Import, LocalId, Mem, Op, Operand, Program, Runtime,
    ScalarTy, Stmt, UnKind, i32c,
};
use crate::run_block as rb;

/// The bytes the allocator asks `rt_chunk` for at least (a larger class asks for its own size): the
/// region's smallest chunk, so an engine never rounds an ask up.
pub const CHUNK_BYTES: i32 = crate::region::MIN_CHUNK as i32;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PreludeError {
    /// A shape points at a type the heap table lacks.
    MissingHeap(TypeId),
    /// The program already has a runtime.
    Twice,
}

const I32: ScalarTy = ScalarTy::I32;

/// The prelude's function ids, fixed before any body is built so bodies can call each other.
struct Ids {
    alloc_raw: FuncId,
    alloc: FuncId,
    free_raw: FuncId,
    free: FuncId,
    dup: FuncId,
    release: FuncId,
    drop: FuncId,
    grow: FuncId,
    walk_push: FuncId,
    /// Per heap: release children and free; and unique.
    kids: Vec<FuncId>,
    unique: Vec<FuncId>,
    chunk: crate::lir::ImportId,
}

/// Adds the prelude's functions and the `rt_chunk` import to `prog` and sets `prog.runtime`.
pub fn add_prelude(prog: &mut Program) -> Result<(), PreludeError> {
    if prog.runtime.is_some() {
        return Err(PreludeError::Twice);
    }
    let mut index: BTreeMap<TypeId, HeapId> = BTreeMap::new();
    for (i, h) in prog.heaps.iter().enumerate() {
        index.entry(h.ty).or_insert(HeapId(i as u32));
    }
    for h in &prog.heaps {
        let mut ptrs = Vec::new();
        match &h.kind {
            HeapKind::List { item, .. } => pointers_of(item, &mut ptrs),
            HeapKind::Box { value, .. } => pointers_of(value, &mut ptrs),
            HeapKind::Map { entry, .. } => pointers_of(entry, &mut ptrs),
            HeapKind::Str => {}
        }
        if let Some(missing) = ptrs.into_iter().find(|t| !index.contains_key(t)) {
            return Err(PreludeError::MissingHeap(missing));
        }
    }
    let chunk = prog.add_import(Import {
        module: "env".into(),
        name: RT_CHUNK.into(),
        params: vec![I32],
        results: vec![I32],
        status: false,
    });
    let base = prog.funcs.len() as u32;
    let n = prog.heaps.len() as u32;
    let id = |i: u32| FuncId(base + i);
    let ids = Ids {
        alloc_raw: id(0),
        alloc: id(1),
        free_raw: id(2),
        free: id(3),
        dup: id(4),
        release: id(5),
        drop: id(6),
        grow: id(7),
        walk_push: id(8),
        kids: (0..n).map(|h| id(9 + 2 * h)).collect(),
        unique: (0..n).map(|h| id(10 + 2 * h)).collect(),
        chunk,
    };
    let mut funcs = vec![
        alloc_raw(&ids),
        alloc(&ids),
        free_raw(),
        free(&ids),
        dup(),
        release(&ids),
        drop_loop(&ids),
        grow(&ids),
        walk_push(&ids),
    ];
    for (h, heap) in prog.heaps.iter().enumerate() {
        funcs.push(kids(&ids, &index, h, &heap.kind));
        funcs.push(unique(&ids, &index, h, &heap.kind));
    }
    for f in funcs {
        prog.add_func(f);
    }
    prog.runtime = Some(Runtime {
        chunk,
        alloc: ids.alloc,
        free: ids.free,
        dup: ids.dup,
        drop: ids.drop,
        grow: ids.grow,
        walk_push: ids.walk_push,
        alloc_raw: ids.alloc_raw,
        free_raw: ids.free_raw,
        unique: ids.unique,
    });
    Ok(())
}

fn bin(b: &mut FuncBuilder, k: BinKind, x: impl Into<Operand>, y: impl Into<Operand>) -> LocalId {
    b.let_(I32, Op::Bin(k, I32, x.into(), y.into()))
}

fn ld(b: &mut FuncBuilder, mem: Mem, addr: impl Into<Operand>, offset: u32) -> LocalId {
    b.let_(
        mem.ty(),
        Op::Load {
            mem,
            addr: addr.into(),
            offset,
        },
    )
}

fn st(b: &mut FuncBuilder, addr: impl Into<Operand>, offset: u32, v: impl Into<Operand>) {
    b.emit(Stmt::Store {
        mem: Mem::I32,
        addr: addr.into(),
        offset,
        value: v.into(),
    });
}

fn call(b: &mut FuncBuilder, f: FuncId, args: Vec<Operand>, results: usize) -> Vec<LocalId> {
    let dsts: Vec<LocalId> = (0..results).map(|_| b.local(I32)).collect();
    b.emit(Stmt::Call {
        dsts: dsts.clone(),
        callee: Callee::Func(f),
        args,
    });
    dsts
}

fn ret(b: &mut FuncBuilder, v: Vec<Operand>) {
    b.emit(Stmt::Return(v));
}

fn run_block(b: &mut FuncBuilder) -> LocalId {
    b.let_(I32, Op::RunBlock)
}

/// The size class of `size`: 0 for 16 bytes or less, else `ceil(log2(size)) - 4`.
fn class_of(b: &mut FuncBuilder, size: LocalId) -> LocalId {
    let less = bin(b, BinKind::Sub, size, i32c(1));
    let lz = b.let_(I32, Op::Un(UnKind::Clz, I32, less.into()));
    let bits = bin(b, BinKind::Sub, i32c(32), lz);
    let c = bin(b, BinKind::Sub, bits, i32c(4));
    let big = bin(b, BinKind::GtU, size, i32c(16));
    b.let_(
        I32,
        Op::Select {
            cond: big.into(),
            a: c.into(),
            b: i32c(0),
        },
    )
}

/// The address of class `c`'s free-list head.
fn head_of(b: &mut FuncBuilder, rbk: LocalId, c: LocalId) -> LocalId {
    let off = bin(b, BinKind::Shl, c, i32c(2));
    let at = bin(b, BinKind::Add, rbk, off);
    bin(b, BinKind::Add, at, i32c(rb::FREE as i32))
}

/// `rt_alloc_raw(size) -> p`: a block of the size's class from its free list, or bumped from the
/// current chunk, or from a new chunk. No count and no live count.
fn alloc_raw(ids: &Ids) -> crate::lir::Func {
    let mut b = FuncBuilder::new("rt_alloc_raw", &[I32], &[I32], false);
    let size = b.param(0);
    let rbk = run_block(&mut b);
    let c = class_of(&mut b, size);
    let huge = bin(&mut b, BinKind::GeU, c, i32c(rb::CLASSES as i32));
    b.if_(huge, |b| {
        let p = b.local(I32);
        b.emit(Stmt::Call {
            dsts: vec![p],
            callee: Callee::Import(ids.chunk),
            args: vec![size.into()],
        });
        refused(b, rbk, p);
        ret(b, vec![p.into()]);
    });
    let slot = head_of(&mut b, rbk, c);
    let head = ld(&mut b, Mem::I32, slot, 0);
    b.if_(head, |b| {
        let next = ld(b, Mem::I32, head, 0);
        st(b, slot, 0, next);
        ret(b, vec![head.into()]);
    });
    let csize = bin(&mut b, BinKind::Shl, i32c(16), c);
    let bump = ld(&mut b, Mem::I32, rbk, rb::BUMP);
    let end = ld(&mut b, Mem::I32, rbk, rb::END);
    let room = bin(&mut b, BinKind::Sub, end, bump);
    let short = bin(&mut b, BinKind::LtU, room, csize);
    b.if_(short, |b| {
        let small = bin(b, BinKind::LtU, csize, i32c(CHUNK_BYTES));
        let len = b.let_(
            I32,
            Op::Select {
                cond: small.into(),
                a: i32c(CHUNK_BYTES),
                b: csize.into(),
            },
        );
        b.emit(Stmt::Call {
            dsts: vec![bump],
            callee: Callee::Import(ids.chunk),
            args: vec![len.into()],
        });
        refused(b, rbk, bump);
        let e = bin(b, BinKind::Add, bump, len);
        st(b, rbk, rb::END, e);
    });
    let next = bin(&mut b, BinKind::Add, bump, csize);
    st(&mut b, rbk, rb::BUMP, next);
    ret(&mut b, vec![bump.into()]);
    b.finish()
}

/// When `rt_chunk` answered 0 at `at`: the run's memory ran out. Records `memory` at the site the
/// run block holds (the Bench operation the allocation serves; a record of kind 0, an internal
/// error, when no operation has set one yet) and halts the run, so no caller sees the 0.
fn refused(b: &mut FuncBuilder, rbk: LocalId, at: LocalId) {
    let none = b.let_(I32, Op::Un(UnKind::Eqz, I32, at.into()));
    b.if_(none, |b| {
        let s = ld(b, Mem::I32, rbk, rb::ALLOC_SITE);
        let kind = b.let_(
            I32,
            Op::Select {
                cond: s.into(),
                a: i32c(rb::trap_code(bench_rt::TrapKind::Memory) as i32),
                b: i32c(0),
            },
        );
        st(b, rbk, rb::TRAP_KIND, kind);
        let site = bin(b, BinKind::Sub, s, i32c(1));
        st(b, rbk, rb::TRAP_SITE, site);
        b.emit(Stmt::Halt);
    });
}

/// `rt_alloc(size) -> p`: a value block, count 1, counted live.
fn alloc(ids: &Ids) -> crate::lir::Func {
    let mut b = FuncBuilder::new("rt_alloc", &[I32], &[I32], false);
    let size = b.param(0);
    let p = call(&mut b, ids.alloc_raw, vec![size.into()], 1)[0];
    st(&mut b, p, 0, i32c(1));
    bump_field(&mut b, rb::LIVE, 1);
    ret(&mut b, vec![p.into()]);
    b.finish()
}

/// Adds `by` to a run block field.
fn bump_field(b: &mut FuncBuilder, field: u32, by: i32) {
    let rbk = run_block(b);
    let v = ld(b, Mem::I32, rbk, field);
    let w = bin(b, BinKind::Add, v, i32c(by));
    st(b, rbk, field, w);
}

/// `rt_free_raw(p, size)`: the block onto its class's free list.
fn free_raw() -> crate::lir::Func {
    let mut b = FuncBuilder::new("rt_free_raw", &[I32, I32], &[], false);
    let (p, size) = (b.param(0), b.param(1));
    let rbk = run_block(&mut b);
    let c = class_of(&mut b, size);
    let ok = bin(&mut b, BinKind::LtU, c, i32c(rb::CLASSES as i32));
    b.if_(ok, |b| {
        let slot = head_of(b, rbk, c);
        let head = ld(b, Mem::I32, slot, 0);
        st(b, p, 0, head);
        st(b, slot, 0, p);
    });
    ret(&mut b, vec![]);
    b.finish()
}

/// `rt_free(p, size)`: a value block freed; one less live.
fn free(ids: &Ids) -> crate::lir::Func {
    let mut b = FuncBuilder::new("rt_free", &[I32, I32], &[], false);
    let (p, size) = (b.param(0), b.param(1));
    call(&mut b, ids.free_raw, vec![p.into(), size.into()], 0);
    bump_field(&mut b, rb::LIVE, -1);
    ret(&mut b, vec![]);
    b.finish()
}

/// Returns at once when `p` is null or immortal (count 0); else gives the count.
fn count_or_return(b: &mut FuncBuilder, p: LocalId, result: Option<LocalId>) -> LocalId {
    let back: Vec<Operand> = result.into_iter().map(Operand::from).collect();
    let null = b.let_(I32, Op::Un(UnKind::Eqz, I32, p.into()));
    b.if_(null, |b| ret(b, back.clone()));
    let c = ld(b, Mem::I32, p, 0);
    let immortal = b.let_(I32, Op::Un(UnKind::Eqz, I32, c.into()));
    b.if_(immortal, |b| ret(b, back));
    c
}

/// `rt_dup(p)`: one more count.
fn dup() -> crate::lir::Func {
    let mut b = FuncBuilder::new("rt_dup", &[I32], &[], false);
    let p = b.param(0);
    let c = count_or_return(&mut b, p, None);
    let more = bin(&mut b, BinKind::Add, c, i32c(1));
    st(&mut b, p, 0, more);
    ret(&mut b, vec![]);
    b.finish()
}

/// `rt_release(p, h)`: one less count; at zero, `(p, h)` onto the pending stack (grown by
/// doubling, a raw block: `[unused][unused]` then `(p, h)` pairs from 8).
fn release(ids: &Ids) -> crate::lir::Func {
    let mut b = FuncBuilder::new("rt_release", &[I32, I32], &[], false);
    let (p, h) = (b.param(0), b.param(1));
    let c = count_or_return(&mut b, p, None);
    let shared = bin(&mut b, BinKind::GtU, c, i32c(1));
    b.if_(shared, |b| {
        let less = bin(b, BinKind::Sub, c, i32c(1));
        st(b, p, 0, less);
        ret(b, vec![]);
    });
    let rbk = run_block(&mut b);
    let len = ld(&mut b, Mem::I32, rbk, rb::PENDING_LEN);
    let cap = ld(&mut b, Mem::I32, rbk, rb::PENDING_CAP);
    let full = bin(&mut b, BinKind::Eq, len, cap);
    b.if_(full, |b| {
        let twice = bin(b, BinKind::Shl, cap, i32c(1));
        let small = bin(b, BinKind::LtU, twice, i32c(64));
        let newcap = b.let_(
            I32,
            Op::Select {
                cond: small.into(),
                a: i32c(64),
                b: twice.into(),
            },
        );
        let bytes = bin(b, BinKind::Shl, newcap, i32c(3));
        let size = bin(b, BinKind::Add, bytes, i32c(8));
        let q = call(b, ids.alloc_raw, vec![size.into()], 1)[0];
        let old = ld(b, Mem::I32, rbk, rb::PENDING);
        b.if_(old, |b| {
            let (to, from) = (bin(b, BinKind::Add, q, i32c(8)), bin(b, BinKind::Add, old, i32c(8)));
            let n = bin(b, BinKind::Shl, len, i32c(3));
            b.emit(Stmt::Copy {
                dst: to.into(),
                src: from.into(),
                len: n.into(),
            });
            let oldbytes = bin(b, BinKind::Shl, cap, i32c(3));
            let oldsize = bin(b, BinKind::Add, oldbytes, i32c(8));
            call(b, ids.free_raw, vec![old.into(), oldsize.into()], 0);
        });
        st(b, rbk, rb::PENDING, q);
        st(b, rbk, rb::PENDING_CAP, newcap);
    });
    let pend = ld(&mut b, Mem::I32, rbk, rb::PENDING);
    let off = bin(&mut b, BinKind::Shl, len, i32c(3));
    let at = bin(&mut b, BinKind::Add, pend, off);
    st(&mut b, at, 8, p);
    st(&mut b, at, 12, h);
    let more = bin(&mut b, BinKind::Add, len, i32c(1));
    st(&mut b, rbk, rb::PENDING_LEN, more);
    ret(&mut b, vec![]);
    b.finish()
}

/// `rt_drop(p, h)`: releases `p`, then pops pending blocks until none is left, releasing each
/// one's heap fields and freeing it. Iterative: a deep value never deepens the call stack.
fn drop_loop(ids: &Ids) -> crate::lir::Func {
    let mut b = FuncBuilder::new("rt_drop", &[I32, I32], &[], false);
    let (p, h) = (b.param(0), b.param(1));
    call(&mut b, ids.release, vec![p.into(), h.into()], 0);
    let rbk = run_block(&mut b);
    b.loop_(|b, top| {
        let len = ld(b, Mem::I32, rbk, rb::PENDING_LEN);
        let none = b.let_(I32, Op::Un(UnKind::Eqz, I32, len.into()));
        b.if_(none, |b| ret(b, vec![]));
        let last = bin(b, BinKind::Sub, len, i32c(1));
        st(b, rbk, rb::PENDING_LEN, last);
        let pend = ld(b, Mem::I32, rbk, rb::PENDING);
        let off = bin(b, BinKind::Shl, last, i32c(3));
        let at = bin(b, BinKind::Add, pend, off);
        let q = ld(b, Mem::I32, at, 8);
        let k = ld(b, Mem::I32, at, 12);
        for (i, kid) in ids.kids.iter().enumerate() {
            let is = bin(b, BinKind::Eq, k, i32c(i as i32));
            b.if_(is, |b| {
                call(b, *kid, vec![q.into()], 0);
                b.emit(Stmt::Br(top));
            });
        }
        b.emit(Stmt::Br(top));
    });
    ret(&mut b, vec![]);
    b.finish()
}

/// `rt_grow(p, need, items_at, stride) -> q`: a unique list with room for `need` items (double the
/// capacity, at least 4 and at least `need`); the items are moved, never dup'd, and the old block
/// freed.
fn grow(ids: &Ids) -> crate::lir::Func {
    let mut b = FuncBuilder::new("rt_grow", &[I32, I32, I32, I32], &[I32], false);
    let (p, need, items_at, stride) = (b.param(0), b.param(1), b.param(2), b.param(3));
    let cap = ld(&mut b, Mem::I32, p, 8);
    let enough = bin(&mut b, BinKind::LeU, need, cap);
    b.if_(enough, |b| ret(b, vec![p.into()]));
    let twice = bin(&mut b, BinKind::Shl, cap, i32c(1));
    let at_least = |b: &mut FuncBuilder, x: LocalId, y: Operand| {
        let lt = bin(b, BinKind::LtU, x, y);
        b.let_(
            I32,
            Op::Select {
                cond: lt.into(),
                a: y,
                b: x.into(),
            },
        )
    };
    let c1 = at_least(&mut b, twice, i32c(4));
    let newcap = at_least(&mut b, c1, need.into());
    // The byte size in 64 bits: a capacity whose size passes 32 bits asks for the most the
    // allocator can name (which the region refuses), never a wrapped, smaller block that the copy
    // below would run past.
    let wide = |b: &mut FuncBuilder, x: LocalId| {
        b.let_(
            ScalarTy::I64,
            Op::Convert {
                from: I32,
                to: ScalarTy::I64,
                signed: false,
                a: x.into(),
            },
        )
    };
    let (cap64, stride64, at64) = (wide(&mut b, newcap), wide(&mut b, stride), wide(&mut b, items_at));
    let bytes64 = b.let_(
        ScalarTy::I64,
        Op::Bin(BinKind::Mul, ScalarTy::I64, cap64.into(), stride64.into()),
    );
    let size64 = b.let_(
        ScalarTy::I64,
        Op::Bin(BinKind::Add, ScalarTy::I64, bytes64.into(), at64.into()),
    );
    let past = b.let_(
        I32,
        Op::Bin(
            BinKind::GtU,
            ScalarTy::I64,
            size64.into(),
            Operand::Const(crate::lir::Const::I64(i64::from(u32::MAX))),
        ),
    );
    let narrow = b.let_(
        I32,
        Op::Convert {
            from: ScalarTy::I64,
            to: I32,
            signed: false,
            a: size64.into(),
        },
    );
    let size = b.let_(
        I32,
        Op::Select {
            cond: past.into(),
            a: i32c(-1),
            b: narrow.into(),
        },
    );
    let q = call(&mut b, ids.alloc, vec![size.into()], 1)[0];
    let len = ld(&mut b, Mem::I32, p, 4);
    let used = bin(&mut b, BinKind::Mul, len, stride);
    let head = bin(&mut b, BinKind::Sub, items_at, i32c(4));
    let n = bin(&mut b, BinKind::Add, head, used);
    let (to, from) = (
        bin(&mut b, BinKind::Add, q, i32c(4)),
        bin(&mut b, BinKind::Add, p, i32c(4)),
    );
    b.emit(Stmt::Copy {
        dst: to.into(),
        src: from.into(),
        len: n.into(),
    });
    st(&mut b, q, 8, newcap);
    let oldbytes = bin(&mut b, BinKind::Mul, cap, stride);
    let oldsize = bin(&mut b, BinKind::Add, items_at, oldbytes);
    call(&mut b, ids.free, vec![p.into(), oldsize.into()], 0);
    ret(&mut b, vec![q.into()]);
    b.finish()
}

/// `rt_walk_push(p, q, h, z)`: an entry `(p, q, h)` on the comparison loops' pending stack (grown
/// by doubling, a raw block of 12-byte entries), unless `z` is set and `p == q`.
fn walk_push(ids: &Ids) -> crate::lir::Func {
    let mut b = FuncBuilder::new("rt_walk_push", &[I32, I32, I32, I32], &[], false);
    let (p, q, h, z) = (b.param(0), b.param(1), b.param(2), b.param(3));
    let same = bin(&mut b, BinKind::Eq, p, q);
    let skip = bin(&mut b, BinKind::And, same, z);
    b.if_(skip, |b| ret(b, vec![]));
    let rbk = run_block(&mut b);
    let len = ld(&mut b, Mem::I32, rbk, rb::WALK_LEN);
    let cap = ld(&mut b, Mem::I32, rbk, rb::WALK_CAP);
    let full = bin(&mut b, BinKind::Eq, len, cap);
    b.if_(full, |b| {
        let twice = bin(b, BinKind::Shl, cap, i32c(1));
        let small = bin(b, BinKind::LtU, twice, i32c(64));
        let newcap = b.let_(
            I32,
            Op::Select {
                cond: small.into(),
                a: i32c(64),
                b: twice.into(),
            },
        );
        let bytes = bin(b, BinKind::Mul, newcap, i32c(12));
        let n = call(b, ids.alloc_raw, vec![bytes.into()], 1)[0];
        let old = ld(b, Mem::I32, rbk, rb::WALK);
        b.if_(old, |b| {
            let used = bin(b, BinKind::Mul, len, i32c(12));
            b.emit(Stmt::Copy {
                dst: n.into(),
                src: old.into(),
                len: used.into(),
            });
            let oldbytes = bin(b, BinKind::Mul, cap, i32c(12));
            call(b, ids.free_raw, vec![old.into(), oldbytes.into()], 0);
        });
        st(b, rbk, rb::WALK, n);
        st(b, rbk, rb::WALK_CAP, newcap);
    });
    let stack = ld(&mut b, Mem::I32, rbk, rb::WALK);
    let off = bin(&mut b, BinKind::Mul, len, i32c(12));
    let at = bin(&mut b, BinKind::Add, stack, off);
    st(&mut b, at, 0, p);
    st(&mut b, at, 4, q);
    st(&mut b, at, 8, h);
    let more = bin(&mut b, BinKind::Add, len, i32c(1));
    st(&mut b, rbk, rb::WALK_LEN, more);
    ret(&mut b, vec![]);
    b.finish()
}

/// The size in bytes of heap kind `kind`'s block at `p`.
fn size_of(b: &mut FuncBuilder, kind: &HeapKind, p: LocalId) -> LocalId {
    match kind {
        HeapKind::List { items_at, stride, .. } | HeapKind::Map { items_at, stride, .. } => {
            let cap = ld(b, Mem::I32, p, 8);
            let bytes = bin(b, BinKind::Mul, cap, i32c(*stride as i32));
            bin(b, BinKind::Add, bytes, i32c(*items_at as i32))
        }
        HeapKind::Str => {
            let n = ld(b, Mem::I32, p, 4);
            bin(b, BinKind::Add, n, i32c(12))
        }
        HeapKind::Box { at, size, .. } => b.let_(I32, Op::Move(i32c((*at + *size) as i32))),
    }
}

/// Emits `each(pointer local, its heap)` for every counted pointer of `shape` at `base`, testing
/// optionals' flags and unions' tags.
fn walk(
    b: &mut FuncBuilder,
    index: &BTreeMap<TypeId, HeapId>,
    shape: &Shape,
    base: LocalId,
    each: &dyn Fn(&mut FuncBuilder, LocalId, HeapId),
) {
    if !shape.has_pointers() {
        return;
    }
    match shape {
        Shape::Scalar { .. } => {}
        Shape::Pointer { offset, ty, .. } => {
            let q = ld(b, Mem::I32, base, *offset);
            each(b, q, index.get(ty).copied().unwrap_or(HeapId(u32::MAX)));
        }
        Shape::Fields(parts) => parts.iter().for_each(|s| walk(b, index, s, base, each)),
        Shape::Opt { offset, inner, .. } => {
            let present = ld(b, Mem::I8U, base, *offset);
            b.if_(present, |b| walk(b, index, inner, base, each));
        }
        Shape::Union { offset, mem, cases, .. } => {
            let tag = ld(b, *mem, base, *offset);
            for (k, case) in cases.iter().enumerate() {
                if case.iter().any(Shape::has_pointers) {
                    let is = bin(b, BinKind::Eq, tag, i32c(k as i32));
                    b.if_(is, |b| case.iter().for_each(|s| walk(b, index, s, base, each)));
                }
            }
        }
    }
}

/// Emits `each` over every item (list) or the value (box) of the block at `p`.
fn walk_block(
    b: &mut FuncBuilder,
    index: &BTreeMap<TypeId, HeapId>,
    kind: &HeapKind,
    p: LocalId,
    each: &dyn Fn(&mut FuncBuilder, LocalId, HeapId),
) {
    match kind {
        HeapKind::Str => {}
        HeapKind::Box { at, value, .. } => {
            let v = bin(b, BinKind::Add, p, i32c(*at as i32));
            walk(b, index, value, v, each);
        }
        HeapKind::List { items_at, stride, item }
        | HeapKind::Map {
            items_at,
            stride,
            entry: item,
        } => {
            if !item.has_pointers() {
                return;
            }
            let len = ld(b, Mem::I32, p, 4);
            let i = b.local(I32);
            b.block(|b, out| {
                b.loop_(|b, top| {
                    let done = bin(b, BinKind::GeU, i, len);
                    b.emit(Stmt::BrIf {
                        cond: done.into(),
                        label: out,
                    });
                    let off = bin(b, BinKind::Mul, i, i32c(*stride as i32));
                    let at = bin(b, BinKind::Add, p, off);
                    let item_at = bin(b, BinKind::Add, at, i32c(*items_at as i32));
                    walk(b, index, item, item_at, each);
                    b.set(i, Op::Bin(BinKind::Add, I32, i.into(), i32c(1)));
                    b.emit(Stmt::Br(top));
                });
            });
        }
    }
}

/// `rt_kids_<h>(p)`: releases the heap fields of a block whose count reached zero, then frees it.
fn kids(ids: &Ids, index: &BTreeMap<TypeId, HeapId>, h: usize, kind: &HeapKind) -> crate::lir::Func {
    let mut b = FuncBuilder::new(&format!("rt_kids_{h}"), &[I32], &[], false);
    let p = b.param(0);
    let release = ids.release;
    walk_block(&mut b, index, kind, p, &|b, q, hq| {
        call(b, release, vec![q.into(), i32c(hq.0 as i32)], 0);
    });
    if matches!(kind, HeapKind::Map { .. }) {
        // The index is a raw block this one owns: `[slots]`, then 8 bytes a slot.
        let idx = ld(&mut b, Mem::I32, p, MAP_INDEX_AT);
        b.if_(idx, |b| {
            let slots = ld(b, Mem::I32, idx, 0);
            let bytes = bin(b, BinKind::Shl, slots, i32c(3));
            let size = bin(b, BinKind::Add, bytes, i32c(4));
            call(b, ids.free_raw, vec![idx.into(), size.into()], 0);
        });
    }
    let size = size_of(&mut b, kind, p);
    call(&mut b, ids.free, vec![p.into(), size.into()], 0);
    ret(&mut b, vec![]);
    b.finish()
}

/// `rt_unique_<h>(p) -> q`: `p` when its count is 1; else a copy whose heap fields are dup'd, and
/// one count less on `p` (an immortal block keeps its count).
fn unique(ids: &Ids, index: &BTreeMap<TypeId, HeapId>, h: usize, kind: &HeapKind) -> crate::lir::Func {
    let mut b = FuncBuilder::new(&format!("rt_unique_{h}"), &[I32], &[I32], false);
    let p = b.param(0);
    let c = ld(&mut b, Mem::I32, p, 0);
    let one = bin(&mut b, BinKind::Eq, c, i32c(1));
    b.if_(one, |b| ret(b, vec![p.into()]));
    let size = size_of(&mut b, kind, p);
    let q = call(&mut b, ids.alloc, vec![size.into()], 1)[0];
    let used = match kind {
        HeapKind::List { items_at, stride, .. } | HeapKind::Map { items_at, stride, .. } => {
            let len = ld(&mut b, Mem::I32, p, 4);
            let bytes = bin(&mut b, BinKind::Mul, len, i32c(*stride as i32));
            bin(&mut b, BinKind::Add, bytes, i32c(*items_at as i32 - 4))
        }
        _ => bin(&mut b, BinKind::Sub, size, i32c(4)),
    };
    let (to, from) = (
        bin(&mut b, BinKind::Add, q, i32c(4)),
        bin(&mut b, BinKind::Add, p, i32c(4)),
    );
    b.emit(Stmt::Copy {
        dst: to.into(),
        src: from.into(),
        len: used.into(),
    });
    if matches!(kind, HeapKind::Map { .. }) {
        // A copy has no index: it is rebuilt by the copy's first lookup.
        st(&mut b, q, MAP_INDEX_AT, i32c(0));
    }
    let dup = ids.dup;
    walk_block(&mut b, index, kind, q, &|b, x, _| {
        call(b, dup, vec![x.into()], 0);
    });
    let shared = bin(&mut b, BinKind::GtU, c, i32c(1));
    b.if_(shared, |b| {
        let less = bin(b, BinKind::Sub, c, i32c(1));
        st(b, p, 0, less);
    });
    bump_field(&mut b, rb::COPIES, 1);
    ret(&mut b, vec![q.into()]);
    b.finish()
}
