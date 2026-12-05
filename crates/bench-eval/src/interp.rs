//! The machine: budgets, frames, and calling a declared function or a function value.

use crate::trap::{Budget, Flow, R, Trap, TrapKind};
use crate::value::{FuncVal, Val};
use bench_check::{Checked, CheckedFile, DeclInfo, DeclRef, ExprInfo, FileId, LocalKind, Res, TyId, TyKind};
use bench_syntax::ast::{BlockId, Body, Decl, ExprId, ExprKind};
use std::rc::Rc;
use wb_base::{OrderedMap, Span};

/// One activation: the locals of the declaration being run (a lambda shares its enclosing
/// declaration's numbering).
pub(crate) struct Frame<'a> {
    pub fid: FileId,
    pub file: &'a CheckedFile,
    pub locals: Vec<Val>,
}

impl<'a> Frame<'a> {
    pub fn new(ck: &'a Checked, fid: FileId, nlocals: usize) -> Frame<'a> {
        Frame {
            fid,
            file: ck.file(fid),
            locals: vec![Val::Unit; nlocals],
        }
    }
    pub fn info(&self, e: ExprId) -> Option<&'a ExprInfo> {
        self.file.expr(e)
    }
    pub fn span(&self, e: ExprId) -> Span {
        self.file.parsed.ast[e].span
    }
}

pub(crate) struct Machine<'a> {
    pub ck: &'a Checked,
    pub consts: OrderedMap<DeclRef, Val>,
    pub budget: Budget,
    pub steps: u64,
    pub depth: u32,
    pub cells: u64,
    /// Expressions and blocks being run at once: bounds the native stack when each call nests
    /// deeply (see `NEST_CAP`).
    pub nest: u32,
}

/// The most expressions and blocks that may be live at once. A frame of the evaluator spine is
/// a few hundred bytes, so this keeps the whole machine inside a 1 MiB stack (tested); the
/// depth budget trips first for any ordinary recursion.
pub(crate) const NEST_CAP: u32 = 2500;

/// What a call hands back: the value or failure, and the final value of each `inout` parameter
/// (by position) for the caller to store in its place.
pub(crate) struct Called {
    pub r: R,
    pub inouts: Vec<(usize, Val)>,
}

impl<'a> Machine<'a> {
    pub fn new(ck: &'a Checked, budget: Budget) -> Machine<'a> {
        Machine {
            ck,
            consts: OrderedMap::new(),
            budget,
            steps: 0,
            depth: 0,
            cells: 0,
            nest: 0,
        }
    }

    pub fn reset(&mut self) {
        self.steps = 0;
        self.depth = 0;
        self.cells = 0;
        self.nest = 0;
    }

    /// An internal error at `span`: the checked tree has a shape this interpreter does not run.
    pub fn internal(&self, fid: FileId, span: Span) -> Flow {
        Flow::Internal(crate::trap::Internal { file: fid, span })
    }

    pub fn trap_at(&self, fid: FileId, kind: TrapKind, span: Span) -> Flow {
        Flow::Trap(Box::new(Trap { kind, file: fid, span }))
    }

    /// One step: a loop pass or a call.
    pub fn tick(&mut self, fid: FileId, span: Span) -> R<()> {
        self.steps += 1;
        if self.steps > self.budget.steps {
            return Err(self.trap_at(fid, TrapKind::Steps, span));
        }
        Ok(())
    }

    /// `n` list items made.
    pub fn charge(&mut self, n: usize, fid: FileId, span: Span) -> R<()> {
        self.cells = self.cells.saturating_add(n as u64);
        if self.cells > self.budget.cells {
            return Err(self.trap_at(fid, TrapKind::Cells, span));
        }
        Ok(())
    }

    /// Traps `cells` if making `n` more cells would pass the budget, without counting them: for
    /// an operation to call before it allocates a result it will be charged for afterwards.
    pub fn guard(&self, n: usize, fid: FileId, span: Span) -> R<()> {
        if self.cells.saturating_add(n as u64) > self.budget.cells {
            return Err(self.trap_at(fid, TrapKind::Cells, span));
        }
        Ok(())
    }

    pub fn kind(&self, t: TyId) -> &'a TyKind {
        let ck: &'a Checked = self.ck;
        ck.types.kind(ck.types.optional_inner(t).unwrap_or(t))
    }

