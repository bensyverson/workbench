//! The core library's entry point: dispatch by name, and the properties.

use crate::core_list::ListOps;
use crate::core_math::MathOps;
use crate::core_str::StrOps;
use crate::trap::{Flow, R, TrapKind};
use crate::value::Val;
use bench_check::{DeclRef, FileId, Prop, TyId, TyKind};
use std::rc::Rc;
use wb_base::Span;

/// Where a core call stands: for traps, and the receiver's static type (a list's `max`).
pub struct CoreCx {
    pub fid: FileId,
    pub span: Span,
    pub recv_ty: Option<TyId>,
}

impl CoreCx {
    pub fn site(&self) -> (FileId, Span) {
        (self.fid, self.span)
    }
}

/// Functions a host adds to the core file (`bench_check::check_with_core`) and answers itself, as the in-page agent's
/// `wb` verbs: the checker sees a signature, the engine calls the host. They take and give plain values.
pub trait HostCalls {
    /// Whether `name` is one of the host's functions.
    fn handles(&self, name: &str) -> bool;
    /// The answer to one call of a function `handles` named. `&self`: an engine holds the host as a shared trait object,
    /// which keeps it covariant; a host that changes keeps its state in a cell.
    fn call(&self, name: &str, args: &[Val]) -> Val;
}

/// What the core primitives need from an engine: its meter, its way to call a function value
/// (a lambda is charged by the engine as any call is), and what it knows of the checked types.
/// The tree walker and the IR interpreter implement this; the primitives are written once.
pub trait CoreHost: Sized {
    /// Counts `n` cells made; traps `cells` past the budget.
    fn charge(&mut self, n: usize, fid: FileId, span: Span) -> R<()>;
    /// Traps `cells` if `n` more cells would pass the budget, without counting them.
    fn guard(&self, n: usize, fid: FileId, span: Span) -> R<()>;
    /// A trap of `kind` at `span`.
    fn trap_at(&self, fid: FileId, kind: TrapKind, span: Span) -> Flow;
    /// An internal error: a shape of the checked program the engine does not run.
    fn internal(&self, fid: FileId, span: Span) -> Flow;
    /// Calls a function value (`xs.map(f)`); a declared function or lambda is a step and a depth.
    fn call_value(&mut self, f: &Val, args: Vec<Val>, site: (FileId, Span)) -> R;
    /// The kind of type `t`, looking through one optional.
    fn kind(&self, t: TyId) -> &TyKind;
    /// The name of core function `d` (one overload of a name).
    fn core_name(&self, d: DeclRef) -> String;
    /// The type of core overload `d`'s first parameter.
    fn first_param_ty(&self, d: DeclRef) -> Option<TyId>;

    /// A core function passed by name and called later, as `xs.map(abs)` does.
    fn core_by_value(&mut self, d: DeclRef, args: &mut [Val], site: (FileId, Span)) -> R {
        let cx = CoreCx {
            fid: site.0,
            span: site.1,
            recv_ty: None,
        };
        self.core_call(d, args, &cx)
    }

    /// The host's answer to a call of `name`, when the host declared it (`HostCalls`); an engine with no host says none.
    fn host_call(&mut self, _name: &str, _args: &[Val]) -> Option<Val> {
        None
    }

    /// Calls the core function `d` (one overload of a name). A changing function mutates
    /// `args[0]`, which the caller stores back in its place.
    fn core_call(&mut self, d: DeclRef, args: &mut [Val], cx: &CoreCx) -> R {
        let name = self.core_name(d);
        let pty = self.first_param_ty(d);
        self.core_call_named(&name, pty, args, cx)
    }

