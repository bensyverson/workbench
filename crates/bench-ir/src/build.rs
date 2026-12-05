//! A small builder for one function's arenas, for lowering and for tests. It checks nothing: the
//! verifier does, so a test can build a program that breaks one rule.

use crate::ir::*;
use crate::span::SrcSpan;
use crate::types::TypeId;

pub struct FuncBuilder {
    f: Function,
    /// The span given to nodes made without one.
    pub span: SrcSpan,
}

impl FuncBuilder {
    /// A function with no parameters, no failure, `counted` and an empty body block (block 0).
    pub fn new(name: &str, result: TypeId, span: SrcSpan) -> FuncBuilder {
        FuncBuilder {
            f: Function {
                name: name.to_string(),
                params: Vec::new(),
                result,
                fails: None,
                locals: Vec::new(),
                counted: true,
                core: false,
                exprs: Vec::new(),
                stmts: Vec::new(),
                blocks: vec![Vec::new()],
                body: BlockId(0),
            },
            span,
        }
    }

    pub fn fails(&mut self, ty: TypeId) -> &mut Self {
        self.f.fails = Some(ty);
        self
    }

    pub fn core(&mut self, core: bool) -> &mut Self {
        self.f.core = core;
        self
    }

    pub fn counted(&mut self, counted: bool) -> &mut Self {
        self.f.counted = counted;
        self
    }

    pub fn local(&mut self, name: &str, ty: TypeId) -> LocalId {
        self.f.locals.push(Local {
            name: name.to_string(),
            ty,
            span: self.span,
        });
        LocalId(self.f.locals.len() as u32 - 1)
    }

    pub fn param(&mut self, name: &str, ty: TypeId, mode: ParamMode) -> LocalId {
        let local = self.local(name, ty);
        self.f.params.push(Param { local, mode });
        local
    }

    pub fn expr(&mut self, ty: TypeId, kind: ExprKind) -> ExprId {
        self.f.exprs.push(Expr {
            ty,
            span: self.span,
            kind,
        });
        ExprId(self.f.exprs.len() as u32 - 1)
    }

    pub fn stmt(&mut self, kind: StmtKind) -> StmtId {
        self.f.stmts.push(Stmt { span: self.span, kind });
        StmtId(self.f.stmts.len() as u32 - 1)
    }

    /// A new block of the statements given (its id is not the body's).
    pub fn block(&mut self, stmts: Vec<StmtId>) -> BlockId {
        self.f.blocks.push(stmts);
        BlockId(self.f.blocks.len() as u32 - 1)
    }

    /// Sets the statements of the body block.
    pub fn body(&mut self, stmts: Vec<StmtId>) -> &mut Self {
        self.f.blocks[0] = stmts;
        self
    }

    /// The type of a local made so far.
    pub fn local_ty(&self, id: LocalId) -> TypeId {
        self.f.locals[id.index()].ty
    }

    /// An expression made so far, for lowering to read the type of what it just built.
    pub fn get_expr(&self, id: ExprId) -> &Expr {
        &self.f.exprs[id.index()]
    }

    pub fn finish(self) -> Function {
        self.f
    }
}
