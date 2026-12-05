#![allow(dead_code)]
//! Helpers for building programs by hand.

use bench_check::{DeclRef, FileId};
use bench_ir::*;

pub mod every;

pub fn sp() -> SrcSpan {
    SrcSpan::new(0, 0, 1)
}

pub fn decl(n: u32) -> DeclRef {
    DeclRef {
        file: FileId(0),
        index: n,
    }
}

/// A program with one file and the scalar types every test wants.
pub struct Ctx {
    pub p: Program,
    pub i32: TypeId,
    pub u8: TypeId,
    pub f64: TypeId,
    pub f32: TypeId,
    pub bool_: TypeId,
    pub str_: TypeId,
    pub char_: TypeId,
    pub unit: TypeId,
}

impl Ctx {
    pub fn new() -> Ctx {
        let mut p = Program {
            files: vec!["t.bench".to_string()],
            ..Program::default()
        };
        let i32 = p.types.int(IntTy::I32);
        let u8 = p.types.int(IntTy::U8);
        let f64 = p.types.float(FloatTy::F64);
        let f32 = p.types.float(FloatTy::F32);
        let bool_ = p.types.bool_();
        let str_ = p.types.str_();
        let char_ = p.types.char_();
        let unit = p.types.unit();
        Ctx {
            p,
            i32,
            u8,
            f64,
            f32,
            bool_,
            str_,
            char_,
            unit,
        }
    }

    pub fn builder(&self, name: &str, result: TypeId) -> FuncBuilder {
        FuncBuilder::new(name, result, sp())
    }

    pub fn add(&mut self, b: FuncBuilder) -> FuncId {
        self.p.funcs.push(b.finish());
        FuncId(self.p.funcs.len() as u32 - 1)
    }

    /// A function `fn <name>() -> unit` whose body is `stmts`, built by `f`.
    pub fn unit_fn(&mut self, f: impl FnOnce(&mut FuncBuilder, &Ctx) -> Vec<StmtId>) -> FuncId {
        let mut b = self.builder("f", self.unit);
        let stmts = f(&mut b, self);
        b.body(stmts);
        self.add(b)
    }
}

pub fn lit_i32(b: &mut FuncBuilder, ty: TypeId, n: i64) -> ExprId {
    b.expr(ty, ExprKind::Lit(Value::Int(n)))
}

pub fn lit_f64(b: &mut FuncBuilder, ty: TypeId, x: f64) -> ExprId {
    b.expr(ty, ExprKind::Lit(Value::F64(x)))
}

pub fn lit_bool(b: &mut FuncBuilder, ty: TypeId, x: bool) -> ExprId {
    b.expr(ty, ExprKind::Lit(Value::Bool(x)))
}

pub fn lit_str(b: &mut FuncBuilder, ty: TypeId, s: &str) -> ExprId {
    b.expr(ty, ExprKind::Lit(Value::Str(s.to_string())))
}

pub fn read(b: &mut FuncBuilder, ty: TypeId, l: LocalId) -> ExprId {
    b.expr(ty, ExprKind::Local(l))
}

pub fn let_(b: &mut FuncBuilder, l: LocalId, e: ExprId) -> StmtId {
    b.stmt(StmtKind::Let(l, e))
}

pub fn ret(b: &mut FuncBuilder, e: ExprId) -> StmtId {
    b.stmt(StmtKind::Return(Some(e)))
}

pub fn ret_unit(b: &mut FuncBuilder) -> StmtId {
    b.stmt(StmtKind::Return(None))
}

pub fn rules(findings: &[Finding]) -> Vec<Rule> {
    findings.iter().map(|f| f.rule).collect()
}

/// The program verifies clean.
pub fn assert_passes(p: &Program) {
    let found = verify(p);
    assert!(
        found.is_empty(),
        "expected no findings, got:\n{}",
        found.iter().map(|f| f.to_string()).collect::<Vec<_>>().join("\n")
    );
}

/// The verifier reports `rule` (other findings may come with it).
pub fn assert_finds(p: &Program, rule: Rule) -> Vec<Finding> {
    let found = verify(p);
    assert!(
        found.iter().any(|f| f.rule == rule),
        "expected {rule:?}, got {:?}",
        found.iter().map(|f| f.to_string()).collect::<Vec<_>>()
    );
    found
}
