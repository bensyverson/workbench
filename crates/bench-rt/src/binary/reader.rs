//! How the canonical encoder reads a value: through a [`ValueReader`], so the bytes are defined
//! once (in `binary.rs`: the type walk, the schema, the layout of each kind) whatever holds the
//! value. [`ValReader`] reads a [`Val`]; a reader over a compiled program's memory gives the same
//! bytes for the same state without building a `Val` first.

use crate::value::Val;
use bench_check::DeclRef;
use std::borrow::Cow;
use std::marker::PhantomData;

/// The shape of a sequence the encoder asks the length or an item of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// A list.
    List,
    /// A set: the members in insertion order.
    Set,
    /// A tuple: its parts in order.
    Tuple,
    /// A map: its entries in insertion order (read with `entry`).
    Map,
}

/// A `<Name>.Value` or a per-entry `<T>`: the run-time form a value has, and the value.
#[derive(Clone, Debug, PartialEq)]
pub enum Dynamic<'a> {
    Int(i64),
    Float(f64),
    Str(Cow<'a, str>),
    Bool(bool),
    Char(char),
}

/// What the canonical encoder needs to know of a value, step by step. The encoder holds the
/// type and walks it; at each step it asks the reader for the one thing the type's kind needs.
///
/// `Item` is a handle on one value: a reference, an address. Every method answers `None` when
/// the handle is not a value of the shape asked for (the encoder then says the value is not of
/// its type), and the methods that take an index are only called with an index below the length
/// the reader gave for that handle and shape.
///
/// A reader must give, per type kind:
///
/// | Kind | Asks |
/// |---|---|
/// | `()` | `unit` |
/// | optional | `optional`: `Some(None)` for none, `Some(Some(inner))` for the value |
/// | integers | `int`, the value as an `i64` (the encoder writes the type's width) |
/// | `f64`, `f32` | `float`; the encoder canonicalizes a NaN and rounds to `f32` |
/// | `bool`, `Char`, `String`, a name | `bool`, `char`, `string` |
/// | `Bytes` | `bytes`: all its bytes |
/// | list | `len(List)`, `item(List, i)` |
/// | set, tuple | `len`, `item` with `Set` or `Tuple` |
/// | map | `len(Map)`, `entry(i)`: the key and the value, in insertion order |
/// | `vecN`, `vecNf` | `vec(n)`, `vecf(n)`: the components (the rest 0) |
/// | record | `record(decl)`: the field count, then `field(i)` |
/// | enum | `enum_member(decl)`: the member's index |
/// | union | `case(decl)`: the case's index and field count, then `field(i)` |
/// | `<Name>.Value`, a per-entry `<T>` | `dynamic`: the form and the value |
/// | a ranged number | nothing: it is its base's |
pub trait ValueReader {
    type Item: Copy;

    /// The value in words, for the error when it is not of its type.
    fn describe(&self, v: Self::Item) -> String;
    fn unit(&self, v: Self::Item) -> Option<()>;
    fn optional(&self, v: Self::Item) -> Option<Option<Self::Item>>;
    fn int(&self, v: Self::Item) -> Option<i64>;
    fn float(&self, v: Self::Item) -> Option<f64>;
    fn bool(&self, v: Self::Item) -> Option<bool>;
    fn char(&self, v: Self::Item) -> Option<char>;
    fn string(&self, v: Self::Item) -> Option<Cow<'_, str>>;
    fn vec(&self, v: Self::Item, n: u8) -> Option<[f64; 4]>;
    /// A `Bytes`' bytes.
    fn bytes(&self, v: Self::Item) -> Option<Cow<'_, [u8]>>;
    fn vecf(&self, v: Self::Item, n: u8) -> Option<[f64; 4]>;
    fn len(&self, v: Self::Item, shape: Shape) -> Option<usize>;
    /// Item `i` of a `List`, `Set` or `Tuple`.
    fn item(&self, v: Self::Item, shape: Shape, i: usize) -> Self::Item;
    /// Key and value of map entry `i`.
    fn entry(&self, v: Self::Item, i: usize) -> (Self::Item, Self::Item);
    /// The field count of a record of `decl`.
    fn record(&self, v: Self::Item, decl: DeclRef) -> Option<usize>;
    /// Field `i` of a record or a union case.
    fn field(&self, v: Self::Item, i: usize) -> Self::Item;
    fn enum_member(&self, v: Self::Item, decl: DeclRef) -> Option<u32>;
    /// The case index and field count of a union value of `decl`.
    fn case(&self, v: Self::Item, decl: DeclRef) -> Option<(u32, usize)>;
    fn dynamic(&self, v: Self::Item) -> Option<Dynamic<'_>>;
}

/// The reader over a [`Val`]: what `encode` and `state_hash` use.
#[derive(Clone, Copy, Debug, Default)]
pub struct ValReader<'v>(PhantomData<&'v Val>);

