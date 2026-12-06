//! The layout function against the design's table (section 1), one test per type kind.

use bench_check::{DeclRef, FileId};
use bench_ir::{Case, Field, FloatTy, IntTy, SrcSpan, TypeTable};
use bench_lir::*;

fn decl(i: u32) -> DeclRef {
    DeclRef {
        file: FileId(0),
        index: i,
    }
}

fn sc(slot: u32, offset: u32, mem: Mem) -> Shape {
    Shape::Scalar { slot, offset, mem }
}

#[test]
fn scalars_take_one_slot_at_their_width() {
    let mut t = TypeTable::new();
    let cases = [
        (t.int(IntTy::U8), Mem::I8U),
        (t.int(IntTy::I16), Mem::I16S),
        (t.int(IntTy::U16), Mem::I16U),
        (t.int(IntTy::I32), Mem::I32),
        (t.int(IntTy::U32), Mem::I32),
        (t.bool_(), Mem::I8U),
        (t.char_(), Mem::I32),
        (t.float(FloatTy::F64), Mem::F64),
        (t.float(FloatTy::F32), Mem::F32),
    ];
    let small = t.enum_(decl(0), "E", &["a", "b"]);
    let members: Vec<String> = (0..300).map(|i| format!("m{i}")).collect();
    let refs: Vec<&str> = members.iter().map(String::as_str).collect();
    let wide = t.enum_(decl(1), "W", &refs);
    for (ty, mem) in cases.into_iter().chain([(small, Mem::I8U), (wide, Mem::I16U)]) {
        let l = layout(&t, ty).unwrap();
        assert_eq!(l.flat, vec![mem.ty()], "{}", t.show(ty));
        assert_eq!((l.size, l.align), (mem.bytes(), mem.bytes()));
        assert_eq!(l.shape, sc(0, 0, mem));
    }
}

#[test]
fn vectors_are_n_floats_inline() {
    let mut t = TypeTable::new();
    let v3 = t.vec(3, FloatTy::F64);
    let l = layout(&t, v3).unwrap();
    assert_eq!(l.flat, vec![ScalarTy::F64; 3]);
    assert_eq!((l.size, l.align), (24, 8));
    assert_eq!(
        l.shape,
        Shape::Fields(vec![sc(0, 0, Mem::F64), sc(1, 8, Mem::F64), sc(2, 16, Mem::F64)])
    );
    let v2f = t.vec(2, FloatTy::F32);
    let l = layout(&t, v2f).unwrap();
    assert_eq!((l.flat.len(), l.size, l.align), (2, 8, 4));
}

#[test]
fn records_and_tuples_align_fields_in_declaration_order() {
    let mut t = TypeTable::new();
    let (u8_, f64_, i32_) = (t.int(IntTy::U8), t.float(FloatTy::F64), t.int(IntTy::I32));
    let r = t.declare_record(decl(0), "R");
    t.define_record(
        r,
        vec![Field::new("a", u8_), Field::new("b", f64_), Field::new("c", i32_)],
    );
    let l = layout(&t, r).unwrap();
    assert_eq!(l.flat, vec![ScalarTy::I32, ScalarTy::F64, ScalarTy::I32]);
    assert_eq!((l.size, l.align), (24, 8));
    assert_eq!(
        l.shape,
        Shape::Fields(vec![sc(0, 0, Mem::I8U), sc(1, 8, Mem::F64), sc(2, 16, Mem::I32)])
    );
    // A tuple nests a record: the inner shape carries outer slots and offsets.
    let tup = t.tuple(vec![i32_, r]);
    let l = layout(&t, tup).unwrap();
    assert_eq!(l.flat.len(), 4);
    assert_eq!((l.size, l.align), (32, 8));
    let Shape::Fields(parts) = &l.shape else { panic!() };
    assert_eq!(parts[0], sc(0, 0, Mem::I32));
    assert_eq!(
        parts[1],
        Shape::Fields(vec![sc(1, 8, Mem::I8U), sc(2, 16, Mem::F64), sc(3, 24, Mem::I32)])
    );
}

#[test]
fn an_optional_is_a_presence_flag_then_its_value() {
    let mut t = TypeTable::new();
    let f64_ = t.float(FloatTy::F64);
    let o = t.opt(f64_);
    let l = layout(&t, o).unwrap();
    assert_eq!(l.flat, vec![ScalarTy::I32, ScalarTy::F64]);
    assert_eq!((l.size, l.align), (16, 8));
    assert_eq!(
        l.shape,
        Shape::Opt {
            slot: 0,
            offset: 0,
            inner: Box::new(sc(1, 8, Mem::F64))
        }
    );
}

