//! Run-time values. Every value is copied on assignment (`[values.copy]`); the copy is a shared
//! `Rc` until one side changes (`Rc::make_mut`), so a copy costs nothing until then. An optional
//! never nests (`[decide.no-nested-optional]`), so `none` is `Val::None` and a present optional
//! is its plain value. `Bytes` is a list of `u8` values, as the spec says it behaves.
//!
//! No operation here recurses on a value's depth (`[guarantee.runs]`): dropping, equality,
//! hashing and `show` all use an explicit stack, because a program can build a chain of
//! records millions deep inside its budget.

use bench_check::{DeclRef, FileId, LocalId};
use bench_syntax::ast::ExprId;
use std::cmp::Ordering;
use std::hash::{Hash, Hasher};
use std::rc::Rc;
use wb_base::OrderedMap;

#[derive(Clone, Debug)]
pub enum Val {
    /// What a function that returns nothing gives, and the content of a `let` not yet assigned.
    Unit,
    None,
    Bool(bool),
    /// Every integer type; the checker's types say which one.
    Int(i64),
    /// Both float types; an `f32` is kept rounded to `f32`.
    F64(f64),
    Char(char),
    Str(Rc<String>),
    /// A list, and `Bytes`.
    List(Rc<Vec<Val>>),
    Tuple(Rc<Vec<Val>>),
    Map(Rc<OrderedMap<Key, Val>>),
    Set(Rc<OrderedMap<Key, ()>>),
    /// `vec2`, `vec3`, `vec4`: the size and the components (the rest are 0).
    Vec(u8, Rc<[f64; 4]>),
    Record(Rc<Rec>),
    /// A union case.
    Case(Rc<Rec>),
    Enum(DeclRef, u32),
    Func(Rc<FuncVal>),
}

/// A record's or union case's fields in declaration order.
#[derive(Clone, Debug)]
pub struct Rec {
    pub decl: DeclRef,
    /// The case's index; 0 for a record.
    pub index: u32,
    pub fields: Vec<Val>,
}

#[derive(Debug)]
pub enum FuncVal {
    Fn(DeclRef),
    Core(DeclRef),
    Lambda {
        file: FileId,
        expr: ExprId,
        /// The captured locals, copied when the lambda was made.
        captures: Vec<(LocalId, Val)>,
        nlocals: usize,
    },
}

/// A map key or set member: equal as SameValueZero (`[decide.equality-keys]`).
#[derive(Clone, Debug)]
pub struct Key(pub Val);

impl PartialEq for Key {
    fn eq(&self, other: &Key) -> bool {
        same_value_zero(&self.0, &other.0)
    }
}
impl Eq for Key {}

impl Hash for Key {
    fn hash<H: Hasher>(&self, h: &mut H) {
        hash_val(&self.0, h)
    }
}

// ---- dropping ----

impl Val {
    /// A value that can hold other values.
    fn holds_values(&self) -> bool {
        matches!(
            self,
            Val::List(_) | Val::Tuple(_) | Val::Map(_) | Val::Set(_) | Val::Record(_) | Val::Case(_) | Val::Func(_)
        )
    }

    /// Moves what this value solely owns, and what can own more, into `work`, leaving it empty.
    /// A shared value is left alone: dropping our handle frees nothing.
    fn take_children(&mut self, work: &mut Vec<Val>) {
        let keep = |v: Val, work: &mut Vec<Val>| {
            if v.holds_values() {
                work.push(v);
            }
        };
        match self {
            Val::List(xs) | Val::Tuple(xs) => {
                if let Some(xs) = Rc::get_mut(xs) {
                    xs.drain(..).for_each(|v| keep(v, work));
                }
            }
            Val::Map(m) => {
                if let Some(m) = Rc::get_mut(m) {
                    for (k, v) in m.take_entries() {
                        keep(k.0, work);
                        keep(v, work);
                    }
                }
            }
            Val::Set(s) => {
                if let Some(s) = Rc::get_mut(s) {
                    for (k, ()) in s.take_entries() {
                        keep(k.0, work);
                    }
                }
            }
            Val::Record(r) | Val::Case(r) => {
                if let Some(r) = Rc::get_mut(r) {
                    r.fields.drain(..).for_each(|v| keep(v, work));
                }
            }
            Val::Func(f) => {
                if let Some(FuncVal::Lambda { captures, .. }) = Rc::get_mut(f) {
                    captures.drain(..).for_each(|(_, v)| keep(v, work));
                }
            }
            _ => {}
        }
    }
}

