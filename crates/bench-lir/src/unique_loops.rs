//! Takes the uniqueness tests of a list out of a loop that cannot share it. A change to a list
//! item is `Unique` first (copy-on-write); in a loop that writes `xs[k]` every pass, each pass tests
//! the count again though nothing in the loop could have raised it, and once inline-rc expands the
//! test, a wasm engine inlines the copy arm into the loop and spills the loop's values around it
//! (project/2026-12-06-fm-generated-code-costs.md).
//!
//! The pass **hoists** the test: before such a loop, `x = Unique(x)` (under `x != 0`), and inside
//! it each `Unique` of `x` becomes `x` itself. A copy-on-write copy charges nothing (`rt_unique_<h>`
//! has no `Charge`, and bench-eval counts no cells for one), so moving it to the loop's entry keeps
//! every step, depth and cell count and every value: a list shared at the entry is copied there
//! instead of at the loop's first write. The one difference is a copy where the loop would have made
//! none (it runs zero times, or never writes the list): one more allocation and one more on the
//! copies counter, neither held to bench-eval. Versioning the loop instead (a copy of it without the
//! tests, entered once every list is held once) kept the copies where they were, but the second
//! loop cost V8 most of the gain (README, Decisions).
//!
//! A list `x` qualifies for a loop when, inside it (nested loops included):
//! - something makes it unique (`Unique { q, x }`), and every write of `x` is the `x = q` right
//!   after such a `Unique`, so `x` names one block from the loop's entry to its end;
//! - no value that may hold `x`'s pointer (anything computed from `x`, flow-insensitively over the
//!   whole function, loads excepted) is `Dup`ped, dropped, passed to a call, stored, copied or
//!   filled: those are the ways a count could rise, fall or reach memory.
//!
//! Why that is enough: a `Unique` that finds count 1 changes the block in place, so the lowering
//! already holds that a count of 1 means `x` is the block's only holder; a load cannot give the
//! pointer back (only a counted holder could have stored it). So once the entry's `Unique` leaves
//! the count at 1 it stays 1 to the loop's end, and every `Unique` of `x` in the loop would have
//! returned `x`. A `Unique` of another name needs no rule: at count 1 it changes nothing, and a
//! block held once is no other block's child.
//!
//! Loops are taken outermost first, so a list is tested once per entry of the outermost loop that
//! cannot share it; an inner loop is then walked for the lists left. Runs before inline-rc, which
//! expands the `Unique`s left, the hoisted ones included.

use crate::lir::*;
use std::collections::{BTreeSet, HashMap, HashSet};

const I32: ScalarTy = ScalarTy::I32;

/// Hoists the uniqueness tests out of every loop of the program's own functions that writes a
/// list it cannot share.
pub fn unique_loops(p: &mut Program) {
    for f in p.funcs.iter_mut().filter(|f| !f.name.starts_with("rt_")) {
        unique_func_loops(f);
    }
}

/// Hoists the tests out of the loops of one function.
pub fn unique_func_loops(f: &mut Func) {
    if !f.blocks.iter().flatten().any(|s| matches!(s, Stmt::Unique { .. })) {
        return;
    }
    let mut cx = Cx {
        flows: flows(f),
        reach: HashMap::new(),
        f,
    };
    let body = cx.f.body;
    cx.visit(body);
}

fn children(s: &Stmt) -> Vec<BlockId> {
    match s {
        Stmt::Block { body, .. } | Stmt::Loop { body, .. } => vec![*body],
        Stmt::If { then, els, .. } => std::iter::once(*then).chain(*els).collect(),
        _ => Vec::new(),
    }
}

fn op_locals(op: &Op) -> Vec<LocalId> {
    let ops: Vec<&Operand> = match op {
        Op::Move(a) | Op::Un(_, _, a) | Op::Convert { a, .. } | Op::Reinterpret { a, .. } => vec![a],
        Op::Bin(_, _, a, b) => vec![a, b],
        Op::Select { cond, a, b } => vec![cond, a, b],
        // A load reads memory, which holds no uncounted copy of a block held once.
        Op::Load { .. } | Op::RunBlock => Vec::new(),
    };
    ops.into_iter().filter_map(local).collect()
}

fn local(o: &Operand) -> Option<LocalId> {
    match o {
        Operand::Local(l) => Some(*l),
        Operand::Const(_) => None,
    }
}

/// Where each local's value may flow in one statement: into the result of an operation on it, of
/// a `Unique` of it, or of a call given it.
fn flows(f: &Func) -> HashMap<LocalId, Vec<LocalId>> {
    let mut to: HashMap<LocalId, Vec<LocalId>> = HashMap::new();
    for s in f.blocks.iter().flatten() {
        let (from, dsts): (Vec<LocalId>, Vec<LocalId>) = match s {
            Stmt::Set { dst, op } => (op_locals(op), vec![*dst]),
            Stmt::Unique { dst, value, .. } => (local(value).into_iter().collect(), vec![*dst]),
            Stmt::Call { dsts, args, .. } => (args.iter().filter_map(local).collect(), dsts.clone()),
            _ => continue,
        };
        for a in from {
            to.entry(a).or_default().extend(dsts.iter().copied());
        }
    }
    to
}

/// The locals a statement writes.
fn writes(s: &Stmt) -> Vec<LocalId> {
    match s {
        Stmt::Set { dst, .. } | Stmt::Alloc { dst, .. } | Stmt::Unique { dst, .. } => vec![*dst],
        Stmt::Call { dsts, .. } => dsts.clone(),
        _ => Vec::new(),
    }
}

