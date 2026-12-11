//! The canonical binary form of a value, from its type: for replay logs, checkpoints, storage
//! and state hashes (`state_hash` is the sha256 of these bytes). One definition for every engine.
//!
//! **Layout.** `"BNV"`, the `VERSION` byte, then the *schema*: a LEB128 count of type entries and
//! the entries (entry 0 is the value's type; the others are the types it reaches, in the order
//! first met), so a log can be read without the program that wrote it. Then the *payload*, with
//! no tag per value:
//!
//! | Type | Payload |
//! |---|---|
//! | integers | little-endian at their width (`int` and `u32` 4 bytes, `u16` and `i16` 2, `u8` 1) |
//! | `f64`, `f32` | the bits, little-endian; **every NaN is the one quiet NaN**; `-0` keeps its sign |
//! | `bool` | one byte; `Char` four bytes (the scalar value) |
//! | `String`, `Bytes` | LEB128 byte length, the bytes |
//! | list, set | LEB128 length, the items in order |
//! | map | LEB128 length, then key and value of each entry **in insertion order** (iteration order is observable) |
//! | tuple, record, `vecN` | the parts in order (`vecN`: `N` `f64`s) |
//! | `vecNf` | `N` `f32`s, each as an `f32` is (every NaN the one quiet NaN) |
//! | enum | LEB128 member index; union: LEB128 case index, then the case's fields |
//! | optional | one byte (0 none, 1 present), then the value |
//! | a name (`<Name>`, `<Name><T>`) | its text, as a `String` |
//! | `<Name>.Value`, a per-entry `<T>` | one byte for the value's run-time form (0 integer, 1 float, 2 `String`, 3 `bool`, 4 `Char`), then the value: an integer as 8 bytes little-endian, a float as an `f64`, the rest as their own types |
//! | a ranged number (`f64 in <lo>...<hi>`) | its base's |
//!
//! Schema entries are a tag byte and: `0` unit; `1` int (width tag: 0 `int`, 1 `u8`, 2 `u16`,
//! 3 `i16`, 4 `u32`); `2` float (0 `f64`, 1 `f32`); `3` bool; `4` String; `5` Char; `6` Bytes;
//! `7` vec (size byte); `16` vecf (size byte); `8` list (element id, `max + 1` or 0); `9` map (key id, value id);
//! `20` map with a `max` (key id, value id, the max);
//! `10` set (element id); `11` tuple (count, ids); `12` optional (inner id); `13` record (name,
//! count, then name and id of each field); `14` enum (name, count, member names); `15` union
//! (name, count, then each case's name, field count, and fields); `17` a name (the kind's name, always written
//! `Col@a.bench` with its declaring file; version 1 wrote it bare unless another file shared the spelling);
//! `18` a value of a kind's types (the same name); `19` a range (the base's id, then `lo` and `hi`
//! as `f64` bits, little-endian). Names are a LEB128 length and
//! UTF-8; ids are LEB128 entry numbers. A function type has no encoding.
//!
//! Encoding reads the value through a [`ValueReader`] (the bytes are defined once, here, whatever holds the value) and walks it with an explicit stack, so a state a million levels deep hashes on
//! any stack. Decoding recurses, and refuses nesting past `MAX_DECODE_DEPTH` and a value of more cells than its limit.

use crate::trap::Budget;
use crate::value::{Key, Rec, Val};
use bench_check::{Checked, DeclInfo, DeclRef, FloatTy, IntTy, TyId, TyKind};
use std::collections::HashMap;
use std::rc::Rc;
use wb_base::OrderedMap;

mod reader;
pub use reader::{Dynamic, Shape, ValReader, ValueReader};

/// The format's version. A change to anything above is a change of this, except a new schema
/// tag for a new type kind: it leaves every existing byte as it was, and an older reader refuses it
/// as an unknown tag (`vecf`, tag 16, was added so).
pub const VERSION: u8 = 2;

/// How deeply `decode` nests before it refuses (the encoder has no limit).
pub const MAX_DECODE_DEPTH: usize = 256;

