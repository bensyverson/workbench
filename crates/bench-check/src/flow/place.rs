//! Places: the names, field paths and map reads a narrowing, an assignment or an `inout` pass
//! can talk about, in a form two of them can be compared in.

use crate::checked::*;
use bench_syntax::ast::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Root {
    Local(LocalId),
    /// A constant never changes, so nothing ends a narrowing of it.
    Const(DeclRef),
}

/// A map key or list index inside a place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Key {
    Const(String),
    Place(Place),
    /// An expression that is neither: it may be any key.
    Any,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Seg {
    Field(String),
    /// A map read `<m>[<k>]`.
    Map(Key),
    /// A list, bytes or vector element `<xs>[<i>]`: no narrowing place, but a place to change.
    Elem(Key),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Place {
    pub root: Root,
    pub segs: Vec<Seg>,
}

fn seg_may_equal(a: &Seg, b: &Seg) -> bool {
    match (a, b) {
        (Seg::Field(x), Seg::Field(y)) => x == y,
        (Seg::Map(x), Seg::Map(y)) => key_may_equal(x, y),
        // Two element places of one list overlap, constant indexes included.
        (Seg::Elem(_), Seg::Elem(_)) => true,
        _ => false,
    }
}

fn key_may_equal(a: &Key, b: &Key) -> bool {
    match (a, b) {
        (Key::Const(x), Key::Const(y)) => x == y,
        _ => true,
    }
}

impl Place {
    /// One place contains the other (or they are the same), so a change to one may change the
    /// other.
    pub fn overlaps(&self, other: &Place) -> bool {
        self.root == other.root && self.segs.iter().zip(&other.segs).all(|(a, b)| seg_may_equal(a, b))
    }

    /// The places inside this one's keys.
    fn deps(&self) -> impl Iterator<Item = &Place> {
        self.segs.iter().filter_map(|s| match s {
            Seg::Map(Key::Place(p)) | Seg::Elem(Key::Place(p)) => Some(p),
            _ => None,
        })
    }

    /// A change to `changed` may change this place's value: it overlaps, or a key of this place
    /// does.
    pub fn touched_by(&self, changed: &Place) -> bool {
        self.overlaps(changed) || self.deps().any(|d| d.touched_by(changed))
    }

    /// A change to `changed` ends a narrowing of this place (`[decide.narrowing-parts]`): it is
    /// this place or one that contains it, or it changes a key this place reads. A change to a
    /// part of this place cannot make the whole `none`.
    pub fn ended_by(&self, changed: &Place) -> bool {
        (changed.segs.len() <= self.segs.len() && self.overlaps(changed)) || self.deps().any(|d| d.touched_by(changed))
    }
}

/// Which places are read: the narrowing places of `[absent.narrowing-places]` (`Narrowing`), or
/// every place a change can name (`Change`: list elements, map entries with a default).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    Narrowing,
    Change,
}

