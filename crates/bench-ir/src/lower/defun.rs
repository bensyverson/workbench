//! The fallback: defunctionalization. A recursive function that passes itself a new lambda at each
//! level makes shapes that nest without end, so that one parameter (and only that one) becomes a
//! closure union: a case per lambda shape that reaches it, holding what the shape needs at run
//! time, and an uncounted `apply` that switches on the case and calls the lifted lambda. Growth is
//! found as `bench-check`'s `recur.rs` finds polymorphic recursion: a copy asked for, down a chain
//! of copies, by a copy of the same function with a shape that sits inside the new one.
//!
//! The same union serves a function value chosen at run time (`choice_fnval`).

use super::fx::Fx;
use super::shape::{FnSig, FnVal, Shape, Target};
use super::{InstKey, Lowerer, R, Src};
use crate::build::FuncBuilder;
use crate::ir::*;
use crate::span::SrcSpan;
use crate::types::{Case, Field, TypeId};
use bench_check::DeclRef;

/// A copy being made (or a lifted lambda, with no key) and the copy that first asked for it.
pub(crate) struct InstInfo {
    pub func: FuncId,
    pub key: Option<InstKey>,
    pub parent: Option<usize>,
}

/// A choice site: its source, file, expression, declaration and type arguments.
pub(crate) type ChoiceKey = (
    Src,
    bench_check::FileId,
    bench_syntax::ast::ExprId,
    DeclRef,
    Vec<TypeId>,
);

/// A closure union: one parameter's function values.
pub(crate) struct Union {
    pub ty: TypeId,
    pub sig: FnSig,
    pub site: SrcSpan,
    pub cases: Vec<Shape>,
    pub apply: FuncId,
    /// How many cases the type and `apply` hold now.
    pub built: usize,
}

impl<'a> Lowerer<'a> {
    /// The positions (among the function parameters) where a call of `decl` at `shapes` holds a
    /// shape that contains the shape an ancestor copy of `decl` was made for.
    pub fn grows(&self, src: Src, decl: DeclRef, shapes: &[Shape]) -> Vec<usize> {
        let mut out = Vec::new();
        let mut at = self.current;
        while let Some(i) = at {
            let info = &self.insts[i];
            if let Some(k) = &info.key
                && k.src == src
                && k.decl == decl
            {
                for (j, (old, new)) in k.shapes.iter().zip(shapes).enumerate() {
                    if new != old && new.contains(old) && !out.contains(&j) {
                        out.push(j);
                    }
                }
            }
            at = info.parent;
        }
        out
    }

    /// The closure union of function parameter `k` of the copy of `decl` at `targs`, made the
    /// first time.
    pub fn union_for(
        &mut self,
        src: Src,
        decl: DeclRef,
        targs: &[TypeId],
        k: usize,
        sig: FnSig,
        site: SrcSpan,
    ) -> usize {
        let key = (src, decl, targs.to_vec(), k);
        if let Some(u) = self.dyn_params.get(&key) {
            return *u;
        }
        let ty = self.prog.types.declare_closures(site);
        let unit = self.prog.types.unit();
        let apply = FuncId(self.prog.funcs.len() as u32);
        self.prog.funcs.push(FuncBuilder::new("apply", unit, site).finish());
        self.unions.push(Union {
            ty,
            sig,
            site,
            cases: Vec::new(),
            apply,
            built: 0,
        });
        let u = self.unions.len() - 1;
        self.dyn_params.insert(key, u);
        u
    }

    /// The closure union for a function value chosen at run time (`if c { f } else { g }`): one
    /// per choice site and type arguments, shared by every copy of the declaration, so a
    /// recursion that passes the choice on asks for the same copy again instead of a new union.
    pub fn choice_union(&mut self, key: ChoiceKey, sig: FnSig, site: SrcSpan) -> usize {
        if let Some(u) = self.choice_unions.get(&key) {
            return *u;
        }
        let ty = self.prog.types.declare_closures(site);
        let unit = self.prog.types.unit();
        let apply = FuncId(self.prog.funcs.len() as u32);
        self.prog.funcs.push(FuncBuilder::new("apply", unit, site).finish());
        self.unions.push(Union {
            ty,
            sig,
            site,
            cases: Vec::new(),
            apply,
            built: 0,
        });
        let u = self.unions.len() - 1;
        self.choice_unions.insert(key, u);
        u
    }

    pub fn apply_func(&self, u: usize) -> FuncId {
        self.unions[u].apply
    }

    /// Defines the cases found so far and builds each changed union's `apply`; whether any was.
    /// Building `apply` asks for lifted lambdas, which may add cases, so the caller loops.
    pub fn finish_unions(&mut self) -> R<bool> {
        let mut changed = false;
        for u in 0..self.unions.len() {
            if self.unions[u].cases.len() == self.unions[u].built {
                continue;
            }
            changed = true;
            let site = self.unions[u].site;
            let shapes = self.unions[u].cases.clone();
            let mut case_tys = Vec::new();
            let mut cases = Vec::new();
            for (n, s) in shapes.iter().enumerate() {
                let tys = self.flat_types(s, site)?;
                let fields = tys
                    .iter()
                    .enumerate()
                    .map(|(i, t)| Field::new(&format!("v{i}"), *t))
                    .collect();
                cases.push(Case::new(&format!("c{n}"), fields));
                case_tys.push(tys);
            }
            let ty = self.unions[u].ty;
            self.prog.types.define_cases(ty, cases);
            self.build_apply(u, &shapes, &case_tys)?;
            self.unions[u].built = shapes.len();
        }
        Ok(changed)
    }

