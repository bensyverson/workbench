//! The functions that flow into `gpu` places: each site the checker recorded
//! (`CheckedFile::gpu_sites`) gets its lifted function, so the slot check (`crate::gpu`) can ask
//! `needs_of` about it. A lambda is lifted with its captures as leading parameters, as any
//! lambda is; a function used by name is its own copy.

use super::shape::{Shape, Target};
use super::{Lowerer, Src, src_span};
use crate::ir::FuncId;
use crate::span::SrcSpan;
use bench_check::{DeclInfo, FileId, Res};
use bench_syntax::ast::ExprId;

/// One function value in a `gpu` place and its lifted function.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GpuSlot {
    pub file: FileId,
    pub expr: ExprId,
    /// The value as written.
    pub span: SrcSpan,
    /// The lifted function of a lambda literal or the copy of a function named in the place.
    /// `None` for anything else (a local, a call's result, a generic function): lowering follows
    /// no other function value to its definition.
    pub func: Option<FuncId>,
    /// The name of a function value the lambda captures, if it does: a shader's captures are numbers,
    /// so that lambda is not lifted (`func` is `None`) and this says why.
    pub captured_function: Option<String>,
}

impl<'a> Lowerer<'a> {
    /// Queues the function of every recorded `gpu` site; lowering them is the work loop's.
    pub(crate) fn lift_gpu_sites(&mut self) -> Vec<GpuSlot> {
        let c = self.c;
        let mut out = Vec::new();
        for (fi, f) in c.files.iter().enumerate() {
            let file = FileId(fi as u32);
            for site in &f.gpu_sites {
                let span = src_span(file, f.parsed.ast[site.expr].span);
                let generic = matches!(c.decl(site.decl), Some(DeclInfo::Fn(sig)) if !sig.type_params.is_empty());
                let captured_function = match f.expr(site.expr).map(|i| &i.res) {
                    Some(Res::Lambda(li)) => {
                        let locals = &c.file(site.decl.file).bodies[site.decl.index as usize].locals;
                        li.captures.iter().find_map(|l| {
                            let info = locals.get(l.0 as usize)?;
                            self.is_func(Src::User, info.ty).then(|| info.name.clone())
                        })
                    }
                    _ => None,
                };
                let func = match f.expr(site.expr).map(|i| &i.res) {
                    Some(Res::Lambda(_)) if !generic && captured_function.is_none() => {
                        let shape = Shape::leaf(Target::Lambda {
                            src: Src::User,
                            file,
                            expr: site.expr,
                            decl: site.decl,
                            targs: Vec::new(),
                        });
                        self.lifted_func(&shape, span).ok()
                    }
                    Some(Res::Func(d)) => match c.decl(*d) {
                        Some(DeclInfo::Fn(sig))
                            if sig.type_params.is_empty()
                                && !sig.params.iter().any(|p| self.is_func(Src::User, p.ty)) =>
                        {
                            Some(self.instance(Src::User, *d, Vec::new(), Vec::new(), None))
                        }
                        _ => None,
                    },
                    _ => None,
                };
                out.push(GpuSlot {
                    file,
                    expr: site.expr,
                    span,
                    func,
                    captured_function,
                });
            }
        }
        out
    }
}