/// The locals a statement hands somewhere a count could change or a second holder appear.
fn escapes(s: &Stmt) -> Vec<LocalId> {
    let ops: Vec<&Operand> = match s {
        Stmt::Dup(v) | Stmt::Drop { value: v, .. } => vec![v],
        Stmt::Call { args, .. } => args.iter().collect(),
        Stmt::Store { value, .. } => vec![value],
        Stmt::Copy { dst, src, len } => vec![dst, src, len],
        Stmt::Fill { dst, byte, len } => vec![dst, byte, len],
        _ => Vec::new(),
    };
    ops.into_iter().filter_map(local).collect()
}

struct Cx<'a> {
    f: &'a mut Func,
    flows: HashMap<LocalId, Vec<LocalId>>,
    /// Every local `x`'s value may reach, `x` included (memoized).
    reach: HashMap<LocalId, HashSet<LocalId>>,
}

impl Cx<'_> {
    /// Hoists out of the loops under block `b`, outermost first.
    fn visit(&mut self, b: BlockId) {
        let mut i = 0;
        while let Some(s) = self.f.blocks[b.0 as usize].get(i).cloned() {
            if let Stmt::Loop { body, .. } = s {
                let lists = self.unshared(body);
                if !lists.is_empty() {
                    let entry = self.hoist(body, &lists);
                    let n = entry.len();
                    self.f.blocks[b.0 as usize].splice(i..i, entry);
                    i += n;
                }
            }
            for c in children(&s) {
                self.visit(c);
            }
            i += 1;
        }
    }

    fn reach(&mut self, x: LocalId) -> &HashSet<LocalId> {
        let flows = &self.flows;
        self.reach.entry(x).or_insert_with(|| {
            let mut seen = HashSet::from([x]);
            let mut todo = vec![x];
            while let Some(a) = todo.pop() {
                for &d in flows.get(&a).into_iter().flatten() {
                    if seen.insert(d) {
                        todo.push(d);
                    }
                }
            }
            seen
        })
    }

    /// The statement lists under `b`, `b` included.
    fn lists(&self, b: BlockId) -> Vec<BlockId> {
        let mut out = vec![b];
        let mut i = 0;
        while i < out.len() {
            if let Some(stmts) = self.f.block(out[i]) {
                out.extend(stmts.iter().flat_map(children));
            }
            i += 1;
        }
        out
    }

    /// The lists the loop body `body` makes unique and cannot share (module doc).
    fn unshared(&mut self, body: BlockId) -> Vec<LocalId> {
        let lists = self.lists(body);
        let mut ok: BTreeSet<LocalId> = lists
            .iter()
            .flat_map(|b| self.f.blocks[b.0 as usize].iter())
            .filter_map(|s| match s {
                Stmt::Unique {
                    value: Operand::Local(x),
                    ..
                } => Some(*x),
                _ => None,
            })
            .filter(|x| self.f.locals.get(x.0 as usize) == Some(&I32))
            .collect();
        if ok.is_empty() {
            return Vec::new();
        }
        // Written other than by `x = q` right after `q = Unique(x)`.
        let mut rewritten = BTreeSet::new();
        // Handed to a `Dup`, a drop, a call, a store, a copy or a fill.
        let mut escaped = HashSet::new();
        for b in &lists {
            let list = &self.f.blocks[b.0 as usize];
            for (i, s) in list.iter().enumerate() {
                for d in writes(s) {
                    let paired = matches!(s, Stmt::Set { dst, op: Op::Move(Operand::Local(q)) }
                        if *dst == d && i > 0 && matches!(&list[i - 1],
                            Stmt::Unique { dst: u, value: Operand::Local(v), .. } if u == q && *v == d));
                    if !paired {
                        rewritten.insert(d);
                    }
                }
                escaped.extend(escapes(s));
            }
        }
        ok.retain(|x| !rewritten.contains(x));
        let mut keep = Vec::new();
        for x in ok {
            let r = self.reach(x);
            if !escaped.iter().any(|v| r.contains(v)) {
                keep.push(x);
            }
        }
        keep
    }

    /// Makes each `Unique` of `lists` under the loop body `body` the list itself, and returns the
    /// statements that go before the loop: per list, `if x != 0 { q = Unique(x); x = q }` (a null
    /// would fault where the loop might never have read it).
    fn hoist(&mut self, body: BlockId, lists: &[LocalId]) -> Vec<Stmt> {
        let under = self.lists(body);
        let mut heap_of = HashMap::new();
        for b in under {
            for s in &mut self.f.blocks[b.0 as usize] {
                if let Stmt::Unique {
                    dst,
                    value: Operand::Local(x),
                    heap,
                } = *s
                    && lists.contains(&x)
                {
                    heap_of.insert(x, heap);
                    *s = Stmt::Set {
                        dst,
                        op: Op::Move(x.into()),
                    };
                }
            }
        }
        let mut out = Vec::new();
        for &x in lists {
            let (live, q) = (self.local(), self.local());
            let then = vec![
                Stmt::Unique {
                    dst: q,
                    value: x.into(),
                    heap: heap_of[&x],
                },
                Stmt::Set {
                    dst: x,
                    op: Op::Move(q.into()),
                },
            ];
            self.f.blocks.push(then);
            let then = BlockId(self.f.blocks.len() as u32 - 1);
            out.push(Stmt::Set {
                dst: live,
                op: Op::Bin(BinKind::Ne, I32, x.into(), i32c(0)),
            });
            out.push(Stmt::If {
                cond: live.into(),
                then,
                els: None,
            });
        }
        // The hoisted `Unique`s are new flows from each list.
        self.flows = flows(self.f);
        self.reach.clear();
        out
    }

    fn local(&mut self) -> LocalId {
        self.f.locals.push(I32);
        LocalId(self.f.locals.len() as u32 - 1)
    }
}
