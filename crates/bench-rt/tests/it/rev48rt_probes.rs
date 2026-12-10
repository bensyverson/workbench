//! Probes from the rev48-rt review of commit 7751eda5.

use crate::common;

use bench_check::{Checked, TyId};
use bench_rt::binary::{decode, decode_within, encode};
use bench_rt::json::{json_to_val, val_to_json};
use bench_rt::{Key, Rec, Val, val_eq};
use common::{Gen, checked, param_ty};
use std::hash::{Hash, Hasher};
use std::rc::Rc;
use wb_base::{OrderedMap, parse};

fn no_defaults(_: bench_check::DeclRef, _: bench_syntax::ast::ExprId) -> Result<Val, String> {
    Err("none".into())
}

fn from_json(ck: &Checked, ty: TyId, text: &str) -> Result<Val, String> {
    json_to_val(ck, ty, &parse(text).unwrap(), &mut no_defaults)
}

const SRC: &str = "\
record Unit0 { }
record P { a: int, b: [int] }
fn lists(x: [int]) -> [int] { return x }
fn units(x: [Unit0]) -> [Unit0] { return x }
fn nested(x: [[int]]) -> [[int]] { return x }
fn unit0(x: Unit0) -> Unit0 { return x }
fn p(x: P) -> P { return x }
fn str(x: String) -> String { return x }
";

/// A decoder must accept only bytes an encoder writes: an overlong LEB128 length is not one.
#[test]
fn decoder_refuses_an_overlong_length() {
    let c = checked(SRC);
    let ty = param_ty(&c, "lists");
    let good = encode(&c, ty, &Val::list(vec![])).unwrap();
    let n = good.len();
    assert_eq!(good[n - 1], 0);
    let mut bad = good[..n - 1].to_vec();
    bad.extend([0x80, 0x00]);
    assert!(decode(&c, ty, &bad).is_err(), "0x80 0x00 is an overlong zero");
}

#[test]
fn decoder_refuses_an_overlong_string_length() {
    let c = checked(SRC);
    let ty = param_ty(&c, "str");
    let good = encode(&c, ty, &Val::str("")).unwrap();
    let n = good.len();
    let mut bad = good[..n - 1].to_vec();
    bad.extend([0x80, 0x00]);
    assert!(decode(&c, ty, &bad).is_err());
}

/// A forged length of zero-width items allocates and loops without bound.
#[test]
fn decoder_bounds_a_forged_length_of_zero_width_items() {
    let c = checked(SRC);
    let ty = param_ty(&c, "units");
    let good = encode(&c, ty, &Val::list(vec![])).unwrap();
    let n = good.len();
    let mut forged = good[..n - 1].to_vec();
    // 2^25 items, in 4 bytes: past the 10,000,000 default cells (2^22 is a list a run can build).
    forged.extend([0x80, 0x80, 0x80, 0x10]);
    let t = std::time::Instant::now();
    let r = decode(&c, ty, &forged);
    assert!(
        r.is_err(),
        "decoded {} items from 4 bytes in {:?}",
        1u64 << 25,
        t.elapsed()
    );
}

/// The cell budget counts as a run's charges do: a list item, map entry, set member, byte and
/// code point is a cell; a record, tuple or number is none.
#[test]
fn decoder_counts_cells_as_a_run_charges_them() {
    let c = checked(SRC);
    let ty = param_ty(&c, "units");
    let v = Val::list(
        (0..5)
            .map(|_| {
                Val::Record(Rc::new(Rec {
                    decl: unit_decl(&c),
                    index: 0,
                    fields: vec![],
                }))
            })
            .collect(),
    );
    let bytes = encode(&c, ty, &v).unwrap();
    assert!(decode_within(&c, ty, &bytes, 5).is_ok());
    let e = decode_within(&c, ty, &bytes, 4).unwrap_err();
    assert!(e.contains("cells"), "{e}");
    let s = param_ty(&c, "str");
    let bytes = encode(&c, s, &Val::str("h\u{e9}llo")).unwrap();
    assert!(decode_within(&c, s, &bytes, 5).is_ok(), "five code points, six bytes");
    assert!(decode_within(&c, s, &bytes, 4).is_err());
    let nested = param_ty(&c, "nested");
    let inner = Val::list(vec![Val::Int(1), Val::Int(2)]);
    let bytes = encode(&c, nested, &Val::list(vec![inner.clone(), inner])).unwrap();
    assert!(decode_within(&c, nested, &bytes, 6).is_ok(), "2 lists + 4 ints");
    assert!(decode_within(&c, nested, &bytes, 5).is_err());
    // A forged 2^62 items is refused at once, not looped.
    let ty = param_ty(&c, "units");
    let mut forged = encode(&c, ty, &Val::list(vec![])).unwrap();
    forged.pop();
    forged.extend([0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x40]);
    assert!(decode(&c, ty, &forged).unwrap_err().contains("cells"));
}

