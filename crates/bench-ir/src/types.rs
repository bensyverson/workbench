//! The interned type table. Every type a program uses is one entry, so equal structural types have
//! equal ids, and nominal types (records, enums, unions, closure unions) are one entry each so a
//! record can name itself through a list. After lowering there are no type parameters, function
//! types, aliases, `Never` or `Error`.

use crate::span::SrcSpan;
use bench_check::DeclRef;
use std::collections::HashMap;

/// An index into a [`TypeTable`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TypeId(pub u32);

/// Integer width and signedness. Every integer operation names one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IntTy {
    I32,
    U8,
    U16,
    I16,
    U32,
    I64,
    U64,
}

impl IntTy {
    pub fn name(self) -> &'static str {
        match self {
            IntTy::I32 => "i32",
            IntTy::U8 => "u8",
            IntTy::U16 => "u16",
            IntTy::I16 => "i16",
            IntTy::U32 => "u32",
            IntTy::I64 => "i64",
            IntTy::U64 => "u64",
        }
    }
    pub fn signed(self) -> bool {
        matches!(self, IntTy::I32 | IntTy::I16 | IntTy::I64)
    }
    /// The width in bits.
    pub fn bits(self) -> u32 {
        match self {
            IntTy::U8 => 8,
            IntTy::U16 | IntTy::I16 => 16,
            IntTy::I32 | IntTy::U32 => 32,
            IntTy::I64 | IntTy::U64 => 64,
        }
    }
    /// The smallest and largest values, exact (`u64`'s largest does not fit an `i64`).
    pub fn min(self) -> i128 {
        match self {
            IntTy::I32 => i32::MIN as i128,
            IntTy::I16 => i16::MIN as i128,
            IntTy::I64 => i64::MIN as i128,
            _ => 0,
        }
    }
    pub fn max(self) -> i128 {
        match self {
            IntTy::I32 => i32::MAX as i128,
            IntTy::I16 => i16::MAX as i128,
            IntTy::U8 => u8::MAX as i128,
            IntTy::U16 => u16::MAX as i128,
            IntTy::U32 => u32::MAX as i128,
            IntTy::I64 => i64::MAX as i128,
            IntTy::U64 => u64::MAX as i128,
        }
    }
    /// `v` as the type holds it (`u64`: its bits in an `i64`), when it is in range.
    pub fn held(self, v: i128) -> Option<i64> {
        (self.min() <= v && v <= self.max()).then_some(v as i64)
    }
    /// The value a held integer stands for.
    pub fn read(self, held: i64) -> i128 {
        if self == IntTy::U64 {
            i128::from(held as u64)
        } else {
            i128::from(held)
        }
    }
    /// True when every value of `self` is a value of `to`.
    pub fn fits_in(self, to: IntTy) -> bool {
        to.min() <= self.min() && self.max() <= to.max()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FloatTy {
    F64,
    F32,
}

impl FloatTy {
    pub fn name(self) -> &'static str {
        match self {
            FloatTy::F64 => "f64",
            FloatTy::F32 => "f32",
        }
    }
}

/// A vector of 2 to 4 components (`vec2`..`vec4` of `f64`; `vec2f`..`vec4f` of `f32`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct VecTy {
    pub n: u8,
    pub of: FloatTy,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Field {
    pub name: String,
    pub ty: TypeId,
}

impl Field {
    pub fn new(name: &str, ty: TypeId) -> Field {
        Field {
            name: name.to_string(),
            ty,
        }
    }
}

/// A union case (or closure case): a name and the fields it holds.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Case {
    pub name: String,
    pub fields: Vec<Field>,
}

impl Case {
    pub fn new(name: &str, fields: Vec<Field>) -> Case {
        Case {
            name: name.to_string(),
            fields,
        }
    }
}

/// What a record type is besides its fields.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RecordKind {
    Plain,
    /// The kit's `Param<f64>` or `Param<int>` record (`ParamF64`, `ParamInt`): a value of it may be
    /// a reference to a top-level param ([`crate::Value::Param`], bench-rt's `Val::Param`), whose
    /// `value` field an engine reads from the live param (`Program::params`).
    Param,
}

