//! Names (Bench stage 2): a name is its identifier's text at run time, as in bench-eval, so a name
//! kind lowers to `string` (`mod.rs`). What this file lowers are the forms that read or make one:
//! a bare name (`.calc`), `<Name>(<text>)` and `<n>.entry` of a data kind. A data kind's names and
//! entries are build-time data, so each is one constant (a list of the names, a map from each name
//! to its entry) and a use is a read of it, charging nothing, as bench-eval's is.

use super::R;
use super::fx::Fx;
use crate::ir::*;
use crate::types::TypeId;
use bench_check::{DeclRef, TyKind};
use bench_syntax::ast::{ExprId as AExpr, ExprKind as K};
use wb_base::Span;

impl Fx<'_, '_> {
    /// A bare name written as an identifier or a dot (`calc`, `.calc`): its text.
    pub fn name_literal(&mut self, id: AExpr, t: TypeId, sp: Span) -> R<ExprId> {
        let text = match &self.cfile().parsed.ast[id].kind {
            K::Ident(n) | K::Dot { name: n, .. } | K::Member { name: n, .. } => n.clone(),
            _ => return Err(self.internal(sp, "a name that is not written as a name")),
        };
        self.at(sp);
        Ok(self.e(t, ExprKind::Lit(Value::Str(text))))
    }

    /// A kit record's field default, read from the core file's tree: an enum member (`.error`) or
    /// `none`.
    pub fn core_default(&mut self, e: AExpr, ty: TypeId, sp: Span) -> R<ExprId> {
        let c: &bench_check::Checked = self.c;
        let core = c.core_file;
        let file = c.file(core);
        self.at(sp);
        match &file.parsed.ast[e].kind {
            K::None => Ok(self.e(ty, ExprKind::None)),
            K::Dot { name, args: None } => {
                let found = file.parsed.file.decls.iter().enumerate().find_map(|(i, d)| match d {
                    bench_syntax::ast::Decl::Enum { members, .. } => {
                        members.iter().position(|m| &m.name == name).map(|m| (i, m))
                    }
                    _ => None,
                });
                let Some((i, m)) = found else {
                    return Err(self.internal(sp, "a kit default that names no enum member"));
                };
                let d = DeclRef {
                    file: core,
                    index: i as u32,
                };
                let t = self.lw.nominal_ty(d, super::src_span(self.file, sp))?;
                Ok(self.e(t, ExprKind::Member(m as u32)))
            }
            _ => Err(self.internal(sp, "a kit default that is neither an enum member nor `none`")),
        }
    }

    /// The data kind a name-typed expression has, from the checker's type.
    fn name_kind_of(&self, e: AExpr, sp: Span) -> R<DeclRef> {
        let ck: &bench_check::Checked = self.c;
        match self.info(e).map(|i| ck.types.kind(i.ty)) {
            Ok(TyKind::NameKind(k) | TyKind::TypedName(k, _)) => Ok(*k),
            _ => Err(self.internal(sp, "a name expression whose type is not a name kind")),
        }
    }

    /// `<Name>(<text>)` of a data kind (`[dataname.from-text]`): the text as a name when the
    /// kind's data lists it, else `none`.
    pub fn name_from_text(&mut self, id: AExpr, t: TypeId, sp: Span) -> R<ExprId> {
        let K::Call { callee, args } = &self.cfile().parsed.ast[id].kind else {
            return Err(self.internal(sp, "a name conversion that is not a call"));
        };
        let (callee, arg) = (*callee, args.first().map(|a| a.value));
        let Some(arg) = arg else {
            return Err(self.internal(sp, "a name conversion with no text"));
        };
        let kind = self.name_kind_of(callee, sp)?;
        let at = super::src_span(self.file, sp);
        let Some((names, names_ty)) = self.lw.data_names_const(kind) else {
            return Err(self.unsupported(
                sp,
                "`<Name>(<text>)` of a kind a Program declares: its names belong to each Program, not to data",
            ));
        };
        let _ = at;
        let text = self.expr(arg)?;
        let text = self.spill("t", text);
        self.at(sp);
        let list = self.e(names_ty, ExprKind::Const(names));
        let bool_ = self.tys().bool_();
        let has = self.e(
            bool_,
            ExprKind::Prim {
                op: PrimOp::new("contains"),
                args: vec![list, text],
            },
        );
        self.cond_value(
            has,
            t,
            sp,
            |fx| {
                let tx = fx.expr_reuse(text);
                Ok(Some(fx.e(t, ExprKind::Wrap(tx))))
            },
            |fx| Ok(Some(fx.e(t, ExprKind::None))),
        )
    }

    /// `<n>.entry` of a data kind (`[dataname.entry]`): the entry the kind's data holds for the
    /// name, read from the constant map of entries.
    pub fn name_entry(&mut self, name: ExprId, object: AExpr, t: TypeId, sp: Span) -> R<ExprId> {
        let kind = self.name_kind_of(object, sp)?;
        let at = super::src_span(self.file, sp);
        let Some((entries, entries_ty)) = self.lw.name_entries_const(kind, t, at)? else {
            return Err(self.unsupported(sp, "`.entry` of a kind a Program declares"));
        };
        self.at(sp);
        let map = self.e(entries_ty, ExprKind::Const(entries));
        let opt = self.tys().opt(t);
        let got = self.e(
            opt,
            ExprKind::Prim {
                op: PrimOp::new("get"),
                args: vec![map, name],
            },
        );
        Ok(self.e(t, ExprKind::Unwrap(got)))
    }

    /// A read of the same local an expression read (a spilled `Local`), for a second use.
    fn expr_reuse(&mut self, e: ExprId) -> ExprId {
        let node = self.fb.get_expr(e).clone();
        self.e(node.ty, node.kind)
    }
}