const MAGIC: &[u8; 3] = b"BNV";

mod tag {
    pub const UNIT: u8 = 0;
    pub const INT: u8 = 1;
    pub const FLOAT: u8 = 2;
    pub const BOOL: u8 = 3;
    pub const STRING: u8 = 4;
    pub const CHAR: u8 = 5;
    pub const BYTES: u8 = 6;
    pub const VEC: u8 = 7;
    pub const LIST: u8 = 8;
    pub const MAP: u8 = 9;
    pub const SET: u8 = 10;
    pub const TUPLE: u8 = 11;
    pub const OPTIONAL: u8 = 12;
    pub const RECORD: u8 = 13;
    pub const ENUM: u8 = 14;
    pub const UNION: u8 = 15;
    pub const VECF: u8 = 16;
    pub const NAME: u8 = 17;
    pub const NAME_VALUE: u8 = 18;
    pub const RANGE: u8 = 19;
    pub const MAP_MAX: u8 = 20;
}

/// The run-time form of a `<Name>.Value` or per-entry `<T>` (`tag::NAME_VALUE`'s payload byte).
mod form {
    pub const INT: u8 = 0;
    pub const FLOAT: u8 = 1;
    pub const STRING: u8 = 2;
    pub const BOOL: u8 = 3;
    pub const CHAR: u8 = 4;
}

const QUIET_NAN_F64: u64 = 0x7ff8_0000_0000_0000;
const QUIET_NAN_F32: u32 = 0x7fc0_0000;

fn leb(out: &mut Vec<u8>, mut n: u64) {
    loop {
        let b = (n & 0x7f) as u8;
        n >>= 7;
        if n == 0 {
            out.push(b);
            return;
        }
        out.push(b | 0x80);
    }
}

fn name(out: &mut Vec<u8>, s: &str) {
    leb(out, s.len() as u64);
    out.extend_from_slice(s.as_bytes());
}

fn int_width(t: IntTy) -> (u8, usize) {
    match t {
        IntTy::Int => (0, 4),
        IntTy::U8 => (1, 1),
        IntTy::U16 => (2, 2),
        IntTy::I16 => (3, 2),
        IntTy::U32 => (4, 4),
        IntTy::I64 => (5, 8),
        IntTy::U64 => (6, 8),
    }
}

fn decl_name(ck: &Checked, d: DeclRef) -> String {
    ck.file(d.file).parsed.file.decls[d.index as usize].head().name.clone()
}

/// The name a kind carries in the schema (tags 17 and 18): its spelling and the file that declares
/// it (`Col@a.bench`), always. Two same-spelled kinds are two kinds (`[pkg.kinds-nominal]`), and
/// qualifying only on a clash would make a kind's bytes (so its state hash and log header) depend
/// on which other files the program holds.
fn kind_name(ck: &Checked, d: DeclRef) -> String {
    format!("{}@{}", decl_name(ck, d), ck.file(d.file).path)
}

/// The types a type directly holds, in the order its schema entry names them.
fn children(ck: &Checked, ty: TyId) -> Result<Vec<TyId>, String> {
    Ok(match ck.types.kind(ty) {
        TyKind::List { elem, .. } | TyKind::Set(elem) | TyKind::Optional(elem) => vec![*elem],
        TyKind::Map(k, v, _) => vec![*k, *v],
        TyKind::Tuple(ts) => ts.clone(),
        TyKind::Range { base, .. } => vec![*base],
        TyKind::Record(d) => match ck.decl(*d) {
            Some(DeclInfo::Record { fields }) => fields.iter().map(|f| f.ty).collect(),
            _ => return Err(format!("`{}` is not a record", ck.types.show(ty))),
        },
        TyKind::Union(d) => match ck.decl(*d) {
            Some(DeclInfo::Union { cases }) => cases.iter().flat_map(|c| c.fields.iter().map(|f| f.ty)).collect(),
            _ => return Err(format!("`{}` is not a union", ck.types.show(ty))),
        },
        _ => Vec::new(),
    })
}