    fn build_apply(&mut self, u: usize, shapes: &[Shape], case_tys: &[Vec<TypeId>]) -> R<()> {
        let (sig, site, ty, apply) = {
            let un = &self.unions[u];
            (un.sig.clone(), un.site, un.ty, un.apply)
        };
        let mut b = FuncBuilder::new(&format!("apply {u}"), sig.ret, site);
        b.counted(false);
        b.core(true);
        if let Some(f) = sig.fails {
            b.fails(f);
        }
        let fv = b.param("f", ty, ParamMode::Value);
        let params: Vec<LocalId> = sig
            .params
            .iter()
            .enumerate()
            .map(|(i, t)| b.param(&format!("a{i}"), *t, ParamMode::Value))
            .collect();
        let mut arms = Vec::new();
        for (n, shape) in shapes.iter().enumerate() {
            let binds: Vec<LocalId> = case_tys[n]
                .iter()
                .enumerate()
                .map(|(i, t)| b.local(&format!("c{n}.{i}"), *t))
                .collect();
            let mut args: Vec<Arg> = Vec::new();
            for (l, t) in binds.iter().zip(&case_tys[n]) {
                args.push(Arg::Value(b.expr(*t, ExprKind::Local(*l))));
            }
            for (l, t) in params.iter().zip(&sig.params) {
                args.push(Arg::Value(b.expr(*t, ExprKind::Local(*l))));
            }
            let call = match &shape.target {
                Target::Lambda { .. } => {
                    let func = self.lifted_func(shape, site)?;
                    b.expr(sig.ret, ExprKind::Call { func, args })
                }
                Target::Named { decl } => {
                    let func = self.instance(Src::User, *decl, Vec::new(), Vec::new(), None);
                    b.expr(sig.ret, ExprKind::Call { func, args })
                }
                Target::Core { name, .. } => {
                    let args = args
                        .into_iter()
                        .filter_map(|a| if let Arg::Value(e) = a { Some(e) } else { None })
                        .collect();
                    b.expr(
                        sig.ret,
                        ExprKind::Prim {
                            op: PrimOp::new(name),
                            args,
                        },
                    )
                }
                // A value of another union, passed on as this one's (`f(h, g)` for `f(g, h)`):
                // applying it applies the other union.
                Target::Dyn(v) => {
                    let func = self.unions[*v].apply;
                    b.expr(sig.ret, ExprKind::Call { func, args })
                }
            };
            let unit = matches!(self.prog.types.get(sig.ret), Some(crate::types::Ty::Unit));
            let mut body = Vec::new();
            match (sig.fails, unit) {
                (None, false) => body.push(b.stmt(StmtKind::Return(Some(call)))),
                (None, true) => {
                    body.push(b.stmt(StmtKind::Eval(call)));
                    body.push(b.stmt(StmtKind::Return(None)));
                }
                (Some(ft), _) => {
                    let err = b.local("err", ft);
                    let ok = if unit { None } else { Some(b.local("ok", sig.ret)) };
                    let on_ok = b.block(vec![]);
                    let ev = b.expr(ft, ExprKind::Local(err));
                    let fail = b.stmt(StmtKind::Fail(ev));
                    let on_fail = b.block(vec![fail]);
                    body.push(b.stmt(StmtKind::TryCall {
                        call,
                        ok,
                        on_ok,
                        err,
                        on_fail,
                    }));
                    let ret = match ok {
                        Some(o) => Some(b.expr(sig.ret, ExprKind::Local(o))),
                        None => None,
                    };
                    body.push(b.stmt(StmtKind::Return(ret)));
                }
            }
            let blk = b.block(body);
            arms.push(Arm {
                pat: Pat::Tag(n as u32),
                binds,
                body: blk,
            });
        }
        let on = b.expr(ty, ExprKind::Local(fv));
        let sw = b.stmt(StmtKind::Switch {
            on,
            arms,
            default: None,
        });
        b.body(vec![sw]);
        self.prog.funcs[apply.index()] = b.finish();
        Ok(())
    }
}

impl Fx<'_, '_> {
    /// A function value as a closure-union value of union `u`: the case for its shape (added
    /// the first time) made from what it holds, in a fresh local.
    pub fn defunctionalize(&mut self, fv: FnVal, u: usize) -> R<FnVal> {
        if matches!(fv.shape.target, Target::Dyn(v) if v == u) {
            return Ok(fv);
        }
        let case = match self.lw.unions[u].cases.iter().position(|s| *s == fv.shape) {
            Some(i) => i,
            None => {
                self.lw.unions[u].cases.push(fv.shape.clone());
                self.lw.unions[u].cases.len() - 1
            }
        };
        let ty = self.lw.unions[u].ty;
        let fields = fv
            .vals
            .iter()
            .map(|v| {
                let t = self.fb.local_ty(*v);
                self.e(t, ExprKind::Local(*v))
            })
            .collect();
        let made = self.e(
            ty,
            ExprKind::MakeCase {
                case: case as u32,
                fields,
            },
        );
        let l = self.spill_local("fn", made);
        Ok(FnVal {
            shape: Shape::leaf(Target::Dyn(u)),
            vals: vec![l],
        })
    }
}
