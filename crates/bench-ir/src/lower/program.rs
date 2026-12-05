//! A Program's builder value, as the hooks see it as `p` (Bench stage 2). The value is a
//! build-time constant (`constval.rs`), so what is known at build time is known where a hook is
//! lowered: a call of its function-valued field (`p.curve(x)`) is specialized as a passed
//! lambda is, a direct call of the lifted lambda the Program holds in that field, and the
//! builder's IR record omits its function fields (`mod.rs`, `slots`). The Program is named when
//! the hooks are lowered (`lower_program`): the same hook lowered for another Program calls that
//! Program's lambda.
//!
//! Only the root builder is resolved so: a nested builder value (an item of one of the
//! root's lists) is reached at run time, and which of its lambdas a call runs is decided there,
//! which needs closure unions over the build-time lambdas (refused, not guessed).

use super::fx::Fx;
use super::shape::{FnVal, Shape, Target};
use super::{LowerError, R, Src, src_span};
use crate::ir::*;
use bench_check::{Checked, DeclInfo, DeclRef, FileId, Res, TyKind};
use bench_rt::Val;
use bench_rt::value::FuncVal;
use bench_syntax::ast::{Decl, ExprId as AExpr, ExprKind as K};
use wb_base::Span;

/// Whether the builder `b` holds a value of its own type through its fields (a list, map, optional,
/// tuple, record or union case that reaches it again).
fn holds_itself(c: &Checked, b: DeclRef) -> bool {
    fn reaches(c: &Checked, t: bench_check::TyId, b: DeclRef, seen: &mut Vec<DeclRef>) -> bool {
        match c.types.kind(t) {
            TyKind::List { elem, .. } | TyKind::Set(elem) | TyKind::Optional(elem) => reaches(c, *elem, b, seen),
            TyKind::Map(k, v) => reaches(c, *k, b, seen) || reaches(c, *v, b, seen),
            TyKind::Tuple(items) => items.iter().any(|i| reaches(c, *i, b, seen)),
            TyKind::Record(d) => {
                if *d == b {
                    return true;
                }
                if seen.contains(d) {
                    return false;
                }
                seen.push(*d);
                match c.decl(*d) {
                    Some(DeclInfo::Record { fields }) => fields.iter().any(|f| reaches(c, f.ty, b, seen)),
                    _ => false,
                }
            }
            TyKind::Union(d) => {
                if seen.contains(d) {
                    return false;
                }
                seen.push(*d);
                match c.decl(*d) {
                    Some(DeclInfo::Union { cases }) => {
                        cases.iter().any(|k| k.fields.iter().any(|f| reaches(c, f.ty, b, seen)))
                    }
                    _ => false,
                }
            }
            _ => false,
        }
    }
    let Some(DeclInfo::Record { fields }) = c.decl(b) else {
        return false;
    };
    let mut seen = vec![b];
    fields.iter().any(|f| reaches(c, f.ty, b, &mut seen))
}

/// Whether the constant type `ty` is the root builder of a language whose builder has a
/// function-valued field: a value of it other than the lowered Program's holds other lambdas.
pub(crate) fn is_root_with_functions(c: &Checked, ty: bench_check::TyId) -> bool {
    let TyKind::Record(b) = c.types.kind(ty) else {
        return false;
    };
    c.languages.iter().any(|l| l.root == *b)
        && matches!(c.decl(*b), Some(DeclInfo::Record { fields }) if fields.iter().any(|f| matches!(c.types.kind(f.ty), TyKind::Func { .. })))
}

/// The Program named `name`: a top-level `pub let` whose type is a language's root builder.
pub(crate) fn find_program(c: &Checked, name: &str) -> Option<DeclRef> {
    for (fi, f) in c.files.iter().enumerate() {
        if FileId(fi as u32) == c.core_file {
            continue;
        }
        for (di, d) in f.parsed.file.decls.iter().enumerate() {
            let Decl::Const { head, .. } = d else { continue };
            let Some(DeclInfo::Const { ty }) = f.decls.get(di) else {
                continue;
            };
            let is_root = matches!(c.types.kind(*ty), TyKind::Record(b) if c.languages.iter().any(|l| l.root == *b));
            if head.public && is_root && head.name == name {
                return Some(DeclRef {
                    file: FileId(fi as u32),
                    index: di as u32,
                });
            }
        }
    }
    None
}

