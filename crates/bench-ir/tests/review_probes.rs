//! Probes from the independent review of the first bench-ir commit. A passing probe pins a
//! property the review confirmed; a `red_probe_*` is an open finding.

mod common;
use bench_ir::*;
use common::*;

/// A table with no `bool` in it: an `If` whose condition is an `i32` must still be refused.
#[test]
fn a_condition_is_refused_when_the_table_has_no_bool() {
    let mut p = Program {
        files: vec!["t.bench".to_string()],
        ..Program::default()
    };
    let i32_ = p.types.int(IntTy::I32);
    let unit = p.types.unit();
    let mut b = FuncBuilder::new("f", unit, sp());
    let cond = b.expr(i32_, ExprKind::Lit(Value::Int(1)));
    let then = b.block(vec![]);
    let els = b.block(vec![]);
    let s = b.stmt(StmtKind::If { cond, then, els });
    let r = b.stmt(StmtKind::Return(None));
    b.body(vec![s, r]);
    p.funcs.push(b.finish());
    assert_finds(&p, Rule::TypeMismatch);
}

/// A structural type that names itself is an infinite value; the verifier must say so, and
/// neither the verifier nor the printer may overflow the stack on it.
#[test]
fn a_structural_type_that_names_itself_is_a_finding_and_prints() {
    let mut p = Program::default();
    let me = TypeId(0);
    let id = p.types.list(me, None);
    assert_eq!(id, me);
    let found = verify(&p);
    assert!(!found.is_empty(), "a self-containing list type verified clean");
    let text = print_program(&p);
    assert!(text.contains("t0"));
}

/// A structural type that points forward to a later entry is just as ill-formed as a cycle.
#[test]
fn a_two_entry_structural_cycle_is_a_finding_and_prints() {
    let mut p = Program::default();
    let a = p.types.list(TypeId(1), None);
    let b = p.types.list(a, None);
    assert_eq!(b, TypeId(1));
    assert!(!verify(&p).is_empty());
    let _ = print_program(&p);
}

/// Two programs that differ only in a literal's integer width print differently.
#[test]
#[ignore = "red probe for the printer losing a literal's type (to be filed)"]
fn red_probe_a_literal_prints_its_type() {
    fn program(u: IntTy) -> Program {
        let mut c = Ctx::new();
        let t = c.p.types.int(u);
        let mut b = c.builder("f", c.bool_);
        let (x, y) = (
            b.expr(t, ExprKind::Lit(Value::Int(5))),
            b.expr(t, ExprKind::Lit(Value::Int(5))),
        );
        let eq = b.expr(c.bool_, ExprKind::Eq(x, y));
        let r = ret(&mut b, eq);
        b.body(vec![r]);
        c.add(b);
        c.p
    }
    assert_passes(&program(IntTy::U8));
    assert_passes(&program(IntTy::I32));
    assert_ne!(print_program(&program(IntTy::U8)), print_program(&program(IntTy::I32)));
}

/// `push(<x>, …)` takes several items (LANGUAGE.md `[list.change]`); the IR's `Change` has an
/// argument list, so a push of two items should verify.
#[test]
fn a_push_of_two_items_verifies() {
    let mut c = Ctx::new();
    let l = c.p.types.list(c.i32, None);
    c.unit_fn(|b, c| {
        let xs = b.local("xs", l);
        let empty = b.expr(l, ExprKind::Lit(Value::List(vec![])));
        let init = let_(b, xs, empty);
        let (a, d) = (lit_i32(b, c.i32, 1), lit_i32(b, c.i32, 2));
        let push = b.stmt(StmtKind::Change {
            place: Place::local(xs),
            op: ChangeOp::Push,
            args: vec![a, d],
            dst: None,
        });
        vec![init, push, ret_unit(b)]
    });
    assert_passes(&c.p);
}

/// A `Bytes` takes the list operations (`[decide.bytes-lists]`), so `push` on one verifies.
#[test]
#[ignore = "red probe for Change on Bytes (to be filed)"]
fn red_probe_push_onto_bytes() {
    let mut c = Ctx::new();
    let bytes = c.p.types.bytes();
    c.unit_fn(|b, c| {
        let bs = b.local("bs", bytes);
        let empty = b.expr(bytes, ExprKind::Lit(Value::Bytes(vec![])));
        let init = let_(b, bs, empty);
        let x = lit_i32(b, c.u8, 1);
        let push = b.stmt(StmtKind::Change {
            place: Place::local(bs),
            op: ChangeOp::Push,
            args: vec![x],
            dst: None,
        });
        vec![init, push, ret_unit(b)]
    });
    assert_passes(&c.p);
}