/// The schema of `ty`: its version-independent description, as the header carries it.
pub fn schema(ck: &Checked, ty: TyId) -> Result<Vec<u8>, String> {
    let mut ids: HashMap<TyId, u64> = HashMap::new();
    let mut order: Vec<TyId> = vec![ty];
    ids.insert(ty, 0);
    let mut i = 0;
    while i < order.len() {
        for c in children(ck, order[i])? {
            if let std::collections::hash_map::Entry::Vacant(slot) = ids.entry(c) {
                slot.insert(order.len() as u64);
                order.push(c);
            }
        }
        i += 1;
    }
    let mut out = Vec::new();
    leb(&mut out, order.len() as u64);
    for t in &order {
        let id = |c: &TyId| ids[c];
        match ck.types.kind(*t) {
            TyKind::Unit => out.push(tag::UNIT),
            TyKind::Int(it) => out.extend([tag::INT, int_width(*it).0]),
            TyKind::Float(f) => out.extend([tag::FLOAT, u8::from(*f == FloatTy::F32)]),
            TyKind::Bool => out.push(tag::BOOL),
            TyKind::String => out.push(tag::STRING),
            TyKind::Char => out.push(tag::CHAR),
            TyKind::Bytes => out.push(tag::BYTES),
            TyKind::Vec(n) => out.extend([tag::VEC, *n]),
            TyKind::VecF(n) => out.extend([tag::VECF, *n]),
            TyKind::List { elem, max } => {
                out.push(tag::LIST);
                leb(&mut out, id(elem));
                leb(&mut out, max.map_or(0, |m| m + 1));
            }
            TyKind::Map(k, v, max) => {
                out.push(if max.is_some() { tag::MAP_MAX } else { tag::MAP });
                leb(&mut out, id(k));
                leb(&mut out, id(v));
                if let Some(m) = max {
                    leb(&mut out, *m);
                }
            }
            TyKind::Set(e) => {
                out.push(tag::SET);
                leb(&mut out, id(e));
            }
            TyKind::Tuple(ts) => {
                out.push(tag::TUPLE);
                leb(&mut out, ts.len() as u64);
                ts.iter().for_each(|c| leb(&mut out, id(c)));
            }
            TyKind::Optional(inner) => {
                out.push(tag::OPTIONAL);
                leb(&mut out, id(inner));
            }
            TyKind::Record(d) => {
                let Some(DeclInfo::Record { fields }) = ck.decl(*d) else {
                    return Err("a record with no declaration".into());
                };
                out.push(tag::RECORD);
                name(&mut out, &decl_name(ck, *d));
                leb(&mut out, fields.len() as u64);
                for f in fields {
                    name(&mut out, &f.name);
                    leb(&mut out, id(&f.ty));
                }
            }
            TyKind::Enum(d) => {
                let Some(DeclInfo::Enum { members }) = ck.decl(*d) else {
                    return Err("an enum with no declaration".into());
                };
                out.push(tag::ENUM);
                name(&mut out, &decl_name(ck, *d));
                leb(&mut out, members.len() as u64);
                members.iter().for_each(|m| name(&mut out, m));
            }
            TyKind::Union(d) => {
                let Some(DeclInfo::Union { cases }) = ck.decl(*d) else {
                    return Err("a union with no declaration".into());
                };
                out.push(tag::UNION);
                name(&mut out, &decl_name(ck, *d));
                leb(&mut out, cases.len() as u64);
                for c in cases {
                    name(&mut out, &c.name);
                    leb(&mut out, c.fields.len() as u64);
                    for f in &c.fields {
                        name(&mut out, &f.name);
                        leb(&mut out, id(&f.ty));
                    }
                }
            }
            TyKind::NameKind(d) | TyKind::TypedName(d, _) => {
                out.push(tag::NAME);
                name(&mut out, &kind_name(ck, *d));
            }
            TyKind::NameValue(d) | TyKind::Entry(d) => {
                out.push(tag::NAME_VALUE);
                name(&mut out, &kind_name(ck, *d));
            }
            TyKind::Range { base, lo, hi } => {
                out.push(tag::RANGE);
                leb(&mut out, id(base));
                out.extend_from_slice(&lo.to_le_bytes());
                out.extend_from_slice(&hi.to_le_bytes());
            }
            _ => return Err(format!("`{}` has no binary encoding", ck.types.show(*t))),
        }
    }
    Ok(out)
}