/// One entry of the table.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Ty {
    Int(IntTy),
    Float(FloatTy),
    Bool,
    /// A Unicode scalar value, a code point and not a byte.
    Char,
    /// Valid Unicode always; UTF-8 inside the core.
    Str,
    /// Packed; items are `u8`. Reads (`Index`, `ForEach`, the read-only prims) take it as a `[u8]`;
    /// `Change` does not, because bench-check refuses `push(&<bytes>, …)` and the rest (`inout`
    /// wants an exact `[u8]`; `[decide.bytes-lists]`), so the verifier refuses it too (V302).
    Bytes,
    Vec(VecTy),
    /// The max is part of the type.
    List {
        elem: TypeId,
        max: Option<u32>,
    },
    Map {
        key: TypeId,
        val: TypeId,
        max: Option<u32>,
    },
    Set {
        elem: TypeId,
    },
    Tuple(Vec<TypeId>),
    /// Never of an `Opt` (the verifier refuses one).
    Opt(TypeId),
    /// Nominal by the source declaration; fields in declaration order.
    Record {
        decl: DeclRef,
        name: String,
        fields: Vec<Field>,
        kind: RecordKind,
    },
    /// A member is its index.
    Enum {
        decl: DeclRef,
        name: String,
        members: Vec<String>,
    },
    /// Tagged; a case is its index; may contain itself through any path.
    Union {
        decl: DeclRef,
        name: String,
        cases: Vec<Case>,
    },
    /// Made only by the defunctionalization fallback: a union whose cases are lambdas and their
    /// captures. `site` is where the call that made it stands; `ord` tells apart the unions made
    /// at one site (two function parameters of one call, or one copy per type arguments): 0 for
    /// the first.
    Closures {
        site: SrcSpan,
        ord: u32,
        cases: Vec<Case>,
    },
    /// Only as a function's result.
    Unit,
}

/// A closure union's name: `closures@<site>`, and `#<ord>` after it for the second and later
/// unions made at one site (the verifier refuses two nominal types of one name, V105).
pub(crate) fn closures_name(site: SrcSpan, ord: u32) -> String {
    if ord == 0 {
        format!("closures{site}")
    } else {
        format!("closures#{ord}{site}")
    }
}

/// The case names of a typed name's value (`<Name>.Value`, the per-entry `<T>`): one case per value
/// form, in the order of bench-rt's form byte (`binary.rs`, schema tag 18): `int`, `float`,
/// `String`, `bool`, `Char`. The `$` keeps them from any union a source declares.
pub const NAME_VALUE_CASES: [&str; 5] = ["$int", "$float", "$string", "$bool", "$char"];

impl Ty {
    /// A typed name's value: a union with [`NAME_VALUE_CASES`]. It is *transparent*: an engine holds
    /// the payload itself (as bench-eval's untagged value is), and the case is read from the
    /// payload's form when a switch or `IsCase` asks, so it encodes, hashes, compares and prints
    /// as the payload does. A backend with a tagged layout lays out the tag.
    pub fn is_name_value(&self) -> bool {
        matches!(self, Ty::Union { cases, .. }
            if cases.len() == NAME_VALUE_CASES.len()
                && cases.iter().zip(NAME_VALUE_CASES).all(|(c, n)| c.name == n && c.fields.len() == 1))
    }

    /// True for the four nominal kinds, which are never interned by structure.
    pub fn is_nominal(&self) -> bool {
        matches!(
            self,
            Ty::Record { .. } | Ty::Enum { .. } | Ty::Union { .. } | Ty::Closures { .. }
        )
    }

    /// The type ids this entry names, in order.
    pub fn children(&self) -> Vec<TypeId> {
        match self {
            Ty::List { elem, .. } | Ty::Set { elem } => vec![*elem],
            Ty::Map { key, val, .. } => vec![*key, *val],
            Ty::Tuple(items) => items.clone(),
            Ty::Opt(t) => vec![*t],
            Ty::Record { fields, .. } => fields.iter().map(|f| f.ty).collect(),
            Ty::Union { cases, .. } | Ty::Closures { cases, .. } => {
                cases.iter().flat_map(|c| c.fields.iter().map(|f| f.ty)).collect()
            }
            _ => Vec::new(),
        }
    }
}

/// The interned table. Structural entries are unique; nominal ones are declared first (so they can
/// name themselves) and defined after.
#[derive(Clone, Debug, Default)]
pub struct TypeTable {
    types: Vec<Ty>,
    interned: HashMap<Ty, TypeId>,
}

