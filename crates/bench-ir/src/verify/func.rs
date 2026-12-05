//! One function: its signature, its locals, and the walk over its statements that keeps scope.

use super::{Finding, Node, PrimSigs, Rule};
use crate::ir::*;
use crate::types::{Ty, TypeId};
use std::collections::HashSet;

/// What the walk has left to do. Statements and blocks are visited with this explicit stack, so
/// nesting depth costs heap, not host stack.
pub(super) enum Work {
    /// Open a scope, bind the locals, then visit the block's statements.
    Block(BlockId, Vec<LocalId>),
    Stmt(StmtId),
    /// Leave the innermost scope; its locals stop being visible.
    Close,
    /// Leave the innermost loop.
    PopLabel,
    /// Bind a local in the scope now innermost (a `TryCall`'s `ok` after a diverging `on_fail`).
    BindOuter(LocalId),
}

pub(super) struct Walk<'a> {
    pub p: &'a Program,
    pub f: &'a Function,
    pub fid: FuncId,
    pub sigs: Option<&'a dyn PrimSigs>,
    pub out: &'a mut Vec<Finding>,
    pub seen_expr: Vec<bool>,
    seen_stmt: Vec<bool>,
    seen_block: Vec<bool>,
    bound: Vec<bool>,
    in_scope: Vec<bool>,
    frames: Vec<Vec<LocalId>>,
    labels_used: HashSet<u32>,
    pub labels_active: Vec<Label>,
}

pub(super) fn check_function(
    p: &Program,
    fid: FuncId,
    f: &Function,
    sigs: Option<&dyn PrimSigs>,
    out: &mut Vec<Finding>,
) {
    let mut w = Walk {
        p,
        f,
        fid,
        sigs,
        out,
        seen_expr: vec![false; f.exprs.len()],
        seen_stmt: vec![false; f.stmts.len()],
        seen_block: vec![false; f.blocks.len()],
        bound: vec![false; f.locals.len()],
        in_scope: vec![false; f.locals.len()],
        frames: Vec::new(),
        labels_used: HashSet::new(),
        labels_active: Vec::new(),
    };
    w.signature();
    w.run();
}

impl<'a> Walk<'a> {
    pub fn report(&mut self, rule: Rule, node: Node, message: String) {
        self.out.push(Finding {
            rule,
            func: Some(self.fid),
            node,
            message,
        });
    }

    pub fn show(&self, t: TypeId) -> String {
        self.p.types.show(t)
    }

