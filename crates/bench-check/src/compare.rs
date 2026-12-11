//! What a comparison refuses beyond its operands' shapes: two number types (`[num.compare-types]`),
//! with an edit that converts one side (`[num.convert]`), and two values of a kind of name that
//! lists several types (`[typed.value]`), whose forms are known only at run time.

use crate::DeclRef;
use crate::checked::{DeclInfo, LocalId, Res};
use crate::codes;
use crate::cx::Cx;
use crate::ty::*;
use bench_syntax::ast::*;
use wb_base::{Applicability, Edit, Span};

/// Whether every value of `from` converts to `to` unchanged: an integer into an integer type that
/// holds its range, any integer of at most 53 bits into `f64`, an integer of at most 24 bits into `f32`, `f32` into `f64`.
fn exact(from: &TyKind, to: &TyKind) -> bool {
    const F32_WHOLE: f64 = 16_777_216.0;
    match (from, to) {
        (TyKind::Int(a), TyKind::Int(b)) => b.min() <= a.min() && a.max() <= b.max(),
        (TyKind::Int(a), TyKind::Float(FloatTy::F64)) => !a.past_f64(),
        (TyKind::Float(FloatTy::F32), TyKind::Float(FloatTy::F64)) => true,
        (TyKind::Int(a), TyKind::Float(FloatTy::F32)) => -F32_WHOLE <= a.min() as f64 && a.max() as f64 <= F32_WHOLE,
        _ => false,
    }
}

/// One operand of a comparison, as the conversion edit sees it.
struct Side {
    expr: ExprId,
    /// The number type, through an optional.
    num: TyId,
    /// An optional or a literal is never wrapped: `f64(<int?>)` takes no optional, and a literal
    /// that did not take the other side's type does not fit it.
    wrappable: bool,
}

