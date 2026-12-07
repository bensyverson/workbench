//! A param's range as a typed fact: `in: <lo>...<hi>` of the `param(…)` call that makes it, read
//! from the checked tree and the built constants, never from the text around it. A `Param` value holds
//! only its value, so the range is found through the address's place (`Program::param_range`).

use crate::Program;
use crate::writeback::WriteRefusal;
use bench_check::{DeclRef, FileId};
use bench_rt::Val;
use bench_syntax::ast::{Decl, ExprId, ExprKind, UnaryOp};
use wb_base::Span;

impl Program<'_> {
    /// The range `in: <lo>...<hi>` of the param the address names (`<program>.<field>….value`), or
    /// `None` when the place is no param, or a bound is neither a number literal nor a top-level
    /// constant of its file. A param written inline is found by its call in the text the place is; one a
    /// top-level `let` holds, by its id. `Err(NoPlace)` when the address names no place.
    pub fn param_range(&mut self, address: &str) -> Result<Option<(f64, f64)>, WriteRefusal> {
        let place = self.place(address)?;
        if !place.param {
            return Ok(None);
        }
        if let Some(call) = self.param_call_in(place.file, place.span) {
            return Ok(self.param_call_bounds(place.file, call));
        }
        let Val::Param(id, _) = &place.at else {
            return Ok(None);
        };
        let held = self
            .m
            .param_refs
            .iter()
            .find(|(_, v)| matches!(v, Val::Param(other, _) if other == id))
            .map(|(d, _)| *d);
        Ok(held.and_then(|d| {
            let Some(Decl::Const { value, .. }) = self.m.ck.file(d.file).parsed.file.decls.get(d.index as usize) else {
                return None;
            };
            self.param_call_bounds(d.file, *value)
        }))
    }

    /// The first `param(…)` call inside `span` of `file`.
    fn param_call_in(&self, file: FileId, span: Span) -> Option<ExprId> {
        let ast = &self.m.ck.file(file).parsed.ast;
        let found = ast.exprs.iter().position(|e| {
            e.span.start >= span.start
                && e.span.end <= span.end
                && matches!(&e.kind, ExprKind::Call { callee, .. }
                    if matches!(&ast[*callee].kind, ExprKind::Ident(n) if n == "param"))
        })?;
        Some(ExprId::from_index(found))
    }

    /// The bounds of `param(<v>, in: <lo>...<hi>)`: number literals, or top-level constants of the
    /// file (read from the built program).
    pub fn param_call_bounds(&self, file: FileId, call: ExprId) -> Option<(f64, f64)> {
        let ck = self.m.ck;
        let ast = &ck.file(file).parsed.ast;
        let ExprKind::Call { args, .. } = &ast[call].kind else {
            return None;
        };
        let arg = args.iter().find(|a| a.label.as_deref() == Some("in"))?;
        let ExprKind::Bounds { lo, hi } = &ast[arg.value].kind else {
            return None;
        };
        Some((self.bound_value(file, *lo)?, self.bound_value(file, *hi)?))
    }

    /// One end of an `in:` range: a number literal or a top-level constant of the file, negated or in
    /// parentheses.
    fn bound_value(&self, file: FileId, e: ExprId) -> Option<f64> {
        let ck = self.m.ck;
        let ast = &ck.file(file).parsed.ast;
        match &ast[e].kind {
            ExprKind::Int { value, .. } | ExprKind::Float { value, .. } => Some(*value),
            ExprKind::Unary {
                op: UnaryOp::Neg,
                operand,
            } => self.bound_value(file, *operand).map(|x| -x),
            ExprKind::Paren(x) => self.bound_value(file, *x),
            ExprKind::Ident(n) => {
                let index = ck
                    .file(file)
                    .parsed
                    .file
                    .decls
                    .iter()
                    .position(|d| matches!(d, Decl::Const { head, .. } if &head.name == n))?;
                match self.constant_value(DeclRef {
                    file,
                    index: index as u32,
                })? {
                    Val::Int(i) => Some(*i as f64),
                    Val::F64(x) => Some(*x),
                    _ => None,
                }
            }
            _ => None,
        }
    }
}
