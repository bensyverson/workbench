//! A list held in a data texture is a marker while a function lowers: `.count`, an index and a loop take it
//! apart. Any marker left in the finished functions is a use the texture cannot serve (the whole list bound,
//! returned or stored), which is refused here and never reaches the verifier. One marker is no longer left:
//! a spilled list passed to a helper, whose parameter takes its texture and count (see `call`).

use crate::lir::*;
use crate::refuse::{Code, NotLowered};
use bench_ir::SrcSpan;

/// The refusals for every list in a data texture that a function still holds whole.
pub(super) fn whole_lists(uniforms: &[Uniform], funcs: &[Func]) -> Vec<NotLowered> {
    let mut out = Vec::new();
    for f in funcs {
        stmts(&f.body, uniforms, &mut |e| {
            if let ExprKind::Uniform(u) = e.kind
                && uniforms.get(u.0 as usize).is_some_and(|x| x.list.is_some())
                && !e.ty.is_texture()
            {
                out.push(NotLowered {
                    code: Code::R002,
                    span: e.span,
                    message: format!(
                        "the list `{}` is held in a data texture (a table this size passes the uniform limit), which `<xs>.count`, `<xs>[<i>]` and `for <x> in <xs>` read and nothing else does: read it where it is captured, or pass it to a helper that counts, indexes or loops it",
                        uniforms[u.0 as usize].leaf
                    ),
                    via: Vec::new(),
                });
            }
        });
    }
    out
}

/// Whether `e` is the marker of a list in a data texture.
fn is_marker(e: &Expr, uniforms: &[Uniform]) -> bool {
    matches!(e.kind, ExprKind::Uniform(u) if uniforms.get(u.0 as usize).is_some_and(|x| x.list.is_some()))
}

fn stmts(body: &[Stmt], uniforms: &[Uniform], f: &mut dyn FnMut(&Expr)) {
    for s in body {
        match &s.kind {
            StmtKind::Let(_, e) => e.iter().for_each(|e| expr(e, uniforms, f)),
            StmtKind::Set { index, value, .. } => {
                index.iter().for_each(|e| expr(e, uniforms, f));
                expr(value, uniforms, f);
            }
            StmtKind::If { cond, then, els } => {
                expr(cond, uniforms, f);
                stmts(then, uniforms, f);
                stmts(els, uniforms, f);
            }
            StmtKind::For { start, end, body, .. } => {
                expr(start, uniforms, f);
                expr(end, uniforms, f);
                stmts(body, uniforms, f);
            }
            StmtKind::Return(e) => expr(e, uniforms, f),
            StmtKind::Break | StmtKind::Continue => {}
        }
    }
}

fn expr(e: &Expr, uniforms: &[Uniform], f: &mut dyn FnMut(&Expr)) {
    f(e);
    use ExprKind::*;
    match &e.kind {
        F32(_) | I32(_) | U32(_) | Bool(_) | Var(_) | Uniform(_) | Zero => {}
        Unary(_, a) | Convert(a) | ToInt(a) | Swizzle(a, _) | Field(a, _) | Bits(a) | TextureSize(a) => {
            expr(a, uniforms, f)
        }
        Binary(_, a, b) | Index(a, b) | DataWord(a, b) | TexelFetch(a, b) => {
            expr(a, uniforms, f);
            expr(b, uniforms, f);
        }
        Select(a, b, c) => {
            expr(a, uniforms, f);
            expr(b, uniforms, f);
            expr(c, uniforms, f);
        }
        // a marker passed as a helper's argument is the list going to a helper whose parameter
        // takes its texture and count; every other use of a marker is refused
        Helper(_, xs) => xs
            .iter()
            .filter(|x| !is_marker(x, uniforms))
            .for_each(|x| expr(x, uniforms, f)),
        Call(_, xs) | Vector(xs) | MakeStruct(xs) | MakeArray(xs) => xs.iter().for_each(|x| expr(x, uniforms, f)),
    }
}

/// The span of a read of a spilled-list parameter's texture that is neither a word read nor a
/// pass-on to another helper: the texture can be counted, indexed and looped, never computed with,
/// bound, stored or returned.
pub(super) fn stray_texture(body: &[Stmt], tex: VarId) -> Option<SrcSpan> {
    fn expr(e: &Expr, tex: VarId, top: bool) -> Option<SrcSpan> {
        if let ExprKind::Var(v) = e.kind {
            return (v == tex && !top).then_some(e.span);
        }
        use ExprKind::*;
        match &e.kind {
            // the texture itself is only legal as the words' source
            DataWord(a, b) => stray(a, tex, true).or_else(|| stray(b, tex, false)),
            // the marker itself as an argument is the list passing to a helper that reads it in
            // place; inside any other node it is a use the texture cannot serve
            Helper(_, xs) => xs
                .iter()
                .filter(|x| !matches!(x.kind, ExprKind::Var(v) if v == tex))
                .find_map(|x| stray(x, tex, false)),
            Call(_, xs) | Vector(xs) | MakeStruct(xs) | MakeArray(xs) => xs.iter().find_map(|x| stray(x, tex, false)),
            _ => children(e).into_iter().find_map(|c| stray(c, tex, false)),
        }
    }
    fn stray(e: &Expr, tex: VarId, top: bool) -> Option<SrcSpan> {
        expr(e, tex, top)
    }
    fn children(e: &Expr) -> Vec<&Expr> {
        use ExprKind::*;
        match &e.kind {
            F32(_) | I32(_) | U32(_) | Bool(_) | Var(_) | Uniform(_) | Zero => Vec::new(),
            Unary(_, a) | Convert(a) | ToInt(a) | Swizzle(a, _) | Field(a, _) | Bits(a) | TextureSize(a) => vec![a],
            Binary(_, a, b) | Index(a, b) | DataWord(a, b) | TexelFetch(a, b) => vec![a, b],
            Select(a, b, c) => vec![a, b, c],
            Call(_, xs) | Helper(_, xs) | Vector(xs) | MakeStruct(xs) | MakeArray(xs) => xs.iter().collect(),
        }
    }
    fn stmts(body: &[Stmt], tex: VarId) -> Option<SrcSpan> {
        for s in body {
            match &s.kind {
                StmtKind::Let(_, e) => {
                    if let Some(at) = e.iter().find_map(|e| expr(e, tex, false)) {
                        return Some(at);
                    }
                }
                StmtKind::Set { index, value, .. } => {
                    if let Some(at) = index
                        .iter()
                        .map(|e| e.as_ref())
                        .chain(std::iter::once(value))
                        .find_map(|e| expr(e, tex, false))
                    {
                        return Some(at);
                    }
                }
                StmtKind::If { cond, then, els } => {
                    if let Some(at) = expr(cond, tex, false)
                        .or_else(|| stmts(then, tex))
                        .or_else(|| stmts(els, tex))
                    {
                        return Some(at);
                    }
                }
                StmtKind::For { start, end, body, .. } => {
                    if let Some(at) = expr(start, tex, false)
                        .or_else(|| expr(end, tex, false))
                        .or_else(|| stmts(body, tex))
                    {
                        return Some(at);
                    }
                }
                StmtKind::Return(e) => {
                    if let Some(at) = expr(e, tex, false) {
                        return Some(at);
                    }
                }
                StmtKind::Break | StmtKind::Continue => {}
            }
        }
        None
    }
    stmts(body, tex)
}
