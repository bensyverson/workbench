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

    pub fn emit(&mut self, s: Stmt) {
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