impl super::Cx<'_> {
    pub(crate) fn peel(&self, mut e: ExprId) -> ExprId {
        while let ExprKind::Paren(i) = &self.ast()[e].kind {
            e = *i;
        }
        e
    }

    pub(crate) fn place_of(&self, e: ExprId, mode: Mode) -> Option<Place> {
        let e = self.peel(e);
        match &self.ast()[e].kind {
            ExprKind::Ident(_) => {
                let root = match self.f.expr(e)?.res {
                    Res::Local(id) => Root::Local(id),
                    Res::Const(d) => Root::Const(d),
                    _ => return None,
                };
                Some(Place { root, segs: Vec::new() })
            }
            ExprKind::Member {
                object,
                name,
                optional: false,
            } => {
                if !matches!(
                    self.f.expr(e)?.res,
                    Res::Field(_) | Res::TupleItem(_) | Res::VecComponent(_)
                ) {
                    return None;
                }
                let mut p = self.place_of(*object, mode)?;
                p.segs.push(Seg::Field(name.clone()));
                Some(p)
            }
            ExprKind::Index {
                object, index, default, ..
            } => {
                let Res::Index(kind) = self.f.expr(e)?.res else {
                    return None;
                };
                if default.is_some() && mode == Mode::Narrowing {
                    return None;
                }
                let mut p = self.place_of(*object, mode)?;
                if kind == IndexKind::Map {
                    p.segs.push(Seg::Map(self.key_of(*index, mode)?));
                } else if mode == Mode::Change {
                    p.segs.push(Seg::Elem(self.key_of(*index, mode)?));
                } else {
                    return None;
                }
                Some(p)
            }
            _ => None,
        }
    }

    fn key_of(&self, e: ExprId, mode: Mode) -> Option<Key> {
        if let Some(c) = self.const_key(e) {
            return Some(Key::Const(c));
        }
        if is_program_name(self.f.expr(e).map(|i| &i.res), &self.ast()[e].kind) {
            // A Program name ([name.once]): declared once in its Program and never assigned, so it
            // is a key that never changes, as constant as a literal. The spelling identifies it
            // among the Program's names, which are unique within it; flow holds no type table and
            // needs none: the same name read twice in one traversal is one key, and two names
            // differ by spelling. Tagged so it collides with no literal's const_key.
            let ExprKind::Ident(n) = &self.ast()[e].kind else {
                return None;
            };
            return Some(Key::Const(format!("name:{n}")));
        }
        match self.place_of(e, Mode::Narrowing) {
            Some(p) => Some(Key::Place(p)),
            None if mode == Mode::Change => Some(Key::Any),
            None => None,
        }
    }

    /// A key that is the same value wherever it is written.
    fn const_key(&self, e: ExprId) -> Option<String> {
        let e = self.peel(e);
        Some(match &self.ast()[e].kind {
            ExprKind::Int { raw, .. } => format!("i{raw}"),
            ExprKind::Float { raw, .. } => format!("f{raw}"),
            ExprKind::Char(Some(c)) => format!("c{c}"),
            ExprKind::Bool(b) => format!("b{b}"),
            ExprKind::String(parts) => {
                let mut s = String::from("s");
                for p in parts {
                    match p {
                        StringPart::Text { value, .. } => s.push_str(value),
                        StringPart::Interp { .. } => return None,
                    }
                }
                s
            }
            ExprKind::Dot { name, args: None } => format!(".{name}"),
            ExprKind::Member { name, .. } => match self.f.expr(e)?.res {
                Res::EnumMember { decl, index } => format!("e{}:{}:{index}:{name}", decl.file.0, decl.index),
                _ => return None,
            },
            _ => return None,
        })
    }

    /// The place a change to `e` is made at: `e` itself, or the nearest place around it
    /// (`<xs>[<i>].<f> = ...` changes `<xs>`).
    pub(crate) fn change_place(&self, e: ExprId) -> Option<Place> {
        let mut e = self.peel(e);
        loop {
            if let Some(p) = self.place_of(e, Mode::Change) {
                return Some(p);
            }
            e = match &self.ast()[e].kind {
                ExprKind::Member { object, .. } | ExprKind::Index { object, .. } => self.peel(*object),
                _ => return None,
            };
        }
    }

    /// `e` as the source would write it, for a message.
    pub(crate) fn render(&self, e: ExprId) -> String {
        let e = self.peel(e);
        match &self.ast()[e].kind {
            ExprKind::Ident(n) => n.clone(),
            ExprKind::Member { object, name, optional } => {
                format!("{}{}{name}", self.render(*object), if *optional { "?." } else { "." })
            }
            ExprKind::Index { object, index, .. } => {
                format!("{}[{}]", self.render(*object), self.render(*index))
            }
            ExprKind::Int { raw, .. } | ExprKind::Float { raw, .. } => raw.clone(),
            ExprKind::String(parts) => {
                let mut s = String::from("\"");
                for p in parts {
                    if let StringPart::Text { value, .. } = p {
                        s.push_str(value);
                    }
                }
                s.push('"');
                s
            }
            ExprKind::Char(Some(c)) => format!("'{c}'"),
            ExprKind::Bool(b) => b.to_string(),
            ExprKind::Dot { name, .. } => format!(".{name}"),
            _ => "<expression>".to_string(),
        }
    }
}
