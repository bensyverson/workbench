//! The core library's entry point: dispatch by name, and the properties.

use crate::interp::{Frame, Machine};
use crate::trap::R;
use crate::value::Val;
use bench_check::{DeclInfo, DeclRef, FileId, Prop, TyId};
use std::rc::Rc;
use wb_base::Span;

/// Where a core call stands: for traps, and the receiver's static type (a list's `max`).
pub(crate) struct CoreCx {
    pub fid: FileId,
    pub span: Span,
    pub recv_ty: Option<TyId>,
}

impl CoreCx {
    pub fn site(&self) -> (FileId, Span) {
        (self.fid, self.span)
    }
}

impl<'a> Machine<'a> {
    /// A core function passed by name and called later, as `xs.map(abs)` does.
    pub(crate) fn core_by_value(&mut self, d: DeclRef, args: &mut [Val], site: (FileId, Span)) -> R {
        let cx = CoreCx {
            fid: site.0,
            span: site.1,
            recv_ty: None,
        };
        self.core_call(d, args, &cx)
    }

    /// Calls the core function `d` (one overload of a name). A changing function mutates
    /// `args[0]`, which the caller stores back in its place.
    #[inline(never)]
    pub(crate) fn core_call(&mut self, d: DeclRef, args: &mut [Val], cx: &CoreCx) -> R {
        let name = self.decl(d).head().name.as_str();
        // No clone of the first argument: a changing function needs its list unshared.
        let r = match args.first() {
            Some(Val::Str(_)) => match self.core_str(name, args, cx) {
                // A string made counts by code point (`repeat` charged before it allocated).
                Some(Ok(v)) if name != "repeat" => {
                    self.charge(string_cells(&v), cx.fid, cx.span)?;
                    Some(Ok(v))
                }
                other => other,
            },
            Some(Val::List(_) | Val::Map(_) | Val::Set(_)) => self.core_list(name, args, cx),
            _ => None,
        };
        match r {
            Some(r) => r,
            None => match self.core_math(name, d, args, cx) {
                Some(r) => r,
                None => Err(self.internal(cx.fid, cx.span)),
            },
        }
    }

    /// The parameter type of core overload `d`'s first parameter.
    pub(crate) fn first_param_ty(&self, d: DeclRef) -> Option<TyId> {
        match self.ck.decl(d) {
            Some(DeclInfo::Fn(sig)) => sig.params.first().map(|p| p.ty),
            _ => None,
        }
    }

    #[inline(never)]
    pub(crate) fn property(&mut self, fr: &Frame<'a>, span: Span, p: Prop, o: &Val) -> R {
        let bad = |s: &Self| Err(s.internal(fr.fid, span));
        Ok(match (p, o) {
            (Prop::Count, Val::List(xs)) => Val::Int(xs.len() as i64),
            (Prop::Count, Val::Map(m)) => Val::Int(m.len() as i64),
            (Prop::Count, Val::Set(s)) => Val::Int(s.len() as i64),
            (Prop::First, Val::List(xs)) => Val::opt(xs.first().cloned()),
            (Prop::Last, Val::List(xs)) => Val::opt(xs.last().cloned()),
            (Prop::Keys, Val::Map(m)) => self.made_list(fr, span, m.keys().map(|k| k.0.clone()).collect())?,
            (Prop::Values, Val::Map(m)) => self.made_list(fr, span, m.values().cloned().collect())?,
            (Prop::Items, Val::Set(s)) => self.made_list(fr, span, s.keys().map(|k| k.0.clone()).collect())?,
            (Prop::Chars, Val::Str(s)) => self.made_list(fr, span, s.chars().map(Val::Char).collect())?,
            (Prop::Units, Val::Str(s)) => {
                self.made_list(fr, span, s.encode_utf16().map(|u| Val::Int(u as i64)).collect())?
            }
            (Prop::Utf8, Val::Str(s)) => self.made_list(fr, span, s.bytes().map(|b| Val::Int(b as i64)).collect())?,
            (Prop::Code, Val::Char(c)) => Val::Int(*c as i64),
            (Prop::IsSpace, Val::Char(c)) => Val::Bool(crate::core_str::is_space(*c)),
            (Prop::IsDigit, Val::Char(c)) => Val::Bool(c.is_ascii_digit()),
            (Prop::IsNan, Val::F64(x)) => Val::Bool(x.is_nan()),
            (Prop::IsFinite, Val::F64(x)) => Val::Bool(x.is_finite()),
            _ => return bad(self),
        })
    }

    fn made_list(&mut self, fr: &Frame<'a>, span: Span, items: Vec<Val>) -> R {
        self.charge(items.len(), fr.fid, span)?;
        Ok(Val::List(Rc::new(items)))
    }
}

/// Cells a string result makes: one per code point, and one per list item holding pieces.
fn string_cells(v: &Val) -> usize {
    match v {
        Val::Str(s) => s.chars().count(),
        Val::List(xs) => xs.len() + xs.iter().map(string_cells).sum::<usize>(),
        _ => 0,
    }
}