fn unit_decl(c: &Checked) -> bench_check::DeclRef {
    match c.types.kind(param_ty(c, "unit0")) {
        bench_check::TyKind::Record(d) => *d,
        _ => unreachable!(),
    }
}

#[test]
fn json_writer_reader_round_trip_minus_zero_and_f32() {
    let c = checked("fn a(x: [f64]) -> [f64] { return x }\nfn b(x: [f32]) -> [f32] { return x }");
    for f in ["a", "b"] {
        let ty = param_ty(&c, f);
        let v = Val::list(vec![
            Val::F64(-0.0),
            Val::F64(0.0),
            Val::F64(f64::NAN),
            Val::F64(f64::INFINITY),
        ]);
        let j = val_to_json(&c, ty, &v).unwrap();
        let text = wb_base::canonical(&j);
        let back = from_json(&c, ty, &text).unwrap();
        assert_eq!(
            encode(&c, ty, &back).unwrap(),
            encode(&c, ty, &v).unwrap(),
            "{f}: {text}"
        );
    }
}

#[test]
fn json_duplicate_object_keys_are_refused_by_the_parser() {
    let e = parse(r#"{"a":1,"a":2,"b":[]}"#).unwrap_err();
    assert!(e.message.contains("duplicate key \"a\""), "{e:?}");
}

#[test]
fn json_refuses_a_fractional_or_huge_int_and_extra_or_missing_fields() {
    let c = checked(SRC);
    let ty = param_ty(&c, "p");
    assert!(from_json(&c, ty, r#"{"a":1.5,"b":[]}"#).is_err());
    assert!(from_json(&c, ty, r#"{"a":2147483648,"b":[]}"#).is_err());
    assert!(from_json(&c, ty, r#"{"a":-2147483649,"b":[]}"#).is_err());
    assert!(from_json(&c, ty, r#"{"a":1,"b":[],"c":1}"#).is_err());
    assert!(from_json(&c, ty, r#"{"a":1}"#).is_err());
    assert!(from_json(&c, ty, r#"{"a":1,"b":[1.0]}"#).is_ok());
    let e = from_json(&c, ty, r#"{"a":1,"b":[true]}"#).unwrap_err();
    assert!(e.starts_with("$.b[0]"), "{e}");
}

// ---- equality and hashing against the plain recursive definitions ----

fn naive_eq(a: &Val, b: &Val, z: bool) -> bool {
    let num = |x: f64, y: f64| x == y || (z && x.is_nan() && y.is_nan());
    match (a, b) {
        (Val::Unit, Val::Unit) | (Val::None, Val::None) => true,
        (Val::Bool(x), Val::Bool(y)) => x == y,
        (Val::Int(x), Val::Int(y)) => x == y,
        (Val::F64(x), Val::F64(y)) => num(*x, *y),
        (Val::Char(x), Val::Char(y)) => x == y,
        (Val::Str(x), Val::Str(y)) => x == y,
        (Val::Bytes(x), Val::Bytes(y)) => x == y,
        (Val::List(x), Val::List(y)) | (Val::Tuple(x), Val::Tuple(y)) => {
            x.len() == y.len() && x.iter().zip(y.iter()).all(|(p, q)| naive_eq(p, q, z))
        }
        (Val::Map(x), Val::Map(y)) => {
            x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| naive_eq(v, w, z)))
        }
        (Val::Set(x), Val::Set(y)) => x.len() == y.len() && x.iter().all(|(k, _)| y.contains_key(k)),
        (Val::Vec(n, x), Val::Vec(m, y)) => n == m && x[..*n as usize].iter().zip(y.iter()).all(|(p, q)| num(*p, *q)),
        (Val::Record(x), Val::Record(y)) | (Val::Case(x), Val::Case(y)) => {
            x.decl == y.decl
                && x.index == y.index
                && x.fields.len() == y.fields.len()
                && x.fields.iter().zip(&y.fields).all(|(p, q)| naive_eq(p, q, z))
        }
        (Val::Enum(d, i), Val::Enum(e, j)) => d == e && i == j,
        _ => false,
    }
}

fn h(v: &Val) -> u64 {
    let mut s = std::collections::hash_map::DefaultHasher::new();
    Key(v.clone()).hash(&mut s);
    s.finish()
}

fn rec(r: &Rec) -> Rc<Rec> {
    Rc::new(Rec {
        decl: r.decl,
        index: r.index,
        fields: r.fields.iter().map(rebuilt).collect(),
    })
}

/// Rebuilds a value with every node fresh (no sharing), maps and sets in reverse order.
fn rebuilt(v: &Val) -> Val {
    match v {
        Val::List(xs) => Val::list(xs.iter().map(rebuilt).collect()),
        Val::Bytes(b) => Val::bytes(b.to_vec()),
        Val::Tuple(xs) => Val::Tuple(Rc::new(xs.iter().map(rebuilt).collect())),
        Val::Map(m) => {
            let mut o: OrderedMap<Key, Val> = OrderedMap::new();
            let es: Vec<_> = m.iter().collect();
            for (k, v) in es.into_iter().rev() {
                o.insert(Key(rebuilt(&k.0)), rebuilt(v));
            }
            Val::Map(Rc::new(o))
        }
        Val::Set(m) => {
            let mut o: OrderedMap<Key, ()> = OrderedMap::new();
            let es: Vec<_> = m.keys().collect();
            for k in es.into_iter().rev() {
                o.insert(Key(rebuilt(&k.0)), ());
            }
            Val::Set(Rc::new(o))
        }
        Val::Record(r) => Val::Record(rec(r)),
        Val::Case(r) => Val::Case(rec(r)),
        other => other.clone(),
    }
}

#[test]
fn eq_and_hash_agree_with_the_plain_definitions_on_generated_values() {
    let c = checked(common::TYPES);
    for probe in common::PROBES {
        let ty = param_ty(&c, probe);
        for seed in 0..300u32 {
            let a = Gen::new(&c, seed).value(ty, 0);
            let b = Gen::new(&c, seed + 7).value(ty, 0);
            let a2 = rebuilt(&a);
            for (x, y) in [(&a, &a), (&a, &a2), (&a, &b), (&b, &a2)] {
                assert_eq!(
                    val_eq(x, y),
                    naive_eq(x, y, false),
                    "{probe} #{seed} ieee {} / {}",
                    x.show(),
                    y.show()
                );
                let z = bench_rt::same_value_zero(x, y);
                assert_eq!(
                    z,
                    naive_eq(x, y, true),
                    "{probe} #{seed} svz {} / {}",
                    x.show(),
                    y.show()
                );
                if z {
                    assert_eq!(h(x), h(y), "{probe} #{seed}: equal values hash alike");
                }
            }
        }
    }
}

#[test]
fn eq_on_a_long_shared_dag_with_nan_matches_the_plain_definition() {
    // 200 shared nodes (past EQ_UNMEMOIZED), nan at the bottom: IEEE unequal to itself, SVZ equal.
    let mut v = Val::list(vec![Val::F64(f64::NAN)]);
    for _ in 0..200 {
        v = Val::list(vec![v.clone(), v.clone()]);
    }
    assert!(!val_eq(&v, &v));
    assert!(bench_rt::same_value_zero(&v, &v));
    let w = Val::Tuple(Rc::new(vec![v.clone(), Val::F64(-0.0)]));
    let w2 = Val::Tuple(Rc::new(vec![v.clone(), Val::F64(0.0)]));
    assert!(bench_rt::same_value_zero(&w, &w2));
    assert!(!val_eq(&w, &w2));
    assert_eq!(h(&w), h(&w2));
}
