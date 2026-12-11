//! What a Grip's gesture says (`[grip.kinds]`) and what its targets are (`[path.target]`): the move
//! read from the value the run made, by the checked program's case and field names, and a target's
//! own range read from the checker's types (`[grip.clamp]`: a Grip has no range of its own).

use crate::grip_math::{Bounds, Kind, Unit};
use crate::node::{Gesture, GestureKind};
use bench_check::{Checked, DeclInfo, DeclRef, FieldSig, TyId, TyKind};
use bench_rt::{Rec, Val};
use wb_abi::schema::grip_mark;

/// A Grip's move: its kind and geometry, the addresses it writes (a translate has two, the rest
/// one) and its `step:`.
#[derive(Clone, Debug, PartialEq)]
pub struct GripMove {
    pub kind: Kind,
    pub targets: Vec<String>,
    pub step: Option<f64>,
}

/// The way a Grip's handle moves, for the page to draw a cursor by (`wb_abi::schema::grip_mark`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GripAxis {
    Horizontal,
    Vertical,
    Free,
}

impl GripAxis {
    /// The value of the handle's `wb-grip` attribute.
    pub fn mark(self) -> &'static str {
        match self {
            GripAxis::Horizontal => grip_mark::HORIZONTAL,
            GripAxis::Vertical => grip_mark::VERTICAL,
            GripAxis::Free => grip_mark::FREE,
        }
    }
}

impl GripMove {
    /// A length moves along its axis (a rotated one counts as the nearer of x and y, a tie going to x); every other kind moves
    /// both ways.
    pub fn axis(&self) -> GripAxis {
        match self.kind {
            Kind::Length { axis: [x, y] } if x == 0.0 && y == 0.0 => GripAxis::Free,
            Kind::Length { axis: [x, y] } if x.abs() >= y.abs() => GripAxis::Horizontal,
            Kind::Length { .. } => GripAxis::Vertical,
            _ => GripAxis::Free,
        }
    }
}

/// Why a gesture is no Grip's move.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MoveError {
    /// The gesture is another kind than a Grip.
    NotGrip,
    /// A value that does not read as the `Move` it should be.
    Unreadable(String),
}

fn case_of<'c>(ck: &'c Checked, rec: &Rec) -> Option<(&'c str, &'c [FieldSig])> {
    match ck.decl(rec.decl)? {
        DeclInfo::Union { cases } => cases
            .get(rec.index as usize)
            .map(|c| (c.name.as_str(), c.fields.as_slice())),
        _ => None,
    }
}

fn field<'v>(rec: &'v Rec, sigs: &[FieldSig], name: &str) -> Option<&'v Val> {
    rec.fields.get(sigs.iter().position(|f| f.name == name)?)
}

/// Reads a `grip(<move>)` gesture. By names, so a reordered field of the package does not misread.
pub fn read_move(ck: &Checked, g: &Gesture) -> Result<GripMove, MoveError> {
    if g.kind != GestureKind::Grip {
        return Err(MoveError::NotGrip);
    }
    let bad = |what: &str| MoveError::Unreadable(format!("{what}: {}", g.val.show()));
    let Val::Case(outer) = &g.val else {
        return Err(bad("not a case"));
    };
    let (_, sigs) = case_of(ck, outer).ok_or_else(|| bad("not a Gesture"))?;
    let Some(Val::Case(mv)) = field(outer, sigs, "move") else {
        return Err(bad("no move"));
    };
    let (case, sigs) = case_of(ck, mv).ok_or_else(|| bad("not a Move"))?;
    let path = |name: &str| match field(mv, sigs, name) {
        Some(Val::Str(s)) => Ok((**s).clone()),
        _ => Err(bad(&format!("no target `{name}`"))),
    };
    let vec2 = |name: &str| match field(mv, sigs, name) {
        Some(Val::Vec(_, c) | Val::VecF(_, c)) => Ok([c[0], c[1]]),
        _ => Err(bad(&format!("no point `{name}`"))),
    };
    let step = match field(mv, sigs, "step") {
        Some(Val::F64(x)) => Some(*x),
        _ => None,
    };
    let (kind, targets) = match case {
        "translate" => (Kind::Translate, vec![path("x")?, path("y")?]),
        "length" => (Kind::Length { axis: vec2("axis")? }, vec![path("to")?]),
        "rotate" => {
            let unit = match field(mv, sigs, "unit") {
                Some(Val::Enum(d, i)) => match ck.decl(*d) {
                    Some(DeclInfo::Enum { members }) if members.get(*i as usize).map(String::as_str) == Some("rad") => {
                        Unit::Rad
                    }
                    _ => Unit::Deg,
                },
                _ => Unit::Deg,
            };
            (
                Kind::Rotate {
                    center: vec2("center")?,
                    unit,
                },
                vec![path("to")?],
            )
        }
        "scale" => (
            Kind::Scale {
                center: vec2("center")?,
            },
            vec![path("to")?],
        ),
        other => return Err(bad(&format!("no Grip kind `{other}`"))),
    };
    Ok(GripMove { kind, targets, step })
}