/// Drops a chain a million values deep without a million nested drops: the children of what is
/// being dropped move onto a work list first, so each value is dropped with nothing inside it.
impl Drop for Val {
    fn drop(&mut self) {
        if !self.holds_values() {
            return;
        }
        let mut work = Vec::new();
        self.take_children(&mut work);
        while let Some(mut v) = work.pop() {
            v.take_children(&mut work);
        }
    }
}

// ---- hashing ----

/// One hasher's share of `hash_val`'s work.
struct HashLevel<'a> {
    hasher: std::collections::hash_map::DefaultHasher,
    /// What is still to feed the hasher, last first.
    work: Vec<&'a Val>,
    kind: LevelKind<'a>,
}

enum LevelKind<'a> {
    /// The bottom level: its hash is the answer.
    Root,
    /// One entry of a map or set: its hash is added into the sum below it.
    Entry,
    /// A map or set: the entries still to start (key, value), and the sum of those done.
    /// Order-free, so each entry has a hasher of its own and the hashes are added.
    Sum(Vec<(&'a Val, Option<&'a Val>)>, u64),
}

fn level<'a>(kind: LevelKind<'a>, work: Vec<&'a Val>) -> HashLevel<'a> {
    HashLevel {
        hasher: std::collections::hash_map::DefaultHasher::new(),
        work,
        kind,
    }
}

/// Feeds a value that holds no other value; false for one that does.
fn hash_scalar<H: Hasher>(v: &Val, hh: &mut H) -> bool {
    match v {
        Val::Unit | Val::None => 0u8.hash(hh),
        Val::Bool(b) => b.hash(hh),
        // An integer and an equal float must hash alike: numbers compare across types.
        Val::Int(i) => hash_f64(*i as f64, hh),
        Val::F64(f) => hash_f64(*f, hh),
        Val::Char(c) => c.hash(hh),
        Val::Str(s) => s.hash(hh),
        Val::Vec(n, a) => a[..*n as usize].iter().for_each(|x| hash_f64(*x, hh)),
        Val::Enum(_, i) => i.hash(hh),
        Val::Func(_) => 1u8.hash(hh),
        Val::List(_) | Val::Tuple(_) | Val::Map(_) | Val::Set(_) | Val::Record(_) | Val::Case(_) => return false,
    }
    true
}

/// Hashes with an explicit stack of levels, never recursing on the value's depth.
fn hash_val<H: Hasher>(v: &Val, h: &mut H) {
    // A value that holds nothing needs no levels (and no allocation): the same hash the loop gives.
    let mut hh = std::collections::hash_map::DefaultHasher::new();
    if hash_scalar(v, &mut hh) {
        return hh.finish().hash(h);
    }
    let mut levels = vec![level(LevelKind::Root, vec![v])];
    let result = loop {
        let top = levels.len() - 1;
        // A map or set starts its next entry.
        if let LevelKind::Sum(pending, _) = &mut levels[top].kind
            && let Some((k, v)) = pending.pop()
        {
            let work = v.into_iter().chain([k]).collect();
            levels.push(level(LevelKind::Entry, work));
            continue;
        }
        let Some(x) = levels[top].work.pop() else {
            let done = levels.pop().expect("a level");
            let hash = done.hasher.finish();
            match (done.kind, levels.last_mut()) {
                (LevelKind::Entry, Some(parent)) => {
                    if let LevelKind::Sum(_, sum) = &mut parent.kind {
                        *sum = sum.wrapping_add(hash);
                    }
                }
                (LevelKind::Sum(_, sum), Some(parent)) => sum.hash(&mut parent.hasher),
                _ => break hash,
            }
            continue;
        };
        let lv = &mut levels[top];
        let hh = &mut lv.hasher;
        if hash_scalar(x, hh) {
            continue;
        }
        match x {
            Val::List(xs) | Val::Tuple(xs) => {
                xs.len().hash(hh);
                lv.work.extend(xs.iter().rev());
            }
            Val::Map(m) => {
                let pending = m.iter().map(|(k, v)| (&k.0, Some(v))).collect();
                levels.push(level(LevelKind::Sum(pending, 0), Vec::new()));
            }
            Val::Set(s) => {
                let pending = s.keys().map(|k| (&k.0, None)).collect();
                levels.push(level(LevelKind::Sum(pending, 0), Vec::new()));
            }
            Val::Record(r) | Val::Case(r) => {
                r.index.hash(hh);
                lv.work.extend(r.fields.iter().rev());
            }
            _ => {}
        }
    };
    result.hash(h)
}

fn hash_f64<H: Hasher>(f: f64, h: &mut H) {
    let bits = if f.is_nan() {
        0x7ff8_0000_0000_0000u64
    } else if f == 0.0 {
        0
    } else {
        f.to_bits()
    };
    bits.hash(h)
}

