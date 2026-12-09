//! Probes from the rev48 review of commit a2b75d72 (leaf u5Q7yA). Two reproduced findings that were
//! filed, not fixed (u4m8j7 and R605Bj); they were these tests' red state and now pass.

use crate::common;

use bench_eval::{Budget, Key, Outcome, Program, RunError, Val, same_value_zero, val_eq};
use std::hash::{Hash, Hasher};
use std::rc::Rc;
use wb_base::OrderedMap;

fn h(v: &Val) -> u64 {
    let mut s = std::collections::hash_map::DefaultHasher::new();
    Key(v.clone()).hash(&mut s);
    s.finish()
}

fn list(xs: Vec<Val>) -> Val {
    Val::List(Rc::new(xs))
}

fn map(entries: Vec<(Val, Val)>) -> Val {
    let mut m: OrderedMap<Key, Val> = OrderedMap::new();
    for (k, v) in entries {
        m.insert(Key(k), v);
    }
    Val::Map(Rc::new(m))
}

fn set(keys: Vec<Val>) -> Val {
    let mut m: OrderedMap<Key, ()> = OrderedMap::new();
    for k in keys {
        m.insert(Key(k), ());
    }
    Val::Set(Rc::new(m))
}

/// Equal under SameValueZero implies equal hash, over nested maps, sets, NaN and -0. An int and a
/// float are never equal (`[num.compare-types]`; they were before Ben's 2026-12-05 ruling).
#[test]
fn equal_values_hash_alike() {
    let nan2 = f64::from_bits(0x7ff8_0000_0000_0001);
    let pairs: Vec<(Val, Val)> = vec![
        (Val::F64(-0.0), Val::F64(0.0)),
        (Val::F64(f64::NAN), Val::F64(nan2)),
        (
            list(vec![Val::F64(f64::NAN), map(vec![(Val::Int(1), Val::F64(-0.0))])]),
            list(vec![Val::F64(nan2), map(vec![(Val::Int(1), Val::F64(0.0))])]),
        ),
        (
            map(vec![
                (Val::str("a"), set(vec![Val::Int(1), Val::Int(2), Val::F64(f64::NAN)])),
                (Val::str("b"), list(vec![])),
            ]),
            map(vec![
                (Val::str("b"), list(vec![])),
                (Val::str("a"), set(vec![Val::F64(nan2), Val::Int(2), Val::Int(1)])),
            ]),
        ),
        (
            list(vec![set(vec![]), map(vec![]), set(vec![Val::Int(1)])]),
            list(vec![set(vec![]), map(vec![]), set(vec![Val::Int(1)])]),
        ),
        (
            map(vec![(
                set(vec![Val::Int(1), Val::Int(2)]),
                map(vec![(Val::Int(1), Val::Int(2))]),
            )]),
            map(vec![(
                set(vec![Val::Int(2), Val::Int(1)]),
                map(vec![(Val::Int(1), Val::Int(2))]),
            )]),
        ),
    ];
    for (a, b) in &pairs {
        assert!(same_value_zero(a, b), "{} vs {}", a.show(), b.show());
        assert_eq!(h(a), h(b), "{} vs {}", a.show(), b.show());
    }
    assert!(!same_value_zero(&Val::Int(3), &Val::F64(3.0)));
    // Distinct structures hash apart (a collision would still be correct, but it would be new).
    let a = list(vec![Val::Int(1), list(vec![Val::Int(2)])]);
    let b = list(vec![list(vec![Val::Int(1)]), Val::Int(2)]);
    assert_ne!(h(&a), h(&b));
    assert_ne!(
        h(&map(vec![(Val::Int(1), Val::Int(2))])),
        h(&map(vec![(Val::Int(2), Val::Int(1))]))
    );
    assert!(!val_eq(&Val::F64(f64::NAN), &Val::F64(f64::NAN)));
}

