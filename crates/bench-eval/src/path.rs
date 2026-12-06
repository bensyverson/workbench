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
                        Val::Str(s) => out.push_str(&key_text(s)),
                        other => out.push_str(&other.show()),
                    }
                    out.push(']');
                }
            }
        }
        Ok(Val::Str(Rc::new(out)))
    }
}

/// A map key as an address writes it: bare when it is a plain name, else in quotes with `\` and
/// `"` escaped, so no key can end its bracket early, read as a field or become a list position
/// (`"3"` is a name, `3` an index). `parse_key` in `src/writeback.rs` reads it back.
pub(crate) fn key_text(key: &str) -> String {
    let plain = key.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_')
        && key.chars().all(|c| c.is_alphanumeric() || c == '_');
    if plain {
        return key.to_string();
    }
    let mut out = String::from('"');
    for c in key.chars() {
        if c == '"' || c == '\\' {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('"');
    out
}