/// Two parameters on one local are one binding site twice.
#[test]
fn a_local_given_as_two_parameters_is_rebound() {
    let mut c = Ctx::new();
    let mut b = c.builder("f", c.unit);
    let x = b.param("x", c.i32, ParamMode::Value);
    let r = ret_unit(&mut b);
    b.body(vec![r]);
    let mut f = b.finish();
    f.params.push(Param {
        local: x,
        mode: ParamMode::Value,
    });
    c.p.funcs.push(f);
    assert_finds(&c.p, Rule::Rebound);
}

/// A unit-typed expression is not a value: `Eq` of two unit calls is refused.
#[test]
fn a_unit_call_is_not_an_operand() {
    let mut c = Ctx::new();
    let callee = c.unit_fn(|b, _| vec![ret_unit(b)]);
    c.unit_fn(|b, c| {
        let (x, y) = (
            b.expr(
                c.unit,
                ExprKind::Call {
                    func: callee,
                    args: vec![],
                },
            ),
            b.expr(
                c.unit,
                ExprKind::Call {
                    func: callee,
                    args: vec![],
                },
            ),
        );
        let eq = b.expr(c.bool_, ExprKind::Eq(x, y));
        vec![b.stmt(StmtKind::Eval(eq)), ret_unit(b)]
    });
    assert!(!verify(&c.p).is_empty());
}

/// An `f32` vector literal holds components that are already `f32`.
#[test]
fn an_f32_vector_literal_holds_rounded_components() {
    let mut c = Ctx::new();
    let v = c.p.types.vec(2, FloatTy::F32);
    c.unit_fn(|b, _| {
        let e = b.expr(v, ExprKind::Lit(Value::Vec(vec![0.1, 0.2])));
        vec![b.stmt(StmtKind::Eval(e)), ret_unit(b)]
    });
    assert!(!verify(&c.p).is_empty());
}

/// Two nominal entries with one name print the same in a signature.
#[test]
#[ignore = "red probe for nominal names that are not unique (to be filed)"]
fn red_probe_two_records_named_alike() {
    let mut c = Ctx::new();
    let a = c.p.types.declare_record(decl(0), "Box");
    let b2 = c.p.types.declare_record(decl(1), "Box");
    c.p.types.define_record(a, vec![Field::new("v", c.i32)]);
    c.p.types.define_record(b2, vec![Field::new("v", c.str_)]);
    assert!(!verify(&c.p).is_empty() || c.p.types.show(a) != c.p.types.show(b2));
}

/// The printer never panics or overflows, whatever the table holds.
#[test]
fn printing_a_self_containing_type_ends() {
    let mut p = Program::default();
    p.types.list(TypeId(0), None);
    let _ = print_program(&p);
}

/// A constant nested 100,000 deep (a long recursive-union value that bench-eval built at build
/// time) verifies, prints and drops without overflowing the stack.
#[test]
#[ignore = "red probe for host recursion on a deep constant Value (to be filed)"]
fn red_probe_deeply_nested_constant() {
    let mut c = Ctx::new();
    let u = c.p.types.declare_union(decl(0), "Chain");
    c.p.types.define_cases(
        u,
        vec![Case::new("end", vec![]), Case::new("next", vec![Field::new("n", u)])],
    );
    let mut v = Value::Case(0, vec![]);
    for _ in 0..100_000 {
        v = Value::Case(1, vec![v]);
    }
    c.p.consts.push(Constant {
        name: "deep".into(),
        ty: u,
        value: v,
    });
    assert!(verify(&c.p).is_empty());
    let _ = print_program(&c.p);
}

/// A type nested 100,000 deep shows without overflowing the stack.
#[test]
fn a_deeply_nested_type_shows() {
    let mut t = TypeTable::new();
    let mut ty = t.int(IntTy::I32);
    for _ in 0..100_000 {
        ty = t.list(ty, None);
    }
    assert!(t.show(ty).len() > 100_000);
}
