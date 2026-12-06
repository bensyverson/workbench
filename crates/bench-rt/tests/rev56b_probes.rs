//! Probes from the rev56b review of commit 8327ef77 (the ValueReader encoder, lax-decode refusals,
//! schema names for clashing kinds). `RFB_OUT=<file>` makes the differential test write one line of
//! hex per generated value, so the same file can be run against the commit's parent.

mod common;

use bench_check::{Checked, DeclInfo, TyId, TyKind};
use bench_rt::binary::{decode, encode};
use bench_rt::{Key, Rec, Val};
use common::{checked, param_ty};
use std::rc::Rc;
use wb_base::{OrderedMap, Rng};

pub const SRC: &str = "\
name Tag
name Col<T in f64, String> shared
type Score = int in 0...10
type Level = f64 in -2.5...2.5
type Neg = int in -5...-1
enum Kind { a, b, c }
union U { leaf(t: Tag, s: Score), pair(l: U, r: U), opt(o: U?, v: vec3f), many(m: [Col<f64>: Col<f64>]), unit }
record R { t: Tag, c: Col<f64>, s: Score, l: Level, n: Neg, cells: [Col<T>: T], u: U, uo: U?, vf2: vec2f, vf4: vec4f, bs: Bytes, nest: [[int]?], k: Kind, e: Set<Tag>, tp: (Tag, f32, Kind?) }
fn pr(x: R) -> R { return x }
fn pu(x: U) -> U { return x }
fn pt(x: Tag) -> Tag { return x }
fn ps(x: Score) -> Score { return x }
fn pl(x: Level) -> Level { return x }
fn pe(x: [Col<T>: T]) -> [Col<T>: T] { return x }
fn pempty(x: [[int]]) -> [[int]] { return x }
";

const LIMIT: usize = 5;

pub struct G<'a> {
    ck: &'a Checked,
    rng: Rng,
}

impl G<'_> {
    pub fn new(ck: &Checked, seed: u32) -> G<'_> {
        G {
            ck,
            rng: Rng::new(seed),
        }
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
    fn len(&mut self, depth: usize) -> usize {
        if depth >= LIMIT { 0 } else { self.rng.int(0, 4) as usize }
    }
    fn ident(&mut self) -> String {
        let pool = ["a", "b", "_x", "Tag_2", "zz9", "_", "x_y", "A"];
        let s = *self.rng.pick(&pool);
        if s == "_" { "__".into() } else { s.to_string() }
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
            TyKind::Int(t) => {
                let (lo, hi) = (t.min() as i64, t.max() as i64);
                Val::Int(match self.rng.int(0, 4) {
                    0 => lo,
                    1 => hi,
                    2 => 0,
                    _ => lo + (self.rng.next_u32() as i64 % (hi - lo + 1)),
                })
            }
            TyKind::Float(f) => Val::F64(self.float(f == bench_check::FloatTy::F32)),
            TyKind::Bool => Val::Bool(self.rng.chance(0.5)),
            TyKind::String => Val::str(&self.ident()),
            TyKind::Char => Val::Char(*self.rng.pick(&['a', 'é', '漢', '😀'])),
            TyKind::Bytes => {
                let n = self.len(depth);
                Val::list((0..n).map(|_| Val::Int(self.rng.int(0, 255))).collect())
            }
            TyKind::Vec(n) => {
                let mut a = [0.0; 4];
                for s in a.iter_mut().take(n as usize) {
                    *s = self.float(false);
                }
                Val::Vec(n, Rc::new(a))
            }
            TyKind::VecF(n) => {
                let mut a = [0.0; 4];
                for s in a.iter_mut().take(n as usize) {
                    *s = self.float(true);
                }
                Val::VecF(n, Rc::new(a))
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
            TyKind::Map(k, v) => {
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
                    panic!()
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
                    panic!()
                };
                Val::Enum(d, self.rng.int(0, members.len() as i64 - 1) as u32)
            }
            TyKind::Union(d) => {
                let Some(DeclInfo::Union { cases }) = ck.decl(d) else {
                    panic!()
                };
                // The last case (`unit`) has no fields, so it ends a recursion.
                let i = if depth >= LIMIT {
                    cases.len() - 1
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
            TyKind::NameKind(_) | TyKind::TypedName(..) => Val::str(&self.ident()),
            TyKind::NameValue(_) | TyKind::Entry(_) => match self.rng.int(0, 4) {
                0 => Val::Int(self.rng.int(-5, 5) * 1_000_000_007),
                1 => Val::F64(self.float(false)),
                2 => Val::str(&self.ident()),
                3 => Val::Bool(self.rng.chance(0.5)),
                _ => Val::Char('λ'),
            },
            TyKind::Range { base, lo, hi } => {
                let (lo, hi) = (f64::from_bits(lo), f64::from_bits(hi));
                match ck.types.kind(base) {
                    TyKind::Int(_) => {
                        let span = (hi - lo) as i64 + 1;
                        Val::Int(match self.rng.int(0, 3) {
                            0 => lo as i64,
                            1 => hi as i64,
                            _ => lo as i64 + self.rng.int(0, span - 1),
                        })
                    }
                    _ => Val::F64(match self.rng.int(0, 3) {
                        0 => lo,
                        1 => hi,
                        2 => -0.0f64.max(lo).min(hi),
                        _ => self.rng.between(lo, hi),
                    }),
                }
            }
            other => panic!("no generator for {other:?}"),
        }
    }
}

