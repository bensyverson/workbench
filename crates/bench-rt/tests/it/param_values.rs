//! `Val::Param`, a reference to a top-level param (leaf `BBesb8`): everything that does not resolve
//! params (equality, hashing, `show`, JSON, the binary form) sees the record it copied, and
//! `show_ids` names the param.

use crate::common;

use bench_check::{DeclInfo, TyKind};
use bench_rt::{Key, ParamId, Rec, Val, val_eq};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

const SRC: &str = "let boost = param(10, in: 0...100)\nrecord Cfg { speed: Param<int>, k: int = 1 }\nfn f(c: Cfg) -> int { return c.k }";

fn hash(v: &Val) -> u64 {
    let mut h = DefaultHasher::new();
    Key(v.clone()).hash(&mut h);
    h.finish()
}

/// The `Cfg` type's id and a `Cfg` holding `speed` (a `Param` record of `ParamInt`, plain or a reference).
fn cfg(reference: bool, n: i64) -> (bench_check::Checked, bench_check::TyId, Val) {
    let ck = common::checked(SRC);
    let cfg_ty = common::param_ty(&ck, "f");
    let TyKind::Record(cfg_decl) = ck.types.kind(cfg_ty).clone() else {
        panic!("Cfg is a record")
    };
    let Some(DeclInfo::Record { fields }) = ck.decl(cfg_decl) else {
        panic!("Cfg is a record")
    };
    let TyKind::Record(param_decl) = ck.types.kind(fields[0].ty).clone() else {
        panic!("Param<int> is a record")
    };
    let copy = Rc::new(Rec {
        decl: param_decl,
        index: 0,
        fields: vec![Val::Int(n)],
    });
    let speed = if reference {
        Val::Param(ParamId(0), copy)
    } else {
        Val::Record(copy)
    };
    let v = Val::Record(Rc::new(Rec {
        decl: cfg_decl,
        index: 0,
        fields: vec![speed, Val::Int(1)],
    }));
    (ck, cfg_ty, v)
}

#[test]
fn a_reference_fits_in_a_value_as_small_as_before() {
    assert_eq!(std::mem::size_of::<Val>(), 16);
}

#[test]
fn equality_and_hashing_see_the_copy() {
    let (_, _, r) = cfg(true, 10);
    let (_, _, plain) = cfg(false, 10);
    let (_, _, other) = cfg(true, 11);
    assert!(val_eq(&r, &plain), "a reference equals a plain record of its copy");
    assert_eq!(hash(&r), hash(&plain));
    assert!(!val_eq(&r, &other));
}

#[test]
fn show_prints_the_copy_and_show_ids_the_param() {
    let (_, _, r) = cfg(true, 10);
    assert_eq!(r.show(), "{{10}, 1}");
    assert_eq!(r.show_ids(), "{{param#0}, 1}");
}

#[test]
fn json_and_the_binary_form_write_the_copy() {
    let (ck, ty, r) = cfg(true, 10);
    let (_, _, plain) = cfg(false, 10);
    let j = |v: &Val| wb_base::canonical(&bench_rt::json::val_to_json(&ck, ty, v).unwrap());
    assert_eq!(j(&r), j(&plain));
    assert_eq!(
        bench_rt::binary::state_hash(&ck, ty, &r).unwrap(),
        bench_rt::binary::state_hash(&ck, ty, &plain).unwrap()
    );
}
