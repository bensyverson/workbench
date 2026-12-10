//! Lists and strings: literals, index, `count`, `+`, `push`. A list block is `[count][len][cap]`
//! then `cap` items of the item layout's size from `items_at`; a string is `[count][byte
//! length][code point count]` then UTF-8 bytes.

use super::fx::{Fx, Vals};
use super::own::Ev;
use super::shape::{load, store};
use super::{NotCompiled, R};
use crate::layout::{Layout, align_up};
use crate::lir::{BinKind, Callee, Const, FuncId, HeapId, Mem, Op, Operand, ScalarTy, Stmt};
use bench_ir::{ExprId, SrcSpan, StmtId, Ty, TypeId};
use bench_rt::TrapKind;
use std::rc::Rc;

const I32: ScalarTy = ScalarTy::I32;

/// A stand-in for the prelude's `rt_grow`, whose id is known only once the prelude is added; the
/// lowering patches every call of it then.
pub(super) const GROW: FuncId = FuncId(u32::MAX);

pub(super) fn c32(n: i32) -> Operand {
    Operand::Const(Const::I32(n))
}

pub(super) struct ListInfo {
    pub max: Option<u32>,
    pub items_at: u32,
    pub stride: u32,
    pub item: Rc<Layout>,
    pub heap: HeapId,
}

impl Fx<'_, '_> {
    pub fn list_info(&mut self, lt: TypeId, at: SrcSpan) -> R<ListInfo> {
        // `Bytes` is a list of `u8`; a map's or set's entries are its items (what a `for` visits).
        match self.lw.ir.types.get(lt) {
            Some(Ty::Bytes) => {
                let heap = self.heap_of(lt, at)?;
                return Ok(ListInfo {
                    max: None,
                    items_at: 12,
                    stride: 1,
                    item: Rc::new(crate::layout::byte_layout()),
                    heap,
                });
            }
            Some(Ty::Map { .. } | Ty::Set { .. }) => {
                let m = self.lw.map_info(lt, at)?;
                return Ok(ListInfo {
                    max: None,
                    items_at: m.items_at,
                    stride: m.stride,
                    item: m.entry.clone(),
                    heap: m.heap,
                });
            }
            _ => {}
        }
        let Some(Ty::List { elem, max }) = self.lw.ir.types.get(lt) else {
            return self.err("list of a non-list", at);
        };
        let (elem, max) = (*elem, *max);
        let item = self.lay_of(elem, at)?;
        let heap = self.heap_of(lt, at)?;
        Ok(ListInfo {
            max,
            items_at: align_up(12, item.align),
            stride: item.size,
            item,
            heap,
        })
    }

    pub fn bin32(&mut self, k: BinKind, a: Operand, b: Operand) -> Operand {
        self.em.tmp(I32, Op::Bin(k, I32, a, b))
    }

    pub fn load_u32(&mut self, addr: Operand, offset: u32) -> Operand {
        self.em.tmp(
            I32,
            Op::Load {
                mem: Mem::I32,
                addr,
                offset,
            },
        )
    }

    pub fn store_u32(&mut self, addr: Operand, offset: u32, value: Operand) {
        self.em.emit(Stmt::Store {
            mem: Mem::I32,
            addr,
            offset,
            value,
        });
    }

    /// A list literal: a block of exactly its items, each owned.
    pub fn make_list(&mut self, es: &[ExprId], ty: TypeId, span: SrcSpan) -> R<Ev> {
        let info = self.list_info(ty, span)?;
        let items = self.evs(es)?;
        let mut owned = Vec::new();
        for (ev, e) in items.into_iter().zip(es) {
            let ety = self.ty_of(*e);
            owned.push(self.own(ev, ety, span)?);
        }
        let n = es.len() as u32;
        let size = n
            .checked_mul(info.stride)
            .and_then(|b| b.checked_add(info.items_at))
            .ok_or_else(|| NotCompiled::new("list literal too large", span))?;
        let p = self.em.local(I32);
        self.em.emit(Stmt::Alloc {
            dst: p,
            size: c32(size as i32),
        });
        let p = Operand::Local(p);
        self.store_u32(p, 4, c32(n as i32));
        self.store_u32(p, 8, c32(n as i32));
        for (k, vals) in owned.iter().enumerate() {
            store(
                &mut self.em,
                &info.item.shape,
                vals,
                p,
                info.items_at + k as u32 * info.stride,
            );
        }
        Ok(Ev::owned(vec![p]))
    }

