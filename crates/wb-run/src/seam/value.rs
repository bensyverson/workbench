//! Frame conversion and the shape hash: a value of one package's port type as the other's, and a
//! hash of a value that does not depend on what its records are called or in what order their
//! fields are declared.

use super::{Mismatch, S211, S212, Side, compare, join};
use bench_check::{Checked, DeclInfo, DeclRef, FieldSig, TyId, TyKind};
use bench_rt::{Key, Rec, Val};
use std::rc::Rc;
use wb_base::OrderedMap;

/// How deep a value may nest: the binary decoder's limit, so a value a run can store converts.
const MAX_DEPTH: usize = 256;

fn bad(path: &str, why: impl std::fmt::Display) -> Mismatch {
    let at = if path.is_empty() {
        "the port".to_string()
    } else {
        format!("`{path}`")
    };
    Mismatch {
        code: S212,
        path: path.to_string(),
        message: format!("{at}: the value is not of its type: {why}"),
    }
}

fn too_deep(path: &str) -> Mismatch {
    Mismatch {
        code: S211,
        path: path.to_string(),
        message: format!("`{path}`: the value nests deeper than {MAX_DEPTH} levels, which a seam does not carry"),
    }
}

fn record_fields(ck: &Checked, d: DeclRef) -> &[FieldSig] {
    match ck.decl(d) {
        Some(DeclInfo::Record { fields }) => fields,
        _ => &[],
    }
}

/// `v`, a value of `from`'s type, as a value of `to`'s: the record by the target's declaration with
/// its fields in the target's order, a union case and an enum member by name. Refused with
/// [`compare`]'s mismatches when the types do not connect, and with S212 when `v` is not a value
/// of `from`'s type (a scalar's form is not checked: the run's values are typed already).
/// Converting back gives a value equal to `v`.
pub fn convert(from: Side, to: Side, v: &Val) -> Result<Val, Vec<Mismatch>> {
    let ms = compare(from, to);
    if !ms.is_empty() {
        return Err(ms);
    }
    go(Cx { f: from.ck, t: to.ck }, from.ty, to.ty, v, "", 0).map_err(|m| vec![m])
}

/// The two programs and where a conversion stands. Each arm of `go` is its own non-inlined
/// function, so the frame of a level that recurses is small: a value 256 levels deep converts on
/// a test thread's default stack.
#[derive(Clone, Copy)]
struct Cx<'a> {
    f: &'a Checked,
    t: &'a Checked,
}

fn go(cx: Cx, a: TyId, b: TyId, v: &Val, path: &str, depth: usize) -> Result<Val, Mismatch> {
    if depth > MAX_DEPTH {
        return Err(too_deep(path));
    }
    let next = depth + 1;
    match (cx.f.types.kind(a), cx.t.types.kind(b)) {
        (TyKind::Optional(x), TyKind::Optional(y)) => match v {
            Val::None => Ok(Val::None),
            _ => go(cx, *x, *y, v, path, depth),
        },
        (TyKind::Range { base: x, .. }, TyKind::Range { base: y, .. }) => go(cx, *x, *y, v, path, depth),
        (TyKind::Record(x), TyKind::Record(y)) => record(cx, *x, *y, v, path, next),
        (TyKind::Union(x), TyKind::Union(y)) => union(cx, *x, *y, v, path, next),
        (TyKind::Enum(x), TyKind::Enum(y)) => enum_member(cx, *x, *y, v, path),
        (TyKind::List { elem: x, .. }, TyKind::List { elem: y, .. }) => list(cx, *x, *y, v, path, next),
        (TyKind::Tuple(xs), TyKind::Tuple(ys)) => tuple(cx, xs, ys, v, path, next),
        (TyKind::Set(x), TyKind::Set(y)) => set(cx, *x, *y, v, path, next),
        (TyKind::Map(k, x, _), TyKind::Map(k2, y, _)) => map(cx, (*k, *k2), (*x, *y), v, path, next),
        // Scalars, vectors, bytes and names: the same bits on both sides.
        _ => Ok(v.clone()),
    }
}

#[inline(never)]
fn record(cx: Cx, x: DeclRef, y: DeclRef, v: &Val, path: &str, depth: usize) -> Result<Val, Mismatch> {
    // A param reference crosses as the record it copied: its id names a param of this package's
    // program, not of the other's.
    let (Val::Record(r) | Val::Param(_, r)) = v else {
        return Err(bad(path, "a record is expected"));
    };
    if r.decl != x {
        return Err(bad(path, "a record of another declaration"));
    }
    let fields = fields_by_name(cx, record_fields(cx.f, x), record_fields(cx.t, y), r, path, depth)?;
    let mut rec = Rec {
        decl: y,
        index: 0,
        fields,
    };
    if rec.has_derived(cx.t) {
        rec.refresh(cx.t);
    }
    Ok(Val::Record(Rc::new(rec)))
}

