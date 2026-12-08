//! The key hash against SameValueZero: values bench-rt calls equal as keys hash alike (`nan`
//! whatever its bits, `-0` and `0`, inside records, lists, tuples, optionals, unions, boxes and a
//! typed name's `int` and `float`), values it calls different mostly do not, and a 100,000-deep
//! value hashes on a 256 KiB thread.

use bench_check::{DeclRef, FileId};
use bench_ir::{Case, Field, FloatTy, IntTy, Program, TypeId, TypeTable};
use bench_lir::codec::Codec;
use bench_lir::lower::probe_key_hash;
use bench_lir::{Const, FuncId, Machine, NoImports, Returned, layout};
use bench_rt::{Budget, Rec, Val, same_value_zero};
use std::rc::Rc;

fn decl(i: u32) -> DeclRef {
    DeclRef {
        file: FileId(0),
        index: i,
    }
}

struct Probe {
    ir: Program,
    ty: TypeId,
    prog: bench_lir::Program,
    f: FuncId,
}

fn probe(build: impl FnOnce(&mut TypeTable) -> TypeId) -> Probe {
    let mut ir = Program::default();
    let ty = build(&mut ir.types);
    let (prog, f) = probe_key_hash(&ir, ty).expect("a type that hashes");
    assert!(bench_lir::verify::verify(&prog).is_empty());
    Probe { ir, ty, prog, f }
}

impl Probe {
    fn hash(&self, v: &Val) -> u32 {
        let mut m = Machine::new(&self.prog);
        m.begin(Budget {
            steps: 100_000_000,
            depth: 100,
            cells: 100_000_000,
        });
        let size = layout(&self.ir.types, self.ty).unwrap().size;
        let at = m.region_mut().chunk(size + 16).unwrap();
        let codec = Codec {
            types: &self.ir.types,
            params: &[],
        };
        codec.write(&mut m, self.ty, v, at).expect("written");
        let r = m.call(self.f, &[Const::I32(at as i32)], &mut NoImports);
        match r {
            Ok(Returned::Value(x)) => match x[..] {
                [Const::I32(h)] => h as u32,
                _ => panic!("{x:?}"),
            },
            other => panic!("{other:?}"),
        }
    }

    /// Equal under SameValueZero: the hashes agree. Different: they are not required to differ,
    /// but across this suite's few values a collision would be a poor hash.
    fn agrees(&self, a: &Val, b: &Val) {
        assert!(same_value_zero(a, b), "{a:?} and {b:?} are meant to be equal keys");
        assert_eq!(self.hash(a), self.hash(b), "{a:?} vs {b:?}");
    }
    fn differs(&self, a: &Val, b: &Val) {
        assert!(!same_value_zero(a, b), "{a:?} and {b:?} are meant to be different keys");
        assert_ne!(self.hash(a), self.hash(b), "{a:?} vs {b:?}");
    }
}

fn f(x: f64) -> Val {
    Val::F64(x)
}
fn s(x: &str) -> Val {
    Val::str(x)
}
fn list(xs: Vec<Val>) -> Val {
    Val::list(xs)
}
fn quiet_nans() -> Vec<f64> {
    vec![
        f64::NAN,
        f64::from_bits(0x7ff8_0000_0000_0001),
        f64::from_bits(0xfff8_0000_0000_0000),
        f64::from_bits(0x7ff0_0000_0000_0001),
        -f64::NAN,
    ]
}

#[test]
fn floats_hash_by_value_with_every_nan_one_and_both_zeros_one() {
    let p = probe(|t| t.float(FloatTy::F64));
    for x in quiet_nans() {
        for y in quiet_nans() {
            p.agrees(&f(x), &f(y));
        }
    }
    p.agrees(&f(0.0), &f(-0.0));
    p.differs(&f(1.0), &f(2.0));
    p.differs(&f(1.0), &f(f64::NAN));
    p.differs(&f(0.0), &f(f64::NAN));
    p.differs(&f(f64::INFINITY), &f(f64::NEG_INFINITY));
}

