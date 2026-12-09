//! What a drag's record type says about the drag, by type and never by name (`[drag.record]`,
//! `[drag.over]`): which field the kit fills with the phase (the one of `DragPhase`), which with the
//! point (the one field typed `point2 @ <F>`), and which are slots a target fills (an optional field,
//! by the type of the value an `over` gives). The checker erases a tag from the type (`[frame.erased]`),
//! so the field's syntax is read for it: a plain `vec2` is never the point, and a record with two
//! `point2` fields has no point the kit can tell: it has none.

use bench_check::{Checked, DeclInfo, DeclRef, FileId, TagKind, TyId, TyKind};
use bench_rt::Val;
use bench_syntax::ast::{Decl, TypeId, TypeKind};

/// The names a drag's phase field is told, in the order the kit's `DragPhase` declares them.
pub const PHASE_MEMBERS: [&str; 4] = ["preview", "commit", "outside", "cancel"];

/// The shape of a value an `over` gives, and of a slot that takes it: the type, with ranges and the
/// `?` left off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Int,
    Num,
    Bool,
    Str,
    Enum(DeclRef),
    Vec(u8),
}

impl Shape {
    /// The shape of the value a run made, or `None` for one no record field holds.
    pub fn of_val(v: &Val) -> Option<Shape> {
        Some(match v {
            Val::Int(_) => Shape::Int,
            Val::F64(_) => Shape::Num,
            Val::Bool(_) => Shape::Bool,
            Val::Str(_) => Shape::Str,
            Val::Enum(d, _) => Shape::Enum(*d),
            Val::Vec(n, _) | Val::VecF(n, _) => Shape::Vec(*n),
            _ => return None,
        })
    }

    fn of_ty(ck: &Checked, t: TyId) -> Option<Shape> {
        let types = &ck.types;
        Some(match types.kind(types.decay(t)) {
            TyKind::Int(_) => Shape::Int,
            TyKind::Float(_) => Shape::Num,
            TyKind::Bool => Shape::Bool,
            TyKind::String => Shape::Str,
            TyKind::Enum(d) => Shape::Enum(*d),
            TyKind::Vec(n) | TyKind::VecF(n) => Shape::Vec(*n),
            _ => return None,
        })
    }

    /// Whether the type is the kit's `DragPhase`: an enum of its four members.
    fn is_phase(ck: &Checked, t: TyId) -> bool {
        let TyKind::Enum(d) = ck.types.kind(ck.types.decay(t)) else {
            return false;
        };
        matches!(ck.decl(*d), Some(DeclInfo::Enum { members }) if members.iter().map(String::as_str).eq(PHASE_MEMBERS))
    }
}

/// Whether the type node is `point2 @ <F>`, written out or through aliases (`[frame.tag]`), however many link the name to it.
fn names_point2(ck: &Checked, file: FileId, node: TypeId) -> bool {
    /// Aliases of aliases a chain follows before it gives up (a cycle is the checker's to refuse).
    const MOST_LINKS: usize = 16;
    let is = |f: FileId, n: TypeId| ck.file(f).tag(n).is_some_and(|t| t.kind == TagKind::Point(2));
    let (mut file, mut node) = (file, node);
    for _ in 0..=MOST_LINKS {
        if is(file, node) {
            return true;
        }
        let TypeKind::Named { name, .. } = &ck.file(file).parsed.ast[node].kind else {
            return false;
        };
        let next = (0..ck.files.len()).find_map(|i| {
            let f = FileId(i as u32);
            ck.file(f).parsed.file.decls.iter().find_map(|d| match d {
                Decl::Alias { head, alias_of } if &head.name == name => Some((f, *alias_of)),
                _ => None,
            })
        });
        let Some((f, n)) = next else { return false };
        (file, node) = (f, n);
    }
    false
}

/// What the kit does with one field of a drag's record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// Told the phase (`DragPhase`).
    Phase,
    /// Given the pointer's frame point.
    Point,
    /// Given the value of the target under the pointer, when it is of this shape: `<T>?`.
    Slot(Shape),
    /// The handle's own.
    Plain,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DragField {
    pub name: String,
    pub role: Role,
}

/// A drag's record type, field by field in the order it declares them.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct DragSchema {
    pub fields: Vec<DragField>,
}

impl DragSchema {
    /// The schema of the record type `d`, or `None` for a declaration that is no record.
    pub fn of_decl(ck: &Checked, d: DeclRef) -> Option<DragSchema> {
        let Some(DeclInfo::Record { fields }) = ck.decl(d) else {
            return None;
        };
        // the checker erases a tag in the type, so the field's own syntax says which `vec2` is a `point2 @ <F>`
        let syntax: Vec<TypeId> = match ck.file(d.file).parsed.file.decls.get(d.index as usize) {
            Some(Decl::Record { fields, .. }) => fields.iter().map(|f| f.field_type).collect(),
            _ => Vec::new(),
        };
        let is_point = |i: usize, t: TyId| {
            matches!(ck.types.kind(ck.types.decay(t)), TyKind::Vec(2) | TyKind::VecF(2))
                && !matches!(ck.types.kind(t), TyKind::Optional(_))
                && syntax.get(i).is_some_and(|n| names_point2(ck, d.file, *n))
        };
        let points = fields.iter().enumerate().filter(|(i, f)| is_point(*i, f.ty)).count();
        let fields = fields
            .iter()
            .enumerate()
            .map(|(i, f)| {
                let role = if Shape::is_phase(ck, f.ty) {
                    Role::Phase
                } else if is_point(i, f.ty) {
                    if points == 1 { Role::Point } else { Role::Plain }
                } else if let TyKind::Optional(inner) = ck.types.kind(f.ty) {
                    Shape::of_ty(ck, *inner).map_or(Role::Plain, Role::Slot)
                } else {
                    Role::Plain
                };
                DragField {
                    name: f.name.clone(),
                    role,
                }
            })
            .collect();
        Some(DragSchema { fields })
    }

    /// The field told the phase, if the record has one: without it a drag sends one record, at the release.
    pub fn phase(&self) -> Option<&str> {
        self.named(|r| r == Role::Phase)
    }

    /// The field given the pointer's frame point.
    pub fn point(&self) -> Option<&str> {
        self.named(|r| r == Role::Point)
    }

    fn named(&self, is: impl Fn(Role) -> bool) -> Option<&str> {
        self.fields.iter().find(|f| is(f.role)).map(|f| f.name.as_str())
    }

    /// The one field a target of this shape fills. Two fields of one shape take none: which a target
    /// meant would be a guess.
    pub fn slot_for(&self, shape: Shape) -> Option<&str> {
        let mut it = self.fields.iter().filter(|f| f.role == Role::Slot(shape));
        match (it.next(), it.next()) {
            (Some(f), None) => Some(&f.name),
            _ => None,
        }
    }

    /// Every slot a target can fill.
    pub fn slots(&self) -> impl Iterator<Item = &DragField> {
        self.fields.iter().filter(|f| matches!(f.role, Role::Slot(_)))
    }

    /// Whether a drag of this record sends only over a target: it has a field a target fills (`[drag.over]`).
    pub fn has_slots(&self) -> bool {
        self.slots().next().is_some()
    }
}
