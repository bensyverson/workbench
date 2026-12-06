//! A key path as a value (VIEWS.md `[path.value]`): the address of a place in one built Program,
//! `<program>.<field>[<i>].<field>`, a string at run time. It compares, prints and serializes as
//! the string does, and `write_back` (`src/writeback.rs`) reads it.

use crate::interp::{Frame, Machine};
use bench_rt::R;
use bench_rt::value::Val;
use bench_syntax::ast::{ExprId, ExprKind};
use std::rc::Rc;

impl<'a> Machine<'a> {
    /// An expression the checker read as a path (`Res::Path`): the Program's name, then each
    /// field as `.<field>` and each index as `[<i>]` (a list position, or a map's name).
    pub(crate) fn eval_path(&mut self, fr: &mut Frame<'a>, id: ExprId) -> R {
        enum Seg {
            Field(String),
            Index(ExprId),
        }
        let ast = &fr.file.parsed.ast;
        let mut segs: Vec<Seg> = Vec::new();
        let mut cur = id;
        loop {
            match &ast[cur].kind {
                ExprKind::Member { object, name, .. } => {
                    segs.push(Seg::Field(name.clone()));
                    cur = *object;
                }
                ExprKind::Index { object, index, .. } => {
                    segs.push(Seg::Index(*index));
                    cur = *object;
                }
                ExprKind::Paren(inner) => cur = *inner,
                _ => break,
            }
        }
        let root = self.eval(fr, cur)?;
        let name = match (&root, self.builder_fields(&root)) {
            (Val::Record(r), Some(n)) => match r.fields.get(n) {
                Some(Val::Str(s)) => s.to_string(),
                _ => return Err(self.internal(fr.fid, fr.span(id))),
            },
            _ => return Err(self.internal(fr.fid, fr.span(id))),
        };
        let mut out = name;
        for seg in segs.into_iter().rev() {
            match seg {
                Seg::Field(f) => {
                    out.push('.');
                    out.push_str(&f);
                }
                Seg::Index(e) => {
                    let k = self.eval(fr, e)?;
                    out.push('[');
                    match &k {
                        Val::Str(s) => out.push_str(s),
                        other => out.push_str(&other.show()),
                    }
                    out.push(']');
                }
            }
        }
        Ok(Val::Str(Rc::new(out)))
    }
}