impl Cx<'_> {
    /// Refuses two different number types on the sides of `==`, `!=`, `<`, `<=`, `>` or `>=`
    /// (`[num.compare-types]`), with an edit converting one side; true when it did.
    pub(crate) fn number_mix(&mut self, l: ExprId, r: ExprId, lt: TyId, rt: TyId, span: Span) -> bool {
        let side = |cx: &Self, e: ExprId, t: TyId| {
            let opt = cx.sema.types.optional_inner(t);
            let num = opt.unwrap_or(t);
            cx.sema.types.is_numeric(num).then(|| Side {
                expr: e,
                num,
                wrappable: opt.is_none() && !cx.is_literal_tree(e),
            })
        };
        let (Some(a), Some(b)) = (side(self, l, lt), side(self, r, rt)) else {
            return false;
        };
        if a.num == b.num {
            return false;
        }
        let (an, bn) = (self.show(a.num), self.show(b.num));
        let message = format!("Cannot compare `{an}` with `{bn}`: two number types are never compared.");
        let (ak, bk) = (self.kind(a.num).clone(), self.kind(b.num).clone());
        // The side to convert: one that converts exactly, else the integer beside a float, else
        // the right.
        let pick = if a.wrappable && exact(&ak, &bk) {
            Some((&a, &b, Applicability::Safe))
        } else if b.wrappable && exact(&bk, &ak) {
            Some((&b, &a, Applicability::Safe))
        } else if a.wrappable && matches!(ak, TyKind::Int(_)) && matches!(bk, TyKind::Float(_)) {
            Some((&a, &b, Applicability::Suggested))
        } else if b.wrappable {
            Some((&b, &a, Applicability::Suggested))
        } else if a.wrappable {
            Some((&a, &b, Applicability::Suggested))
        } else {
            None
        };
        let Some((from, to, how)) = pick else {
            self.err(
                span,
                codes::NUM_MIX,
                message,
                &format!("Convert one side first: `{an}(<value>)` or `{bn}(<value>)`."),
            );
            return true;
        };
        let target = self.show(to.num);
        let source = self.show(from.num);
        let tip = if how == Applicability::Safe {
            format!("Convert one side first: `{target}(<{source}>)` is exact.")
        } else {
            format!("Convert one side first: `{target}(<{source}>)` traps on a value `{target}` cannot hold.")
        };
        let sp = self.span(from.expr);
        // A parenthesized side already has its parentheses: name the type before them.
        let edits = if matches!(self.ast()[from.expr].kind, ExprKind::Paren(_)) {
            vec![Edit {
                range: Span::new(sp.start, sp.start),
                text: target,
            }]
        } else {
            vec![
                Edit {
                    range: Span::new(sp.start, sp.start),
                    text: format!("{target}("),
                },
                Edit {
                    range: Span::new(sp.end, sp.end),
                    text: ")".to_string(),
                },
            ]
        };
        self.err_edits(span, codes::NUM_MIX, message, &tip, edits, how);
        true
    }

    /// The kind of name that lists several types whose `<Name>.Value` `t` is or holds, if any:
    /// such values may be of two types, and are not compared (`[typed.value]`).
    pub(crate) fn mixed_name_value(&mut self, t: TyId) -> Option<DeclRef> {
        self.mixed_in(t, &mut Vec::new())
    }

    fn mixed_in(&mut self, t: TyId, seen: &mut Vec<DeclRef>) -> Option<DeclRef> {
        match self.kind(t).clone() {
            TyKind::NameValue(d) => {
                let mut listed = self.listed_types(d);
                listed.sort();
                listed.dedup();
                (listed.len() > 1).then_some(d)
            }
            TyKind::Optional(i) | TyKind::Set(i) => self.mixed_in(i, seen),
            TyKind::List { elem, .. } => self.mixed_in(elem, seen),
            TyKind::Map(k, v, _) => self.mixed_in(k, seen).or_else(|| self.mixed_in(v, seen)),
            TyKind::Tuple(items) => items.into_iter().find_map(|i| self.mixed_in(i, seen)),
            TyKind::Record(d) | TyKind::Union(d) => {
                if seen.contains(&d) {
                    return None;
                }
                seen.push(d);
                crate::decls::resolve_decl(self.src, self.sema, d);
                let fields: Vec<TyId> = match self.sema.info(d) {
                    Some(DeclInfo::Record { fields }) => fields.iter().map(|f| f.ty).collect(),
                    Some(DeclInfo::Union { cases }) => {
                        cases.iter().flat_map(|c| c.fields.iter().map(|f| f.ty)).collect()
                    }
                    _ => Vec::new(),
                };
                fields.into_iter().find_map(|f| self.mixed_in(f, seen))
            }
            _ => None,
        }
    }

    /// Two reads by one name that never changes (a `let`, a parameter, a loop name), each written
    /// `<m>[<c>]` or a `let` holding one: both are of `<c>`'s type whichever it is (`[typed.value]`).
    pub(crate) fn reads_by_one_name(&self, l: ExprId, r: ExprId) -> bool {
        matches!((self.read_key(l), self.read_key(r)), (Some(a), Some(b)) if a == b)
    }

    /// The name `e` reads by: `<m>[<c>]` with `<c>` a local that is never assigned, or a `let`
    /// that holds such a read.
    pub(crate) fn read_key(&self, e: ExprId) -> Option<LocalId> {
        let local = |e: ExprId| match self.info(e).map(|i| &i.res) {
            Some(Res::Local(id)) => Some(*id),
            _ => None,
        };
        match &self.ast()[e].kind {
            ExprKind::Paren(i) => self.read_key(*i),
            ExprKind::Index {
                index, default: None, ..
            } => local(*index).filter(|c| {
                // Only a name's type fixes the entry's type: an `int` or a value used as the key
                // reads values of any type.
                let l = &self.locals[c.0 as usize];
                !l.mutable && matches!(self.sema.types.kind(l.ty), TyKind::NameKind(_))
            }),
            ExprKind::Ident(_) => local(e).and_then(|x| self.name_reads.get(&x).copied()),
            _ => None,
        }
    }

    pub(crate) fn mixed_name_value_refused(&mut self, span: Span, op: &str, kind: DeclRef) {
        let listed: Vec<String> = self.listed_types(kind).into_iter().map(|t| self.show(t)).collect();
        let name = match crate::sema::decl_of(self.src, kind) {
            Decl::Name { head, .. } => head.name.clone(),
            _ => "<Name>".to_string(),
        };
        let first = listed.first().cloned().unwrap_or_default();
        self.err(
            span,
            codes::BAD_OPERAND,
            format!(
                "`{op}` does not compare `{name}.Value`s: `{name}` lists several types ({}), and values of two types are never compared.",
                listed.iter().map(|t| format!("`{t}`")).collect::<Vec<_>>().join(", ")
            ),
            &format!(
                "Compare two reads by one name (`<m>[<c>] == <m2>[<c>]`), or after a typed read: with `<c>: {name}<{first}>`, `<m>[<c>]` is a `{first}?`."
            ),
        );
    }
}