    /// `list[i]`: the item, borrowed from the list (owned when the list was a temporary).
    pub fn list_index(&mut self, a: ExprId, b: ExprId, span: SrcSpan) -> R<Ev> {
        let mut vs = self.evs(&[a, b])?;
        let idx = vs.pop().map(|v| v.vals[0]).unwrap_or(c32(0));
        let list = vs.pop().unwrap_or(Ev::borrowed(Vec::new()));
        let (lt, ety) = (self.ty_of(a), self.ty_of(a));
        let info = self.list_info(lt, span)?;
        let p = list.vals[0];
        let len = self.load_u32(p, 4);
        let oob = self.bin32(BinKind::GeU, idx, len);
        self.trap_if(oob, TrapKind::Index, span);
        let addr = self.item_addr(p, idx, info.stride);
        let dst = self.em.locals_of(&info.item.flat);
        load(&mut self.em, &info.item.shape, &dst, addr, info.items_at);
        let vals: Vals = dst.into_iter().map(Operand::Local).collect();
        if list.owned {
            // The item outlives the temporary list that held it.
            self.dup_vals(&info.item.shape, &vals, span);
            self.release(&list, ety, span)?;
            return Ok(Ev::owned(vals));
        }
        Ok(Ev::borrowed(vals))
    }

    /// The cells `n` bytes of `Bytes` cost: one per 16, rounded up (bench-rt's `bytes_cells`).
    pub fn bytes_cells(&mut self, n: Operand) -> Operand {
        let up = self.bin32(BinKind::Add, n, c32(15));
        self.bin32(BinKind::ShrU, up, c32(4))
    }

    /// The cells to charge for `n` items of the list type `lt`: `n`, or `n` bytes' cells.
    pub fn cells_for(&mut self, lt: TypeId, n: Operand) -> Operand {
        if matches!(self.lw.ir.types.get(lt), Some(Ty::Bytes)) {
            self.bytes_cells(n)
        } else {
            n
        }
    }

    /// `Bytes(<list of u8>)`: the same block, as a `Bytes`; one cell per 16 bytes.
    pub fn bytes_of(&mut self, arg: ExprId, lt: TypeId, span: SrcSpan) -> R<Ev> {
        let ev = self.ev(arg)?;
        let len = self.load_u32(ev.vals[0], 4);
        let n = self.bytes_cells(len);
        let site = self.cells_site(span);
        self.em.emit(Stmt::Charge { n, site });
        Ok(Ev::owned(self.own(ev, lt, span)?))
    }

    /// `list.count`.
    pub fn list_count(&mut self, a: Ev, aty: TypeId, span: SrcSpan) -> R<Vals> {
        let n = self.load_u32(a.vals[0], 4);
        self.release(&a, aty, span)?;
        Ok(vec![n])
    }

    /// Runs `body(idx)` for `idx` in `0..n`: no step is charged (the pass is the lowering's own).
    pub fn counted_loop(&mut self, n: Operand, body: &mut dyn FnMut(&mut Self, Operand)) {
        let i = self.em.local(I32);
        // Locals are zero only on function entry: a loop run again in one activation (inside a
        // `for` or `while`) must start its count over.
        self.em.set(i, Op::Move(c32(0)));
        let (brk, top) = (self.em.label(), self.em.label());
        self.em.open();
        self.em.open();
        let done = self.bin32(BinKind::GeU, Operand::Local(i), n);
        self.em.emit(Stmt::BrIf { cond: done, label: brk });
        body(self, Operand::Local(i));
        self.em.set(i, Op::Bin(BinKind::Add, I32, Operand::Local(i), c32(1)));
        self.em.emit(Stmt::Br(top));
        let lbody = self.em.close();
        self.em.emit(Stmt::Loop {
            label: top,
            body: lbody,
        });
        let outer = self.em.close();
        self.em.emit(Stmt::Block {
            label: brk,
            body: outer,
        });
    }

    fn cells_site(&mut self, span: SrcSpan) -> crate::lir::SiteId {
        self.site(&[TrapKind::Cells], span)
    }