const PROBES: &[&str] = &["pr", "pu", "pt", "ps", "pl", "pe", "pempty"];

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// Differential: run with `RFB_OUT=/path` here and in a worktree at the parent, then diff the files.
#[test]
fn dump_bytes_of_generated_values() {
    let c = checked(SRC);
    let mut out = String::new();
    for p in PROBES {
        let ty = param_ty(&c, p);
        for seed in 0..1500 {
            let v = G::new(&c, seed).value(ty, 0);
            out.push_str(&format!("{p} {seed} {}\n", hex(&encode(&c, ty, &v).unwrap())));
        }
    }
    if let Ok(path) = std::env::var("RFB_OUT") {
        std::fs::write(path, out).unwrap();
    }
}

/// decode(encode(v)) re-encodes to the same bytes, and a ranged number stays at its bounds.
#[test]
fn round_trip_is_bitwise_over_names_ranges_entries() {
    let c = checked(SRC);
    for p in PROBES {
        let ty = param_ty(&c, p);
        for seed in 0..1500 {
            let v = G::new(&c, seed).value(ty, 0);
            let b = encode(&c, ty, &v).unwrap();
            let back = decode(&c, ty, &b).unwrap_or_else(|e| panic!("{p} #{seed}: {e}"));
            assert_eq!(encode(&c, ty, &back).unwrap(), b, "{p} #{seed}");
            assert_eq!(back.show(), v.show(), "{p} #{seed}");
        }
    }
}

/// Canonical both ways: whatever decode accepts re-encodes to the very bytes (so there is one
/// form per value), over single-byte mutations, truncations and appends of canonical bytes.
#[test]
fn decode_accepts_only_what_encode_writes() {
    let c = checked(SRC);
    let mut rng = Rng::new(99);
    let mut accepted = 0;
    for p in PROBES {
        let ty = param_ty(&c, p);
        for seed in 0..300 {
            let v = G::new(&c, seed).value(ty, 0);
            let b = encode(&c, ty, &v).unwrap();
            let mut cases: Vec<Vec<u8>> = Vec::new();
            for _ in 0..40 {
                let mut m = b.clone();
                let i = rng.int(0, m.len() as i64 - 1) as usize;
                m[i] = rng.next_u32() as u8;
                cases.push(m);
            }
            cases.push(b[..b.len() - 1].to_vec());
            let mut app = b.clone();
            app.push(0);
            cases.push(app);
            for m in cases {
                if let Ok(back) = decode(&c, ty, &m) {
                    accepted += 1;
                    assert_eq!(encode(&c, ty, &back).unwrap(), m, "{p} #{seed}: non-canonical accepted");
                }
            }
        }
    }
    assert!(accepted > 0);
}

/// Exhaustive: every byte value at every payload position of a small value.
#[test]
fn decode_every_single_byte_substitution_is_canonical_or_refused() {
    let c = checked(SRC);
    for (p, v) in [("pt", Val::str("a")), ("ps", Val::Int(3)), ("pl", Val::F64(-0.0))] {
        let ty = param_ty(&c, p);
        let b = encode(&c, ty, &v).unwrap();
        for i in 0..b.len() {
            for x in 0..=255u8 {
                let mut m = b.clone();
                m[i] = x;
                if let Ok(back) = decode(&c, ty, &m) {
                    assert_eq!(encode(&c, ty, &back).unwrap(), m, "{p} byte {i}={x}");
                }
            }
        }
    }
}

/// Range bounds: both ends, -0 at a bound of 0, and an int whose f64 rounds into the range.
#[test]
fn range_edges() {
    let c = checked(
        "type Big = int in -2147483648...2147483647\ntype Z = f64 in 0...1\nfn pb(x: Big) -> Big { return x }\nfn pz(x: Z) -> Z { return x }\n",
    );
    let zt = param_ty(&c, "pz");
    for x in [0.0, -0.0, 1.0, f64::from_bits(1), 1.0 - f64::EPSILON / 2.0] {
        let b = encode(&c, zt, &Val::F64(x)).unwrap();
        let back = decode(&c, zt, &b).unwrap();
        assert_eq!(back.show(), Val::F64(x).show());
    }
    for x in [1.0 + f64::EPSILON, -f64::from_bits(1)] {
        let b = encode(&c, zt, &Val::F64(x)).unwrap();
        assert!(decode(&c, zt, &b).is_err(), "{x}");
    }
    let bt = param_ty(&c, "pb");
    for (n, ok) in [(i32::MIN as i64, true), (i32::MAX as i64, true)] {
        let b = encode(&c, bt, &Val::Int(n)).unwrap();
        assert_eq!(decode(&c, bt, &b).is_ok(), ok, "{n}");
    }
}