#[inline(never)]
fn union(cx: Cx, x: DeclRef, y: DeclRef, v: &Val, path: &str, depth: usize) -> Result<Val, Mismatch> {
    let Val::Case(r) = v else {
        return Err(bad(path, "a union case is expected"));
    };
    let (Some(DeclInfo::Union { cases: cases_a }), Some(DeclInfo::Union { cases: cases_b })) =
        (cx.f.decl(x), cx.t.decl(y))
    else {
        return Err(bad(path, "not a union"));
    };
    let Some(ca) = cases_a.get(r.index as usize).filter(|_| r.decl == x) else {
        return Err(bad(path, "a case the union does not have"));
    };
    let Some(index) = cases_b.iter().position(|c| c.name == ca.name) else {
        return Err(bad(path, "a case the consumer lacks"));
    };
    let fields = fields_by_name(cx, &ca.fields, &cases_b[index].fields, r, &join(path, &ca.name), depth)?;
    Ok(Val::Case(Rc::new(Rec {
        decl: y,
        index: index as u32,
        fields,
    })))
}

#[inline(never)]
fn enum_member(cx: Cx, x: DeclRef, y: DeclRef, v: &Val, path: &str) -> Result<Val, Mismatch> {
    let Val::Enum(d, i) = v else {
        return Err(bad(path, "an enum member is expected"));
    };
    let (Some(DeclInfo::Enum { members: ma }), Some(DeclInfo::Enum { members: mb })) = (cx.f.decl(x), cx.t.decl(y))
    else {
        return Err(bad(path, "not an enum"));
    };
    let name = ma
        .get(*i as usize)
        .filter(|_| *d == x)
        .ok_or_else(|| bad(path, "a member the enum does not have"))?;
    let j = mb
        .iter()
        .position(|m| m == name)
        .ok_or_else(|| bad(path, "a member the consumer lacks"))?;
    Ok(Val::Enum(y, j as u32))
}

#[inline(never)]
fn list(cx: Cx, x: TyId, y: TyId, v: &Val, path: &str, depth: usize) -> Result<Val, Mismatch> {
    let Val::List(xs) = v else {
        return Err(bad(path, "a list is expected"));
    };
    let at = join(path, "[]");
    let items: Result<Vec<Val>, Mismatch> = xs.iter().map(|e| go(cx, x, y, e, &at, depth)).collect();
    Ok(Val::List(Rc::new(items?)))
}

#[inline(never)]
fn tuple(cx: Cx, xs: &[TyId], ys: &[TyId], v: &Val, path: &str, depth: usize) -> Result<Val, Mismatch> {
    let Val::Tuple(vs) = v else {
        return Err(bad(path, "a tuple is expected"));
    };
    if vs.len() != xs.len() {
        return Err(bad(path, "a tuple of another length"));
    }
    let mut items = Vec::new();
    for (i, ((x, y), e)) in xs.iter().zip(ys).zip(vs.iter()).enumerate() {
        items.push(go(cx, *x, *y, e, &join(path, &format!("[{i}]")), depth)?);
    }
    Ok(Val::Tuple(Rc::new(items)))
}

#[inline(never)]
fn set(cx: Cx, x: TyId, y: TyId, v: &Val, path: &str, depth: usize) -> Result<Val, Mismatch> {
    let Val::Set(s) = v else {
        return Err(bad(path, "a set is expected"));
    };
    let at = join(path, "[]");
    let mut out: OrderedMap<Key, ()> = OrderedMap::new();
    for k in s.keys() {
        out.insert(Key(go(cx, x, y, &k.0, &at, depth)?), ());
    }
    Ok(Val::Set(Rc::new(out)))
}

#[inline(never)]
fn map(cx: Cx, k: (TyId, TyId), x: (TyId, TyId), v: &Val, path: &str, depth: usize) -> Result<Val, Mismatch> {
    let Val::Map(m) = v else {
        return Err(bad(path, "a map is expected"));
    };
    let mut out: OrderedMap<Key, Val> = OrderedMap::new();
    for (key, val) in m.iter() {
        let key = go(cx, k.0, k.1, &key.0, &join(path, "[key]"), depth)?;
        out.insert(Key(key), go(cx, x.0, x.1, val, &join(path, "[value]"), depth)?);
    }
    Ok(Val::Map(Rc::new(out)))
}