#[test]
fn lists_tuples_and_strings_hash_by_content_in_order() {
    let lf = probe(|t| {
        let x = t.float(FloatTy::F64);
        t.list(x, None)
    });
    lf.agrees(&list(vec![f(f64::NAN), f(0.0)]), &list(vec![f(-f64::NAN), f(-0.0)]));
    lf.differs(&list(vec![]), &list(vec![f(0.0)]));
    lf.differs(&list(vec![f(1.0), f(2.0)]), &list(vec![f(2.0), f(1.0)]));
    let ls = probe(|t| {
        let x = t.str_();
        t.list(x, None)
    });
    ls.agrees(&list(vec![s("a"), s("")]), &list(vec![s("a"), s("")]));
    ls.differs(&list(vec![s("a"), s("b")]), &list(vec![s("ab"), s("")]));
    ls.differs(&list(vec![s("")]), &list(vec![]));
    let ll = probe(|t| {
        let i = t.int(IntTy::I32);
        let l = t.list(i, None);
        t.list(l, None)
    });
    let ints = |xs: &[i64]| list(xs.iter().map(|x| Val::Int(*x)).collect());
    ll.agrees(&list(vec![ints(&[1]), ints(&[])]), &list(vec![ints(&[1]), ints(&[])]));
    ll.differs(&list(vec![ints(&[1]), ints(&[])]), &list(vec![ints(&[]), ints(&[1])]));
    ll.differs(&list(vec![ints(&[1, 2])]), &list(vec![ints(&[1]), ints(&[2])]));
    let tup = probe(|t| {
        let (a, b) = (t.str_(), t.float(FloatTy::F64));
        t.tuple(vec![a, b])
    });
    let pair = |a: &str, b: f64| Val::Tuple(Rc::new(vec![s(a), f(b)]));
    tup.agrees(&pair("k", f64::NAN), &pair("k", -f64::NAN));
    tup.agrees(&pair("k", 0.0), &pair("k", -0.0));
    tup.differs(&pair("k", 1.0), &pair("j", 1.0));
}

#[test]
fn records_optionals_and_unions_hash_by_their_fields() {
    let rec = |decl: DeclRef, fields: Vec<Val>| Val::Record(Rc::new(Rec { decl, index: 0, fields }));
    let case = |decl: DeclRef, index: u32, fields: Vec<Val>| Val::Case(Rc::new(Rec { decl, index, fields }));
    let r = probe(|t| {
        let (x, k) = (t.float(FloatTy::F64), t.str_());
        let xs = t.list(x, None);
        let r = t.declare_record(decl(0), "R");
        t.define_record(r, vec![Field::new("x", x), Field::new("k", k), Field::new("xs", xs)]);
        r
    });
    let v = |x: f64, k: &str, xs: Vec<f64>| rec(decl(0), vec![f(x), s(k), list(xs.into_iter().map(f).collect())]);
    r.agrees(&v(f64::NAN, "a", vec![0.0]), &v(-f64::NAN, "a", vec![-0.0]));
    r.differs(&v(1.0, "a", vec![]), &v(1.0, "b", vec![]));
    r.differs(&v(1.0, "a", vec![1.0]), &v(1.0, "a", vec![]));
    let o = probe(|t| {
        let x = t.float(FloatTy::F64);
        let l = t.list(x, None);
        t.opt(l)
    });
    o.agrees(&Val::None, &Val::None);
    o.agrees(&list(vec![f(f64::NAN)]), &list(vec![f(-f64::NAN)]));
    o.differs(&Val::None, &list(vec![]));
    let u = probe(|t| {
        let (x, k) = (t.float(FloatTy::F64), t.str_());
        let u = t.declare_union(decl(1), "U");
        t.define_cases(
            u,
            vec![
                Case::new("a", vec![]),
                Case::new("b", vec![Field::new("x", x)]),
                Case::new("c", vec![Field::new("k", k), Field::new("x", x)]),
            ],
        );
        u
    });
    u.agrees(&case(decl(1), 0, vec![]), &case(decl(1), 0, vec![]));
    u.agrees(
        &case(decl(1), 1, vec![f(f64::NAN)]),
        &case(decl(1), 1, vec![f(-f64::NAN)]),
    );
    u.agrees(
        &case(decl(1), 2, vec![s("k"), f(0.0)]),
        &case(decl(1), 2, vec![s("k"), f(-0.0)]),
    );
    u.differs(&case(decl(1), 0, vec![]), &case(decl(1), 1, vec![f(0.0)]));
    u.differs(&case(decl(1), 1, vec![f(1.0)]), &case(decl(1), 2, vec![s(""), f(1.0)]));
}

