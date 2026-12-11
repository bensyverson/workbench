//! `==`, SameValueZero and hashing over values that share nodes: linear in the distinct nodes,
//! and exact about `nan` (a value holding one is not equal to itself under IEEE).

use bench_check::{DeclRef, FileId};
use bench_rt::{Key, Rec, Val, same_value_zero, val_eq};
use std::hash::{Hash, Hasher};
use std::rc::Rc;
use std::time::{Duration, Instant};
use wb_base::OrderedMap;

fn h(v: &Val) -> u64 {
    let mut s = std::collections::hash_map::DefaultHasher::new();
    Key(v.clone()).hash(&mut s);
    s.finish()
}

fn decl() -> DeclRef {
    DeclRef {
        file: FileId(0),
        index: 0,
    }
}

fn pair(a: Val, b: Val) -> Val {
    Val::Record(Rc::new(Rec {
        decl: decl(),
        index: 0,
        fields: vec![a, b],
    }))
}

/// A doubling DAG: `k` levels, each holding the one below twice, over `leaf`. 2^k paths, k + 1 nodes.
fn dag(k: usize, leaf: Val) -> Val {
    (0..k).fold(leaf, |n, _| pair(n.clone(), n))
}

const FAST: Duration = Duration::from_millis(100);

#[test]
fn timed_a_doubling_dag_compares_and_hashes_in_linear_time_both_ways() {
    for z in [false, true] {
        let (a, b) = (dag(48, Val::Int(1)), dag(48, Val::Int(1)));
        let t = Instant::now();
        let eq = |x: &Val, y: &Val| if z { same_value_zero(x, y) } else { val_eq(x, y) };
        assert!(eq(&a, &b), "separately built, z={z}");
        assert!(eq(&a, &a), "one node twice, z={z}");
        assert_eq!(h(&a), h(&b));
        assert!(t.elapsed() < FAST, "{:?}", t.elapsed());
        // A difference at the bottom is found without walking every path.
        let c = dag(48, Val::Int(2));
        let t = Instant::now();
        assert!(!eq(&a, &c), "z={z}");
        assert_ne!(h(&a), h(&c));
        assert!(t.elapsed() < FAST, "{:?}", t.elapsed());
    }
}

#[test]
fn timed_a_nan_inside_makes_a_value_unequal_to_itself_even_through_one_shared_pointer() {
    let leaf = Val::list(vec![Val::F64(f64::NAN)]);
    let shared = pair(leaf.clone(), leaf);
    // The very same Rc on both sides: IEEE `==` still says no, SameValueZero says yes.
    assert!(!val_eq(&shared, &shared));
    assert!(same_value_zero(&shared, &shared));
    let twin = shared.clone();
    assert!(!val_eq(&shared, &twin));
    // At the bottom of a doubling DAG too, and fast.
    let deep = dag(48, Val::F64(f64::NAN));
    let t = Instant::now();
    assert!(!val_eq(&deep, &deep));
    assert!(same_value_zero(&deep, &deep));
    assert_eq!(h(&deep), h(&dag(48, Val::F64(f64::from_bits(0x7ff8_0000_0000_0001)))));
    assert!(t.elapsed() < FAST, "{:?}", t.elapsed());
    // A value with no `nan` is equal to itself through one pointer.
    assert!(val_eq(&dag(48, Val::F64(1.5)), &dag(48, Val::F64(1.5))));
    // `[nan] == [nan]` is false, as the design's Comparisons section says.
    let l = Val::list(vec![Val::F64(f64::NAN)]);
    assert!(!val_eq(&l, &l.clone()));
}

#[test]
fn timed_equal_values_hash_alike_across_shared_and_unshared_builds() {
    // The same structure built with sharing and without.
    let shared = {
        let x = Val::list(vec![Val::Int(1), Val::F64(-0.0)]);
        pair(x.clone(), x)
    };
    let fresh = pair(
        Val::list(vec![Val::Int(1), Val::F64(0.0)]),
        Val::list(vec![Val::Int(1), Val::F64(0.0)]),
    );
    assert!(same_value_zero(&shared, &fresh));
    assert_eq!(h(&shared), h(&fresh));
    // An int and a float of one value are never equal (`[num.compare-types]`; they were before
    // Ben's 2026-12-05 ruling), inside a structure too.
    assert!(!same_value_zero(&Val::Int(7), &Val::F64(7.0)));
    assert!(!same_value_zero(
        &Val::list(vec![Val::Int(1)]),
        &Val::list(vec![Val::F64(1.0)])
    ));
    // Equal as SameValueZero inside map keys and set members that are themselves shared.
    let key = dag(30, Val::F64(7.0));
    let mut m: OrderedMap<Key, Val> = OrderedMap::new();
    m.insert(Key(key.clone()), Val::Int(1));
    let t = Instant::now();
    assert!(m.contains_key(&Key(dag(30, Val::F64(7.0)))));
    assert!(!m.contains_key(&Key(dag(30, Val::Int(7)))));
    assert!(t.elapsed() < FAST, "{:?}", t.elapsed());
    // Different structure hashes apart.
    assert_ne!(
        h(&pair(Val::Int(1), pair(Val::Int(2), Val::Int(3)))),
        h(&pair(pair(Val::Int(1), Val::Int(2)), Val::Int(3)))
    );
}

#[test]
fn timed_a_dag_of_maps_and_sets_is_linear_too() {
    let mut v = Val::Int(0);
    for _ in 0..40 {
        let mut m: OrderedMap<Key, Val> = OrderedMap::new();
        m.insert(Key(Val::Int(1)), v.clone());
        m.insert(Key(Val::Int(2)), v.clone());
        v = Val::Map(Rc::new(m));
    }
    let t = Instant::now();
    let w = v.clone();
    assert!(val_eq(&v, &w));
    h(&v);
    assert!(t.elapsed() < FAST, "{:?}", t.elapsed());
}

#[test]
fn a_bytes_and_the_u8_list_equal_to_it_hash_alike() {
    for bytes in [vec![], vec![0], vec![1, 2, 255], (0..=255).collect::<Vec<u8>>()] {
        let list = Val::List(Rc::new(bytes.iter().map(|b| Val::Int(i64::from(*b))).collect()));
        let packed = Val::Bytes(Rc::new(bytes));
        assert!(same_value_zero(&list, &packed));
        assert_eq!(h(&list), h(&packed), "{list:?}");
        // and inside another value
        let (a, b) = (pair(list, Val::Int(1)), pair(packed, Val::Int(1)));
        assert_eq!(h(&a), h(&b));
    }
}