    pub fn decl(&self, d: DeclRef) -> &'a Decl {
        &self.ck.file(d.file).parsed.file.decls[d.index as usize]
    }

    /// The slot of `d`'s first parameter. A lambda in a parameter default is numbered before the
    /// parameters (the checker numbers locals in the order it meets them), so they do not
    /// always start at slot 0.
    fn first_param_slot(&self, d: DeclRef) -> usize {
        self.ck.file(d.file).bodies.get(d.index as usize).map_or(0, |b| {
            b.locals
                .iter()
                .position(|l| matches!(l.kind, LocalKind::Param | LocalKind::InoutParam))
                .unwrap_or(0)
        })
    }

    pub fn nlocals(&self, d: DeclRef) -> usize {
        self.ck
            .file(d.file)
            .bodies
            .get(d.index as usize)
            .map_or(0, |b| b.locals.len())
    }

    /// Evaluates a default (`ParamSig::default`, a field's default) in its declaring file.
    pub fn eval_default(&mut self, d: DeclRef, e: ExprId) -> R {
        let mut fr = Frame::new(self.ck, d.file, self.nlocals(d));
        self.eval(&mut fr, e)
    }

    /// Calls the declared function `d`. `args` may be shorter than the parameters: the rest take
    /// their defaults. `site` is where the call stands, for a depth or step trap.
    pub fn call_fn(&mut self, d: DeclRef, mut args: Vec<Val>, site: (FileId, Span)) -> Called {
        let fail = |f: Flow| Called {
            r: Err(f),
            inouts: Vec::new(),
        };
        let (Decl::Fn(f), Some(DeclInfo::Fn(sig))) = (self.decl(d), self.ck.decl(d)) else {
            return fail(self.internal(site.0, site.1));
        };
        for p in sig.params.iter().skip(args.len()) {
            let v = match p.default {
                Some(e) => self.eval_default(d, e),
                None => Ok(Val::None),
            };
            match v {
                Ok(v) => args.push(v),
                Err(e) => return fail(e),
            }
        }
        // Charged on entry, after the arguments and defaults are evaluated.
        if let Err(f) = self.tick(site.0, site.1) {
            return fail(f);
        }
        if self.depth + 1 > self.budget.depth {
            return fail(self.trap_at(site.0, TrapKind::Depth, site.1));
        }
        let mut fr = Frame::new(self.ck, d.file, self.nlocals(d));
        let base = self.first_param_slot(d);
        for (i, a) in args.into_iter().enumerate() {
            if let Some(slot) = fr.locals.get_mut(base + i) {
                *slot = a;
            }
        }
        self.depth += 1;
        let r = self.run_block(&mut fr, f.body);
        self.depth -= 1;
        let inouts = sig
            .params
            .iter()
            .enumerate()
            .filter(|(_, p)| p.inout)
            .map(|(i, _)| (i, std::mem::replace(&mut fr.locals[base + i], Val::Unit)))
            .collect();
        Called {
            r: finish(r.map(|()| Val::Unit)),
            inouts,
        }
    }

    /// Runs a function body; a `return` arrives as `Err(Flow::Return)`.
    fn run_block(&mut self, fr: &mut Frame<'a>, b: BlockId) -> R<()> {
        self.exec_block(fr, b)
    }

    /// Calls a function value: a named function, a core function or a lambda.
    pub fn call_value(&mut self, f: &Val, mut args: Vec<Val>, site: (FileId, Span)) -> R {
        let Val::Func(func) = f else {
            return Err(self.internal(site.0, site.1));
        };
        let func: Rc<FuncVal> = func.clone();
        match &*func {
            FuncVal::Fn(d) => self.call_fn(*d, args, site).r,
            FuncVal::Core(d) => {
                // A core function is no step, and no depth.
                self.core_by_value(*d, &mut args, site)
            }
            FuncVal::Lambda {
                file,
                expr,
                captures,
                nlocals,
            } => {
                self.tick(site.0, site.1)?;
                if self.depth + 1 > self.budget.depth {
                    return Err(self.trap_at(site.0, TrapKind::Depth, site.1));
                }
                let mut fr = Frame::new(self.ck, *file, *nlocals);
                for (id, v) in captures {
                    fr.locals[id.0 as usize] = v.clone();
                }
                let ast = &fr.file.parsed.ast;
                let ExprKind::Lambda { body, .. } = &ast[*expr].kind else {
                    return Err(self.internal(site.0, site.1));
                };
                let Some(Res::Lambda(li)) = fr.info(*expr).map(|i| &i.res) else {
                    return Err(self.internal(site.0, site.1));
                };
                for (id, v) in li.params.iter().zip(args) {
                    fr.locals[id.0 as usize] = v;
                }
                self.depth += 1;
                let r = match body {
                    Body::Expr(e) => self.eval(&mut fr, *e),
                    Body::Block(b) => self.exec_block(&mut fr, *b).map(|()| Val::Unit),
                };
                self.depth -= 1;
                finish(r)
            }
        }
    }
}

/// Turns what a body ended in into what its call gives: `return` is the value, and a failure
/// raised inside (`fail`, `try`) is the call's failure.
pub(crate) fn finish(r: R) -> R {
    match r {
        Err(Flow::Return(v)) => Ok(v),
        Err(Flow::Raise(v)) => Err(Flow::Fail(v)),
        Err(Flow::Break) | Err(Flow::Continue) => Ok(Val::Unit),
        other => other,
    }
}