// ---- equality ----

/// `==` on values: IEEE for floats, contents for everything else (`[rec.equality]`).
pub fn val_eq(a: &Val, b: &Val) -> bool {
    eq(a, b, false)
}

/// Equality for keys, `contains`, `indexOf`: `nan` equals `nan`, `-0` equals `0`, inside any
/// structure as well.
pub fn same_value_zero(a: &Val, b: &Val) -> bool {
    eq(a, b, true)
}

fn num_eq(a: f64, b: f64, szero: bool) -> bool {
    a == b || (szero && a.is_nan() && b.is_nan())
}

/// Compares with a stack of pairs still to compare, so a deep chain costs no native stack.
fn eq(a: &Val, b: &Val, z: bool) -> bool {
    let mut pairs: Vec<(&Val, &Val)> = Vec::new();
    let mut cur = (a, b);
    loop {
        if !eq_one(cur.0, cur.1, z, &mut pairs) {
            return false;
        }
        match pairs.pop() {
            Some(next) => cur = next,
            None => return true,
        }
    }
}

/// Compares two values' own parts; what they contain goes onto `pairs`.
fn eq_one<'a>(a: &'a Val, b: &'a Val, z: bool, pairs: &mut Vec<(&'a Val, &'a Val)>) -> bool {
    match (a, b) {
        (Val::Unit, Val::Unit) | (Val::None, Val::None) => true,
        (Val::Bool(x), Val::Bool(y)) => x == y,
        (Val::Int(x), Val::Int(y)) => x == y,
        (Val::F64(x), Val::F64(y)) => num_eq(*x, *y, z),
        (Val::Int(x), Val::F64(y)) | (Val::F64(y), Val::Int(x)) => *x as f64 == *y,
        (Val::Char(x), Val::Char(y)) => x == y,
        (Val::Str(x), Val::Str(y)) => x == y,
        (Val::List(x), Val::List(y)) | (Val::Tuple(x), Val::Tuple(y)) => {
            pairs.extend(x.iter().zip(y.iter()));
            x.len() == y.len()
        }
        (Val::Map(x), Val::Map(y)) => {
            if x.len() != y.len() {
                return false;
            }
            for (k, v) in x.iter() {
                match y.get(k) {
                    Some(w) => pairs.push((v, w)),
                    None => return false,
                }
            }
            true
        }
        (Val::Set(x), Val::Set(y)) => x.len() == y.len() && x.iter().all(|(k, _)| y.contains_key(k)),
        (Val::Vec(n, x), Val::Vec(m, y)) => {
            n == m && x[..*n as usize].iter().zip(y.iter()).all(|(p, q)| num_eq(*p, *q, z))
        }
        (Val::Record(x), Val::Record(y)) | (Val::Case(x), Val::Case(y)) => {
            pairs.extend(x.fields.iter().zip(y.fields.iter()));
            x.decl == y.decl && x.index == y.index
        }
        (Val::Enum(d, i), Val::Enum(e, j)) => d == e && i == j,
        _ => false,
    }
}

/// The order of two numbers, strings or characters; `None` when a `nan` is involved.
pub fn val_cmp(a: &Val, b: &Val) -> Option<Ordering> {
    match (a, b) {
        (Val::Int(x), Val::Int(y)) => Some(x.cmp(y)),
        (Val::F64(x), Val::F64(y)) => x.partial_cmp(y),
        (Val::Int(x), Val::F64(y)) => (*x as f64).partial_cmp(y),
        (Val::F64(x), Val::Int(y)) => x.partial_cmp(&(*y as f64)),
        // UTF-8 byte order is code point order (`[str.order]`).
        (Val::Str(x), Val::Str(y)) => Some(x.as_str().cmp(y.as_str())),
        (Val::Char(x), Val::Char(y)) => Some(x.cmp(y)),
        _ => None,
    }
}

/// A piece of `show`'s output still to write.
enum Piece<'a> {
    Text(&'static str),
    Val(&'a Val),
    Owned(String),
}

/// Writes `open`, then each item's pieces with `, ` between.
fn seq<'a>(parts: &mut Vec<Piece<'a>>, open: Piece<'a>, items: impl Iterator<Item = Vec<Piece<'a>>>) {
    parts.push(open);
    for (i, item) in items.enumerate() {
        if i > 0 {
            parts.push(Piece::Text(", "));
        }
        parts.extend(item);
    }
}

impl Val {
    pub fn str(s: &str) -> Val {
        Val::Str(Rc::new(s.to_string()))
    }
    pub fn list(items: Vec<Val>) -> Val {
        Val::List(Rc::new(items))
    }

