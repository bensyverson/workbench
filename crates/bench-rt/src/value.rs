//! Run-time values. Every value is copied on assignment (`[values.copy]`); the copy is a shared
//! `Rc` until one side changes (`Rc::make_mut`), so a copy costs nothing until then. An optional
//! never nests (`[decide.no-nested-optional]`), so `none` is `Val::None` and a present optional
//! is its plain value. `Bytes` is a list of `u8` that behaves as one, held packed (`Val::Bytes`, a
//! byte per byte where a list holds a 16-byte `Val` per item).
//!
//! No operation here recurses on a value's depth (`[guarantee.runs]`): dropping, equality,
//! hashing and `show` all use an explicit stack, because a program can build a chain of
//! records millions deep inside its budget.

use bench_check::{DeclRef, FileId, LocalId};
use bench_syntax::ast::ExprId;
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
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
    /// A list.
    List(Rc<Vec<Val>>),
    /// `Bytes`: a list of `u8`, packed. Cells are charged one per 16 bytes (`bytes_cells`).
    Bytes(Rc<Vec<u8>>),
    Tuple(Rc<Vec<Val>>),
    Map(Rc<OrderedMap<Key, Val>>),
    Set(Rc<OrderedMap<Key, ()>>),
    /// `vec2`, `vec3`, `vec4`: the size and the components (the rest are 0).
    Vec(u8, Rc<[f64; 4]>),
    /// `vec2f`, `vec3f`, `vec4f`: the size and the components, each kept rounded to `f32`.
    VecF(u8, Rc<[f64; 4]>),
    Record(Rc<Rec>),
    /// A union case.
    Case(Rc<Rec>),
    Enum(DeclRef, u32),
    Func(Rc<FuncVal>),
    /// A reference to a top-level param (`[param.id]`): what a read of the param's `let` gives, so
    /// a `Param` held in a field or a state is an id the host's `set_param` reaches. The record is
    /// a plain `Param` record (`ParamF64`, `ParamInt`) copying the value the param had when the
    /// reference was made: a reader that resolves params (`.value`) looks the id up, and one that
    /// does not (`show`, JSON, the binary form, equality, hashing) sees the copy.
    Param(ParamId, Rc<Rec>),
}

/// The cells `n` bytes of `Bytes` cost: one per 16 (`[decide.budgets]`), rounded up, in every engine.
pub fn bytes_cells(n: usize) -> usize {
    n.div_ceil(16)
}

/// A record's or union case's fields in declaration order.
#[derive(Clone, Debug)]
pub struct Rec {
    pub decl: DeclRef,
    /// The case's index; 0 for a record.
    pub index: u32,
    pub fields: Vec<Val>,
}

/// Which top-level param a [`Val::Param`] names: the position of its `let` in the checked
/// program's `const_order`, the same in every engine run from one checked program.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ParamId(pub u32);

impl ParamId {
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

impl Rec {
    /// Whether `new` may replace `self` as a param's live value (`Engine::set_param`): the same
    /// declaration, and each field of the form its old one has. An integer must fit an `int`
    /// (32 bits), which is all a compiled engine stores, so no engine reads what another truncates.
    pub fn accepts_param(&self, new: &Rec) -> bool {
        self.decl == new.decl
            && self.fields.len() == new.fields.len()
            && self.fields.iter().zip(&new.fields).all(|(old, new)| match (old, new) {
                (Val::Int(_), Val::Int(n)) => i32::try_from(*n).is_ok(),
                (Val::F64(_), Val::F64(_)) => true,
                _ => false,
            })
    }

    /// Whether the record's declaration has an `out <port> = <path>` field (`[port.out-path]`).
    pub fn has_derived(&self, ck: &bench_check::Checked) -> bool {
        matches!(ck.decl(self.decl), Some(bench_check::DeclInfo::Record { fields }) if fields.iter().any(|f| f.derived.is_some()))
    }