impl TypeTable {
    pub fn new() -> TypeTable {
        TypeTable::default()
    }

    pub fn len(&self) -> usize {
        self.types.len()
    }

    pub fn is_empty(&self) -> bool {
        self.types.is_empty()
    }

    pub fn get(&self, id: TypeId) -> Option<&Ty> {
        self.types.get(id.0 as usize)
    }

    pub fn iter(&self) -> impl Iterator<Item = (TypeId, &Ty)> {
        self.types.iter().enumerate().map(|(i, t)| (TypeId(i as u32), t))
    }

    /// The id of a structural type already in the table.
    pub fn find(&self, ty: &Ty) -> Option<TypeId> {
        self.interned.get(ty).copied()
    }

    /// Adds a type and returns its id: the existing one for an equal structural type; a new one
    /// each time for a nominal type. It does not check the table's invariants (the verifier does),
    /// so a test can build a broken table. Interning a `Vec`, `Bytes`, `Str` or `Map` also interns
    /// what reading an element of it gives (the scalar, `u8`, `Char`, the key and value tuple), so
    /// the verifier can find those ids without a mutable table.
    pub fn intern(&mut self, ty: Ty) -> TypeId {
        if !ty.is_nominal() {
            if let Some(id) = self.interned.get(&ty) {
                return *id;
            }
            match &ty {
                Ty::Vec(v) => {
                    self.intern(Ty::Float(v.of));
                }
                Ty::Bytes => {
                    self.intern(Ty::Int(IntTy::U8));
                }
                Ty::Str => {
                    self.intern(Ty::Char);
                }
                Ty::Map { key, val, .. } => {
                    self.intern(Ty::Tuple(vec![*key, *val]));
                }
                _ => {}
            }
        }
        let id = TypeId(self.types.len() as u32);
        if !ty.is_nominal() {
            self.interned.insert(ty.clone(), id);
        }
        self.types.push(ty);
        id
    }

    /// Whether `a` and `b` may meet at `==` the way the checker's comparable rule does: one type,
    /// or the same structure with `Bytes` in place of a `[u8]` at any depth in the containers it
    /// recurses through, or an optional unwrapped on one side (`[decide.bytes-lists]`).
    pub fn comparable(&self, a: TypeId, b: TypeId) -> bool {
        self.comparable_at(a, b, &mut Vec::new())
    }

    fn comparable_at(&self, a: TypeId, b: TypeId, seen: &mut Vec<(TypeId, TypeId)>) -> bool {
        if a == b {
            return true;
        }
        if self.shape_comparable(a, b, seen) {
            return true;
        }
        // The checker unwraps an optional on one side and compares the rest (`[absent.optional]`).
        // Each unwrap takes one `Opt` off the type, so the chain ends without a cycle guard; the
        // shape walk below has its own for a hand-made table.
        match (self.get(a), self.get(b)) {
            (Some(Ty::Opt(x)), _) => self.comparable_at(*x, b, seen),
            (_, Some(Ty::Opt(y))) => self.comparable_at(a, *y, seen),
            _ => false,
        }
    }

    /// The checker's `same_shape(_, _, true)`: the same structure with `Bytes` in place of a `[u8]`
    /// at any depth, recursing through lists, maps, sets, tuples and optionals, never into a
    /// record's or a union's fields (a nominal type compares as itself).
    fn shape_comparable(&self, a: TypeId, b: TypeId, seen: &mut Vec<(TypeId, TypeId)>) -> bool {
        if a == b {
            return true;
        }
        if seen.contains(&(a, b)) {
            return false;
        }
        seen.push((a, b));
        match (self.get(a), self.get(b)) {
            (Some(Ty::Bytes), Some(Ty::List { elem, .. })) | (Some(Ty::List { elem, .. }), Some(Ty::Bytes)) => {
                matches!(self.get(*elem), Some(Ty::Int(IntTy::U8)))
            }
            _ => {
                let parts = |t: Option<&Ty>| match t {
                    Some(Ty::List { elem, .. }) | Some(Ty::Set { elem }) => vec![*elem],
                    Some(Ty::Map { key, val, .. }) => vec![*key, *val],
                    Some(Ty::Tuple(xs)) => xs.clone(),
                    Some(Ty::Opt(x)) => vec![*x],
                    _ => Vec::new(),
                };
                let (pa, pb) = (parts(self.get(a)), parts(self.get(b)));
                !pa.is_empty()
                    && pa.len() == pb.len()
                    && pa.iter().zip(&pb).all(|(x, y)| self.shape_comparable(*x, *y, seen))
            }
        }
    }