/// A deep value encodes without recursion (on a 256 KiB stack).
#[test]
fn a_deep_value_encodes_iteratively() {
    let h = std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(move || {
            let c = checked("record Chain { next: Chain?, n: int }\nfn pc(x: Chain) -> Chain { return x }\n");
            let ty = param_ty(&c, "pc");
            let TyKind::Record(d) = c.types.kind(ty).clone() else {
                panic!()
            };
            let mut v = Val::None;
            for i in 0..100_000 {
                v = Val::Record(Rc::new(Rec {
                    decl: d,
                    index: 0,
                    fields: vec![v, Val::Int(i)],
                }));
            }
            let b = encode(&c, ty, &v).unwrap();
            std::mem::forget(v);
            b.len()
        })
        .unwrap();
    assert!(h.join().unwrap() > 100_000);
}

/// Non-minimal LEB128 lengths, an overlong 10-byte length, bad bool/option bytes and bad UTF-8
/// are refused (one form per value).
#[test]
fn decode_refuses_non_minimal_forms() {
    let c = checked(
        "fn pe(x: [[int]]) -> [[int]] { return x }\nfn pb(x: [bool?]) -> [bool?] { return x }\nfn ps(x: String) -> String { return x }\nfn pc(x: Char) -> Char { return x }\n",
    );
    let ty = param_ty(&c, "pe");
    let base = encode(&c, ty, &Val::list(vec![])).unwrap();
    let head = &base[..base.len() - 1];
    for tail in [
        &[0x80u8, 0x00][..],
        &[0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x00],
        &[0xff; 11],
    ] {
        let mut m = head.to_vec();
        m.extend_from_slice(tail);
        assert!(decode(&c, ty, &m).is_err(), "{tail:?}");
    }
    let ty = param_ty(&c, "pb");
    let base = encode(&c, ty, &Val::list(vec![Val::Bool(true)])).unwrap();
    let mut m = base.clone();
    *m.last_mut().unwrap() = 2;
    assert!(decode(&c, ty, &m).is_err());
    let ty = param_ty(&c, "ps");
    let mut m = encode(&c, ty, &Val::str("a")).unwrap();
    *m.last_mut().unwrap() = 0xff;
    assert!(decode(&c, ty, &m).is_err());
    let ty = param_ty(&c, "pc");
    let mut m = encode(&c, ty, &Val::Char('a')).unwrap();
    let n = m.len();
    m[n - 3..].copy_from_slice(&[0x00, 0xd8, 0x00]);
    m[n - 4] = 0x00;
    assert!(decode(&c, ty, &m).is_err(), "a surrogate is not a Char");
}

/// A kind's schema name depends on every file of the program, imported by the kind's users or
/// not: a helper file's private `name Tag` changes the bytes (so the hash) of main's `Tag`.
#[test]
#[ignore = "red probe for A3xl7c: kind_name qualifies a spelling shared with any file of the program, even a private kind nothing imports"]
fn red_probe_a_private_kind_of_a_helper_file_changes_the_bytes_of_an_unrelated_kind() {
    let main = "bench 1\nuse \"h.bench\" { helper }\nname Tag\nfn pt(x: Tag) -> Tag { return x }\nfn q() -> int { return helper() }\n";
    let plain =
        bench_check::MemorySources::new().with_file("h.bench", "bench 1\npub fn helper() -> int { return 1 }\n");
    let alone = bench_check::check("main.bench", main, &plain);
    assert!(alone.ok(), "{:?}", alone.diagnostics);
    let priv_src = bench_check::MemorySources::new()
        .with_file("h.bench", "bench 1\nname Tag\npub fn helper() -> int { return 1 }\n");
    let with_private = bench_check::check("main.bench", main, &priv_src);
    assert!(with_private.ok(), "{:?}", with_private.diagnostics);
    let a = encode(&alone, param_ty(&alone, "pt"), &Val::str("x")).unwrap();
    let b = encode(&with_private, param_ty(&with_private, "pt"), &Val::str("x")).unwrap();
    assert_eq!(
        a, b,
        "main's Tag is unrelated to the helper's private Tag; its bytes should not change"
    );
}