#[test]
fn a_union_overlays_its_cases_on_a_typed_pool() {
    let mut t = TypeTable::new();
    let (i32_, f64_, s) = (t.int(IntTy::I32), t.float(FloatTy::F64), t.str_());
    let u = t.declare_union(decl(0), "U");
    t.define_cases(
        u,
        vec![
            Case::new("none", vec![]),
            Case::new("a", vec![Field::new("x", f64_), Field::new("n", i32_)]),
            Case::new(
                "b",
                vec![Field::new("s", s), Field::new("y", f64_), Field::new("z", f64_)],
            ),
        ],
    );
    let l = layout(&t, u).unwrap();
    // Tag, then the pool: one i32 (both cases need one), two f64 (case b).
    assert_eq!(l.flat, vec![ScalarTy::I32, ScalarTy::I32, ScalarTy::F64, ScalarTy::F64]);
    // Tag byte, payload at 8; case b is the largest: 4 + pad + 8 + 8 = 24.
    assert_eq!((l.size, l.align), (32, 8));
    let Shape::Union {
        slot,
        offset,
        mem,
        cases,
    } = &l.shape
    else {
        panic!()
    };
    assert_eq!((*slot, *offset, *mem), (0, 0, Mem::I8U));
    assert_eq!(cases[0], vec![]);
    assert_eq!(cases[1], vec![sc(2, 8, Mem::F64), sc(1, 16, Mem::I32)]);
    assert_eq!(
        cases[2],
        vec![
            Shape::Pointer {
                slot: 1,
                offset: 8,
                ty: s
            },
            sc(2, 16, Mem::F64),
            sc(3, 24, Mem::F64)
        ]
    );
    // A closure union lays out the same way.
    let c = t.declare_closures(SrcSpan::new(0, 1, 2));
    t.define_cases(c, vec![Case::new("k", vec![Field::new("n", i32_)])]);
    let l = layout(&t, c).unwrap();
    assert_eq!((l.flat.len(), l.size, l.align), (2, 8, 4));
}

#[test]
fn heap_values_are_one_pointer() {
    let mut t = TypeTable::new();
    let i32_ = t.int(IntTy::I32);
    let tys = [t.list(i32_, None), t.str_(), t.bytes(), t.map(i32_, i32_), t.set(i32_)];
    for ty in tys {
        let l = layout(&t, ty).unwrap();
        assert_eq!(l.flat, vec![ScalarTy::I32]);
        assert_eq!((l.size, l.align), (4, 4));
        assert_eq!(l.shape, Shape::Pointer { slot: 0, offset: 0, ty });
    }
}

#[test]
fn a_self_containing_type_is_a_pointer_to_a_box() {
    let mut t = TypeTable::new();
    let i32_ = t.int(IntTy::I32);
    // Chain = end | link(n: i32, next: Chain)
    let chain = t.declare_union(decl(0), "Chain");
    t.define_cases(
        chain,
        vec![
            Case::new("end", vec![]),
            Case::new("link", vec![Field::new("n", i32_), Field::new("next", chain)]),
        ],
    );
    // Through a list it is not boxed.
    let tree = t.declare_record(decl(1), "Tree");
    let kids = t.list(tree, None);
    t.define_record(tree, vec![Field::new("kids", kids)]);
    assert!(is_boxed(&t, chain));
    assert!(!is_boxed(&t, tree));
    assert_eq!(
        layout(&t, chain).unwrap().shape,
        Shape::Pointer {
            slot: 0,
            offset: 0,
            ty: chain
        }
    );
    let inside = box_contents(&t, chain).unwrap();
    assert_eq!(inside.flat, vec![ScalarTy::I32, ScalarTy::I32, ScalarTy::I32]);
    assert_eq!((inside.size, inside.align), (12, 4));
    let heaps = heap_table(&t, &[chain]).unwrap();
    assert_eq!(heaps.len(), 1);
    assert_eq!(heaps[0].ty, chain);
    let HeapKind::Box { at, size, value } = &heaps[0].kind else {
        panic!()
    };
    assert_eq!((*at, *size), (4, 12));
    assert!(value.has_pointers());
}

#[test]
fn the_heap_table_lists_each_block_kind_once_in_order() {
    let mut t = TypeTable::new();
    let (f64_, s) = (t.float(FloatTy::F64), t.str_());
    let names = t.list(s, None);
    let nums = t.list(f64_, Some(4));
    let pair = t.tuple(vec![names, nums, names]);
    let heaps = heap_table(&t, &[pair]).unwrap();
    let tys: Vec<_> = heaps.iter().map(|h| h.ty).collect();
    assert_eq!(tys, vec![names, nums, s]);
    assert_eq!(
        heaps[1].kind,
        HeapKind::List {
            items_at: 16,
            stride: 8,
            item: sc(0, 0, Mem::F64)
        }
    );
    assert_eq!(heaps[2].kind, HeapKind::Str);
    // A map and a set are `[count][len][cap][index]` then entries from a 16-byte header: a map's
    // entry is the `(key, value)` tuple, a set's the key alone.
    let m = t.map(s, f64_);
    let heaps = heap_table(&t, &[m]).unwrap();
    assert_eq!(heaps.iter().map(|h| h.ty).collect::<Vec<_>>(), vec![m, s]);
    let HeapKind::Map {
        items_at,
        stride,
        entry,
    } = &heaps[0].kind
    else {
        panic!()
    };
    assert_eq!((*items_at, *stride), (16, 16));
    assert_eq!(
        *entry,
        Shape::Fields(vec![
            Shape::Pointer {
                slot: 0,
                offset: 0,
                ty: s
            },
            sc(1, 8, Mem::F64)
        ])
    );
    let set = t.set(f64_);
    let heaps = heap_table(&t, &[set]).unwrap();
    assert_eq!(
        heaps[0].kind,
        HeapKind::Map {
            items_at: 16,
            stride: 8,
            entry: sc(0, 0, Mem::F64)
        }
    );
}

#[test]
fn bad_and_deep_types_are_errors_not_panics() {
    let mut t = TypeTable::new();
    assert_eq!(
        layout(&t, bench_ir::TypeId(9)),
        Err(LayoutError::BadType(bench_ir::TypeId(9)))
    );
    let mut ty = t.int(IntTy::I32);
    for _ in 0..(MAX_TYPE_DEPTH + 10) {
        ty = t.tuple(vec![ty]);
    }
    assert!(matches!(layout(&t, ty), Err(LayoutError::TooDeep(_))));
    let u = t.unit();
    assert_eq!(layout(&t, u).unwrap().flat, vec![]);
}