enum Seg {
    Field(String),
    Key,
}

/// `<program>.<field>[<key>].<field>` as its fields and keys, after the program's name.
fn segments(address: &str) -> Option<Vec<Seg>> {
    let mut rest = &address[address.find(['.', '['])?..];
    let mut out = Vec::new();
    while !rest.is_empty() {
        if let Some(r) = rest.strip_prefix('.') {
            let end = r.find(['.', '[']).unwrap_or(r.len());
            out.push(Seg::Field(r[..end].to_owned()));
            rest = &r[end..];
        } else {
            let r = rest.strip_prefix('[')?;
            let mut close = None;
            let (mut quoted, mut escaped) = (false, false);
            for (i, c) in r.char_indices() {
                match c {
                    _ if escaped => escaped = false,
                    '\\' if quoted => escaped = true,
                    '"' => quoted = !quoted,
                    ']' if !quoted => {
                        close = Some(i);
                        break;
                    }
                    _ => {}
                }
            }
            out.push(Seg::Key);
            rest = &r[close? + 1..];
        }
    }
    Some(out)
}

/// The record or builder a type is, or holds as its items.
fn record_of(ck: &Checked, t: TyId) -> Option<DeclRef> {
    match ck.types.kind(t) {
        TyKind::Record(d) => Some(*d),
        TyKind::List { elem, .. } | TyKind::Optional(elem) => record_of(ck, *elem),
        TyKind::Map(_, v, _) => record_of(ck, *v),
        _ => None,
    }
}

/// The type the target `address` names in the Program whose builder is `root`, with its `Optional`s and `in:`
/// ranges stripped: `None` for an address no place answers or the types do not reach.
fn target_ty(ck: &Checked, root: DeclRef, address: &str) -> Option<TyId> {
    let segs = segments(address)?;
    let (mut decl, mut ty): (Option<DeclRef>, Option<TyId>) = (Some(root), None);
    for seg in segs {
        let Seg::Field(name) = seg else { continue };
        let d = decl?;
        let found = if let Some(steps) = ck.builders.get(&d) {
            steps.iter().find(|s| s.name == name).and_then(|s| s.item)
        } else if let Some(DeclInfo::Record { fields }) = ck.decl(d) {
            fields.iter().find(|f| f.name == name).map(|f| f.ty)
        } else {
            None
        };
        let t = found?;
        ty = Some(t);
        decl = record_of(ck, t);
    }
    let mut t = ty?;
    while let TyKind::Optional(inner) = ck.types.kind(t) {
        t = *inner;
    }
    Some(t)
}

/// The enum the target `address` holds a member of, if it holds one: a native range or number input sends a
/// number, and no number is a member, so the host has no literal to write there (leaf Qa4rM2).
pub fn target_member(ck: &Checked, root: DeclRef, address: &str) -> Option<DeclRef> {
    let mut t = target_ty(ck, root, address)?;
    t = match ck.types.kind(t) {
        TyKind::Range { base, .. } => *base,
        _ => t,
    };
    match ck.types.kind(t) {
        TyKind::Enum(d) => Some(*d),
        _ => None,
    }
}

/// The range of the target `address` names in the Program whose builder is `root`: the bounds of its
/// `f64 in <lo>...<hi>` (or `int in …`) type, whole for an integer and held to its width (`u8` is 0...255, a plain
/// `int` is 32 bits, as the write-back holds it); none for a float with no range, and for a place the checker's types do not reach (a param's `.value`: its range is the
/// run's, `Program::param_range`, which the host merges with [`Bounds::within`]).
pub fn target_bounds(ck: &Checked, root: DeclRef, address: &str) -> Bounds {
    let Some(t) = target_ty(ck, root, address) else {
        return Bounds::default();
    };
    let mut t = t;
    while let TyKind::Optional(inner) = ck.types.kind(t) {
        t = *inner;
    }
    // the write-back holds an `int` to its width as well as its `in:` range (`IntTy`), so a Grip stops there and an
    // input is judged against it
    let (base, lo, hi) = match ck.types.range_of(t) {
        Some((base, lo, hi)) => (base, lo, hi),
        None => (t, f64::NEG_INFINITY, f64::INFINITY),
    };
    match ck.types.int_ty(base) {
        Some(w) => Bounds {
            min: Some(lo.max(w.min() as f64)),
            max: Some(hi.min(w.max() as f64)),
            whole: true,
        },
        None => Bounds {
            min: lo.is_finite().then_some(lo),
            max: hi.is_finite().then_some(hi),
            whole: false,
        },
    }
}