#[test]
fn a_typed_names_int_and_float_are_different_keys() {
    let n = probe(|t| {
        let (i, fl, st, b, c) = (t.int(IntTy::I32), t.float(FloatTy::F64), t.str_(), t.bool_(), t.char_());
        let u = t.declare_union(decl(2), "name.Value");
        let names = bench_ir::types::NAME_VALUE_CASES;
        let tys = [i, fl, st, b, c];
        t.define_cases(
            u,
            names
                .iter()
                .zip(tys)
                .map(|(n, ty)| Case::new(n, vec![Field::new("v", ty)]))
                .collect(),
        );
        u
    });
    // An int and a float of one value are never equal (`[typed.value]`), so they are two keys;
    // they may hash alike, as bench-rt's do.
    assert!(!same_value_zero(&Val::Int(1), &f(1.0)));
    assert!(!same_value_zero(&Val::Int(0), &f(-0.0)));
    n.agrees(&Val::Int(1), &Val::Int(1));
    n.agrees(&f(0.0), &f(-0.0));
    n.agrees(&f(f64::NAN), &f(-f64::NAN));
    n.agrees(&s("x"), &s("x"));
    n.differs(&Val::Int(1), &f(2.0));
    n.differs(&s("1"), &Val::Int(1));
    n.differs(&Val::Bool(true), &Val::Int(1));
    n.differs(&Val::Char('a'), &s("a"));
}

#[test]
fn a_boxed_value_hashes_by_content_and_a_deep_one_on_a_small_stack() {
    let l = probe(|t| {
        let x = t.float(FloatTy::F64);
        let u = t.declare_union(decl(3), "L");
        t.define_cases(
            u,
            vec![
                Case::new("nil", vec![]),
                Case::new("cons", vec![Field::new("h", x), Field::new("t", u)]),
            ],
        );
        u
    });
    let mk = |n: usize, last: f64| {
        let nil = Val::Case(Rc::new(Rec {
            decl: decl(3),
            index: 0,
            fields: vec![],
        }));
        let mut v = Val::Case(Rc::new(Rec {
            decl: decl(3),
            index: 1,
            fields: vec![f(last), nil],
        }));
        for _ in 0..n {
            v = Val::Case(Rc::new(Rec {
                decl: decl(3),
                index: 1,
                fields: vec![f(1.0), v],
            }));
        }
        v
    };
    l.agrees(&mk(3, f64::NAN), &mk(3, -f64::NAN));
    l.agrees(&mk(3, 0.0), &mk(3, -0.0));
    l.differs(&mk(3, 1.0), &mk(4, 1.0));
    l.differs(&mk(3, 1.0), &mk(3, 2.0));
    let (a, b, c) = std::thread::Builder::new()
        .stack_size(256 << 10)
        .spawn(move || {
            (
                l.hash(&mk(100_000, f64::NAN)),
                l.hash(&mk(100_000, -f64::NAN)),
                l.hash(&mk(100_000, 1.0)),
            )
        })
        .unwrap()
        .join()
        .unwrap();
    assert_eq!(a, b);
    assert_ne!(a, c);
}

// ---- equality probes: the compare against bench-rt's `val_eq` and `same_value_zero` ----

struct EqProbe {
    ir: Program,
    ty: TypeId,
    ieee: (bench_lir::Program, FuncId),
    zero: (bench_lir::Program, FuncId),
}

fn eq_probe(build: impl FnOnce(&mut TypeTable) -> TypeId) -> EqProbe {
    let mut ir = Program::default();
    let ty = build(&mut ir.types);
    let ieee = bench_lir::lower::probe_eq(&ir, ty, false).expect("a type that compares");
    let zero = bench_lir::lower::probe_eq(&ir, ty, true).expect("a type that compares");
    assert!(bench_lir::verify::verify(&ieee.0).is_empty());
    EqProbe { ir, ty, ieee, zero }
}