    /// Stores each `out <port> = <path>` field's value from its path. A derived field is kept
    /// filled (when a record is made and after every write), so every reader of a record
    /// (`show`, equality, hashing, the binary and JSON forms) sees it.
    pub fn refresh(&mut self, ck: &bench_check::Checked) {
        let Some(bench_check::DeclInfo::Record { fields }) = ck.decl(self.decl) else {
            return;
        };
        for (i, f) in fields.iter().enumerate() {
            if let Some(path) = &f.derived {
                let v = walk_path(self, path);
                self.fields[i] = v;
            }
        }
    }

    /// Field `i`, read from its path for an `out <port> = <path>` field.
    pub fn field(&self, ck: &bench_check::Checked, i: usize) -> Val {
        let path = match ck.decl(self.decl) {
            Some(bench_check::DeclInfo::Record { fields }) => fields.get(i).and_then(|f| f.derived.as_ref()),
            _ => None,
        };
        let Some(path) = path else {
            return self.fields[i].clone();
        };
        walk_path(self, path)
    }
}

/// The value at the end of `path` (field indexes), `none` where a step is no record.
fn walk_path(rec: &Rec, path: &[u32]) -> Val {
    let Some((&at, rest)) = path.split_first() else {
        return Val::None;
    };
    match (rec.fields.get(at as usize), rest.is_empty()) {
        (Some(v), true) => v.clone(),
        // A derived field is stored, so a path through a param reference reads its copy.
        (Some(Val::Record(r) | Val::Param(_, r)), false) => walk_path(r, rest),
        _ => Val::None,
    }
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
            Val::List(_)
                | Val::Tuple(_)
                | Val::Map(_)
                | Val::Set(_)
                | Val::Record(_)
                | Val::Case(_)
                | Val::Func(_)
                | Val::Param(..)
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
            Val::Record(r) | Val::Case(r) | Val::Param(_, r) => {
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
    // Most drops are of a scalar or of a shared handle, which free nothing deep: those return
    // here, inlined, and only a sole owner takes the out-of-line look at what it holds.
    #[inline]
    fn drop(&mut self) {
        if self.sole_owner() {
            self.drop_nested();
        }
    }
}

impl Val {
    /// Whether this handle solely owns a collection, record or lambda: the only drop that frees
    /// what it holds.
    #[inline]
    fn sole_owner(&self) -> bool {
        match self {
            Val::List(xs) | Val::Tuple(xs) => Rc::strong_count(xs) == 1,
            Val::Record(r) | Val::Case(r) | Val::Param(_, r) => Rc::strong_count(r) == 1,
            Val::Map(m) => Rc::strong_count(m) == 1,
            Val::Set(s) => Rc::strong_count(s) == 1,
            Val::Func(f) => Rc::strong_count(f) == 1,
            _ => false,
        }
    }

    /// Whether this handle solely owns something that holds a value which can hold others: the
    /// only drop that could nest.
    fn owns_nested(&mut self) -> bool {
        let any = |xs: &[Val]| xs.iter().any(Val::holds_values);
        match self {
            Val::List(xs) | Val::Tuple(xs) => Rc::get_mut(xs).is_some_and(|xs| any(xs)),
            Val::Record(r) | Val::Case(r) | Val::Param(_, r) => Rc::get_mut(r).is_some_and(|r| any(&r.fields)),
            Val::Map(m) => {
                Rc::get_mut(m).is_some_and(|m| m.iter().any(|(k, v)| k.0.holds_values() || v.holds_values()))
            }
            Val::Set(s) => Rc::get_mut(s).is_some_and(|s| s.keys().any(|k| k.0.holds_values())),
            Val::Func(f) => {
                matches!(Rc::get_mut(f), Some(FuncVal::Lambda { captures, .. }) if captures.iter().any(|(_, v)| v.holds_values()))
            }
            _ => false,
        }
    }

    #[inline(never)]
    fn drop_nested(&mut self) {
        if !self.owns_nested() {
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

/// Feeds a value that holds no other value; false for one that does.
fn hash_scalar<H: Hasher>(v: &Val, hh: &mut H) -> bool {
    match v {
        Val::Unit | Val::None => 0u8.hash(hh),
        Val::Bool(b) => b.hash(hh),
        // An integer and a float are never equal, so hashing them alike costs at most a collision.
        Val::Int(i) => hash_f64(*i as f64, hh),
        Val::F64(f) => hash_f64(*f, hh),
        Val::Char(c) => c.hash(hh),
        Val::Str(s) => s.hash(hh),
        Val::Vec(n, a) | Val::VecF(n, a) => a[..*n as usize].iter().for_each(|x| hash_f64(*x, hh)),
        Val::Enum(_, i) => i.hash(hh),
        Val::Func(_) => 1u8.hash(hh),
        Val::Bytes(_)
        | Val::List(_)
        | Val::Tuple(_)
        | Val::Map(_)
        | Val::Set(_)
        | Val::Record(_)
        | Val::Case(_)
        | Val::Param(..) => {
            return false;
        }
    }
    true
}

/// The hash of a value that has no node of its own to walk, if `v` is one.
fn leaf_hash(v: &Val) -> Option<u64> {
    // A `Bytes` is `==` to the `[u8]` of the same items, so it hashes as that list's frame does.
    if let Val::Bytes(b) = v {
        let list = Val::Unit;
        let mut frame = HashFrame::new(&list, 0);
        (0u8, b.len()).hash(&mut frame.hasher);
        for byte in b.iter() {
            let mut item = std::collections::hash_map::DefaultHasher::new();
            hash_f64(f64::from(*byte), &mut item);
            item.finish().hash(&mut frame.hasher);
        }
        return Some(frame.finish());
    }
    let mut h = std::collections::hash_map::DefaultHasher::new();
    hash_scalar(v, &mut h).then(|| h.finish())
}

/// The address of what a heap value shares, or `None` for a value that holds no other value.
fn node_id(v: &Val) -> Option<usize> {
    Some(match v {
        Val::List(x) | Val::Tuple(x) => Rc::as_ptr(x) as *const () as usize,
        Val::Map(x) => Rc::as_ptr(x) as *const () as usize,
        Val::Set(x) => Rc::as_ptr(x) as *const () as usize,
        Val::Record(x) | Val::Case(x) | Val::Param(_, x) => Rc::as_ptr(x) as *const () as usize,
        _ => return None,
    })
}

/// One composite value being hashed: its own hasher, which child is next, and the order-free
/// sum of a map's or set's entries.
struct HashFrame<'a> {
    v: &'a Val,
    id: usize,
    next: usize,
    hasher: std::collections::hash_map::DefaultHasher,
    sum: u64,
    /// A map entry's key hash, waiting for its value's.
    key: u64,
}

impl<'a> HashFrame<'a> {
    fn new(v: &'a Val, id: usize) -> HashFrame<'a> {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        match v {
            Val::List(xs) | Val::Tuple(xs) => (0u8, xs.len()).hash(&mut hasher),
            Val::Map(m) => (1u8, m.len()).hash(&mut hasher),
            Val::Set(s) => (2u8, s.len()).hash(&mut hasher),
            // A param reference hashes as the record it copied: hashes ignore the reference.
            Val::Record(r) | Val::Param(_, r) => (3u8, r.fields.len()).hash(&mut hasher),
            Val::Case(r) => (3u8, r.index, r.fields.len()).hash(&mut hasher),
            _ => {}
        }
        HashFrame {
            v,
            id,
            next: 0,
            hasher,
            sum: 0,
            key: 0,
        }
    }

    /// The child to hash next, if any.
    fn child(&self) -> Option<&'a Val> {
        let i = self.next;
        match self.v {
            Val::List(xs) | Val::Tuple(xs) => xs.get(i),
            Val::Record(r) | Val::Case(r) | Val::Param(_, r) => r.fields.get(i),
            Val::Map(m) => m
                .get_index(i / 2)
                .map(|(k, v)| if i.is_multiple_of(2) { &k.0 } else { v }),
            Val::Set(s) => s.get_index(i).map(|(k, ())| &k.0),
            _ => None,
        }
    }

    /// Takes in the hash of the child `child()` gave.
    fn absorb(&mut self, h: u64) {
        match self.v {
            Val::Map(_) => {
                if self.next.is_multiple_of(2) {
                    self.key = h;
                } else {
                    let mut e = std::collections::hash_map::DefaultHasher::new();
                    (self.key, h).hash(&mut e);
                    self.sum = self.sum.wrapping_add(e.finish());
                }
            }
            Val::Set(_) => self.sum = self.sum.wrapping_add(h),
            _ => h.hash(&mut self.hasher),
        }
        self.next += 1;
    }

    fn finish(mut self) -> u64 {
        self.sum.hash(&mut self.hasher);
        self.hasher.finish()
    }
}

/// A value's own hash, over its parts, so that a node's hash is its parts' and nothing about
/// where it stands: that is what lets a shared node be hashed once. Iterative (a chain millions
/// deep costs no native stack), and each distinct node is visited once however many ways it is
/// reached (a doubling DAG is linear, not exponential): `memo` holds what each is worth.
fn hash_val<H: Hasher>(v: &Val, h: &mut H) {
    if let Some(hash) = leaf_hash(v) {
        return hash.hash(h);
    }
    let mut memo: HashMap<usize, u64> = HashMap::new();
    let root = node_id(v).expect("a composite value");
    let mut frames = vec![HashFrame::new(v, root)];
    let result = loop {
        let top = frames.len() - 1;
        let Some(child) = frames[top].child() else {
            let done = frames.pop().expect("a frame");
            let id = done.id;
            let hash = done.finish();
            memo.insert(id, hash);
            match frames.last_mut() {
                Some(parent) => {
                    parent.absorb(hash);
                    continue;
                }
                None => break hash,
            }
        };
        if let Some(hash) = leaf_hash(child) {
            frames[top].absorb(hash);
            continue;
        }
        let id = node_id(child).expect("a composite value");
        match memo.get(&id) {
            Some(known) => {
                let known = *known;
                frames[top].absorb(known);
            }
            None => frames.push(HashFrame::new(child, id)),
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

/// How many pairs `eq` compares before it starts remembering which it has: a short comparison
/// pays nothing for the set, and a long one is cut to the distinct pairs.
const EQ_UNMEMOIZED: usize = 64;

/// Compares with a stack of pairs still to compare, so a deep chain costs no native stack, and
/// never compares the same pair of nodes twice, so a DAG that shares nodes costs its distinct
/// nodes, not its paths. A pair already seen is skipped, which is sound: the first visit either
/// found a difference (and `eq` returned false) or is still pending on the stack.
///
/// Two handles to one node are equal under SameValueZero (it is reflexive) and skipped at once.
/// Under IEEE they are not necessarily equal: a `nan` inside makes a value unequal to itself,
/// so there the node is compared like any other pair.
fn eq(a: &Val, b: &Val, z: bool) -> bool {
    let mut pairs: Vec<(&Val, &Val)> = Vec::new();
    let mut seen: HashSet<(usize, usize)> = HashSet::new();
    let mut compared = 0usize;
    let mut cur = (a, b);
    loop {
        let skip = match (node_id(cur.0), node_id(cur.1)) {
            (Some(x), Some(y)) if z && x == y && std::mem::discriminant(cur.0) == std::mem::discriminant(cur.1) => true,
            (Some(x), Some(y)) => {
                compared += 1;
                compared > EQ_UNMEMOIZED && !seen.insert((x, y))
            }
            _ => false,
        };
        if !skip && !eq_one(cur.0, cur.1, z, &mut pairs) {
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
        (Val::Char(x), Val::Char(y)) => x == y,
        (Val::Str(x), Val::Str(y)) => x == y,
        (Val::Bytes(x), Val::Bytes(y)) => x == y,
        // `[u8] == Bytes` compares (`[decide.bytes-lists]`).
        (Val::Bytes(x), Val::List(y)) | (Val::List(y), Val::Bytes(x)) => {
            x.len() == y.len()
                && x.iter()
                    .zip(y.iter())
                    .all(|(p, q)| matches!(q, Val::Int(q) if i64::from(*p) == *q))
        }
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
        (Val::Vec(n, x), Val::Vec(m, y)) | (Val::VecF(n, x), Val::VecF(m, y)) => {
            n == m && x[..*n as usize].iter().zip(y.iter()).all(|(p, q)| num_eq(*p, *q, z))
        }
        // A param reference equals the record it copied: `==` ignores the reference.
        (Val::Record(x) | Val::Param(_, x), Val::Record(y) | Val::Param(_, y)) => {
            pairs.extend(x.fields.iter().zip(y.fields.iter()));
            x.decl == y.decl
        }
        (Val::Case(x), Val::Case(y)) => {
            pairs.extend(x.fields.iter().zip(y.fields.iter()));
            x.decl == y.decl && x.index == y.index
        }
        (Val::Enum(d, i), Val::Enum(e, j)) => d == e && i == j,
        _ => false,
    }
}

/// The order of two numbers, strings, characters or bools (`false` first, as a typed name's value
/// orders); `None` when a `nan` is involved, and for two values of different types, which are never
/// compared (`[num.compare-types]`, `[typed.value]`).
pub fn val_cmp(a: &Val, b: &Val) -> Option<Ordering> {
    match (a, b) {
        (Val::Int(x), Val::Int(y)) => Some(x.cmp(y)),
        (Val::F64(x), Val::F64(y)) => x.partial_cmp(y),
        (Val::Bool(x), Val::Bool(y)) => Some(x.cmp(y)),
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

/// Field `i`'s value, led by its name when the declaration's fields are at hand.
fn named<'a>(names: Option<&Vec<bench_check::FieldSig>>, i: usize, v: &'a Val) -> Vec<Piece<'a>> {
    match names.and_then(|n| n.get(i)) {
        Some(f) => vec![Piece::Owned(format!("{}: ", f.name)), Piece::Val(v)],
        None => vec![Piece::Val(v)],
    }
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

/// Whether `d` is the `host` package's `Blob`.
fn is_blob(ck: &bench_check::Checked, d: bench_check::DeclRef) -> bool {
    ck.decl_name(d) == Some("Blob")
        && ck
            .files
            .get(d.file.0 as usize)
            .is_some_and(|f| f.pkg.as_deref() == Some("host"))
}

impl Val {
    pub fn str(s: &str) -> Val {
        Val::Str(Rc::new(s.to_string()))
    }
    pub fn list(items: Vec<Val>) -> Val {
        Val::List(Rc::new(items))
    }
    pub fn bytes(items: Vec<u8>) -> Val {
        Val::Bytes(Rc::new(items))
    }

    /// A plain, type-free rendering for tests and logs: lists `[a, b]`, tuples `(a, b)`, maps
    /// `[k: v]`, sets `Set(a, b)`, records `{a, b}`, union cases `case<n>(a)`, enum members
    /// `enum<n>`, strings and characters quoted. Written with a stack of pieces, not by
    /// recursion, so a deep value prints.
    pub fn show(&self) -> String {
        self.render(false, None)
    }

    /// `show` with the names a checked program's declarations give: records `{x: 1, y: 2}`, union cases
    /// `circle(r: 3)` and enum members by name. A declaration the program does not hold prints as `show` does.
    pub fn show_in(&self, ck: &bench_check::Checked) -> String {
        self.render(false, Some(ck))
    }

    /// `show`, except that a reference to a param (`Val::Param`) prints as the param it is
    /// (`{param#<n>}`), not as the value it copied: two builds' constants that hold the same
    /// param then compare equal when only the param's value moved.
    pub fn show_ids(&self) -> String {
        self.render(true, None)
    }

    fn render(&self, ids: bool, ck: Option<&bench_check::Checked>) -> String {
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
                Val::Bytes(b) => {
                    let items = b.iter().map(|x| vec![Piece::Owned(x.to_string())]);
                    seq(&mut parts, Piece::Text("["), items);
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
                Val::VecF(n, a) => {
                    let items: Vec<String> = a[..*n as usize].iter().map(|x| crate::fmt::js_f32(*x)).collect();
                    parts.push(Piece::Owned(format!("vec{n}f({})", items.join(", "))));
                }
                Val::Param(id, _) if ids => parts.push(Piece::Owned(format!("{{param#{}}}", id.0))),
                // a `Blob` is its digest and size, not its record (bench/HOST.md `[host.blob]`)
                Val::Record(r) if ck.is_some_and(|c| is_blob(c, r.decl)) => {
                    let size = r.fields.first().map_or(0, Val::as_int);
                    let digits = match r.fields.get(1) {
                        Some(Val::Str(h)) => h.chars().take(6).collect::<String>(),
                        _ => String::new(),
                    };
                    parts.push(Piece::Owned(format!("blob {digits} ({size} bytes)")));
                }
                // `show` prints a reference as the record it copied.
                Val::Record(r) | Val::Param(_, r) => {
                    let names = ck.and_then(|c| match c.decl(r.decl) {
                        Some(bench_check::DeclInfo::Record { fields }) => Some(fields),
                        _ => None,
                    });
                    seq(
                        &mut parts,
                        Piece::Text("{"),
                        r.fields.iter().enumerate().map(|(i, x)| named(names, i, x)),
                    );
                    parts.push(Piece::Text("}"));
                }
                Val::Case(r) => {
                    let case = ck.and_then(|c| match c.decl(r.decl) {
                        Some(bench_check::DeclInfo::Union { cases }) => cases.get(r.index as usize),
                        _ => None,
                    });
                    let open = Piece::Owned(match case {
                        Some(c) => format!("{}(", c.name),
                        None => format!("case{}(", r.index),
                    });
                    let names = case.map(|c| &c.fields);
                    seq(
                        &mut parts,
                        open,
                        r.fields.iter().enumerate().map(|(i, x)| named(names, i, x)),
                    );
                    parts.push(Piece::Text(")"));
                }
                Val::Enum(d, i) => {
                    let member = ck.and_then(|c| match c.decl(*d) {
                        Some(bench_check::DeclInfo::Enum { members }) => members.get(*i as usize),
                        _ => None,
                    });
                    parts.push(Piece::Owned(match member {
                        Some(m) => m.clone(),
                        None => format!("enum{i}"),
                    }));
                }
                Val::Func(_) => parts.push(Piece::Text("<fn>")),
            }
            todo.extend(parts.into_iter().rev());
        }
        out
    }

    // Accessors for a value the checker has already typed: a wrong shape gives a neutral value
    // rather than a panic, so a bug in a caller cannot take the interpreter down.

    #[inline]
    pub fn as_int(&self) -> i64 {
        match self {
            Val::Int(i) => *i,
            Val::F64(f) => *f as i64,
            _ => 0,
        }
    }
    #[inline]
    pub fn as_f64(&self) -> f64 {
        match self {
            Val::F64(f) => *f,
            Val::Int(i) => *i as f64,
            _ => f64::NAN,
        }
    }
    #[inline]
    pub fn as_bool(&self) -> bool {
        matches!(self, Val::Bool(true))
    }
    pub fn as_str(&self) -> &str {
        match self {
            Val::Str(s) => s.as_str(),
            _ => "",
        }
    }
    #[inline]
    pub fn as_list(&self) -> &[Val] {
        match self {
            Val::List(xs) | Val::Tuple(xs) => xs,
            _ => &[],
        }
    }
    /// A `Bytes`' bytes (none for another value).
    #[inline]
    pub fn as_bytes(&self) -> &[u8] {
        match self {
            Val::Bytes(b) => b,
            _ => &[],
        }
    }
    /// The items of a list or `Bytes` as values: the form every list function reads.
    pub fn to_items(&self) -> Vec<Val> {
        match self {
            Val::Bytes(b) => b.iter().map(|x| Val::Int(i64::from(*x))).collect(),
            Val::List(xs) | Val::Tuple(xs) => xs.to_vec(),
            _ => Vec::new(),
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
