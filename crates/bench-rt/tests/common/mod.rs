//! Test helpers: a checked program for its types, and a seeded generator of values of any type.
#![allow(dead_code)]

use bench_check::{Checked, DeclInfo, FloatTy, IntTy, TyId, TyKind, check_source};
use bench_rt::{Key, Rec, Val};
use std::rc::Rc;
use wb_base::{OrderedMap, Rng};

pub fn checked(src: &str) -> Checked {
    let full = format!("bench 1\n{src}\n");
    let c = check_source(&full);
    assert!(c.ok(), "does not check: {:?}\n{full}", c.diagnostics);
    c
}

/// The type of the parameter `name` of the function `f`'s first parameter, or its return.
pub fn param_ty(c: &Checked, f: &str) -> TyId {
    let file = c.file(bench_check::FileId(0));
    let index = file
        .parsed
        .file
        .decls
        .iter()
        .position(|d| matches!(d, bench_syntax::ast::Decl::Fn(x) if x.head.name == f))
        .expect("the function");
    let d = bench_check::DeclRef {
        file: bench_check::FileId(0),
        index: index as u32,
    };
    match c.decl(d) {
        Some(DeclInfo::Fn(sig)) => sig.params[0].ty,
        _ => panic!("not a function"),
    }
}

/// Values of a type, from a seeded generator: edge numbers often (`nan` with other payloads, `-0`,
/// the extremes), recursion cut off past `LIMIT` levels so a recursive union ends.
pub struct Gen<'a> {
    pub ck: &'a Checked,
    pub rng: Rng,
}

const LIMIT: usize = 5;

impl Gen<'_> {
    pub fn new(ck: &Checked, seed: u32) -> Gen<'_> {
        Gen {
            ck,
            rng: Rng::new(seed),
        }
    }

    fn len(&mut self, depth: usize) -> usize {
        if depth >= LIMIT { 0 } else { self.rng.int(0, 4) as usize }
    }

    fn float(&mut self, f32_ty: bool) -> f64 {
        let x = match self.rng.int(0, 9) {
            0 => f64::NAN,
            1 => f64::from_bits(0x7ff8_0000_0000_0001),
            2 => -0.0,
            3 => 0.0,
            4 => f64::INFINITY,
            5 => f64::NEG_INFINITY,
            6 => self.rng.int(-1000, 1000) as f64,
            7 => self.rng.between(-1e6, 1e6),
            8 => f64::from_bits(((self.rng.next_u32() as u64) << 32) | self.rng.next_u32() as u64),
            _ => self.rng.between(-1.0, 1.0),
        };
        if f32_ty { x as f32 as f64 } else { x }
    }

    fn int(&mut self, t: IntTy) -> i64 {
        let (lo, hi) = (t.min() as i64, t.max() as i64);
        match self.rng.int(0, 5) {
            0 => lo,
            1 => hi,
            2 => 0,
            // a 64-bit type's range does not fit `hi - lo + 1` in an `i64`: any bit pattern is a value
            _ if t.bits() == 64 => (((self.rng.next_u32() as u64) << 32) | self.rng.next_u32() as u64) as i64,
            _ => lo + (self.rng.next_u32() as i64 % (hi - lo + 1)),
        }
    }

    fn string(&mut self) -> String {
        let pool = ['a', 'z', ' ', 'é', 'λ', '漢', '😀', '\n', '"', '\\', '\u{0}'];
        (0..self.rng.int(0, 6)).map(|_| *self.rng.pick(&pool)).collect()
    }

    pub fn value(&mut self, ty: TyId, depth: usize) -> Val {
        let ck = self.ck;
        match ck.types.kind(ty).clone() {
            TyKind::Optional(inner) => {
                if depth >= LIMIT || self.rng.chance(0.4) {
                    Val::None
                } else {
                    self.value(inner, depth + 1)
                }
            }
            TyKind::Unit => Val::Unit,
            TyKind::Int(t) => Val::Int(self.int(t)),
            TyKind::Float(f) => Val::F64(self.float(f == FloatTy::F32)),
            TyKind::Bool => Val::Bool(self.rng.chance(0.5)),
            TyKind::String => Val::str(&self.string()),
            TyKind::Char => Val::Char(*self.rng.pick(&['a', 'é', '漢', '😀', '\n'])),
            TyKind::Bytes => {
                let n = self.len(depth);
                Val::bytes((0..n).map(|_| self.rng.int(0, 255) as u8).collect())
            }
            TyKind::Vec(n) => {
                let mut a = [0.0; 4];
                for slot in a.iter_mut().take(n as usize) {
                    *slot = self.float(false);
                }
                Val::Vec(n, Rc::new(a))
            }
            TyKind::List { elem, max } => {
                let n = self.len(depth).min(max.unwrap_or(u64::MAX) as usize);
                Val::list((0..n).map(|_| self.value(elem, depth + 1)).collect())
            }
            TyKind::Set(elem) => {
                let mut s: OrderedMap<Key, ()> = OrderedMap::new();
                for _ in 0..self.len(depth) {
                    s.insert(Key(self.value(elem, depth + 1)), ());
                }
                Val::Set(Rc::new(s))
            }
            TyKind::Map(k, v, _) => {
                let mut m: OrderedMap<Key, Val> = OrderedMap::new();
                for _ in 0..self.len(depth) {
                    let key = self.value(k, depth + 1);
                    let val = self.value(v, depth + 1);
                    m.insert(Key(key), val);
                }
                Val::Map(Rc::new(m))
            }
            TyKind::Tuple(ts) => Val::Tuple(Rc::new(ts.iter().map(|t| self.value(*t, depth + 1)).collect())),
            TyKind::Record(d) => {
                let Some(DeclInfo::Record { fields }) = ck.decl(d) else {
                    panic!("record")
                };
                let fields = fields.iter().map(|f| self.value(f.ty, depth + 1)).collect();
                Val::Record(Rc::new(Rec {
                    decl: d,
                    index: 0,
                    fields,
                }))
            }
            TyKind::Enum(d) => {
                let Some(DeclInfo::Enum { members }) = ck.decl(d) else {
                    panic!("enum")
                };
                Val::Enum(d, self.rng.int(0, members.len() as i64 - 1) as u32)
            }
            TyKind::Union(d) => {
                let Some(DeclInfo::Union { cases }) = ck.decl(d) else {
                    panic!("union")
                };
                // Case 0 is written without recursion in every test program, so it ends one.
                let i = if depth >= LIMIT {
                    0
                } else {
                    self.rng.int(0, cases.len() as i64 - 1) as usize
                };
                let fields = cases[i].fields.iter().map(|f| self.value(f.ty, depth + 1)).collect();
                Val::Case(Rc::new(Rec {
                    decl: d,
                    index: i as u32,
                    fields,
                }))
            }
            TyKind::VecF(n) => {
                let mut a = [0.0; 4];
                for slot in a.iter_mut().take(n as usize) {
                    *slot = self.float(true);
                }
                Val::VecF(n, Rc::new(a))
            }
            // A name is its text; a typed-name value is any of the five run-time forms.
            TyKind::NameKind(_) | TyKind::TypedName(..) => Val::str(self.rng.pick(&["a", "voice", "op_2", "Z"])),
            TyKind::NameValue(_) | TyKind::Entry(_) => match self.rng.int(0, 4) {
                0 => Val::Int(self.rng.int(-1000, 1000)),
                1 => Val::F64(self.float(false)),
                2 => Val::str(&self.string()),
                3 => Val::Bool(self.rng.chance(0.5)),
                _ => Val::Char(*self.rng.pick(&['a', 'é', '漢'])),
            },
            // A ranged number is its base's, inside the range.
            TyKind::Range { base, lo, hi } => match ck.types.kind(base) {
                TyKind::Int(_) => Val::Int(self.rng.int(f64::from_bits(lo) as i64, f64::from_bits(hi) as i64)),
                _ => Val::F64(self.rng.between(f64::from_bits(lo), f64::from_bits(hi))),
            },
            other => panic!("no generator for {other:?}"),
        }
    }
}