fn header(ck: &Checked, ty: TyId) -> Result<Vec<u8>, String> {
    let mut out = MAGIC.to_vec();
    out.push(VERSION);
    out.extend(schema(ck, ty)?);
    Ok(out)
}

/// The bytes of `v`, a value of type `ty`: header and payload. `Err` for a type with no
/// encoding or a value that is not of its type.
pub fn encode(ck: &Checked, ty: TyId, v: &Val) -> Result<Vec<u8>, String> {
    encode_with(ck, ty, &ValReader::new(), v)
}

/// `encode` for a value held in any way a [`ValueReader`] can read: the same bytes for the same
/// value, because the type walk, the schema and the layout of each kind are only here.
pub fn encode_with<R: ValueReader>(ck: &Checked, ty: TyId, r: &R, v: R::Item) -> Result<Vec<u8>, String> {
    let mut out = header(ck, ty)?;
    let mut work: Vec<(TyId, R::Item)> = vec![(ty, v)];
    let wrong = |ty: TyId, v: R::Item| format!("the value {} is not a {}", r.describe(v), ck.types.show(ty));
    while let Some((ty, v)) = work.pop() {
        match ck.types.kind(ty) {
            TyKind::Optional(inner) => match r.optional(v).ok_or_else(|| wrong(ty, v))? {
                None => out.push(0),
                Some(x) => {
                    out.push(1);
                    work.push((*inner, x));
                }
            },
            TyKind::Unit => r.unit(v).ok_or_else(|| wrong(ty, v))?,
            TyKind::Int(t) => {
                let i = r.int(v).ok_or_else(|| wrong(ty, v))?;
                let (_, w) = int_width(*t);
                out.extend_from_slice(&i.to_le_bytes()[..w]);
            }
            TyKind::Float(f) => {
                let x = r.float(v).ok_or_else(|| wrong(ty, v))?;
                if *f == FloatTy::F32 {
                    out.extend_from_slice(&canonical_f32(x).to_le_bytes());
                } else {
                    out.extend_from_slice(&canonical_f64(x).to_le_bytes());
                }
            }
            TyKind::Bool => out.push(u8::from(r.bool(v).ok_or_else(|| wrong(ty, v))?)),
            TyKind::Char => {
                let c = r.char(v).ok_or_else(|| wrong(ty, v))?;
                out.extend_from_slice(&(c as u32).to_le_bytes());
            }
            TyKind::String | TyKind::NameKind(_) | TyKind::TypedName(..) => {
                name(&mut out, &r.string(v).ok_or_else(|| wrong(ty, v))?);
            }
            TyKind::Bytes => {
                let b = r.bytes(v).ok_or_else(|| wrong(ty, v))?;
                leb(&mut out, b.len() as u64);
                out.extend_from_slice(&b);
            }
            TyKind::Vec(n) => {
                let a = r.vec(v, *n).ok_or_else(|| wrong(ty, v))?;
                for x in &a[..*n as usize] {
                    out.extend_from_slice(&canonical_f64(*x).to_le_bytes());
                }
            }
            TyKind::VecF(n) => {
                let a = r.vecf(v, *n).ok_or_else(|| wrong(ty, v))?;
                for x in &a[..*n as usize] {
                    out.extend_from_slice(&canonical_f32(*x).to_le_bytes());
                }
            }
            TyKind::List { elem, max } => {
                let n = r.len(v, Shape::List).ok_or_else(|| wrong(ty, v))?;
                // A list past its `max` is not a value of its type.
                if let Some(m) = max
                    && n as u64 > *m
                {
                    return Err(format!("a list of {n} items is past its max {m}"));
                }
                leb(&mut out, n as u64);
                work.extend((0..n).rev().map(|i| (*elem, r.item(v, Shape::List, i))));
            }
            TyKind::Set(elem) => {
                let n = r.len(v, Shape::Set).ok_or_else(|| wrong(ty, v))?;
                leb(&mut out, n as u64);
                work.extend((0..n).rev().map(|i| (*elem, r.item(v, Shape::Set, i))));
            }
            TyKind::Map(k, vt, max) => {
                let n = r.len(v, Shape::Map).ok_or_else(|| wrong(ty, v))?;
                if let Some(m) = max
                    && n as u64 > *m
                {
                    return Err(format!("a map of {n} entries is past its max {m}"));
                }
                leb(&mut out, n as u64);
                for i in (0..n).rev() {
                    let (key, val) = r.entry(v, i);
                    work.push((*vt, val));
                    work.push((*k, key));
                }
            }
            TyKind::Tuple(ts) => {
                if r.len(v, Shape::Tuple) != Some(ts.len()) {
                    return Err(wrong(ty, v));
                }
                work.extend(
                    ts.iter()
                        .enumerate()
                        .rev()
                        .map(|(i, t)| (*t, r.item(v, Shape::Tuple, i))),
                );
            }
            TyKind::Record(d) => {
                let Some(DeclInfo::Record { fields }) = ck.decl(*d) else {
                    return Err(wrong(ty, v));
                };
                if r.record(v, *d) != Some(fields.len()) {
                    return Err(wrong(ty, v));
                }
                work.extend(fields.iter().enumerate().rev().map(|(i, f)| (f.ty, r.field(v, i))));
            }
            TyKind::Enum(d) => leb(&mut out, u64::from(r.enum_member(v, *d).ok_or_else(|| wrong(ty, v))?)),
            TyKind::NameValue(_) | TyKind::Entry(_) => match r.dynamic(v).ok_or_else(|| wrong(ty, v))? {
                Dynamic::Int(i) => {
                    out.push(form::INT);
                    out.extend_from_slice(&i.to_le_bytes());
                }
                Dynamic::Float(x) => {
                    out.push(form::FLOAT);
                    out.extend_from_slice(&canonical_f64(x).to_le_bytes());
                }
                Dynamic::Str(s) => {
                    out.push(form::STRING);
                    name(&mut out, &s);
                }
                Dynamic::Bool(b) => out.extend([form::BOOL, u8::from(b)]),
                Dynamic::Char(c) => {
                    out.push(form::CHAR);
                    out.extend_from_slice(&(c as u32).to_le_bytes());
                }
            },
            TyKind::Range { base, .. } => work.push((*base, v)),
            TyKind::Union(d) => {
                let Some(DeclInfo::Union { cases }) = ck.decl(*d) else {
                    return Err(wrong(ty, v));
                };
                let Some((index, n)) = r.case(v, *d) else {
                    return Err(wrong(ty, v));
                };
                let Some(c) = cases.get(index as usize).filter(|c| c.fields.len() == n) else {
                    return Err(wrong(ty, v));
                };
                leb(&mut out, u64::from(index));
                work.extend(c.fields.iter().enumerate().rev().map(|(i, f)| (f.ty, r.field(v, i))));
            }
            _ => return Err(wrong(ty, v)),
        }
    }
    Ok(out)
}

