//! One LIR function being built: a block arena with a stack of open blocks, typed locals and
//! labels. (`FuncBuilder` closes over a cursor; the lowering needs to recurse with its own state
//! between opening and closing a block, so it keeps the stack here.)

use crate::lir::*;

pub struct Emit {
    name: String,
    params: u32,
    pub locals: Vec<ScalarTy>,
    results: Vec<ScalarTy>,
    blocks: Vec<Vec<Stmt>>,
    open: Vec<BlockId>,
    labels: u32,
    /// The deepest control nesting so far.
    pub deepest: usize,
    /// The span of the Bench operation being lowered: an allocation emitted now is reported there
    /// when the run's memory runs out (a `Site` before it). `None` outside any operation.
    pub op_at: Option<bench_ir::SrcSpan>,
    /// The spans the `Site` statements emitted so far stand for: `Site(SiteId(k))` is `op_sites[k]`
    /// until [`Emit::resolve_sites`] makes each a real site.
    op_sites: Vec<bench_ir::SrcSpan>,
}

impl Emit {
    pub fn new(name: &str, params: &[ScalarTy], results: &[ScalarTy]) -> Emit {
        Emit {
            name: name.to_string(),
            params: params.len() as u32,
            locals: params.to_vec(),
            results: results.to_vec(),
            blocks: vec![Vec::new()],
            open: vec![BlockId(0)],
            labels: 0,
            deepest: 0,
            op_at: None,
            op_sites: Vec::new(),
        }
    }

    pub fn local(&mut self, ty: ScalarTy) -> LocalId {
        self.locals.push(ty);
        LocalId(self.locals.len() as u32 - 1)
    }

    pub fn locals_of(&mut self, tys: &[ScalarTy]) -> Vec<LocalId> {
        tys.iter().map(|t| self.local(*t)).collect()
    }

    pub fn label(&mut self) -> Label {
        self.labels += 1;
        Label(self.labels - 1)
    }

    /// Appends `s` to the open block. A statement that may allocate (`Alloc`, `Unique`, a call of
    /// a helper or the prelude) is preceded by a `Site` of the operation being lowered, so a
    /// `memory` trap names it; a call of a Bench function goes through [`Emit::emit_bench_call`],
    /// since the callee sets its own sites.
    pub fn emit(&mut self, s: Stmt) {
        let allocates = matches!(
            s,
            Stmt::Alloc { .. }
                | Stmt::Unique { .. }
                | Stmt::Call {
                    callee: Callee::Func(_),
                    ..
                }
        );
        if allocates && let Some(at) = self.op_at {
            self.mark_site(at);
        }
        self.push(s);
    }

    /// Appends the `Site` of `at`: for allocations [`Emit::emit`] does not see, a drop's.
    pub fn mark_site(&mut self, at: bench_ir::SrcSpan) {
        let k = match self.op_sites.last() {
            Some(last) if *last == at => self.op_sites.len() - 1,
            _ => {
                self.op_sites.push(at);
                self.op_sites.len() - 1
            }
        };
        self.push(Stmt::Site(SiteId(k as u32)));
    }

    /// Appends a call of a Bench function: no `Site` before it.
    pub fn emit_bench_call(&mut self, s: Stmt) {
        self.push(s);
    }

    /// Turns each `Site` placeholder into the site `site_for` gives its span.
    pub fn resolve_sites(&mut self, mut site_for: impl FnMut(bench_ir::SrcSpan) -> SiteId) {
        let ids: Vec<SiteId> = self.op_sites.iter().map(|at| site_for(*at)).collect();
        for s in self.blocks.iter_mut().flatten() {
            if let Stmt::Site(k) = s
                && let Some(id) = ids.get(k.0 as usize)
            {
                *k = *id;
            }
        }
    }

    fn push(&mut self, s: Stmt) {
        if let Some(b) = self.open.last().and_then(|b| self.blocks.get_mut(b.0 as usize)) {
            b.push(s);
        }
    }

    pub fn set(&mut self, dst: LocalId, op: Op) {
        self.emit(Stmt::Set { dst, op });
    }

    /// A new local holding `op`, as an operand.
    pub fn tmp(&mut self, ty: ScalarTy, op: Op) -> Operand {
        let l = self.local(ty);
        self.set(l, op);
        Operand::Local(l)
    }

    /// Opens a block: statements go into it until [`Emit::close`].
    pub fn open(&mut self) {
        self.blocks.push(Vec::new());
        self.open.push(BlockId(self.blocks.len() as u32 - 1));
        self.deepest = self.deepest.max(self.open.len());
    }

    pub fn close(&mut self) -> BlockId {
        self.open.pop().unwrap_or(BlockId(0))
    }

    /// Appends a statement to a closed block.
    pub fn push_to(&mut self, b: BlockId, s: Stmt) {
        if let Some(x) = self.blocks.get_mut(b.0 as usize) {
            x.push(s);
        }
    }

    pub fn depth(&self) -> usize {
        self.open.len()
    }

    /// True when nothing has been emitted into the open block (nor any block it holds).
    pub fn is_empty_block(&self, b: BlockId) -> bool {
        self.blocks.get(b.0 as usize).is_none_or(Vec::is_empty)
    }

    pub fn finish(self) -> Func {
        Func {
            name: self.name,
            params: self.params,
            locals: self.locals,
            results: self.results,
            status: true,
            blocks: self.blocks,
            body: BlockId(0),
        }
    }
}