/// The target's fields in the target's order, each converted from the source field of its name.
fn fields_by_name(
    cx: Cx,
    from: &[FieldSig],
    to: &[FieldSig],
    r: &Rec,
    path: &str,
    depth: usize,
) -> Result<Vec<Val>, Mismatch> {
    let mut out = Vec::with_capacity(to.len());
    for fb in to {
        let i = from
            .iter()
            .position(|g| g.name == fb.name)
            .ok_or_else(|| bad(path, format!("no field `{}`", fb.name)))?;
        if r.fields.len() != from.len() {
            return Err(bad(path, "a record of another length"));
        }
        out.push(go(
            cx,
            from[i].ty,
            fb.ty,
            &r.field(cx.f, i),
            &join(path, &fb.name),
            depth,
        )?);
    }
    Ok(out)
}

// ---- the shape hash ----------------------------------------------------------------------

const MAGIC: &[u8; 3] = b"BSH";
const VERSION: u8 = 1;
const QUIET_NAN: u64 = 0x7ff8_0000_0000_0000;

/// The sha256 of `v`'s canonical form by its shape: the names of fields, cases and enum members
/// and the values, with no record, enum or union name and no field order (a record's fields are
/// written sorted by name), so a value made as one package's record hashes as the same value made
/// as another's. Numbers are as in bench-rt's binary form (every NaN one NaN, `-0` kept); map
/// entries stay in insertion order. Refused as `convert` is.
pub fn shape_hash(side: Side, v: &Val) -> Result<[u8; 32], Mismatch> {
    let mut e = Enc {
        ck: side.ck,
        out: MAGIC.to_vec(),
    };
    e.out.push(VERSION);
    e.val(side.ty, v, "", 0)?;
    Ok(wb_base::sha256(&e.out))
}

struct Enc<'a> {
    ck: &'a Checked,
    out: Vec<u8>,
}

