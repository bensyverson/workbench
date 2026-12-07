//! Core functions (`Prim` nodes) to LIR builtins.

use super::Lowering;
use crate::lir::*;
use crate::refuse::Code;
use bench_ir::{ExprId, SrcSpan, TypeId};

impl<'p> Lowering<'p> {
    pub(super) fn prim(&mut self, name: &str, args: &[ExprId], ty: TypeId, span: SrcSpan) -> Option<Expr> {
        if name == "count" && args.len() == 1 && self.is_list_expr(args[0]) {
            let list = self.expr(args[0])?;
            return self.list_count(list, span);
        }
        let Some(builtin) = Builtin::from_name(name) else {
            self.refuse(
                Code::R003,
                span,
                format!("it calls `{name}`, a core function with no GPU form"),
            );
            return None;
        };
        let lowered: Vec<Option<Expr>> = args.iter().map(|a| self.expr(*a)).collect();
        let lowered = lowered.into_iter().collect::<Option<Vec<_>>>()?;
        let types: Vec<GType> = lowered.iter().map(|a| a.ty).collect();
        if builtin == Builtin::Abs && types == [GType::I32] {
            self.refuse(
                Code::R007,
                span,
                "`abs` on i32 can trap (the most negative value has no absolute value), and the GPU cannot trap",
            );
            return None;
        }
        let Some(result) = builtin.signature(&types) else {
            let shown: Vec<String> = types.iter().map(|t| t.show()).collect();
            self.refuse(
                Code::R003,
                span,
                format!("`{name}` on ({}) has no GPU form", shown.join(", ")),
            );
            return None;
        };
        let want = self.gty(ty, span)?;
        if want != result {
            self.no_form(span, &format!("`{name}` giving {}", want.show()));
            return None;
        }
        Some(Expr {
            ty: result,
            span,
            kind: ExprKind::Call(builtin, lowered),
        })
    }
}