    pub fn ty(&self, t: TypeId) -> Option<&'a Ty> {
        let p: &'a Program = self.p;
        p.types.get(t)
    }

    pub fn find(&self, ty: &Ty) -> Option<TypeId> {
        self.p.types.find(ty)
    }

    pub fn local_ty(&self, l: LocalId) -> Option<TypeId> {
        self.f.local(l).map(|l| l.ty)
    }

    /// Reports `TypeMismatch` unless the two ids are one type.
    pub fn same(&mut self, at: Node, what: &str, got: TypeId, want: TypeId) -> bool {
        if got == want {
            return true;
        }
        let msg = format!("{what} has type {}, expected {}", self.show(got), self.show(want));
        self.report(Rule::TypeMismatch, at, msg);
        false
    }

    pub fn check_span(&mut self, at: Node, span: crate::span::SrcSpan) {
        if span.file.0 as usize >= self.p.files.len() {
            let msg = format!(
                "span in file {}, and the program has {} files",
                span.file.0,
                self.p.files.len()
            );
            self.report(Rule::BadSpan, at, msg);
        }
    }

    /// A local read: it exists and is in scope.
    pub fn use_local(&mut self, l: LocalId, at: Node) -> bool {
        if l.index() >= self.f.locals.len() {
            let msg = format!("local l{} does not exist ({} locals)", l.0, self.f.locals.len());
            self.report(Rule::UnknownLocal, at, msg);
            return false;
        }
        if !self.in_scope[l.index()] {
            let msg = format!(
                "local l{} ({}) is not in scope here",
                l.0,
                self.f.locals[l.index()].name
            );
            self.report(Rule::OutOfScope, at, msg);
            return false;
        }
        true
    }

    /// A local bound here: it exists, is bound nowhere else, and is visible to the rest of the
    /// innermost scope.
    pub fn bind(&mut self, l: LocalId, at: Node) {
        if l.index() >= self.f.locals.len() {
            let msg = format!("local l{} does not exist ({} locals)", l.0, self.f.locals.len());
            self.report(Rule::UnknownLocal, at, msg);
            return;
        }
        if self.bound[l.index()] {
            let msg = format!(
                "local l{} ({}) is bound at two sites",
                l.0,
                self.f.locals[l.index()].name
            );
            self.report(Rule::Rebound, at, msg);
        }
        self.bound[l.index()] = true;
        self.in_scope[l.index()] = true;
        if let Some(frame) = self.frames.last_mut() {
            frame.push(l);
        }
    }

    /// Declares a loop's label and makes it the innermost target.
    pub fn enter_loop(&mut self, label: Label, at: Node, work: &mut Vec<Work>) {
        if !self.labels_used.insert(label.0) {
            self.report(Rule::BadLabel, at, format!("label {} names two loops", label.0));
        }
        self.labels_active.push(label);
        work.push(Work::PopLabel);
    }

    fn signature(&mut self) {
        let f = self.f;
        let at = Node::Function;
        for (i, l) in f.locals.iter().enumerate() {
            let at = Node::Local(LocalId(i as u32));
            match self.ty(l.ty) {
                None => {
                    let msg = format!("local {} has type t{}, not in the table", l.name, l.ty.0);
                    self.report(Rule::BadTypeId, at, msg);
                }
                Some(Ty::Unit) => {
                    let msg = format!("local {} has type unit", l.name);
                    self.report(Rule::UnitMisused, at, msg);
                }
                Some(_) => {}
            }
            self.check_span(at, l.span);
        }
        if self.ty(f.result).is_none() {
            let msg = format!("result type t{} is not in the table", f.result.0);
            self.report(Rule::BadTypeId, at, msg);
        }
        if let Some(fails) = f.fails {
            match self.ty(fails) {
                None => {
                    let msg = format!("failure type t{} is not in the table", fails.0);
                    self.report(Rule::BadTypeId, at, msg);
                }
                Some(Ty::Unit) => {
                    self.report(Rule::UnitMisused, at, "the failure type is unit".to_string());
                }
                Some(_) => {}
            }
        }
        if f.block(f.body).is_none() {
            let msg = format!("body block b{} does not exist", f.body.0);
            self.report(Rule::BadId, at, msg);
        }
    }

    fn run(&mut self) {
        let f = self.f;
        // The parameters are bound in the outermost scope.
        self.frames.push(Vec::new());
        for p in &f.params {
            self.bind(p.local, Node::Function);
        }
        let mut work = vec![Work::Block(f.body, Vec::new())];
        while let Some(w) = work.pop() {
            match w {
                Work::Block(b, binds) => self.open_block(b, binds, &mut work),
                Work::Stmt(s) => self.visit_stmt(s, &mut work),
                Work::Close => {
                    for l in self.frames.pop().unwrap_or_default() {
                        self.in_scope[l.index()] = false;
                    }
                }
                Work::PopLabel => {
                    self.labels_active.pop();
                }
                Work::BindOuter(l) => self.bind(l, Node::Function),
            }
        }
    }

    fn open_block(&mut self, b: BlockId, binds: Vec<LocalId>, work: &mut Vec<Work>) {
        let f = self.f;
        let Some(stmts) = f.block(b) else {
            self.report(Rule::BadId, Node::Block(b), format!("block b{} does not exist", b.0));
            return;
        };
        if std::mem::replace(&mut self.seen_block[b.index()], true) {
            self.report(
                Rule::SharedNode,
                Node::Block(b),
                format!("block b{} has two parents", b.0),
            );
            return;
        }
        self.frames.push(Vec::new());
        for l in binds {
            self.bind(l, Node::Block(b));
        }
        work.push(Work::Close);
        for s in stmts.iter().rev() {
            work.push(Work::Stmt(*s));
        }
    }

    fn visit_stmt(&mut self, s: StmtId, work: &mut Vec<Work>) {
        let f = self.f;
        let at = Node::Stmt(s);
        let Some(stmt) = f.stmt(s) else {
            self.report(Rule::BadId, at, format!("statement s{} does not exist", s.0));
            return;
        };
        if std::mem::replace(&mut self.seen_stmt[s.index()], true) {
            self.report(Rule::SharedNode, at, format!("statement s{} has two parents", s.0));
            return;
        }
        self.check_span(at, stmt.span);
        self.stmt(at, &stmt.kind, work);
    }

    pub fn block_diverges(&self, b: BlockId) -> bool {
        self.f
            .block(b)
            .and_then(|stmts| stmts.last())
            .and_then(|s| self.f.stmt(*s))
            .is_some_and(|s| s.kind.diverges())
    }
}