fn canonical_f32(x: f64) -> u32 {
    if x.is_nan() {
        QUIET_NAN_F32
    } else {
        (x as f32).to_bits()
    }
}

fn canonical_f64(x: f64) -> u64 {
    if x.is_nan() { QUIET_NAN_F64 } else { x.to_bits() }
}

/// The state hash: the sha256 of the canonical binary form, equal for equal states however
/// they were built.
pub fn state_hash(ck: &Checked, ty: TyId, v: &Val) -> Result<[u8; 32], String> {
    state_hash_with(ck, ty, &ValReader::new(), v)
}

/// `state_hash` of a value any [`ValueReader`] can read.
pub fn state_hash_with<R: ValueReader>(ck: &Checked, ty: TyId, r: &R, v: R::Item) -> Result<[u8; 32], String> {
    Ok(wb_base::sha256(&encode_with(ck, ty, r, v)?))
}

/// The value of type `ty` in `bytes`, or what is wrong and where. The header must be the one
/// `ty` writes (a log from another type or version is refused), the payload must be what the
/// canonical form would write (a NaN with other bits, a ranged number outside its range and the text of a name that is not a name are refused), and nothing may follow it.
///
/// The value may hold at most `Budget::default().cells` cells, counted as a run's charges count
/// them (`decode_within` takes another limit).
pub fn decode(ck: &Checked, ty: TyId, bytes: &[u8]) -> Result<Val, String> {
    decode_within(ck, ty, bytes, Budget::default().cells)
}

