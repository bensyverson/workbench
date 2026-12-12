//! The hash's edges, each held to `Resident::hash`: a NaN's bits and `-0`, a `Blob`, a recursive value
//! as deep as the frames given, and what the walker answers for memory that is not a value (a control
//! that the comparison can fail, and the refusals by name).

use crate::cc::compilers;
use crate::fixtures::Fixture;
use crate::hash_parity::{Driver, hex, record, rig};
use crate::rt_common::Gen;
use bench_check::{DeclInfo, TyId, TyKind};
use bench_lir::LirSession;
use bench_rt::Val;
use bench_rt::value::Rec;
use std::rc::Rc;

struct Kinds {
    fix: Fixture,
    sess: LirSession,
    drv: Driver,
    ty: TyId,
    base: Val,
    ir: Rc<bench_ir::Program>,
}

fn kinds() -> Option<Kinds> {
    let (_, exe) = compilers().into_iter().next()?;
    let fix = Fixture::kinds();
    let (sess, drv, ir) = rig(&exe, &fix, &["-O1"]);
    let ty = fix.state_ty();
    let base = Gen::new(fix.ck, 3).value(ty, 0);
    Some(Kinds {
        fix,
        sess,
        drv,
        ty,
        base,
        ir,
    })
}

impl Kinds {
    fn field_ty(&self, rec: TyId, name: &str) -> (usize, TyId) {
        let TyKind::Record(d) = self.fix.ck.types.kind(rec) else {
            panic!("not a record")
        };
        let Some(DeclInfo::Record { fields }) = self.fix.ck.decl(*d) else {
            panic!("no fields")
        };
        let i = fields.iter().position(|f| f.name == name).expect("field");
        (i, fields[i].ty)
    }

    /// The base state with `name` set to `v`.
    fn with(&self, name: &str, v: Val) -> Val {
        let (i, _) = self.field_ty(self.ty, name);
        let Val::Record(r) = &self.base else { panic!("a record") };
        let mut r = (**r).clone();
        r.fields[i] = v;
        Val::Record(Rc::new(r))
    }

    /// The C hash and the interpreter's of `state`, and the case where they are the same.
    fn both(&mut self, state: &Val, frames: u32) -> (String, String) {
        assert!(self.sess.set_state(state), "the state is written");
        let mut dump = Vec::new();
        record(&mut dump, &self.sess);
        let want = hex(self.sess.hash(self.fix.ck, self.ty).expect("hash"));
        (self.drv.run(&dump, frames).remove(0), want)
    }

    fn same(&mut self, state: &Val) -> String {
        let (got, want) = self.both(state, 1 << 16);
        assert_eq!(got, want);
        got
    }
}

#[test]
fn a_nan_of_any_bits_hashes_as_the_quiet_one_and_minus_zero_keeps_its_sign() {
    let Some(mut k) = kinds() else { return };
    let (_, osc_ty) = k.field_ty(k.ty, "osc");
    let (_, level_ty) = k.field_ty(osc_ty, "level");
    assert!(matches!(k.fix.ck.types.kind(level_ty), TyKind::Float(_)));
    let osc_with = |k: &Kinds, x: f64| {
        let v = Gen::new(k.fix.ck, 3).value(osc_ty, 0);
        let Val::Record(osc) = &v else { panic!("a record") };
        let mut osc = (**osc).clone();
        osc.fields[0] = Val::F64(x);
        k.with("osc", Val::Record(Rc::new(osc)))
    };
    let quiet = k.same(&osc_with(&k, f64::NAN));
    for bits in [
        0x7ff8_0000_0000_0001u64,
        0xfff8_0000_0000_0000,
        0x7ff0_0000_0000_0001,
        0xffff_ffff_ffff_ffff,
    ] {
        assert_eq!(k.same(&osc_with(&k, f64::from_bits(bits))), quiet, "{bits:#x}");
    }
    let zero = k.same(&osc_with(&k, 0.0));
    let minus = k.same(&osc_with(&k, -0.0));
    assert_ne!(zero, minus, "-0 keeps its sign");
    assert_ne!(zero, quiet);
}

#[test]
fn a_blob_hashes_as_its_size_and_its_64_digit_hash_text() {
    let Some(mut k) = kinds() else { return };
    let (_, blob_opt) = k.field_ty(k.ty, "blob");
    let TyKind::Optional(blob_ty) = k.fix.ck.types.kind(blob_opt).clone() else {
        panic!("an optional Blob")
    };
    let TyKind::Record(decl) = k.fix.ck.types.kind(blob_ty).clone() else {
        panic!("a record")
    };
    let blob = |size: i64, text: &str| {
        Val::Record(Rc::new(Rec {
            decl,
            index: 0,
            fields: vec![Val::Int(size), Val::str(text)],
        }))
    };
    let digits = wb_base::sha256_hex(b"photo");
    assert_eq!(digits.len(), 64);
    let a = k.same(&k.with("blob", blob(123_456_789_012, &digits)));
    assert_ne!(
        a,
        k.same(&k.with("blob", blob(123_456_789_013, &digits))),
        "the size is in"
    );
    assert_ne!(
        a,
        k.same(&k.with("blob", blob(123_456_789_012, &wb_base::sha256_hex(b"other")))),
        "the hash is in"
    );
    assert_ne!(a, k.same(&k.with("blob", Val::None)), "present is not absent");
    // the canonical bytes are the size (8 bytes) and the text (a length, then 64 ASCII digits)
    let bytes = bench_rt::binary::encode(k.fix.ck, k.ty, &k.with("blob", blob(7, &digits))).unwrap();
    let at = bytes
        .windows(64)
        .position(|w| w == digits.as_bytes())
        .expect("the digits are in the form");
    assert_eq!(bytes[at - 1], 64, "a length of 64");
    assert_eq!(bytes[at - 9..at - 1], 7i64.to_le_bytes(), "the size, 8 bytes");
}

