//! Inlines the fast paths of `Dup`, `Drop` and `Unique`. Most counts a program touches change
//! nothing but a number (a drop that leaves the block alive, a dup, a unique block), yet each costs
//! a call into the prelude, and a drop two. The pass writes the prelude's own tests in place
//! (`prelude.rs`: `count_or_return`, `release`, `unique`) and calls the runtime only where it has
//! work:
//!
//! - `Dup(p)`: nothing when `p` is null or its count is 0 (immortal), else the count plus one.
//! - `Drop(p, h)`: nothing when null or immortal; above 1 the count less one; at exactly 1
//!   `rt_drop(p, h)`, which frees the block and walks its children.
//! - `Unique { dst, p, h }`: `p` itself at count 1, else `rt_unique_<h>(p)`. Like the runtime's, the
//!   test reads the count of `p` and so does not take a null.
//!
//! Every count, free and copy is the runtime's, so the live-block and copy counters agree with the
//! unexpanded program. The statements stay the lowering's vocabulary: this pass is the one that
//! expands them, so a pass before it still sees them whole. The prelude's own functions are left
//! alone (their dups and drops are calls, and an expansion there would only grow the module).
//! A function takes three temporaries, shared by all its sites; `reuse-locals` runs after and
//! packs them.

use crate::lir::*;

/// Expands every `Dup`, `Drop` and `Unique` of the program's own functions.
pub fn inline_rc(p: &mut Program) {
    let Some(rt) = p.runtime.clone() else {
        return;
    };
    for f in p.funcs.iter_mut().filter(|f| !f.name.starts_with("rt_")) {
        inline_func_rc(f, &rt);
    }
}

/// Expands the heap statements of one function against the runtime's function ids.
pub fn inline_func_rc(f: &mut Func, rt: &Runtime) {
    let has = f
        .blocks
        .iter()
        .flatten()
        .any(|s| matches!(s, Stmt::Dup(_) | Stmt::Drop { .. } | Stmt::Unique { .. }));
    if !has {
        return;
    }
    let mut cx = Cx::new(f, rt);
    for b in 0..cx.f.blocks.len() {
        // New blocks are pushed past the end and hold no heap statement, so the walk of the
        // original range sees every site once.
        let old = std::mem::take(&mut cx.f.blocks[b]);
        let mut out = Vec::with_capacity(old.len());
        for s in old {
            match s {
                Stmt::Dup(p) => cx.dup(&mut out, p),
                Stmt::Drop { value, heap } => cx.drop_(&mut out, value, heap),
                Stmt::Unique { dst, value, heap } => cx.unique(&mut out, dst, value, heap),
                s => out.push(s),
            }
        }
        cx.f.blocks[b] = out;
    }
}

struct Cx<'a> {
    f: &'a mut Func,
    rt: &'a Runtime,
    /// `p != 0`, the count, and a scratch for the count's new value.
    live: LocalId,
    count: LocalId,
    next: LocalId,
}

fn set(dst: LocalId, op: Op) -> Stmt {
    Stmt::Set { dst, op }
}

impl<'a> Cx<'a> {
    fn new(f: &'a mut Func, rt: &'a Runtime) -> Self {
        let local = |f: &mut Func| {
            f.locals.push(ScalarTy::I32);
            LocalId(f.locals.len() as u32 - 1)
        };
        let (live, count, next) = (local(f), local(f), local(f));
        Cx {
            f,
            rt,
            live,
            count,
            next,
        }
    }

    fn block(&mut self, body: Vec<Stmt>) -> BlockId {
        self.f.blocks.push(body);
        BlockId(self.f.blocks.len() as u32 - 1)
    }

    fn if_(&mut self, cond: LocalId, then: Vec<Stmt>, els: Option<Vec<Stmt>>) -> Stmt {
        let then = self.block(then);
        let els = els.map(|e| self.block(e));
        Stmt::If {
            cond: cond.into(),
            then,
            els,
        }
    }

    fn bin(&self, kind: BinKind, a: LocalId, n: i32) -> Op {
        Op::Bin(kind, ScalarTy::I32, a.into(), i32c(n))
    }

    fn store(&self, p: Operand, v: LocalId) -> Stmt {
        Stmt::Store {
            mem: Mem::I32,
            addr: p,
            offset: 0,
            value: v.into(),
        }
    }

    fn load(&self, p: Operand) -> Stmt {
        set(
            self.count,
            Op::Load {
                mem: Mem::I32,
                addr: p,
                offset: 0,
            },
        )
    }

    /// `if p { c = load p; if c { <inner> } }`: past null and immortal blocks.
    fn counted(&mut self, out: &mut Vec<Stmt>, p: Operand, inner: Vec<Stmt>) {
        let inner = self.if_(self.count, inner, None);
        let guarded = vec![self.load(p), inner];
        out.push(set(self.live, Op::Bin(BinKind::Ne, ScalarTy::I32, p, i32c(0))));
        let s = self.if_(self.live, guarded, None);
        out.push(s);
    }

    fn dup(&mut self, out: &mut Vec<Stmt>, p: Operand) {
        let inner = vec![
            set(self.next, self.bin(BinKind::Add, self.count, 1)),
            self.store(p, self.next),
        ];
        self.counted(out, p, inner);
    }

    fn drop_(&mut self, out: &mut Vec<Stmt>, p: Operand, heap: HeapId) {
        let shared = vec![
            set(self.next, self.bin(BinKind::Sub, self.count, 1)),
            self.store(p, self.next),
        ];
        let last = vec![Stmt::Call {
            dsts: vec![],
            callee: Callee::Func(self.rt.drop),
            args: vec![p, i32c(heap.0 as i32)],
        }];
        let more = set(self.next, self.bin(BinKind::GtU, self.count, 1));
        let pick = self.if_(self.next, shared, Some(last));
        self.counted(out, p, vec![more, pick]);
    }

    fn unique(&mut self, out: &mut Vec<Stmt>, dst: LocalId, p: Operand, heap: HeapId) {
        let Some(&u) = self.rt.unique.get(heap.0 as usize) else {
            // No such heap: leave the statement for the verifier to name.
            out.push(Stmt::Unique { dst, value: p, heap });
            return;
        };
        out.push(self.load(p));
        out.push(set(self.live, self.bin(BinKind::Eq, self.count, 1)));
        let own = vec![set(dst, Op::Move(p))];
        let copy = vec![Stmt::Call {
            dsts: vec![dst],
            callee: Callee::Func(u),
            args: vec![p],
        }];
        let s = self.if_(self.live, own, Some(copy));
        out.push(s);
    }
}
