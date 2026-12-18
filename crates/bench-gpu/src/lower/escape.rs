//! A list held in a data texture is a marker while a function lowers: `.count`, an index and a loop take it
//! apart. Any marker left in the finished functions is a use the texture cannot serve (the whole list passed
//! to a function, returned, bound or stored), which is refused here and never reaches the verifier.

use crate::lir::*;
use crate::refuse::{Code, NotLowered};

/// The refusals for every list in a data texture that a function still holds whole.
pub(super) fn whole_lists(uniforms: &[Uniform], funcs: &[Func]) -> Vec<NotLowered> {
    let mut out = Vec::new();
    for f in funcs {
        stmts(&f.body, &mut |e| {
            if let ExprKind::Uniform(u) = e.kind
                && uniforms.get(u.0 as usize).is_some_and(|x| x.list.is_some())
                && !e.ty.is_texture()
            {
                out.push(NotLowered {
                    code: Code::R002,
                    span: e.span,
                    message: format!(
                        "the list `{}` is held in a data texture (a table this size passes the uniform limit), which `<xs>.count`, `<xs>[<i>]` and `for <x> in <xs>` read and nothing else does: read it where it is captured, not in a function it is passed to",
                        uniforms[u.0 as usize].leaf
                    ),
                    via: Vec::new(),
                });
            }
        });
    }
    out
}

fn stmts(body: &[Stmt], f: &mut dyn FnMut(&Expr)) {
    for s in body {
        match &s.kind {
            StmtKind::Let(_, e) => e.iter().for_each(|e| expr(e, f)),
            StmtKind::Set { index, value, .. } => {
                index.iter().for_each(|e| expr(e, f));
                expr(value, f);
            }
            StmtKind::If { cond, then, els } => {
                expr(cond, f);
                stmts(then, f);
                stmts(els, f);
            }
            StmtKind::For { start, end, body, .. } => {
                expr(start, f);
                expr(end, f);
                stmts(body, f);
            }
            StmtKind::Return(e) => expr(e, f),
            StmtKind::Break | StmtKind::Continue => {}
        }
    }
}

fn expr(e: &Expr, f: &mut dyn FnMut(&Expr)) {
    f(e);
    use ExprKind::*;
    match &e.kind {
        F32(_) | I32(_) | U32(_) | Bool(_) | Var(_) | Uniform(_) | Zero => {}
        Unary(_, a) | Convert(a) | ToInt(a) | Swizzle(a, _) | Field(a, _) | Bits(a) | TextureSize(a) => expr(a, f),
        Binary(_, a, b) | Index(a, b) | DataWord(a, b) | TexelFetch(a, b) => {
            expr(a, f);
            expr(b, f);
        }
        Select(a, b, c) => {
            expr(a, f);
            expr(b, f);
            expr(c, f);
        }
        Call(_, xs) | Helper(_, xs) | Vector(xs) | MakeStruct(xs) | MakeArray(xs) => xs.iter().for_each(|x| expr(x, f)),
    }
}