impl Fx<'_, '_> {
    /// The function value in the Program's field that `callee` (`p.<f>`) reads, or `None` when
    /// `callee` is not a function-typed field of a builder.
    pub fn builder_field_fnval(&mut self, callee: AExpr, sp: Span) -> R<Option<FnVal>> {
        let c: &Checked = self.c;
        let K::Member { object, .. } = &self.cfile().parsed.ast[callee].kind else {
            return Ok(None);
        };
        let object = *object;
        let Res::Field(i) = &self.info(callee)?.res else {
            return Ok(None);
        };
        let i = *i as usize;
        let TyKind::Record(owner) = *c.types.kind(self.info(object)?.ty) else {
            return Ok(None);
        };
        if !c.builders.contains_key(&owner) {
            return Ok(None);
        }
        let at = src_span(self.file, sp);
        let Some(program) = self.lw.program else {
            return Err(self.unsupported(
                sp,
                "a call of a builder's function-valued field with no Program to read it from (lower the hooks \
                 with `lower_program`)",
            ));
        };
        let root =
            matches!(c.decl(program), Some(DeclInfo::Const { ty }) if *c.types.kind(*ty) == TyKind::Record(owner));
        if !root {
            return Err(self.unsupported(
                sp,
                "a call of a function field of a nested builder value: which lambda runs is decided at run \
                 time (needs closure unions over the build-time lambdas)",
            ));
        }
        if holds_itself(c, owner) {
            return Err(self.unsupported(
                sp,
                "a call of a function field of a builder that holds values of its own type: `p.<f>(..)` could be \
                 the Program's or a nested value's, decided at run time (needs closure unions over the build-time \
                 lambdas)",
            ));
        }
        let held = {
            let Some(p) = self.lw.eval_program(at)? else {
                return Err(self.unsupported(sp, "a builder's function field where building the program traps"));
            };
            match p.constant_value(program) {
                Some(Val::Record(r)) => r.fields.get(i).cloned(),
                _ => None,
            }
        };
        let Some(Val::Func(f)) = &held else {
            return Err(self.internal(sp, "a function field the Program's value does not hold"));
        };
        match &**f {
            FuncVal::Fn(d) => Ok(Some(FnVal {
                shape: Shape::leaf(Target::Named { decl: *d }),
                vals: Vec::new(),
            })),
            FuncVal::Core(_) => Err(self.unsupported(sp, "a core function held in a builder's field")),
            FuncVal::Lambda {
                file, expr, captures, ..
            } => {
                let Some(decl) = self.decl_holding(*file, *expr) else {
                    return Err(self.internal(sp, "a Program's lambda that no declaration holds"));
                };
                let body = &c.file(decl.file).bodies[decl.index as usize];
                let mut vals = Vec::new();
                for (l, v) in captures {
                    let info = &body.locals[l.0 as usize];
                    if matches!(c.types.kind(info.ty), TyKind::Func { .. }) {
                        return Err(self.unsupported(sp, "a Program's lambda that captures a function value"));
                    }
                    let ty = self.lw.ir_ty_in(c, info.ty, &Default::default(), at)?;
                    let value = self.lw.to_value(v, ty, at)?;
                    let id = self.lw.anon_const(&info.name, ty, value);
                    let read = self.e(ty, ExprKind::Const(id));
                    vals.push(self.spill_local(&info.name, read));
                }
                let target = Target::Lambda {
                    src: Src::User,
                    file: *file,
                    expr: *expr,
                    decl,
                    targs: Vec::new(),
                };
                Ok(Some(FnVal {
                    shape: Shape::leaf(target),
                    vals,
                }))
            }
        }
    }

    /// The top-level declaration whose initializer (or, for a builder, whose field default) holds
    /// the lambda `expr` of `file`.
    fn decl_holding(&self, file: FileId, expr: AExpr) -> Option<DeclRef> {
        let cf = self.c.file(file);
        let at = cf.parsed.ast[expr].span;
        let holds = |e: AExpr| {
            let s = cf.parsed.ast[e].span;
            s.start <= at.start && at.end <= s.end
        };
        cf.parsed.file.decls.iter().enumerate().find_map(|(i, d)| {
            let found = match d {
                Decl::Const { value, .. } => holds(*value),
                Decl::Builder { fields, .. } => fields.iter().any(|f| f.default.is_some_and(holds)),
                _ => false,
            };
            found.then_some(DeclRef { file, index: i as u32 })
        })
    }
}

#[allow(dead_code)]
fn _unused(_: LowerError) {}