fn tree(k: &Kinds, kind: &str, fields: Vec<Val>) -> Val {
    let (_, tree_ty) = k.field_ty(k.ty, "tree");
    let TyKind::Union(d) = k.fix.ck.types.kind(tree_ty).clone() else {
        panic!("a union")
    };
    let Some(DeclInfo::Union { cases }) = k.fix.ck.decl(d) else {
        panic!("cases")
    };
    let index = cases.iter().position(|c| c.name == kind).expect("case") as u32;
    Val::Case(Rc::new(Rec { decl: d, index, fields }))
}

#[test]
fn a_recursive_value_needs_frames_by_its_depth_but_a_chain_through_the_last_field_needs_none_extra() {
    let Some(mut k) = kinds() else { return };
    let leaf = |k: &Kinds, n: i64| tree(k, "leaf", vec![Val::Int(n)]);
    // right chain: node(leaf, node(leaf, ...)): the link is the last field
    let mut right = leaf(&k, 0);
    for n in 0..3000 {
        right = tree(&k, "node", vec![leaf(&k, n), right]);
    }
    let state = k.with("tree", right);
    let (got, want) = k.both(&state, 4);
    assert_eq!(got, want, "a right chain of 3,000 in 4 frames");
    // left chain: node(node(...), leaf): the link is the first field, so every level waits on a frame
    let mut left = leaf(&k, 0);
    for n in 0..60 {
        left = tree(&k, "node", vec![left, leaf(&k, n)]);
    }
    let state = k.with("tree", left);
    let (got, want) = k.both(&state, 200);
    assert_eq!(got, want, "a left chain of 60 in 200 frames");
    let (got, _) = k.both(&state, 8);
    assert_eq!(got, "E3", "too few frames is refused by name, not a wrong hash");
}

#[test]
fn memory_that_is_not_a_value_is_refused_and_a_changed_byte_changes_the_hash() {
    let Some(mut k) = kinds() else { return };
    let state = k.base.clone();
    assert!(k.sess.set_state(&state));
    let want = hex(k.sess.hash(k.fix.ck, k.ty).unwrap());
    let (mem, _, at) = k.sess.memory();
    let (mem, at) = (mem.to_vec(), at as usize);
    let dump = |mem: &[u8], len: usize| {
        let mut d = Vec::new();
        d.extend((at as u32).to_le_bytes());
        d.extend((len as u32).to_le_bytes());
        d.extend(&mem[..len]);
        d
    };
    assert_eq!(k.drv.run(&dump(&mem, mem.len()), 1 << 16), std::slice::from_ref(&want));
    // a control: the walker does read the bytes (every byte of a string's text, then of the home)
    let size = bench_lir::layout(&k.ir.types, k.sess.memory().1).unwrap().size as usize;
    let mut changed = 0;
    for i in 0..size {
        let mut m = mem.clone();
        m[at + i] ^= 0x5a;
        let got = k.drv.run(&dump(&m, m.len()), 1 << 16).remove(0);
        changed += usize::from(got != want);
    }
    assert!(changed > size / 2, "{changed} of {size} home bytes change the hash");
    // memory too short for the home
    assert_eq!(k.drv.run(&dump(&mem, at + 4), 1 << 16), ["E1"]);
    // a home of zeros holds null pointers
    let mut m = mem.clone();
    m[at..at + size].fill(0);
    assert_eq!(k.drv.run(&dump(&m, m.len()), 1 << 16), ["E2"]);
    // a home of ones points past the memory
    let mut m = mem.clone();
    m[at..at + size].fill(0xff);
    let got = k.drv.run(&dump(&m, m.len()), 1 << 16).remove(0);
    assert!(got == "E1" || got == "E2", "{got}");
}

#[test]
fn the_tables_are_static_const_and_small() {
    let Some((_, exe)) = compilers().into_iter().next() else {
        return;
    };
    for fix in [
        Fixture::kinds(),
        Fixture::example("photo-filter", "photo.bench"),
        Fixture::example("habit-tracker", "habits.bench"),
    ] {
        let (_sess, drv, _) = rig(&exe, &fix, &["-O1"]);
        let c = drv.desc.to_c("st");
        assert!(
            c.lines()
                .filter(|l| l.starts_with("static"))
                .all(|l| l.starts_with("static const"))
        );
        eprintln!(
            "{}: {} nodes, {} kids, {} bytes",
            fix.name,
            drv.desc.nodes.len(),
            drv.desc.kids.len(),
            drv.desc.bytes()
        );
        // The JSON extension (field, case, member and type names, the derived pool) roughly doubled
        // the tables — photo-filter 772 -> 1703, habit-tracker 515 -> 1120 bytes; kinds is the
        // largest at 4281. The bound is headroom, not a target: a table that grows past it is a
        // finding, not a number to edit quietly.
        assert!(drv.desc.bytes() < 8192, "{}: {} bytes", fix.name, drv.desc.bytes());
    }
}