/// Every kind of value, a recursive union, a recursive map, event records with a capped list: the
/// types the encodings are tested on. `probe` takes each as its first parameter.
pub const TYPES: &str = "\
enum Kind { a, b, c }
record Event { t: int, kind: Kind, at: vec2, tag: String?, data: Bytes }
union Node { leaf(text: String), pair(left: Node, right: Node), many(items: [Node]), empty }
record Grammar { rules: [String: Node], order: [String], seen: Set<int>, byKey: [Node: int] }
record Scalars { a: int, b: u8, c: u16, d: i16, e: u32, f: f64, g: f32, h: bool, i: Char, j: (int, f64), k: vec3, l: vec4 }
record Replay { events: [Event max 6], last: Event?, nested: [int: [Node]] }
record Chain { next: Chain?, n: int }
fn probeNode(x: Node) -> Node { return x }
fn probeGrammar(x: Grammar) -> Grammar { return x }
fn probeScalars(x: Scalars) -> Scalars { return x }
fn probeReplay(x: Replay) -> Replay { return x }
fn probeChain(x: Chain) -> Chain { return x }
fn probeEvent(x: Event) -> Event { return x }
fn probeF(x: [f64]) -> [f64] { return x }
fn probeInt(x: int) -> int { return x }
fn probeOpt(x: [int?]) -> [int?] { return x }
fn probeF32(x: f32) -> f32 { return x }
";

pub const PROBES: &[&str] = &[
    "probeNode",
    "probeGrammar",
    "probeScalars",
    "probeReplay",
    "probeChain",
    "probeEvent",
    "probeF",
    "probeInt",
    "probeOpt",
    "probeF32",
];