impl EqProbe {
    fn run(&self, which: &(bench_lir::Program, FuncId), a: &Val, b: &Val) -> bool {
        let mut m = Machine::new(&which.0);
        m.begin(Budget {
            steps: 100_000_000,
            depth: 100,
            cells: 100_000_000,
        });
        let size = layout(&self.ir.types, self.ty).unwrap().size;
        let (pa, pb) = (
            m.region_mut().chunk(size + 16).unwrap(),
            m.region_mut().chunk(size + 16).unwrap(),
        );
        let codec = Codec {
            types: &self.ir.types,
            params: &[],
        };
        codec.write(&mut m, self.ty, a, pa).expect("written");
        codec.write(&mut m, self.ty, b, pb).expect("written");
        match m.call(which.1, &[Const::I32(pa as i32), Const::I32(pb as i32)], &mut NoImports) {
            Ok(Returned::Value(x)) => x == vec![Const::I32(1)],
            other => panic!("{other:?}"),
        }
    }

    /// Every pair of `vals`, both modes, against bench-rt.
    fn all_pairs_agree(&self, vals: &[Val]) {
        for a in vals {
            for b in vals {
                assert_eq!(self.run(&self.ieee, a, b), bench_rt::val_eq(a, b), "== {a:?} {b:?}");
                assert_eq!(self.run(&self.zero, a, b), same_value_zero(a, b), "SVZ {a:?} {b:?}");
            }
        }
    }
}

fn name_value_type(t: &mut TypeTable) -> TypeId {
    let (i, fl, st, b, c) = (t.int(IntTy::I32), t.float(FloatTy::F64), t.str_(), t.bool_(), t.char_());
    let u = t.declare_union(decl(2), "name.Value");
    let tys = [i, fl, st, b, c];
    t.define_cases(
        u,
        bench_ir::types::NAME_VALUE_CASES
            .iter()
            .zip(tys)
            .map(|(n, ty)| Case::new(n, vec![Field::new("v", ty)]))
            .collect(),
    );
    u
}

#[test]
fn a_typed_names_values_compare_as_bench_rt_compares_them() {
    let p = eq_probe(name_value_type);
    p.all_pairs_agree(&[
        Val::Int(1),
        Val::Int(2),
        Val::Int(0),
        f(1.0),
        f(2.5),
        f(0.0),
        f(-0.0),
        f(f64::NAN),
        s("1"),
        s(""),
        Val::Bool(true),
        Val::Bool(false),
        Val::Char('a'),
        Val::Char('b'),
    ]);
    let l = eq_probe(|t| {
        let v = name_value_type(t);
        t.list(v, None)
    });
    l.all_pairs_agree(&[
        list(vec![]),
        list(vec![Val::Int(1)]),
        list(vec![f(1.0)]),
        list(vec![f(f64::NAN)]),
        list(vec![Val::Int(1), s("a")]),
        list(vec![f(1.0), s("a")]),
    ]);
}

#[test]
fn records_lists_and_optionals_of_floats_compare_in_both_modes_as_bench_rt_does() {
    let p = eq_probe(|t| {
        let (x, k) = (t.float(FloatTy::F64), t.str_());
        let xs = t.list(x, None);
        let r = t.declare_record(decl(0), "R");
        t.define_record(r, vec![Field::new("x", x), Field::new("k", k), Field::new("xs", xs)]);
        t.opt(r)
    });
    let rec = |x: f64, k: &str, xs: Vec<f64>| {
        Val::Record(Rc::new(Rec {
            decl: decl(0),
            index: 0,
            fields: vec![f(x), s(k), list(xs.into_iter().map(f).collect())],
        }))
    };
    p.all_pairs_agree(&[
        Val::None,
        rec(1.0, "a", vec![]),
        rec(1.0, "a", vec![f64::NAN]),
        rec(f64::NAN, "a", vec![]),
        rec(0.0, "a", vec![0.0]),
        rec(-0.0, "a", vec![-0.0]),
        rec(1.0, "b", vec![]),
    ]);
}
