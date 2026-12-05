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
    /// How many cases the type and `apply` hold now (`usize::MAX`: not built yet, even with none).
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
            built: usize::MAX,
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
            built: usize::MAX,
        });
        let u = self.unions.len() - 1;
        self.choice_unions.insert(key, u);
        u
    }

    /// The closure union for the function type with this signature, where a record, a union case
    /// or a collection holds a function value: one per signature, its cases the lambdas of the
    /// program's constants (`value_of` adds them), and a function-typed local read from data a
    /// `Dyn` of it.
    pub fn data_union(&mut self, sig: FnSig, site: SrcSpan) -> usize {
        let key = (sig.params.clone(), sig.ret, sig.fails);
        if let Some(u) = self.data_unions.get(&key) {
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
            built: usize::MAX,
        });
        let u = self.unions.len() - 1;
        self.data_unions.insert(key, u);
        u
    }

    /// The closure union whose IR type is `ty`.
    pub fn union_of_ty(&self, ty: TypeId) -> Option<usize> {
        self.unions.iter().position(|u| u.ty == ty)
    }

    /// The case of closure union `u` for `shape`, added the first time.
    pub fn union_case(&mut self, u: usize, shape: &Shape) -> u32 {
        match self.unions[u].cases.iter().position(|s| s == shape) {
            Some(i) => i as u32,
            None => {
                self.unions[u].cases.push(shape.clone());
                (self.unions[u].cases.len() - 1) as u32
            }
        }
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

    /// The IR type a shape's function returns; `fallback` for a shape with no function of its own.
    fn shape_ret(&mut self, shape: &Shape, fallback: TypeId, at: SrcSpan) -> R<TypeId> {
        match &shape.target {
            Target::Lambda {
                src,
                file,
                expr,
                decl,
                targs,
            } => {
                let c = self.checked(*src);
                let Some(bench_check::Res::Lambda(li)) = c.file(*file).expr(*expr).map(|i| &i.res) else {
                    return Ok(fallback);
                };
                let subst = self.decl_subst(*src, *decl, targs);
                self.ir_ty_in(c, li.ret, &subst, at)
            }
            Target::Named { decl } => match self.c.decl(*decl) {
                Some(bench_check::DeclInfo::Fn(sig)) => self.ir_ty_in(self.c, sig.ret, &Default::default(), at),
                _ => Ok(fallback),
            },
            _ => Ok(fallback),
        }
    }

    /// `e` of type `from` where `to` is wanted, when they differ by a typed name's value: the
    /// payload wrapped into its case, under an optional too (statements go to `pre`).
    fn wrap_name_value(
        &mut self,
        b: &mut FuncBuilder,
        e: ExprId,
        from: TypeId,
        to: TypeId,
        pre: &mut Vec<StmtId>,
    ) -> ExprId {
        use crate::types::Ty;
        if from == to {
            return e;
        }
        let case_of = |types: &crate::types::TypeTable, u: TypeId, payload: TypeId| match types.get(u) {
            Some(t @ Ty::Union { cases, .. }) if t.is_name_value() => {
                cases.iter().position(|c| c.fields[0].ty == payload).map(|i| i as u32)
            }
            _ => None,
        };
        match (self.prog.types.get(from).cloned(), self.prog.types.get(to).cloned()) {
            (_, Some(t)) if t.is_name_value() => match case_of(&self.prog.types, to, from) {
                Some(case) => b.expr(to, ExprKind::MakeCase { case, fields: vec![e] }),
                None => e,
            },
            // A value where a `<Name>.Value?` (or any `T?`) is the signature's result.
            (_, Some(Ty::Opt(u))) if u == from => b.expr(to, ExprKind::Wrap(e)),
            (_, Some(Ty::Opt(u))) if case_of(&self.prog.types, u, from).is_some() => {
                let case = case_of(&self.prog.types, u, from).unwrap_or(0);
                let made = b.expr(u, ExprKind::MakeCase { case, fields: vec![e] });
                b.expr(to, ExprKind::Wrap(made))
            }
            (Some(Ty::Opt(a)), Some(Ty::Opt(u))) if case_of(&self.prog.types, u, a).is_some() => {
                let l = b.local("got", from);
                pre.push(b.stmt(StmtKind::Let(l, e)));
                let read = b.expr(from, ExprKind::Local(l));
                let cond = {
                    let bool_ = self.prog.types.bool_();
                    b.expr(bool_, ExprKind::IsNone(read))
                };
                let none = b.expr(to, ExprKind::None);
                let again = b.expr(from, ExprKind::Local(l));
                let opened = b.expr(a, ExprKind::Unwrap(again));
                let case = case_of(&self.prog.types, u, a).unwrap_or(0);
                let made = b.expr(
                    u,
                    ExprKind::MakeCase {
                        case,
                        fields: vec![opened],
                    },
                );
                let wrapped = b.expr(to, ExprKind::Wrap(made));
                b.expr(
                    to,
                    ExprKind::Select {
                        cond,
                        a: none,
                        b: wrapped,
                    },
                )
            }
            _ => e,
        }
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
            // What the lambda itself returns: a typed name's value (`T?` where the field's
            // signature says `<Name>.Value?`) is wrapped into the union as it comes back.
            let got = self.shape_ret(shape, sig.ret, site)?;
            let call = match &shape.target {
                Target::Lambda { .. } => {
                    let func = self.lifted_func(shape, site)?;
                    b.expr(got, ExprKind::Call { func, args })
                }
                Target::Named { decl } => {
                    let func = self.instance(Src::User, *decl, Vec::new(), Vec::new(), None);
                    b.expr(got, ExprKind::Call { func, args })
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
                (None, false) => {
                    let r = self.wrap_name_value(&mut b, call, got, sig.ret, &mut body);
                    body.push(b.stmt(StmtKind::Return(Some(r))));
                }
                (None, true) => {
                    body.push(b.stmt(StmtKind::Eval(call)));
                    body.push(b.stmt(StmtKind::Return(None)));
                }
                (Some(ft), _) => {
                    let err = b.local("err", ft);
                    let ok = if unit { None } else { Some(b.local("ok", got)) };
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
                        Some(o) => {
                            let read = b.expr(got, ExprKind::Local(o));
                            Some(self.wrap_name_value(&mut b, read, got, sig.ret, &mut body))
                        }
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
        // A union no constant holds a lambda of (a hook lowered with no value to read) has no case to
        // switch on: its `apply` cannot run, so its body is the kit-bug `unwrap(none)`.
        if arms.is_empty() {
            let unit = matches!(self.prog.types.get(sig.ret), Some(crate::types::Ty::Unit));
            let ret = if unit {
                b.stmt(StmtKind::Return(None))
            } else if matches!(self.prog.types.get(sig.ret), Some(crate::types::Ty::Opt(_))) {
                let none = b.expr(sig.ret, ExprKind::None);
                b.stmt(StmtKind::Return(Some(none)))
            } else {
                let opt = self.prog.types.opt(sig.ret);
                let none = b.expr(opt, ExprKind::None);
                let bug = b.expr(sig.ret, ExprKind::Unwrap(none));
                b.stmt(StmtKind::Return(Some(bug)))
            };
            b.body(vec![ret]);
            self.prog.funcs[apply.index()] = b.finish();
            return Ok(());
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
