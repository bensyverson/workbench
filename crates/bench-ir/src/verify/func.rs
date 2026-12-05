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
    /// A `while`'s test block, then its condition (in the test block's scope), then its body.
    WhileTest {
        stmt: StmtId,
        test: BlockId,
        cond: ExprId,
        body: BlockId,
    },
    /// Starts a set of branches: remembers which declared locals are set now.
    Fork,
    /// A branch ends: its end state joins the others, and the next branch starts from the fork's.
    ArmEnd,
    /// The branches are done: a declared local is set after them only if every branch that
    /// reaches the end set it.
    Join,
    /// A loop body is done: it may have run no times, so what it set does not count.
    LoopEnd,
    /// A `while`'s condition, checked inside the still-open test scope.
    WhileCond(StmtId, ExprId),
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
    /// Per local: set on every path to here (true for all but a `Declare`d local not yet set).
    pub assigned: Vec<bool>,
    /// The path to here ended the function or a loop pass, so nothing after it runs.
    dead: bool,
    forks: Vec<Fork>,
}

/// One set of branches being walked.
struct Fork {
    /// `assigned` where the branches began.
    start: Vec<bool>,
    /// The meet of the end states of the branches that reach the end; none yet.
    ends: Option<Vec<bool>>,
    all_dead: bool,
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
        assigned: vec![true; f.locals.len()],
        dead: false,
        forks: Vec::new(),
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
        if !self.assigned[l.index()] {
            let msg = format!(
                "local l{} ({}) is read where some path has not set it",
                l.0,
                self.f.locals[l.index()].name
            );
            self.report(Rule::UnsetLocal, at, msg);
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
                Work::WhileTest { stmt, test, cond, body } => {
                    // The test block's scope stays open through the condition and the body.
                    self.fork();
                    work.push(Work::LoopEnd);
                    let after = vec![Work::Block(body, Vec::new()), Work::WhileCond(stmt, cond)];
                    self.open_block_then(test, Vec::new(), after, &mut work);
                }
                Work::Fork => self.fork(),
                Work::ArmEnd => self.arm_end(),
                Work::Join => self.join(),
                Work::LoopEnd => self.loop_end(),
                Work::WhileCond(s, c) => self.expect_bool(c, Node::Stmt(s), "the condition"),
            }
        }
    }

    pub(super) fn fork(&mut self) {
        self.forks.push(Fork {
            start: self.assigned.clone(),
            ends: None,
            all_dead: true,
        });
    }

    fn arm_end(&mut self) {
        let Some(fork) = self.forks.last_mut() else { return };
        if !self.dead {
            fork.all_dead = false;
            match &mut fork.ends {
                None => fork.ends = Some(self.assigned.clone()),
                Some(e) => e.iter_mut().zip(&self.assigned).for_each(|(a, b)| *a &= *b),
            }
        }
        self.assigned.clone_from(&fork.start);
        self.dead = false;
    }

    fn join(&mut self) {
        let Some(fork) = self.forks.pop() else { return };
        self.dead = fork.all_dead;
        self.assigned = fork.ends.unwrap_or(fork.start);
    }

    fn loop_end(&mut self) {
        let Some(fork) = self.forks.pop() else { return };
        self.assigned = fork.start;
        self.dead = false;
    }

    fn open_block(&mut self, b: BlockId, binds: Vec<LocalId>, work: &mut Vec<Work>) {
        self.open_block_then(b, binds, Vec::new(), work);
    }

    /// Opens a block; `after` runs, last item first, once its statements are done and before its
    /// scope closes.
    fn open_block_then(&mut self, b: BlockId, binds: Vec<LocalId>, after: Vec<Work>, work: &mut Vec<Work>) {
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
        work.extend(after);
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
        if stmt.kind.diverges() {
            self.dead = true;
        }
    }

    pub fn block_diverges(&self, b: BlockId) -> bool {
        self.f
            .block(b)
            .and_then(|stmts| stmts.last())
            .and_then(|s| self.f.stmt(*s))
            .is_some_and(|s| s.kind.diverges())
    }
}
