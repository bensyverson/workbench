//! `[decide.partial-builder]`: a step function sees the chain so far, so it may not read a
//! required field, which may not have been called yet.

use crate::checked::*;
use crate::codes;
use crate::sema::{Sema, Slot};
use crate::source::Sources;
use crate::ty::*;
use crate::visit::{Visitor, walk_block};
use bench_syntax::ast::*;

struct Members(Vec<ExprId>, Vec<StmtId>);

impl Visitor for Members {
    fn expr(&mut self, id: ExprId) {
        self.0.push(id);
    }
    fn stmt(&mut self, id: StmtId) {
        self.1.push(id);
    }
}

/// Refuses a read of a required field (a `Once` or `Lambda` step with no `?` and no default)
/// of the builder a step function takes first and returns, anywhere in its body.
pub(crate) fn check_partial_builder(src: &Sources, sema: &mut Sema) {
    for fi in 0..src.files.len() {
        let file = FileId(fi as u32);
        if file == sema.core_file || src.is_broken(file) {
            continue;
        }
        let parsed = &src.files[fi].parsed;
        for (di, decl) in parsed.file.decls.iter().enumerate() {
            let Decl::Fn(f) = decl else { continue };
            let d = DeclRef { file, index: di as u32 };
            let Some(Slot::Done(DeclInfo::Fn(sig))) = sema.files[fi].decls.get(di) else {
                continue;
            };
            let Some(first) = sig.params.first().map(|p| p.ty) else {
                continue;
            };
            let TyKind::Record(b) = sema.types.kind(first).clone() else {
                continue;
            };
            if sig.ret != first || !sema.builders.contains_key(&b) || !sema.step_fns.contains(&d) {
                continue;
            }
            let mut found = Members(Vec::new(), Vec::new());
            walk_block(parsed, f.body, &mut found);
            // The chain so far is the first parameter's local and the locals `let` straight from
            // one of those, by binding: a lambda parameter or a rebound name is another local.
            let file_sema = &sema.files[fi];
            let Some(first_param) = file_sema.bodies.get(di).and_then(|b| b.locals.first()) else {
                continue;
            };
            if first_param.kind != LocalKind::Param || first_param.name != f.params[0].name {
                continue;
            }
            let mut chain = vec![LocalId(0)];
            for &s in &found.1 {
                if let StmtKind::Let {
                    pattern: BindingPattern::Name(_),
                    value: Some(v),
                    ..
                } = &parsed.ast[s].kind
                    && let Some(Some(info)) = file_sema.exprs.get(v.index())
                    && let Res::Local(from) = info.res
                    && chain.contains(&from)
                    && let Some(Some(StmtInfo::Let(ids))) = file_sema.stmts.get(s.index())
                    && let [id] = ids[..]
                {
                    chain.push(id);
                }
            }
            let mut refused: Vec<(wb_base::Span, String)> = Vec::new();
            for id in found.0 {
                let ExprKind::Member { object, .. } = &parsed.ast[id].kind else {
                    continue;
                };
                let tables = &sema.files[d.file.0 as usize].exprs;
                let (Some(Some(info)), Some(Some(obj))) = (tables.get(id.index()), tables.get(object.index())) else {
                    continue;
                };
                let Res::Field(i) = info.res else { continue };
                let Res::Local(on) = obj.res else {
                    continue;
                };
                if obj.ty != first || !chain.contains(&on) {
                    continue;
                }
                if let Some(step) = sema.builders.get(&b).and_then(|s| s.get(i as usize))
                    && step.required
                {
                    refused.push((parsed.ast[id].span, step.name.clone()));
                }
            }
            for (span, name) in refused {
                sema.err(
                    file,
                    codes::PARTIAL_BUILDER,
                    span,
                    format!(
                        "The step function `{}` reads the required field `{name}`, which may not have been called yet.",
                        f.head.name
                    ),
                    "Read an optional, defaulted, list or map field, or build the step from what the call gives.",
                );
            }
        }
    }
}
