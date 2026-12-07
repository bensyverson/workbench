//! What a function value is while lowering: a shape (what it calls and the shapes of the function
//! values it holds), never a runtime value. A copy of a function that takes a function is made per
//! shape; the values a shape needs at run time (a lambda's captures) travel as extra parameters.

use super::{LowerError, Lowerer, R, Src, Subst};
use crate::ir::LocalId;
use crate::span::SrcSpan;
use crate::types::TypeId;
use bench_check::{DeclInfo, DeclRef, FileId, Res, TyKind};
use bench_syntax::ast::ExprId as AExpr;

/// What a function value calls.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Target {
    /// A lambda expression of declaration `decl`, made inside the copy of `decl` at `targs`.
    Lambda {
        src: Src,
        file: FileId,
        expr: AExpr,
        decl: DeclRef,
        targs: Vec<TypeId>,
    },
    /// A function of yours used by name (not generic: a generic one used by name is refused).
    Named { decl: DeclRef },
    /// A core function used by name (`xs.map(abs)`): a primitive.
    Core {
        name: String,
        params: Vec<TypeId>,
        ret: TypeId,
    },
    /// A value of closure union number `n` (the defunctionalization fallback): one runtime value.
    Dyn(usize),
}

/// A function value's static part: its target and the shapes of the function values it captured.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Shape {
    pub target: Target,
    pub fcaps: Vec<Shape>,
}

impl Shape {
    pub fn leaf(target: Target) -> Shape {
        Shape {
            target,
            fcaps: Vec::new(),
        }
    }

    /// Whether `other` is this shape or one nested inside it.
    pub fn contains(&self, other: &Shape) -> bool {
        self == other || self.fcaps.iter().any(|s| s.contains(other))
    }
}

/// A function value being lowered: its shape, and the locals that hold what the shape needs at
/// run time, flattened (see [`Lowerer::flat_types`]).
#[derive(Clone, Debug)]
pub(crate) struct FnVal {
    pub shape: Shape,
    pub vals: Vec<LocalId>,
}

/// A function type as lowering needs it: its IR parameters, result and failure.
#[derive(Clone, Debug)]
pub(crate) struct FnSig {
    pub params: Vec<TypeId>,
    pub ret: TypeId,
    pub fails: Option<TypeId>,
}

impl<'a> Lowerer<'a> {
    /// The substitution of a declaration's type parameters at `targs`.
    pub fn decl_subst(&self, src: Src, decl: DeclRef, targs: &[TypeId]) -> Subst {
        match self.checked(src).decl(decl) {
            Some(DeclInfo::Fn(sig)) => sig.type_params.iter().copied().zip(targs.iter().copied()).collect(),
            _ => Subst::new(),
        }
    }

    /// The lambda's checker info and its captures' checker types, for a lambda target.
    fn lambda_caps(
        &self,
        src: Src,
        file: FileId,
        expr: AExpr,
        decl: DeclRef,
    ) -> Option<Vec<(bench_check::LocalId, bench_check::TyId)>> {
        let c = self.checked(src);
        let Some(Res::Lambda(li)) = c.file(file).expr(expr).map(|i| &i.res) else {
            return None;
        };
        let body = &c.file(decl.file).bodies[decl.index as usize];
        Some(li.captures.iter().map(|l| (*l, body.locals[l.0 as usize].ty)).collect())
    }

    /// Whether a checker type is a function type.
    pub fn is_func(&self, src: Src, t: bench_check::TyId) -> bool {
        matches!(self.checked(src).types.kind(t), TyKind::Func { .. })
    }

    /// The IR types of the run-time values a shape needs, in order: a lambda's captures that are
    /// not function values, then what each captured function value needs; a closure union's one
    /// value; nothing for a named or core function.
    pub fn flat_types(&mut self, shape: &Shape, at: SrcSpan) -> R<Vec<TypeId>> {
        let mut out = Vec::new();
        match &shape.target {
            Target::Lambda {
                src,
                file,
                expr,
                decl,
                targs,
            } => {
                let Some(caps) = self.lambda_caps(*src, *file, *expr, *decl) else {
                    return Err(LowerError {
                        internal: true,
                        message: "a lambda shape for an expression that is no lambda".into(),
                        span: at,
                    });
                };
                let subst = self.decl_subst(*src, *decl, targs);
                let c = self.checked(*src);
                for (_, ty) in caps {
                    if !self.is_func(*src, ty) {
                        out.push(self.ir_ty_in(c, ty, &subst, at)?);
                    }
                }
            }
            Target::Dyn(u) => out.push(self.unions[*u].ty),
            Target::Named { .. } | Target::Core { .. } => {}
        }
        for f in &shape.fcaps {
            out.extend(self.flat_types(f, at)?);
        }
        Ok(out)
    }

    /// A function type of the checker as an IR signature.
    pub fn fn_sig(&mut self, src: Src, t: bench_check::TyId, subst: &Subst, at: SrcSpan) -> R<FnSig> {
        let c = self.checked(src);
        let TyKind::Func { params, ret, fails, .. } = c.types.kind(t).clone() else {
            return Err(LowerError {
                internal: true,
                message: "a function value whose type is not a function type".into(),
                span: at,
            });
        };
        let mut ps = Vec::new();
        for p in params {
            ps.push(self.ir_ty_in(c, p, subst, at)?);
        }
        let ret = self.ir_ty_in(c, ret, subst, at)?;
        let fails = self.fails_ty(src, fails, subst, at)?;
        Ok(FnSig { params: ps, ret, fails })
    }

    pub fn fails_ty(&mut self, src: Src, f: bench_check::ty::Fails, subst: &Subst, at: SrcSpan) -> R<Option<TypeId>> {
        use bench_check::ty::Fails;
        Ok(match f {
            Fails::No => None,
            Fails::Message => Some(self.prog.types.str_()),
            Fails::Of(t) => Some(self.ir_ty_in(self.checked(src), t, subst, at)?),
        })
    }

    /// The failure a call of a function with this shape can end in.
    pub fn shape_fails(&mut self, shape: &Shape, at: SrcSpan) -> R<Option<TypeId>> {
        match &shape.target {
            Target::Lambda {
                src,
                file,
                expr,
                decl,
                targs,
            } => {
                let c = self.checked(*src);
                let Some(Res::Lambda(li)) = c.file(*file).expr(*expr).map(|i| &i.res) else {
                    return Ok(None);
                };
                let subst = self.decl_subst(*src, *decl, targs);
                self.fails_ty(*src, li.fails, &subst, at)
            }
            Target::Named { decl } => match self.c.decl(*decl) {
                Some(DeclInfo::Fn(sig)) => self.fails_ty(Src::User, sig.fails, &Subst::new(), at),
                _ => Ok(None),
            },
            Target::Core { .. } => Ok(None),
            Target::Dyn(u) => Ok(self.unions[*u].sig.fails),
        }
    }
}
