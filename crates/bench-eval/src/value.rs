//! Run-time values. Every value is copied on assignment (`[values.copy]`); the copy is a shared
//! `Rc` until one side changes (`Rc::make_mut`), so a copy costs nothing until then. An optional
//! never nests (`[decide.no-nested-optional]`), so `none` is `Val::None` and a present optional
//! is its plain value. `Bytes` is a list of `u8` values, as the spec says it behaves.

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

fn hash_val<H: Hasher>(v: &Val, h: &mut H) {
    match v {
        Val::Unit | Val::None => 0u8.hash(h),
        Val::Bool(b) => b.hash(h),
        // An integer and an equal float must hash alike: numbers compare across types.
        Val::Int(i) => hash_f64(*i as f64, h),
        Val::F64(f) => hash_f64(*f, h),
        Val::Char(c) => c.hash(h),
        Val::Str(s) => s.hash(h),
        Val::List(xs) | Val::Tuple(xs) => {
            xs.len().hash(h);
            xs.iter().for_each(|x| hash_val(x, h));
        }
        // Order-free: combine member hashes by addition.
        Val::Map(m) => {
            let mut sum = 0u64;
            for (k, v) in m.iter() {
                let mut hh = std::collections::hash_map::DefaultHasher::new();
                hash_val(&k.0, &mut hh);
                hash_val(v, &mut hh);
                sum = sum.wrapping_add(hh.finish());
            }
            sum.hash(h)
        }
        Val::Set(s) => {
            let mut sum = 0u64;
            for (k, _) in s.iter() {
                let mut hh = std::collections::hash_map::DefaultHasher::new();
                hash_val(&k.0, &mut hh);
                sum = sum.wrapping_add(hh.finish());
            }
            sum.hash(h)
        }
        Val::Vec(n, a) => a[..*n as usize].iter().for_each(|x| hash_f64(*x, h)),
        Val::Record(r) | Val::Case(r) => {
            r.index.hash(h);
            r.fields.iter().for_each(|x| hash_val(x, h));
        }
        Val::Enum(_, i) => i.hash(h),
        Val::Func(_) => 1u8.hash(h),
    }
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

fn eq(a: &Val, b: &Val, z: bool) -> bool {
    match (a, b) {
        (Val::Unit, Val::Unit) | (Val::None, Val::None) => true,
        (Val::Bool(x), Val::Bool(y)) => x == y,
        (Val::Int(x), Val::Int(y)) => x == y,
        (Val::F64(x), Val::F64(y)) => num_eq(*x, *y, z),
        (Val::Int(x), Val::F64(y)) | (Val::F64(y), Val::Int(x)) => *x as f64 == *y,
        (Val::Char(x), Val::Char(y)) => x == y,
        (Val::Str(x), Val::Str(y)) => x == y,
        (Val::List(x), Val::List(y)) | (Val::Tuple(x), Val::Tuple(y)) => {
            x.len() == y.len() && x.iter().zip(y.iter()).all(|(p, q)| eq(p, q, z))
        }
        (Val::Map(x), Val::Map(y)) => {
            x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| eq(v, w, z)))
        }
        (Val::Set(x), Val::Set(y)) => x.len() == y.len() && x.iter().all(|(k, _)| y.contains_key(k)),
        (Val::Vec(n, x), Val::Vec(m, y)) => {
            n == m && x[..*n as usize].iter().zip(y.iter()).all(|(p, q)| num_eq(*p, *q, z))
        }
        (Val::Record(x), Val::Record(y)) | (Val::Case(x), Val::Case(y)) => {
            x.decl == y.decl && x.index == y.index && x.fields.iter().zip(y.fields.iter()).all(|(p, q)| eq(p, q, z))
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

impl Val {
    pub fn str(s: &str) -> Val {
        Val::Str(Rc::new(s.to_string()))
    }
    pub fn list(items: Vec<Val>) -> Val {
        Val::List(Rc::new(items))
    }

    /// A plain, type-free rendering for tests and logs: lists `[a, b]`, tuples `(a, b)`, maps
    /// `[k: v]`, sets `Set(a, b)`, records `{a, b}`, union cases `case<n>(a)`, enum members
    /// `enum<n>`, strings and characters quoted.
    pub fn show(&self) -> String {
        let join = |xs: &[Val]| xs.iter().map(Val::show).collect::<Vec<_>>().join(", ");
        match self {
            Val::Unit => "()".into(),
            Val::None => "none".into(),
            Val::Bool(b) => b.to_string(),
            Val::Int(i) => i.to_string(),
            Val::F64(f) => crate::fmt::js_f64(*f),
            Val::Char(c) => format!("'{c}'"),
            Val::Str(s) => format!("\"{s}\""),
            Val::List(xs) => format!("[{}]", join(xs)),
            Val::Tuple(xs) => format!("({})", join(xs)),
            Val::Map(m) => {
                let parts: Vec<String> = m.iter().map(|(k, v)| format!("{}: {}", k.0.show(), v.show())).collect();
                format!("[{}]", parts.join(", "))
            }
            Val::Set(s) => {
                let parts: Vec<String> = s.iter().map(|(k, _)| k.0.show()).collect();
                format!("Set({})", parts.join(", "))
            }
            Val::Vec(n, a) => {
                let parts: Vec<String> = a[..*n as usize].iter().map(|x| crate::fmt::js_f64(*x)).collect();
                format!("vec{n}({})", parts.join(", "))
            }
            Val::Record(r) => format!("{{{}}}", join(&r.fields)),
            Val::Case(r) => format!("case{}({})", r.index, join(&r.fields)),
            Val::Enum(_, i) => format!("enum{i}"),
            Val::Func(_) => "<fn>".into(),
        }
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