    /// Calls the core function `name` whose first parameter has type `pty` (what an engine that
    /// has no `DeclRef` for a primitive, such as the IR interpreter, calls).
    #[inline(never)]
    fn core_call_named(&mut self, name: &str, pty: Option<TyId>, args: &mut [Val], cx: &CoreCx) -> R {
        if let Some(v) = self.host_call(name, args) {
            return Ok(v);
        }
        if name == crate::blob::READ || name == crate::blob::TEXT {
            return self.blob_call(name, args, cx);
        }
        // `<rng>.next()` (`[decide.rng]`): mulberry32 over the `Rng`'s state, which it advances.
        if name == "next"
            && let Some(Val::Record(r)) = args.first_mut()
        {
            let rec = Rc::make_mut(r);
            let mut g = wb_base::Rng::new(rec.fields.first().map_or(0, |v| v.as_int() as u32));
            let x = g.next_f64();
            if let Some(slot) = rec.fields.first_mut() {
                *slot = Val::Int(i64::from(g.state()));
            }
            return Ok(Val::F64(x));
        }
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
            Some(Val::List(_) | Val::Bytes(_) | Val::Map(_) | Val::Set(_)) => self.core_list(name, args, cx),
            _ => None,
        };
        match r {
            Some(r) => r,
            None => match self.core_math(name, pty, args, cx) {
                Some(r) => r,
                None => Err(self.internal(cx.fid, cx.span)),
            },
        }
    }

    /// The host's blob reads (`[host.blob-read]`): the `host` package's `asBytes`, `window` and `asText` call these.
    /// Whatever a build does with the store (a C build asks the platform), these two names are all it must answer.
    #[inline(never)]
    fn blob_call(&mut self, name: &str, args: &mut [Val], cx: &CoreCx) -> R {
        let (fid, span) = cx.site();
        let hash = match args.first() {
            Some(Val::Str(h)) => h.as_str(),
            _ => return Err(self.internal(fid, span)),
        };
        if name == crate::blob::TEXT {
            let Some(text) = crate::blob::text(hash) else {
                return Err(self.internal(fid, span));
            };
            return Ok(match text {
                Some(t) => {
                    self.charge(t.chars().count(), fid, span)?;
                    Val::str(&t)
                }
                None => Val::None,
            });
        }
        let (from, count) = match (args.get(1), args.get(2)) {
            (Some(f), Some(c)) => (f.as_int(), c.as_int()),
            _ => return Err(self.internal(fid, span)),
        };
        let Some(size) = crate::blob::size(hash) else {
            return Err(self.internal(fid, span));
        };
        let take = (size as i64).saturating_sub(from.max(0)).clamp(0, count.max(0)) as usize;
        self.guard(crate::value::bytes_cells(take), fid, span)?;
        self.charge(crate::value::bytes_cells(take), fid, span)?;
        Ok(Val::bytes(crate::blob::read(hash, from, count).unwrap_or_default()))
    }

    #[inline(never)]
    fn property(&mut self, fid: FileId, span: Span, p: Prop, o: &Val) -> R {
        let bad = |s: &Self| Err(s.internal(fid, span));
        Ok(match (p, o) {
            (Prop::Count, Val::List(xs)) => Val::Int(xs.len() as i64),
            (Prop::Count, Val::Bytes(b)) => Val::Int(b.len() as i64),
            (Prop::First, Val::Bytes(b)) => Val::opt(b.first().map(|x| Val::Int(i64::from(*x)))),
            (Prop::Last, Val::Bytes(b)) => Val::opt(b.last().map(|x| Val::Int(i64::from(*x)))),
            (Prop::Count, Val::Map(m)) => Val::Int(m.len() as i64),
            (Prop::Count, Val::Set(s)) => Val::Int(s.len() as i64),
            (Prop::First, Val::List(xs)) => Val::opt(xs.first().cloned()),
            (Prop::Last, Val::List(xs)) => Val::opt(xs.last().cloned()),
            (Prop::Keys, Val::Map(m)) => self.made_list(fid, span, m.keys().map(|k| k.0.clone()).collect())?,
            (Prop::Values, Val::Map(m)) => self.made_list(fid, span, m.values().cloned().collect())?,
            (Prop::Items, Val::Set(s)) => self.made_list(fid, span, s.keys().map(|k| k.0.clone()).collect())?,
            (Prop::Chars, Val::Str(s)) => self.made_list(fid, span, s.chars().map(Val::Char).collect())?,
            (Prop::Units, Val::Str(s)) => {
                self.made_list(fid, span, s.encode_utf16().map(|u| Val::Int(u as i64)).collect())?
            }
            (Prop::Utf8, Val::Str(s)) => {
                self.charge(crate::value::bytes_cells(s.len()), fid, span)?;
                Val::bytes(s.as_bytes().to_vec())
            }
            (Prop::Code, Val::Char(c)) => Val::Int(*c as i64),
            (Prop::IsSpace, Val::Char(c)) => Val::Bool(crate::core_str::is_space(*c)),
            (Prop::IsDigit, Val::Char(c)) => Val::Bool(c.is_ascii_digit()),
            (Prop::IsNan, Val::F64(x)) => Val::Bool(x.is_nan()),
            (Prop::IsFinite, Val::F64(x)) => Val::Bool(x.is_finite()),
            _ => return bad(self),
        })
    }

    fn made_list(&mut self, fid: FileId, span: Span, items: Vec<Val>) -> R {
        self.charge(items.len(), fid, span)?;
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