    /// A plain, type-free rendering for tests and logs: lists `[a, b]`, tuples `(a, b)`, maps
    /// `[k: v]`, sets `Set(a, b)`, records `{a, b}`, union cases `case<n>(a)`, enum members
    /// `enum<n>`, strings and characters quoted. Written with a stack of pieces, not by
    /// recursion, so a deep value prints.
    pub fn show(&self) -> String {
        let mut out = String::new();
        let mut todo = vec![Piece::Val(self)];
        while let Some(piece) = todo.pop() {
            let v = match piece {
                Piece::Text(t) => {
                    out.push_str(t);
                    continue;
                }
                Piece::Owned(t) => {
                    out.push_str(&t);
                    continue;
                }
                Piece::Val(v) => v,
            };
            // Pieces go on in reverse; `parts` is written in reading order.
            let mut parts: Vec<Piece> = Vec::new();
            match v {
                Val::Unit => parts.push(Piece::Text("()")),
                Val::None => parts.push(Piece::Text("none")),
                Val::Bool(b) => parts.push(Piece::Owned(b.to_string())),
                Val::Int(i) => parts.push(Piece::Owned(i.to_string())),
                Val::F64(f) => parts.push(Piece::Owned(crate::fmt::js_f64(*f))),
                Val::Char(c) => parts.push(Piece::Owned(format!("'{c}'"))),
                Val::Str(s) => parts.push(Piece::Owned(format!("\"{s}\""))),
                Val::List(xs) => {
                    seq(&mut parts, Piece::Text("["), xs.iter().map(|x| vec![Piece::Val(x)]));
                    parts.push(Piece::Text("]"));
                }
                Val::Tuple(xs) => {
                    seq(&mut parts, Piece::Text("("), xs.iter().map(|x| vec![Piece::Val(x)]));
                    parts.push(Piece::Text(")"));
                }
                Val::Map(m) => {
                    let entries = m
                        .iter()
                        .map(|(k, v)| vec![Piece::Val(&k.0), Piece::Text(": "), Piece::Val(v)]);
                    seq(&mut parts, Piece::Text("["), entries);
                    parts.push(Piece::Text("]"));
                }
                Val::Set(s) => {
                    seq(
                        &mut parts,
                        Piece::Text("Set("),
                        s.keys().map(|k| vec![Piece::Val(&k.0)]),
                    );
                    parts.push(Piece::Text(")"));
                }
                Val::Vec(n, a) => {
                    let items: Vec<String> = a[..*n as usize].iter().map(|x| crate::fmt::js_f64(*x)).collect();
                    parts.push(Piece::Owned(format!("vec{n}({})", items.join(", "))));
                }
                Val::Record(r) => {
                    seq(
                        &mut parts,
                        Piece::Text("{"),
                        r.fields.iter().map(|x| vec![Piece::Val(x)]),
                    );
                    parts.push(Piece::Text("}"));
                }
                Val::Case(r) => {
                    let open = Piece::Owned(format!("case{}(", r.index));
                    seq(&mut parts, open, r.fields.iter().map(|x| vec![Piece::Val(x)]));
                    parts.push(Piece::Text(")"));
                }
                Val::Enum(_, i) => parts.push(Piece::Owned(format!("enum{i}"))),
                Val::Func(_) => parts.push(Piece::Text("<fn>")),
            }
            todo.extend(parts.into_iter().rev());
        }
        out
    }

    // Accessors for a value the checker has already typed: a wrong shape gives a neutral value
    // rather than a panic, so a bug in a caller cannot take the interpreter down.

    pub fn as_int(&self) -> i64 {
        match self {
            Val::Int(i) => *i,
            Val::F64(f) => *f as i64,
            _ => 0,
        }
    }
    pub fn as_f64(&self) -> f64 {
        match self {
            Val::F64(f) => *f,
            Val::Int(i) => *i as f64,
            _ => f64::NAN,
        }
    }
    pub fn as_bool(&self) -> bool {
        matches!(self, Val::Bool(true))
    }
    pub fn as_str(&self) -> &str {
        match self {
            Val::Str(s) => s.as_str(),
            _ => "",
        }
    }
    pub fn as_list(&self) -> &[Val] {
        match self {
            Val::List(xs) | Val::Tuple(xs) => xs,
            _ => &[],
        }
    }
    /// An optional's plain value, or `None` for `none`.
    pub fn some(self) -> Option<Val> {
        if matches!(self, Val::None) { None } else { Some(self) }
    }
    pub fn opt(v: Option<Val>) -> Val {
        v.unwrap_or(Val::None)
    }
}
