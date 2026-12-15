//! Lambda lifting: a lambda becomes a function whose first parameters are what it captured (the
//! values a shape flattens to, see `shape.rs`) and then its own parameters. It is counted, as
//! bench-eval charges a lambda call a step and a depth level.

use super::fx::Fx;
use super::shape::{FnVal, Shape, Target};
use super::{LowerError, Lowerer, R, Src, Work, src_span};
use crate::build::FuncBuilder;
use crate::ir::*;
use crate::span::SrcSpan;
use crate::types::Ty;
use bench_check::{DeclInfo, Res};
use bench_syntax::ast::{Body, ExprKind as K};

impl<'a> Lowerer<'a> {
    /// A short name for a shape, for the names of the copies it makes.
    pub fn shape_name(&self, s: &Shape) -> String {
        let own = match &s.target {
            Target::Lambda {
                file, expr, src, decl, ..
            } => format!("\u{3bb}@{}:{}", file.0, self.lambda_path(*src, *file, *decl, *expr)),
            Target::Named { decl } => self.decl_name(*decl).to_string(),
            Target::Core { name, .. } => name.clone(),
            Target::Dyn(u) => format!("dyn{u}"),
        };
        if s.fcaps.is_empty() {
            own
        } else {
            let inner: Vec<String> = s.fcaps.iter().map(|f| self.shape_name(f)).collect();
            format!("{own}({})", inner.join(", "))
        }
    }

    /// A lambda's place by what it is in, not where its bytes are: its declaration's name and its
    /// number among the lambdas of that declaration, so an edit elsewhere in the file (a longer
    /// literal) does not rename it, and the shader text a page already compiled stays the same.
    fn lambda_path(
        &self,
        src: Src,
        file: bench_check::FileId,
        decl: bench_check::DeclRef,
        expr: bench_syntax::ast::ExprId,
    ) -> String {
        let cf = self.checked(src).file(file);
        let whole = cf.parsed.file.decls[decl.index as usize].head().span;
        let at = cf.parsed.ast[expr].span.start;
        let ordinal = cf
            .parsed
            .ast
            .exprs
            .iter()
            .filter(|e| matches!(e.kind, K::Lambda { .. }) && e.span.start >= whole.start && e.span.start < at)
            .count();
        format!("{}#{ordinal}", cf.parsed.file.decls[decl.index as usize].head().name)
    }

    /// The lifted function of a lambda shape, queued for lowering the first time it is asked for.
    pub fn lifted_func(&mut self, shape: &Shape, at: SrcSpan) -> R<FuncId> {
        if let Some(id) = self.lifted.get(shape) {
            return Ok(*id);
        }
        let Target::Lambda { .. } = &shape.target else {
            return Err(LowerError {
                internal: true,
                message: "a lifted function asked for a shape that is no lambda".into(),
                span: at,
            });
        };
        let id = FuncId(self.prog.funcs.len() as u32);
        let unit = self.prog.types.unit();
        let name = format!("lambda {}", self.shape_name(shape));
        self.prog.funcs.push(FuncBuilder::new(&name, unit, at).finish());
        self.lifted.insert(shape.clone(), id);
        self.insts.push(super::defun::InstInfo {
            func: id,
            key: None,
            parent: self.current,
        });
        self.work.push(Work::Lambda(id, shape.clone()));
        Ok(id)
    }
}

impl<'l, 'a> Fx<'l, 'a> {
    /// Lowers a lifted lambda: captured values first, then the lambda's parameters.
    pub fn lower_lambda(lw: &'l mut Lowerer<'a>, id: FuncId, shape: &Shape) -> R<Function> {
        let _ = id;
        let Target::Lambda {
            src,
            file,
            expr,
            decl,
            targs,
        } = &shape.target
        else {
            return Err(LowerError {
                internal: true,
                message: "a lambda to lower that is no lambda".into(),
                span: SrcSpan::new(0, 0, 0),
            });
        };
        let c = lw.checked(*src);
        let cf = c.file(*file);
        let sp = cf.parsed.ast[*expr].span;
        let at = src_span(*file, sp);
        let (Some(Res::Lambda(li)), K::Lambda { body, .. }) =
            (cf.expr(*expr).map(|i| &i.res), &cf.parsed.ast[*expr].kind)
        else {
            return Err(LowerError {
                internal: true,
                message: "a lambda shape for an expression that is no lambda".into(),
                span: at,
            });
        };
        let subst = lw.decl_subst(*src, *decl, targs);
        let result = lw.ir_ty_in(c, li.ret, &subst, at)?;
        let fails = lw.fails_ty(*src, li.fails, &subst, at)?;
        let name = format!("lambda {}", lw.shape_name(shape));
        let mut fx = Fx::new(lw, *src, *decl, targs.clone(), subst, &name, result, fails, at);
        fx.file = *file;
        fx.auto_try = false;
        fx.fb.counted(true);
        let info = |l: bench_check::LocalId| &fx.body.locals[l.0 as usize];
        // The captured values, then each captured function value's.
        let mut fcaps = shape.fcaps.iter();
        let mut fvs = Vec::new();
        let caps: Vec<_> = li
            .captures
            .iter()
            .map(|l| (*l, info(*l).ty, info(*l).name.clone()))
            .collect();
        for (l, ty, name) in &caps {
            if fx.lw.is_func(*src, *ty) {
                let Some(s) = fcaps.next() else {
                    return Err(fx.internal(sp, "a lambda shape with fewer function captures than the lambda has"));
                };
                fvs.push((*l, name.clone(), s.clone()));
            } else {
                let t = fx.ty(*ty, sp)?;
                let p = fx.fb.param(name, t, ParamMode::Value);
                fx.locals.insert(*l, p);
            }
        }
        for (l, name, s) in fvs {
            fx.param_fnval(l, &name, s, at)?;
        }
        for p in &li.params {
            let (name, ty) = (info(*p).name.clone(), info(*p).ty);
            let t = fx.ty(ty, sp)?;
            let l = fx.fb.param(&name, t, ParamMode::Value);
            fx.locals.insert(*p, l);
            // A function it takes is a value of the closure union of its signature.
            if fx.lw.is_func(*src, ty)
                && let Some(u) = fx.lw.union_of_ty(t)
            {
                fx.fvals.insert(
                    *p,
                    FnVal {
                        shape: Shape::leaf(Target::Dyn(u)),
                        vals: vec![l],
                    },
                );
            }
        }
        fx.fb.span = at;
        match body {
            // A body that is a bare `fail(...)` is the failure itself, with no value to return.
            Body::Expr(e) => {
                if let Some(v) = fx.arm_value(*e, result)? {
                    fx.at(fx.espan(*e));
                    if matches!(fx.kind(result), Ty::Unit) {
                        fx.emit(StmtKind::Eval(v));
                    } else {
                        fx.emit(StmtKind::Return(Some(v)));
                    }
                }
            }
            Body::Block(b) => fx.stmts_of_block(*b)?,
        }
        let stmts = fx.cur.pop().unwrap_or_default();
        fx.fb.body(stmts);
        let _ = DeclInfo::Const { ty: li.ret };
        let _: Src = *src;
        Ok(fx.fb.finish())
    }
}