/// `decode` with a limit of `cells` on what the value holds: one cell per item of a list or
/// `Bytes`, entry of a map, member of a set and code point of a string (`[decide.budgets]`;
/// records, tuples and numbers are none). Past it, the error says so: a value no run could
/// build is not read, and a forged length of zero-width items cannot loop or allocate.
pub fn decode_within(ck: &Checked, ty: TyId, bytes: &[u8], cells: u64) -> Result<Val, String> {
    if bytes.len() < 4 || &bytes[..3] != MAGIC {
        return Err("not a Bench value: the bytes do not start with \"BNV\"".into());
    }
    if bytes[3] != VERSION {
        return Err(format!(
            "version {} is not readable (this reads version {VERSION})",
            bytes[3]
        ));
    }
    let want = header(ck, ty)?;
    if !bytes.starts_with(&want) {
        return Err(format!(
            "the schema differs: these bytes were written for another type than {}",
            ck.types.show(ty)
        ));
    }
    let mut r = Reader {
        ck,
        bytes,
        pos: want.len(),
        cells_left: cells,
        cell_limit: cells,
    };
    let v = r.value(ty, 0)?;
    if r.pos != bytes.len() {
        return Err(r.err("bytes follow the value"));
    }
    Ok(v)
}

struct Reader<'a> {
    ck: &'a Checked,
    bytes: &'a [u8],
    pos: usize,
    cells_left: u64,
    cell_limit: u64,
}