impl Enc<'_> {
    fn len(&mut self, n: usize) {
        self.out.extend_from_slice(&(n as u64).to_le_bytes());
    }

    fn text(&mut self, s: &str) {
        self.len(s.len());
        self.out.extend_from_slice(s.as_bytes());
    }

    fn float(&mut self, x: f64) {
        let bits = if x.is_nan() { QUIET_NAN } else { x.to_bits() };
        self.out.extend_from_slice(&bits.to_le_bytes());
    }

    /// A record's or case's fields, sorted by name.
    fn fields(&mut self, fields: &[FieldSig], r: &Rec, path: &str, depth: usize) -> Result<(), Mismatch> {
        if r.fields.len() != fields.len() {
            return Err(bad(path, "a record of another length"));
        }
        let mut order: Vec<usize> = (0..fields.len()).collect();
        order.sort_by(|a, b| fields[*a].name.cmp(&fields[*b].name));
        self.len(fields.len());
        for i in order {
            self.text(&fields[i].name);
            self.val(fields[i].ty, &r.field(self.ck, i), &join(path, &fields[i].name), depth)?;
        }
        Ok(())
    }

    fn val(&mut self, ty: TyId, v: &Val, path: &str, depth: usize) -> Result<(), Mismatch> {
        if depth > MAX_DEPTH {
            return Err(too_deep(path));
        }
        let ck = self.ck;
        let next = depth + 1;
        let mismatch = |what: &str| bad(path, format!("{what} is expected"));
        match (ck.types.kind(ty), v) {
            (TyKind::Optional(inner), _) => {
                if matches!(v, Val::None) {
                    self.out.push(0);
                    Ok(())
                } else {
                    self.out.push(1);
                    self.val(*inner, v, path, depth)
                }
            }
            (TyKind::Range { base, .. }, _) => self.val(*base, v, path, depth),
            (TyKind::Int(_), Val::Int(i)) => {
                self.out.push(1);
                self.out.extend_from_slice(&i.to_le_bytes());
                Ok(())
            }
            (TyKind::Float(_), Val::F64(x)) => {
                self.out.push(2);
                self.float(*x);
                Ok(())
            }
            (TyKind::Bool, Val::Bool(b)) => {
                self.out.extend_from_slice(&[3, u8::from(*b)]);
                Ok(())
            }
            (TyKind::String, Val::Str(s)) => {
                self.out.push(4);
                self.text(s);
                Ok(())
            }
            (TyKind::Char, Val::Char(c)) => {
                self.out.push(5);
                self.out.extend_from_slice(&(*c as u32).to_le_bytes());
                Ok(())
            }
            (TyKind::Unit, _) => {
                self.out.push(0);
                Ok(())
            }
            (TyKind::Vec(_) | TyKind::VecF(_), Val::Vec(n, a) | Val::VecF(n, a)) => {
                self.out
                    .extend_from_slice(&[if matches!(v, Val::Vec(..)) { 7 } else { 16 }, *n]);
                for x in &a[..*n as usize] {
                    self.float(*x);
                }
                Ok(())
            }
            (TyKind::Bytes, Val::Bytes(b)) => {
                self.out.push(6);
                self.len(b.len());
                self.out.extend_from_slice(b);
                Ok(())
            }
            (TyKind::Bytes, Val::List(xs)) => {
                self.out.push(6);
                self.len(xs.len());
                for x in xs.iter() {
                    match x {
                        Val::Int(i) => self.out.push(*i as u8),
                        _ => return Err(mismatch("a byte")),
                    }
                }
                Ok(())
            }
            (TyKind::List { elem, .. }, Val::List(xs)) => {
                self.out.push(8);
                self.len(xs.len());
                let at = join(path, "[]");
                xs.iter().try_for_each(|x| self.val(*elem, x, &at, next))
            }
            (TyKind::Tuple(items), Val::Tuple(xs)) if items.len() == xs.len() => {
                self.out.push(11);
                self.len(xs.len());
                for (i, (t, x)) in items.iter().zip(xs.iter()).enumerate() {
                    self.val(*t, x, &join(path, &format!("[{i}]")), next)?;
                }
                Ok(())
            }
            (TyKind::Set(elem), Val::Set(s)) => {
                self.out.push(10);
                self.len(s.len());
                let at = join(path, "[]");
                s.keys().try_for_each(|k| self.val(*elem, &k.0, &at, next))
            }
            (TyKind::Map(kt, vt, _), Val::Map(m)) => {
                self.out.push(9);
                self.len(m.len());
                for (k, x) in m.iter() {
                    self.val(*kt, &k.0, &join(path, "[key]"), next)?;
                    self.val(*vt, x, &join(path, "[value]"), next)?;
                }
                Ok(())
            }
            // A param reference hashes as the record it copied, as bench-rt's hashes do.
            (TyKind::Record(d), Val::Record(r) | Val::Param(_, r)) if r.decl == *d => {
                self.out.push(13);
                self.fields(record_fields(ck, *d), r, path, next)
            }
            (TyKind::Union(d), Val::Case(r)) if r.decl == *d => {
                let Some(DeclInfo::Union { cases }) = ck.decl(*d) else {
                    return Err(mismatch("a union"));
                };
                let case = cases
                    .get(r.index as usize)
                    .ok_or_else(|| bad(path, "a case the union does not have"))?;
                self.out.push(15);
                self.text(&case.name);
                self.fields(&case.fields, r, &join(path, &case.name), next)
            }
            (TyKind::Enum(d), Val::Enum(vd, i)) if vd == d => {
                let Some(DeclInfo::Enum { members }) = ck.decl(*d) else {
                    return Err(mismatch("an enum"));
                };
                let m = members
                    .get(*i as usize)
                    .ok_or_else(|| bad(path, "a member the enum does not have"))?;
                self.out.push(14);
                self.text(m);
                Ok(())
            }
            (TyKind::NameKind(_) | TyKind::TypedName(..), Val::Str(s)) => {
                self.out.push(17);
                self.text(s);
                Ok(())
            }
            (TyKind::NameValue(_) | TyKind::Entry(_), _) => {
                let (form, bytes): (u8, Vec<u8>) = match v {
                    Val::Int(i) => (0, i.to_le_bytes().to_vec()),
                    Val::F64(x) => (
                        1,
                        (if x.is_nan() { QUIET_NAN } else { x.to_bits() })
                            .to_le_bytes()
                            .to_vec(),
                    ),
                    Val::Str(s) => (2, [&(s.len() as u64).to_le_bytes()[..], s.as_bytes()].concat()),
                    Val::Bool(b) => (3, vec![u8::from(*b)]),
                    Val::Char(c) => (4, (*c as u32).to_le_bytes().to_vec()),
                    _ => return Err(mismatch("a name's value")),
                };
                self.out.push(18);
                self.out.push(form);
                self.out.extend_from_slice(&bytes);
                Ok(())
            }
            (TyKind::Func { .. } | TyKind::Param(_) | TyKind::Error | TyKind::Never, _) => Err(Mismatch {
                code: S211,
                path: path.to_string(),
                message: format!("`{path}`: a function or a type parameter is not a seam type"),
            }),
            (k, _) => Err(mismatch(&format!("a value of {k:?}"))),
        }
    }
}
