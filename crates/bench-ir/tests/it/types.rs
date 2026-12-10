//! The interned type table.

use crate::common;
use bench_ir::*;
use common::*;

#[test]
fn equal_structural_types_have_equal_ids() {
    let mut t = TypeTable::new();
    let i = t.int(IntTy::I32);
    assert_eq!(i, t.int(IntTy::I32));
    assert_ne!(i, t.int(IntTy::U32));
    let a = t.list(i, Some(4));
    assert_eq!(a, t.list(i, Some(4)));
    assert_ne!(a, t.list(i, None));
    assert_ne!(a, t.list(i, Some(5)));
    let f = t.float(FloatTy::F32);
    assert_eq!(t.tuple(vec![i, f]), t.tuple(vec![i, f]));
    assert_ne!(t.tuple(vec![i, f]), t.tuple(vec![f, i]));
    assert_ne!(t.vec(3, FloatTy::F64), t.vec(3, FloatTy::F32));
}

#[test]
fn nominal_types_are_one_entry_each_and_may_name_themselves() {
    let mut t = TypeTable::new();
    let a = t.declare_record(decl(0), "Tree");
    let b = t.declare_record(decl(0), "Tree");
    assert_ne!(a, b, "a declared record is its own entry");
    let kids = t.list(a, None);
    assert!(t.define_record(a, vec![Field::new("kids", kids)]));
    assert!(!t.define_cases(a, vec![]), "a record has no cases");
    assert!(matches!(t.get(a), Some(Ty::Record { fields, .. }) if fields[0].ty == kids));
    assert_eq!(t.show(a), "Tree");
    assert_eq!(t.show(kids), "[Tree]");
}

#[test]
fn interning_a_container_interns_what_reading_it_gives() {
    let mut t = TypeTable::new();
    let s = t.str_();
    let i = t.int(IntTy::I32);
    let m = t.map(s, i);
    assert!(t.find(&Ty::Tuple(vec![s, i])).is_some());
    assert!(t.find(&Ty::Char).is_some());
    t.vec(3, FloatTy::F32);
    assert!(t.find(&Ty::Float(FloatTy::F32)).is_some());
    t.bytes();
    assert!(t.find(&Ty::Int(IntTy::U8)).is_some());
    assert!(matches!(t.get(m), Some(Ty::Map { .. })));
}

#[test]
fn types_show_as_the_printer_writes_them() {
    let mut t = TypeTable::new();
    let i = t.int(IntTy::U8);
    let f = t.float(FloatTy::F64);
    let s = t.str_();
    let l = t.list(i, Some(8));
    let m = t.map(s, l);
    let o = t.opt(f);
    let tu = t.tuple(vec![i, o]);
    assert_eq!(t.show(l), "[u8 max 8]");
    assert_eq!(t.show(m), "[string: [u8 max 8]]");
    assert_eq!(t.show(o), "f64?");
    assert_eq!(t.show(tu), "(u8, f64?)");
    let v = t.vec(2, FloatTy::F32);
    assert_eq!(t.show(v), "vec2f");
    let v = t.vec(4, FloatTy::F64);
    assert_eq!(t.show(v), "vec4");
    assert_eq!(t.show(TypeId(77)), "t?77");
}

#[test]
fn integer_ranges() {
    assert!(IntTy::U8.fits_in(IntTy::I16));
    assert!(IntTy::U8.fits_in(IntTy::U8));
    assert!(!IntTy::U32.fits_in(IntTy::I32));
    assert!(!IntTy::I16.fits_in(IntTy::U32));
    assert_eq!(IntTy::I32.min(), i32::MIN as i128);
    assert_eq!(IntTy::U32.max(), u32::MAX as i128);
}

#[test]
fn recursive_nominal_types_verify() {
    let mut c = Ctx::new();
    let list = c.p.types.declare_union(decl(5), "Chain");
    let tail = c.p.types.opt(list);
    c.p.types.define_cases(
        list,
        vec![
            Case::new("end", vec![]),
            Case::new("link", vec![Field::new("head", c.i32), Field::new("tail", tail)]),
        ],
    );
    assert_passes(&c.p);
}

#[test]
fn a_deep_expression_verifies_and_drops_without_the_host_stack() {
    // 200,000 nested additions: a recursive walk or a recursive drop would overflow a test thread.
    let mut c = Ctx::new();
    let i32_ = c.i32;
    let mut b = c.builder("deep", i32_);
    let one = lit_i32(&mut b, i32_, 1);
    let mut e = one;
    for _ in 0..200_000 {
        let n = lit_i32(&mut b, i32_, 1);
        e = b.expr(
            i32_,
            ExprKind::Int {
                op: IntOp::Add,
                ity: IntTy::I32,
                a: e,
                b: Some(n),
            },
        );
    }
    let r = ret(&mut b, e);
    b.body(vec![r]);
    c.add(b);
    assert_passes(&c.p);
    let text = print_program(&c.p);
    assert!(!text.is_empty());
}
