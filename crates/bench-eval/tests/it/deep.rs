//! `[guarantee.runs]`: no operation recurses on a value's depth. Chains built 2,000,000 deep (the
//! step budget's reach is 10,000,000) are built, compared, printed, hashed and dropped on a
//! 1 MiB thread; none of it may overflow the native stack.

use crate::common;

use bench_eval::json::val_to_json;
use bench_eval::{Budget, Key, Outcome, Program, Val, same_value_zero, val_eq};
use wb_base::OrderedMap;

const DEEP: i64 = 2_000_000;

fn on_1_mib<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    std::thread::Builder::new()
        .stack_size(1 << 20)
        .spawn(f)
        .expect("spawn")
        .join()
        .expect("the interpreter overflowed the stack or panicked")
}

/// Builds the chain `build(DEEP)` twice in one program, hands both to `check`, and drops them.
fn twice(src: &'static str, check: impl FnOnce(&Val, &Val) + Send + 'static) {
    on_1_mib(move || {
        let c = common::checked(src);
        let mut p = Program::new(&c, Budget::default()).expect("new");
        let mut build = || match p.call("build", vec![Val::Int(DEEP)]) {
            Ok(Outcome::Value(v)) => v,
            other => panic!("{other:?}"),
        };
        let (a, b) = (build(), build());
        check(&a, &b);
    });
}

fn all_operations(a: &Val, b: &Val, shown_len: usize) {
    assert!(val_eq(a, b));
    assert!(same_value_zero(a, b));
    assert_eq!(a.show().len(), shown_len);
    // Hashing and key equality: the chain as a set member, twice.
    let mut set: OrderedMap<Key, ()> = OrderedMap::new();
    set.insert(Key(a.clone()), ());
    set.insert(Key(b.clone()), ());
    assert_eq!(set.len(), 1);
}

const RECORD_CHAIN: &str = "record N { next: N? }\nfn build(k: int) -> N { var n = N(next: none)\nfor i in 0 ..< k { n = N(next: n) }\nreturn n }";

#[test]
#[ignore = "prerelease"]
fn a_deep_record_chain_is_built_compared_printed_hashed_and_dropped() {
    // `{{{...none...}}}`: two braces per link and the innermost's `none`.
    twice(RECORD_CHAIN, |a, b| all_operations(a, b, 2 * (DEEP as usize + 1) + 4));
}

#[test]
#[ignore = "prerelease"]
fn a_deep_chain_through_lists_maps_and_sets_is_safe_too() {
    twice(
        "record L { kids: [L] }\nfn build(k: int) -> L { var n = L(kids: [])\nfor i in 0 ..< k { n = L(kids: [n]) }\nreturn n }",
        |a, b| {
            assert!(val_eq(a, b));
            assert!(same_value_zero(a, b));
            assert!(!a.show().is_empty());
            let mut set: OrderedMap<Key, ()> = OrderedMap::new();
            set.insert(Key(a.clone()), ());
            set.insert(Key(b.clone()), ());
            assert_eq!(set.len(), 1);
        },
    );
    twice(
        "record M { kids: [String: M] }\nfn build(k: int) -> M { var n = M(kids: [])\nfor i in 0 ..< k { n = M(kids: [\"a\": n]) }\nreturn n }",
        |a, b| {
            assert!(val_eq(a, b));
            assert!(!a.show().is_empty());
            let mut set: OrderedMap<Key, ()> = OrderedMap::new();
            set.insert(Key(a.clone()), ());
            set.insert(Key(b.clone()), ());
            assert_eq!(set.len(), 1);
        },
    );
}

#[test]
fn a_deep_chain_of_different_ends_is_not_equal() {
    on_1_mib(|| {
        let c = common::checked(
            "record N { next: N?, tag: int }\nfn build(k: int, tag: int) -> N { var n = N(next: none, tag: tag)\nfor i in 0 ..< k { n = N(next: n, tag: 0) }\nreturn n }",
        );
        let mut p = Program::new(&c, Budget::default()).expect("new");
        let mut build = |tag| match p.call("build", vec![Val::Int(DEEP), Val::Int(tag)]) {
            Ok(Outcome::Value(v)) => v,
            other => panic!("{other:?}"),
        };
        let (a, b) = (build(1), build(2));
        assert!(!val_eq(&a, &b));
        assert!(!same_value_zero(&a, &b));
    });
}

#[test]
fn a_program_builds_compares_and_drops_a_deep_chain_itself() {
    let src = format!(
        "{RECORD_CHAIN}\nfn main() -> bool {{ let a = build({DEEP})\nlet b = build({DEEP})\nlet same = a == b\nvar keep = [a]\nkeep = []\nreturn same }}"
    );
    assert_eq!(on_1_mib(move || common::show(&src)), "true");
}

#[test]
fn a_deep_value_is_beyond_json_and_says_so_instead_of_overflowing() {
    on_1_mib(|| {
        let c = common::checked(RECORD_CHAIN);
        let mut p = Program::new(&c, Budget::default()).expect("new");
        let sig = p.signature("build").expect("build");
        let Ok(Outcome::Value(v)) = p.call("build", vec![Val::Int(DEEP)]) else {
            panic!("build")
        };
        let err = val_to_json(&c, sig.ret, &v).expect_err("deeper than JSON holds");
        assert!(err.contains("256"), "{err}");
        // Just inside the limit it converts.
        let Ok(Outcome::Value(v)) = p.call("build", vec![Val::Int(100)]) else {
            panic!("build")
        };
        assert!(val_to_json(&c, sig.ret, &v).is_ok());
    });
}