    /// `t` with no `max` at any depth: what two values that differ only in their `max`es both are
    /// (`==` compares them). A record or union keeps its fields' types: it is nominal.
    pub fn unbounded(&mut self, t: TypeId) -> TypeId {
        match self.get(t).cloned() {
            Some(Ty::List { elem, .. }) => {
                let e = self.unbounded(elem);
                self.list(e, None)
            }
            Some(Ty::Map { key, val, .. }) => {
                let (k, v) = (self.unbounded(key), self.unbounded(val));
                self.map(k, v)
            }
            Some(Ty::Set { elem }) => {
                let e = self.unbounded(elem);
                self.set(e)
            }
            Some(Ty::Tuple(items)) => {
                let items = items.into_iter().map(|i| self.unbounded(i)).collect();
                self.tuple(items)
            }
            Some(Ty::Opt(inner)) => {
                let i = self.unbounded(inner);
                self.opt(i)
            }
            _ => t,
        }
    }

    pub fn int(&mut self, t: IntTy) -> TypeId {
        self.intern(Ty::Int(t))
    }
    pub fn float(&mut self, t: FloatTy) -> TypeId {
        self.intern(Ty::Float(t))
    }
    pub fn bool_(&mut self) -> TypeId {
        self.intern(Ty::Bool)
    }
    pub fn char_(&mut self) -> TypeId {
        self.intern(Ty::Char)
    }
    pub fn str_(&mut self) -> TypeId {
        self.intern(Ty::Str)
    }
    pub fn bytes(&mut self) -> TypeId {
        self.intern(Ty::Bytes)
    }
    pub fn unit(&mut self) -> TypeId {
        self.intern(Ty::Unit)
    }
    pub fn vec(&mut self, n: u8, of: FloatTy) -> TypeId {
        self.intern(Ty::Vec(VecTy { n, of }))
    }
    pub fn list(&mut self, elem: TypeId, max: Option<u32>) -> TypeId {
        self.intern(Ty::List { elem, max })
    }
    pub fn map(&mut self, key: TypeId, val: TypeId) -> TypeId {
        self.map_max(key, val, None)
    }
    pub fn map_max(&mut self, key: TypeId, val: TypeId, max: Option<u32>) -> TypeId {
        self.intern(Ty::Map { key, val, max })
    }
    pub fn set(&mut self, elem: TypeId) -> TypeId {
        self.intern(Ty::Set { elem })
    }
    pub fn tuple(&mut self, items: Vec<TypeId>) -> TypeId {
        self.intern(Ty::Tuple(items))
    }
    /// Unchecked: `opt(opt(t))` is made as asked, and the verifier refuses it.
    pub fn opt(&mut self, t: TypeId) -> TypeId {
        self.intern(Ty::Opt(t))
    }
    pub fn enum_(&mut self, decl: DeclRef, name: &str, members: &[&str]) -> TypeId {
        self.intern(Ty::Enum {
            decl,
            name: name.to_string(),
            members: members.iter().map(|m| m.to_string()).collect(),
        })
    }
    /// A record with no fields yet; give them with [`TypeTable::define_record`].
    pub fn declare_record(&mut self, decl: DeclRef, name: &str) -> TypeId {
        self.declare_record_of(decl, name, RecordKind::Plain)
    }
    /// [`TypeTable::declare_record`] of a given kind.
    pub fn declare_record_of(&mut self, decl: DeclRef, name: &str, kind: RecordKind) -> TypeId {
        self.intern(Ty::Record {
            decl,
            name: name.to_string(),
            fields: Vec::new(),
            kind,
        })
    }
    /// Whether `id` is a `Param` record ([`RecordKind::Param`]).
    pub fn is_param_record(&self, id: TypeId) -> bool {
        matches!(
            self.get(id),
            Some(Ty::Record {
                kind: RecordKind::Param,
                ..
            })
        )
    }
    /// A union with no cases yet; give them with [`TypeTable::define_cases`].
    pub fn declare_union(&mut self, decl: DeclRef, name: &str) -> TypeId {
        self.intern(Ty::Union {
            decl,
            name: name.to_string(),
            cases: Vec::new(),
        })
    }
    /// A closure union with no cases yet; give them with [`TypeTable::define_cases`].
    pub fn declare_closures(&mut self, site: SrcSpan) -> TypeId {
        let ord = self
            .types
            .iter()
            .filter(|t| matches!(t, Ty::Closures { site: s, .. } if *s == site))
            .count() as u32;
        self.intern(Ty::Closures {
            site,
            ord,
            cases: Vec::new(),
        })
    }
    /// Sets a declared record's fields; false when `id` is not a record.
    pub fn define_record(&mut self, id: TypeId, new_fields: Vec<Field>) -> bool {
        match self.types.get_mut(id.0 as usize) {
            Some(Ty::Record { fields, .. }) => {
                *fields = new_fields;
                true
            }
            _ => false,
        }
    }
    /// Sets a declared union's or closure union's cases; false when `id` is neither.
    pub fn define_cases(&mut self, id: TypeId, new_cases: Vec<Case>) -> bool {
        match self.types.get_mut(id.0 as usize) {
            Some(Ty::Union { cases, .. }) | Some(Ty::Closures { cases, .. }) => {
                *cases = new_cases;
                true
            }
            _ => false,
        }
    }