impl Reader<'_> {
    fn err(&self, msg: &str) -> String {
        format!("at byte {}: {msg}", self.pos)
    }

    /// Counts `n` cells, refusing past the limit.
    fn charge(&mut self, n: u64) -> Result<(), String> {
        if n > self.cells_left {
            return Err(self.err(&format!("more than {} cells (the decoding limit)", self.cell_limit)));
        }
        self.cells_left -= n;
        Ok(())
    }

    fn take(&mut self, n: usize) -> Result<&[u8], String> {
        let end = self.pos.checked_add(n).filter(|e| *e <= self.bytes.len());
        let Some(end) = end else {
            return Err(self.err("the bytes end inside a value"));
        };
        let s = &self.bytes[self.pos..end];
        self.pos = end;
        Ok(s)
    }

    fn leb(&mut self) -> Result<u64, String> {
        let mut n = 0u64;
        for shift in (0..70).step_by(7) {
            let b = self.take(1)?[0];
            if shift == 63 && b > 1 {
                return Err(self.err("a length that does not fit 64 bits"));
            }
            n |= u64::from(b & 0x7f) << shift;
            if b & 0x80 == 0 {
                // The encoder never writes a trailing zero group: that is not its length.
                if b == 0 && shift > 0 {
                    return Err(self.err("a length written with more bytes than it needs"));
                }
                return Ok(n);
            }
        }
        Err(self.err("a length that does not fit 64 bits"))
    }

    /// A count of items that must each take at least `min` bytes: refused if the bytes left
    /// cannot hold it, so a forged length allocates nothing.
    fn count(&mut self, min: usize) -> Result<usize, String> {
        let n = self.leb()?;
        let left = (self.bytes.len() - self.pos) as u64;
        if n.saturating_mul(min as u64) > left {
            return Err(self.err("a length past the end of the bytes"));
        }
        Ok(n as usize)
    }

    fn f32(&mut self) -> Result<f32, String> {
        let b = u32::from_le_bytes(self.take(4)?.try_into().expect("4 bytes"));
        let x = f32::from_bits(b);
        if x.is_nan() && b != QUIET_NAN_F32 {
            return Err(self.err("a NaN that is not the canonical quiet NaN"));
        }
        Ok(x)
    }

    fn f64(&mut self) -> Result<f64, String> {
        let b = u64::from_le_bytes(self.take(8)?.try_into().expect("8 bytes"));
        let x = f64::from_bits(b);
        if x.is_nan() && b != QUIET_NAN_F64 {
            return Err(self.err("a NaN that is not the canonical quiet NaN"));
        }
        Ok(x)
    }

    fn value(&mut self, ty: TyId, depth: usize) -> Result<Val, String> {
        if depth > MAX_DECODE_DEPTH {
            return Err(self.err("nested deeper than the reader holds"));
        }
        let ck = self.ck;
        let d = depth + 1;
        Ok(match ck.types.kind(ty).clone() {
            TyKind::Optional(inner) => match self.take(1)?[0] {
                0 => Val::None,
                1 => self.value(inner, d)?,
                _ => return Err(self.err("an optional's flag is not 0 or 1")),
            },
            TyKind::Unit => Val::Unit,
            TyKind::Int(t) => {
                let (_, w) = int_width(t);
                let mut b = [0u8; 8];
                b[..w].copy_from_slice(self.take(w)?);
                let raw = u64::from_le_bytes(b);
                Val::Int(match t {
                    IntTy::Int => raw as u32 as i32 as i64,
                    IntTy::I16 => raw as u16 as i16 as i64,
                    _ => raw as i64,
                })
            }
            TyKind::Float(FloatTy::F32) => Val::F64(f64::from(self.f32()?)),
            TyKind::Float(FloatTy::F64) => Val::F64(self.f64()?),
            TyKind::Bool => match self.take(1)?[0] {
                0 => Val::Bool(false),
                1 => Val::Bool(true),
                _ => return Err(self.err("a bool is not 0 or 1")),
            },
            TyKind::Char => {
                let n = u32::from_le_bytes(self.take(4)?.try_into().expect("4 bytes"));
                match char::from_u32(n) {
                    Some(c) => Val::Char(c),
                    None => return Err(self.err("a Char that is not a Unicode scalar value")),
                }
            }
            TyKind::String => {
                let n = self.count(1)?;
                let Ok(s) = std::str::from_utf8(self.take(n)?).map(str::to_owned) else {
                    return Err(self.err("a String that is not UTF-8"));
                };
                self.charge(s.chars().count() as u64)?;
                Val::str(&s)
            }
            TyKind::Bytes => {
                let n = self.count(1)?;
                self.charge(crate::value::bytes_cells(n) as u64)?;
                Val::bytes(self.take(n)?.to_vec())
            }
            TyKind::Vec(n) => {
                let mut a = [0.0; 4];
                for slot in a.iter_mut().take(n as usize) {
                    *slot = self.f64()?;
                }
                Val::Vec(n, Rc::new(a))
            }
            TyKind::VecF(n) => {
                let mut a = [0.0; 4];
                for slot in a.iter_mut().take(n as usize) {
                    *slot = f64::from(self.f32()?);
                }
                Val::VecF(n, Rc::new(a))
            }
            TyKind::List { elem, max } => {
                let n = self.count(0)?;
                self.charge(n as u64)?;
                if let Some(m) = max
                    && n as u64 > m
                {
                    return Err(self.err(&format!("a list of {n} items is past its max {m}")));
                }
                let mut xs = Vec::with_capacity(n.min(self.bytes.len()));
                for _ in 0..n {
                    xs.push(self.value(elem, d)?);
                }
                Val::list(xs)
            }
            TyKind::Set(elem) => {
                let n = self.count(0)?;
                self.charge(n as u64)?;
                let mut s: OrderedMap<Key, ()> = OrderedMap::new();
                for _ in 0..n {
                    if s.insert(Key(self.value(elem, d)?), ()).is_some() {
                        return Err(self.err("a duplicate set member"));
                    }
                }
                Val::Set(Rc::new(s))
            }
            TyKind::Map(k, vt, max) => {
                let n = self.count(0)?;
                self.charge(n as u64)?;
                if let Some(m) = max
                    && n as u64 > m
                {
                    return Err(self.err(&format!("a map of {n} entries is past its max {m}")));
                }
                let mut m: OrderedMap<Key, Val> = OrderedMap::new();
                for _ in 0..n {
                    let key = self.value(k, d)?;
                    let val = self.value(vt, d)?;
                    if m.insert(Key(key), val).is_some() {
                        return Err(self.err("a duplicate map key"));
                    }
                }
                Val::Map(Rc::new(m))
            }
            TyKind::Tuple(ts) => {
                let mut xs = Vec::new();
                for t in ts {
                    xs.push(self.value(t, d)?);
                }
                Val::Tuple(Rc::new(xs))
            }
            TyKind::Record(decl) => {
                let Some(DeclInfo::Record { fields }) = ck.decl(decl) else {
                    return Err(self.err("a record with no declaration"));
                };
                let mut xs = Vec::new();
                for f in fields {
                    xs.push(self.value(f.ty, d)?);
                }
                // The bytes of a derived field may be forged or stale: its path is the truth.
                let mut rec = Rec {
                    decl,
                    index: 0,
                    fields: xs,
                };
                rec.refresh(ck);
                Val::Record(Rc::new(rec))
            }
            TyKind::Enum(decl) => {
                let Some(DeclInfo::Enum { members }) = ck.decl(decl) else {
                    return Err(self.err("an enum with no declaration"));
                };
                let i = self.leb()?;
                if i >= members.len() as u64 {
                    return Err(self.err(&format!("member {i} of an enum with {} members", members.len())));
                }
                Val::Enum(decl, i as u32)
            }
            TyKind::Union(decl) => {
                let Some(DeclInfo::Union { cases }) = ck.decl(decl) else {
                    return Err(self.err("a union with no declaration"));
                };
                let i = self.leb()?;
                let Some(c) = cases.get(i as usize).filter(|_| i <= u64::from(u32::MAX)) else {
                    return Err(self.err(&format!("case {i} of a union with {} cases", cases.len())));
                };
                let mut xs = Vec::new();
                for f in &c.fields {
                    xs.push(self.value(f.ty, d)?);
                }
                Val::Case(Rc::new(Rec {
                    decl,
                    index: i as u32,
                    fields: xs,
                }))
            }
            TyKind::NameKind(_) | TyKind::TypedName(..) => {
                let at = self.pos;
                let v = self.value(bench_check::ty::STRING, d)?;
                if let Some(why) = bench_check::name_problem(v.as_str()) {
                    self.pos = at;
                    return Err(self.err(&format!("\"{}\" is not a name: it {why}", v.as_str())));
                }
                v
            }
            TyKind::NameValue(_) | TyKind::Entry(_) => match self.take(1)?[0] {
                form::INT => Val::Int(i64::from_le_bytes(self.take(8)?.try_into().expect("8 bytes"))),
                form::FLOAT => Val::F64(self.f64()?),
                form::STRING => self.value(bench_check::ty::STRING, d)?,
                form::BOOL => self.value(bench_check::ty::BOOL, d)?,
                form::CHAR => self.value(bench_check::ty::CHAR, d)?,
                _ => return Err(self.err("a name's value of no known form")),
            },
            TyKind::Range { base, lo, hi } => {
                let at = self.pos;
                let v = self.value(base, d)?;
                // The test the JSON reader makes: a NaN is outside every range.
                let x = match &v {
                    Val::Int(i) => *i as f64,
                    Val::F64(f) => *f,
                    _ => return Ok(v),
                };
                if !(x >= f64::from_bits(lo) && x <= f64::from_bits(hi)) {
                    self.pos = at;
                    return Err(self.err(&format!(
                        "{} is outside {}",
                        wb_base::json::number_text(x),
                        ck.types.show(ty)
                    )));
                }
                v
            }
            _ => return Err(self.err("a type with no binary encoding")),
        })
    }
}
