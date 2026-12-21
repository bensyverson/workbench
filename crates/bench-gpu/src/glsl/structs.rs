//! Which structs a shader's text names. A list held in a data texture is read word by word, so its `{ count, items }`
//! struct (and the one a helper's wider parameter would have had) is in the module but in no declaration.

use crate::lir::*;

/// Whether each struct of `m` is named by the text: by a uniform's type, a function's result or variable, a
/// constructor (`MakeStruct`, `MakeArray`, a zero), or a field of one that is. Every struct when nothing is in a
/// data texture, so a program without one keeps the text it always had.
pub(super) fn named(m: &Module) -> Vec<bool> {
    let mut used = vec![m.data_captures().is_empty(); m.structs.len()];
    if used.iter().all(|u| *u) {
        return used;
    }
    m.uniforms.iter().for_each(|u| mark(m, u.ty, &mut used));
    for f in &m.funcs {
        mark(m, f.ret, &mut used);
        f.vars.iter().for_each(|v| mark(m, v.ty, &mut used));
        stmts(&f.body, &mut |e| {
            if matches!(
                e.kind,
                ExprKind::MakeStruct(_) | ExprKind::MakeArray(_) | ExprKind::Zero
            ) {
                mark(m, e.ty, &mut used);
            }
        });
    }
    used
}

fn mark(m: &Module, t: GType, used: &mut [bool]) {
    match t {
        GType::Struct(s) => {
            let i = s.0 as usize;
            if used.get(i) == Some(&false) {
                used[i] = true;
                m.structs[i].fields.iter().for_each(|f| mark(m, f.ty, used));
            }
        }
        GType::Array(a) => {
            if let Some(d) = m.arrays.get(a.0 as usize) {
                mark(m, d.elem, used);
            }
        }
        _ => {}
    }
}

/// Every expression of `body`, each node once.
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