    /// A type as the printer writes it: structural types in full, nominal ones by name (which is
    /// what stops a recursive type), a bad id as `t?<n>`. It walks with an explicit stack, so a
    /// deeply nested type cannot overflow the host stack, and a path longer than the table has
    /// entries (a structural cycle, which the verifier refuses) ends in `...`.
    pub fn show(&self, id: TypeId) -> String {
        enum Piece {
            Text(String),
            Ty(TypeId, usize),
        }
        let mut out = String::new();
        let mut stack = vec![Piece::Ty(id, 0)];
        while let Some(piece) = stack.pop() {
            let (id, depth) = match piece {
                Piece::Text(t) => {
                    out.push_str(&t);
                    continue;
                }
                Piece::Ty(id, depth) => (id, depth),
            };
            let Some(ty) = self.get(id) else {
                out.push_str(&format!("t?{}", id.0));
                continue;
            };
            if depth > self.types.len() {
                out.push_str("...");
                continue;
            }
            let text = |s: &str| Piece::Text(s.to_string());
            let below = |t: TypeId| Piece::Ty(t, depth + 1);
            // Pieces in reading order; pushed reversed.
            let seq: Vec<Piece> = match ty {
                Ty::Int(i) => vec![text(i.name())],
                Ty::Float(f) => vec![text(f.name())],
                Ty::Bool => vec![text("bool")],
                Ty::Char => vec![text("char")],
                Ty::Str => vec![text("string")],
                Ty::Bytes => vec![text("bytes")],
                Ty::Unit => vec![text("unit")],
                Ty::Vec(v) => vec![Piece::Text(match v.of {
                    FloatTy::F64 => format!("vec{}", v.n),
                    FloatTy::F32 => format!("vec{}f", v.n),
                })],
                Ty::List { elem, max: None } => vec![text("["), below(*elem), text("]")],
                Ty::List { elem, max: Some(m) } => {
                    vec![text("["), below(*elem), Piece::Text(format!(" max {m}]"))]
                }
                Ty::Map { key, val, max: None } => vec![text("["), below(*key), text(": "), below(*val), text("]")],
                Ty::Map { key, val, max: Some(m) } => {
                    let end = Piece::Text(format!(" max {m}]"));
                    vec![text("["), below(*key), text(": "), below(*val), end]
                }
                Ty::Set { elem } => vec![text("set<"), below(*elem), text(">")],
                Ty::Tuple(items) => {
                    let mut seq = vec![text("(")];
                    for (i, t) in items.iter().enumerate() {
                        if i > 0 {
                            seq.push(text(", "));
                        }
                        seq.push(below(*t));
                    }
                    seq.push(text(")"));
                    seq
                }
                Ty::Opt(t) => vec![below(*t), text("?")],
                Ty::Record { name, .. } | Ty::Enum { name, .. } | Ty::Union { name, .. } => {
                    vec![Piece::Text(name.clone())]
                }
                Ty::Closures { site, ord, .. } => vec![Piece::Text(closures_name(*site, *ord))],
            };
            stack.extend(seq.into_iter().rev());
        }
        out
    }
}