impl ValReader<'_> {
    pub fn new() -> Self {
        ValReader(PhantomData)
    }
}

impl<'v> ValueReader for ValReader<'v> {
    type Item = &'v Val;

    fn describe(&self, v: &'v Val) -> String {
        v.show()
    }
    fn unit(&self, v: &'v Val) -> Option<()> {
        matches!(v, Val::Unit).then_some(())
    }
    fn optional(&self, v: &'v Val) -> Option<Option<&'v Val>> {
        Some(if matches!(v, Val::None) { None } else { Some(v) })
    }
    fn int(&self, v: &'v Val) -> Option<i64> {
        match v {
            Val::Int(i) => Some(*i),
            _ => None,
        }
    }
    fn float(&self, v: &'v Val) -> Option<f64> {
        match v {
            Val::F64(x) => Some(*x),
            _ => None,
        }
    }
    fn bool(&self, v: &'v Val) -> Option<bool> {
        match v {
            Val::Bool(b) => Some(*b),
            _ => None,
        }
    }
    fn char(&self, v: &'v Val) -> Option<char> {
        match v {
            Val::Char(c) => Some(*c),
            _ => None,
        }
    }
    fn string(&self, v: &'v Val) -> Option<Cow<'v, str>> {
        match v {
            Val::Str(s) => Some(Cow::Borrowed(s.as_str())),
            _ => None,
        }
    }
    fn bytes(&self, v: &'v Val) -> Option<Cow<'v, [u8]>> {
        match v {
            Val::Bytes(b) => Some(Cow::Borrowed(b.as_slice())),
            _ => None,
        }
    }
    fn vec(&self, v: &'v Val, n: u8) -> Option<[f64; 4]> {
        match v {
            Val::Vec(m, a) if *m == n => Some(**a),
            _ => None,
        }
    }
    fn vecf(&self, v: &'v Val, n: u8) -> Option<[f64; 4]> {
        match v {
            Val::VecF(m, a) if *m == n => Some(**a),
            _ => None,
        }
    }
    fn len(&self, v: &'v Val, shape: Shape) -> Option<usize> {
        match (shape, v) {
            (Shape::List, Val::List(xs)) | (Shape::Tuple, Val::Tuple(xs)) => Some(xs.len()),
            (Shape::Set, Val::Set(s)) => Some(s.len()),
            (Shape::Map, Val::Map(m)) => Some(m.len()),
            _ => None,
        }
    }
    fn item(&self, v: &'v Val, shape: Shape, i: usize) -> &'v Val {
        match (shape, v) {
            (Shape::List, Val::List(xs)) | (Shape::Tuple, Val::Tuple(xs)) => &xs[i],
            (Shape::Set, Val::Set(s)) => &s.get_index(i).expect("an index below the length").0.0,
            _ => unreachable!("`item` is asked of a shape `len` answered"),
        }
    }
    fn entry(&self, v: &'v Val, i: usize) -> (&'v Val, &'v Val) {
        let Val::Map(m) = v else {
            unreachable!("`entry` is asked of a map `len` answered")
        };
        let (k, x) = m.get_index(i).expect("an index below the length");
        (&k.0, x)
    }
    fn record(&self, v: &'v Val, decl: DeclRef) -> Option<usize> {
        // A param reference encodes as the record it copied, so the state hash ignores it.
        match v {
            Val::Record(r) | Val::Param(_, r) if r.decl == decl => Some(r.fields.len()),
            _ => None,
        }
    }
    fn field(&self, v: &'v Val, i: usize) -> &'v Val {
        match v {
            Val::Record(r) | Val::Param(_, r) | Val::Case(r) => &r.fields[i],
            _ => unreachable!("`field` is asked of a value `record` or `case` answered"),
        }
    }
    fn enum_member(&self, v: &'v Val, decl: DeclRef) -> Option<u32> {
        match v {
            Val::Enum(e, i) if *e == decl => Some(*i),
            _ => None,
        }
    }
    fn case(&self, v: &'v Val, decl: DeclRef) -> Option<(u32, usize)> {
        match v {
            Val::Case(r) if r.decl == decl => Some((r.index, r.fields.len())),
            _ => None,
        }
    }
    fn dynamic(&self, v: &'v Val) -> Option<Dynamic<'v>> {
        match v {
            Val::Int(i) => Some(Dynamic::Int(*i)),
            Val::F64(x) => Some(Dynamic::Float(*x)),
            Val::Str(s) => Some(Dynamic::Str(Cow::Borrowed(s.as_str()))),
            Val::Bool(b) => Some(Dynamic::Bool(*b)),
            Val::Char(c) => Some(Dynamic::Char(*c)),
            _ => None,
        }
    }
}