/// `val_to_json` refuses exactly what JSON's reader would refuse, no earlier and no later.
#[test]
fn json_depth_boundary_is_the_readers() {
    use bench_eval::json::val_to_json;
    let c = common::checked(
        "record N { next: N? }\nfn build(k: int) -> N { var n = N(next: none)\nfor i in 0 ..< k { n = N(next: n) }\nreturn n }",
    );
    let mut p = Program::new(&c, Budget::default()).unwrap();
    let sig = p.signature("build").unwrap();
    for k in 250..260 {
        let Ok(Outcome::Value(v)) = p.call("build", vec![Val::Int(k)]) else {
            panic!()
        };
        match val_to_json(&c, sig.ret, &v) {
            Ok(j) => assert!(
                wb_base::json::parse(&wb_base::json::canonical(&j)).is_ok(),
                "k={k} produced JSON its own reader refuses"
            ),
            // A chain of k records is k + 1 objects deep.
            Err(_) => assert!(k as usize + 1 > wb_base::json::MAX_DEPTH, "k={k} refused early"),
        }
    }
}

/// Dropping frees exactly what is solely owned: nothing leaks, nothing shared is emptied.
#[test]
fn drop_frees_unique_parts_and_keeps_shared_ones() {
    let leaf = Rc::new(vec![Val::Int(7)]);
    let weak = Rc::downgrade(&leaf);
    // A chain 100k deep ending in the leaf, held by two parents.
    let mut chain = Val::List(leaf.clone());
    for _ in 0..100_000 {
        chain = Val::Tuple(Rc::new(vec![chain, Val::Int(1)]));
    }
    drop(leaf);
    let shared = Rc::new(vec![chain]);
    let a = Val::List(shared.clone());
    let b = map(vec![
        (Val::Int(1), Val::List(shared.clone())),
        (Val::Int(2), set(vec![Val::str("k")])),
    ]);
    drop(shared);
    drop(a);
    assert!(
        weak.upgrade().is_some(),
        "the chain was freed while a map still held it"
    );
    let Val::Map(m) = &b else { unreachable!() };
    assert_eq!(m.len(), 2);
    drop(b);
    assert!(weak.upgrade().is_none(), "the chain leaked");
}

/// A library caller who does not move to a bigger thread: plain recursion on a default test
/// thread (2 MiB). The call owns its stack (it runs on a thread sized from its budget), so it
/// traps `depth` where it once overflowed the caller's.
#[test]
fn deep_recursion_on_a_default_thread_traps_depth() {
    let src = "fn f(n: int) -> int { if n <= 0 { return 0 }\nreturn 0 + (0 + (0 + (0 + (0 + (0 + (0 + (0 + (0 + (0 + f(n - 1)))))))))) }\nfn main() -> int { return f(1000000) }";
    let c = common::checked(src);
    let mut p = Program::new(&c, Budget::default()).unwrap();
    match p.call("main", Vec::new()) {
        Err(RunError::Trap(t)) => assert_eq!(t.kind.code(), "depth"),
        other => panic!("{other:?}"),
    }
}

/// A record whose two fields share one child is a DAG, and `==` and hashing once walked it as a
/// tree: 2^k visits for k statements of the program, uncharged to any budget.
#[test]
fn timed_a_doubling_dag_compares_in_linear_time() {
    let src = "record N { a: N?, b: N? }\nfn build(k: int) -> N { var n = N(a: none, b: none)\nfor i in 0 ..< k { n = N(a: n, b: n) }\nreturn n }";
    let c = common::checked(src);
    let mut p = Program::new(&c, Budget::default()).unwrap();
    let mut build = |k| match p.call("build", vec![Val::Int(k)]) {
        Ok(Outcome::Value(v)) => v,
        other => panic!("{other:?}"),
    };
    let (a, b) = (build(24), build(24));
    let t = std::time::Instant::now();
    assert!(val_eq(&a, &b));
    h(&a);
    // About 0.5 s today (16 million nodes, twice); a memoized walk takes microseconds.
    assert!(t.elapsed() < std::time::Duration::from_millis(50), "{:?}", t.elapsed());
}