    /// `a + b` on two lists or two strings: only what is added is a cell.
    pub fn add(&mut self, a: Ev, b: Ev, tys: (TypeId, TypeId), result: TypeId, span: SrcSpan) -> R<Ev> {
        if matches!(self.lw.ir.types.get(result), Some(Ty::Str)) {
            let chars = self.load_u32(b.vals[0], 8);
            let site = self.cells_site(span);
            self.em.emit(Stmt::Charge { n: chars, site });
            let f = self.lw.str_cat_func();
            let out = self.em.local(I32);
            self.em.emit(Stmt::Call {
                dsts: vec![out],
                callee: Callee::Func(f),
                args: vec![a.vals[0], b.vals[0]],
            });
            self.release(&a, tys.0, span)?;
            self.release(&b, tys.1, span)?;
            return Ok(Ev::owned(vec![Operand::Local(out)]));
        }
        let info = self.list_info(result, span)?;
        let pa = self.own(a, tys.0, span)?[0];
        let q = self.unique(pa, info.heap);
        let lb = b.vals[0];
        let (len_a, len_b) = (self.load_u32(q, 4), self.load_u32(lb, 4));
        let total = self.bin32(BinKind::Add, len_a, len_b);
        if let Some(m) = info.max {
            let over = self.bin32(BinKind::GtU, total, c32(m as i32));
            self.trap_if(over, TrapKind::Capacity, span);
        }
        let site = self.cells_site(span);
        let cells = self.cells_for(result, len_b);
        self.em.emit(Stmt::Charge { n: cells, site });
        let q2 = self.grow(q, total, &info);
        // Items are copied, so each pointer in them gains a count.
        if info.item.shape.has_pointers() {
            let (shape, stride, items_at) = (info.item.shape.clone(), info.stride, info.items_at);
            self.counted_loop(len_b, &mut |fx, i| {
                let src = fx.item_addr(lb, i, stride);
                let dst = fx.em.locals_of(&info.item.flat);
                load(&mut fx.em, &shape, &dst, src, items_at);
                let vals: Vals = dst.into_iter().map(Operand::Local).collect();
                fx.dup_vals(&shape, &vals, span);
            });
        }
        let from = self.bin32(BinKind::Add, lb, c32(info.items_at as i32));
        let at = self.item_addr(q2, len_a, info.stride);
        let to = self.bin32(BinKind::Add, at, c32(info.items_at as i32));
        let bytes = if info.stride == 1 {
            len_b
        } else {
            self.bin32(BinKind::Mul, len_b, c32(info.stride as i32))
        };
        self.em.emit(Stmt::Copy {
            dst: to,
            src: from,
            len: bytes,
        });
        self.store_u32(q2, 4, total);
        self.release(&b, tys.1, span)?;
        Ok(Ev::owned(vec![q2]))
    }

    /// `Unique` of a list pointer.
    pub fn unique(&mut self, p: Operand, heap: HeapId) -> Operand {
        let q = self.em.local(I32);
        self.em.emit(Stmt::Unique { dst: q, value: p, heap });
        Operand::Local(q)
    }

    /// The unique list `q` with room for `need` items (the prelude's `rt_grow` when it has not).
    pub fn grow(&mut self, q: Operand, need: Operand, info: &ListInfo) -> Operand {
        let out = self.em.local(I32);
        self.em.set(out, Op::Move(q));
        let cap = self.load_u32(q, 8);
        let short = self.bin32(BinKind::GtU, need, cap);
        self.em.open();
        self.em.emit(Stmt::Call {
            dsts: vec![out],
            callee: Callee::Func(GROW),
            args: vec![q, need, c32(info.items_at as i32), c32(info.stride as i32)],
        });
        let then = self.em.close();
        self.em.emit(Stmt::If {
            cond: short,
            then,
            els: None,
        });
        Operand::Local(out)
    }

    /// `place.push(items...)`.
    pub fn push(&mut self, place: &bench_ir::Place, args: &[ExprId], span: SrcSpan, _s: StmtId) -> R<()> {
        let evs = self.evs(args)?;
        let mut items = Vec::new();
        for (ev, e) in evs.into_iter().zip(args) {
            let ety = self.ty_of(*e);
            items.push(self.own(ev, ety, span)?);
        }
        let t = self.walk(place, span, true)?;
        let super::place::Target {
            shape: crate::layout::Shape::Pointer { ty: lt, .. },
            ..
        } = &t
        else {
            return self.err("push on a non-list", span);
        };
        let info = self.list_info(*lt, span)?;
        let ptr = self.target_ptr(&t)?;
        let q = self.unique(ptr, info.heap);
        let len = self.load_u32(q, 4);
        let n = items.len() as i32;
        if let Some(m) = info.max {
            for k in 0..n {
                let at = self.bin32(BinKind::Add, len, c32(k));
                let full = self.bin32(BinKind::GeU, at, c32(m as i32));
                self.trap_if(full, TrapKind::Capacity, span);
            }
        }
        let total = self.bin32(BinKind::Add, len, c32(n));
        let q2 = self.grow(q, total, &info);
        self.target_set_ptr(&t, q2);
        for (k, vals) in items.iter().enumerate() {
            let at = self.bin32(BinKind::Add, len, c32(k as i32));
            let addr = self.item_addr(q2, at, info.stride);
            store(&mut self.em, &info.item.shape, vals, addr, info.items_at);
        }
        self.store_u32(q2, 4, total);
        if !self.f.core {
            let site = self.cells_site(span);
            let cells = self.cells_for(*lt, c32(n));
            self.em.emit(Stmt::Charge { n: cells, site });
        }
        Ok(())
    }
}
