//! One passing and one breaking program for each verifier rule. The breaking one is the passing
//! one with a single change, so a finding is the rule's, not noise.

use crate::common;
use ParamMode::Value as ByValue;
use bench_ir::*;
use common::*;

/// A record `Pt { x: f64, y: f64 }`.
fn pt(c: &mut Ctx) -> TypeId {
    let t = c.p.types.declare_record(decl(0), "Pt");
    c.p.types
        .define_record(t, vec![Field::new("x", c.f64), Field::new("y", c.f64)]);
    t
}

/// An enum `Color { red, green }`.
fn color(c: &mut Ctx) -> TypeId {
    c.p.types.enum_(decl(1), "Color", &["red", "green"])
}

/// A union `Shape { circle(r: f64), rect(w: f64, h: f64) }`.
fn shape(c: &mut Ctx) -> TypeId {
    let t = c.p.types.declare_union(decl(2), "Shape");
    c.p.types.define_cases(
        t,
        vec![
            Case::new("circle", vec![Field::new("r", c.f64)]),
            Case::new("rect", vec![Field::new("w", c.f64), Field::new("h", c.f64)]),
        ],
    );
    t
}

/// `fn risky(x: i32) -> i32 fails i32 { return x }`
fn risky(c: &mut Ctx) -> FuncId {
    let mut b = c.builder("risky", c.i32);
    b.fails(c.i32);
    let x = b.param("x", c.i32, ByValue);
    let e = read(&mut b, c.i32, x);
    let r = ret(&mut b, e);
    b.body(vec![r]);
    c.add(b)
}

fn empty_block(b: &mut FuncBuilder) -> BlockId {
    b.block(vec![])
}

// ---- V101 nested-optional ----

fn nested_optional(broken: bool) -> Program {
    let mut c = Ctx::new();
    let o = c.p.types.opt(c.i32);
    if broken {
        c.p.types.opt(o);
    }
    c.p
}

#[test]
fn v101_nested_optional() {
    assert_passes(&nested_optional(false));
    let found = assert_finds(&nested_optional(true), Rule::NestedOptional);
    assert!(matches!(found[0].node, Node::Type(_)), "{:?}", found[0]);
}

// ---- V102 bad-type-id ----

fn bad_type_id(broken: bool) -> Program {
    let mut c = Ctx::new();
    c.unit_fn(|b, c| {
        b.local("x", if broken { TypeId(999) } else { c.i32 });
        vec![]
    });
    c.p
}

#[test]
fn v102_bad_type_id() {
    assert_passes(&bad_type_id(false));
    assert_finds(&bad_type_id(true), Rule::BadTypeId);
    // A table entry naming a type that is not there.
    let mut c = Ctx::new();
    c.p.types.list(TypeId(500), None);
    assert_finds(&c.p, Rule::BadTypeId);
}

// ---- V103 bad-vector ----

#[test]
fn v103_bad_vector() {
    for n in [2, 3, 4] {
        let mut c = Ctx::new();
        c.p.types.vec(n, FloatTy::F64);
        c.p.types.vec(n, FloatTy::F32);
        assert_passes(&c.p);
    }
    for n in [0, 1, 5] {
        let mut c = Ctx::new();
        c.p.types.vec(n, FloatTy::F32);
        assert_finds(&c.p, Rule::BadVector);
    }
}

// ---- V104 unit-misused ----

#[test]
fn v104_unit_only_as_a_result() {
    // Passing: unit is a function's result.
    let mut c = Ctx::new();
    c.unit_fn(|_, _| vec![]);
    assert_passes(&c.p);
    // A local of unit.
    let mut c = Ctx::new();
    c.unit_fn(|b, c| {
        b.local("x", c.unit);
        vec![]
    });
    assert_finds(&c.p, Rule::UnitMisused);
    // Unit inside a list, an optional and a record field.
    for build in [
        (|c: &mut Ctx| c.p.types.list(c.unit, None)) as fn(&mut Ctx) -> TypeId,
        |c| c.p.types.opt(c.unit),
        |c| {
            let r = c.p.types.declare_record(decl(9), "R");
            c.p.types.define_record(r, vec![Field::new("u", c.unit)]);
            r
        },
    ] {
        let mut c = Ctx::new();
        build(&mut c);
        assert_finds(&c.p, Rule::UnitMisused);
    }
}

// ---- V105 duplicate-name ----

#[test]
fn v105_two_nominal_types_never_share_a_name() {
    // Passing: two records, two names (Box<i32> and Box<string> as lowering names them).
    let mut c = Ctx::new();
    let a = c.p.types.declare_record(decl(0), "Box<i32>");
    let b = c.p.types.declare_record(decl(1), "Box<string>");
    c.p.types.define_record(a, vec![Field::new("v", c.i32)]);
    c.p.types.define_record(b, vec![Field::new("v", c.str_)]);
    assert_passes(&c.p);
    // Breaking: the same two under one name.
    let mut c = Ctx::new();
    let a = c.p.types.declare_record(decl(0), "Box");
    let b = c.p.types.declare_record(decl(1), "Box");
    c.p.types.define_record(a, vec![Field::new("v", c.i32)]);
    c.p.types.define_record(b, vec![Field::new("v", c.str_)]);
    let found = assert_finds(&c.p, Rule::DuplicateName);
    assert!(found.iter().any(|f| f.node == Node::Type(b)), "{found:?}");
    // A record and an enum collide too: the name is one namespace.
    let mut c = Ctx::new();
    let a = c.p.types.declare_record(decl(0), "Box");
    c.p.types.define_record(a, vec![Field::new("v", c.i32)]);
    c.p.types.enum_(decl(1), "Box", &["x"]);
    assert_finds(&c.p, Rule::DuplicateName);
}

// ---- V201 unknown-local, V202 out-of-scope, V203 rebound ----

fn unknown_local(broken: bool) -> Program {
    let mut c = Ctx::new();
    c.unit_fn(|b, c| {
        let x = b.local("x", c.i32);
        let y = b.local("y", c.i32);
        let one = lit_i32(b, c.i32, 1);
        let s1 = let_(b, x, one);
        let r = read(b, c.i32, if broken { LocalId(7) } else { x });
        let s2 = let_(b, y, r);
        vec![s1, s2]
    });
    c.p
}

#[test]
fn v201_unknown_local() {
    assert_passes(&unknown_local(false));
    assert_finds(&unknown_local(true), Rule::UnknownLocal);
}

fn out_of_scope(broken: bool) -> Program {
    let mut c = Ctx::new();
    c.unit_fn(|b, c| {
        let x = b.local("x", c.i32);
        let y = b.local("y", c.i32);
        let one = lit_i32(b, c.i32, 1);
        let bind_x = let_(b, x, one);
        let r = read(b, c.i32, x);
        let use_x = let_(b, y, r);
        let cond = lit_bool(b, c.bool_, true);
        let els = empty_block(b);
        if broken {
            // x is bound inside the then block and used after the if.
            let then = b.block(vec![bind_x]);
            let iff = b.stmt(StmtKind::If { cond, then, els });
            vec![iff, use_x]
        } else {
            let then = b.block(vec![bind_x, use_x]);
            let iff = b.stmt(StmtKind::If { cond, then, els });
            vec![iff]
        }
    });
    c.p
}

#[test]
fn v202_out_of_scope() {
    assert_passes(&out_of_scope(false));
    assert_finds(&out_of_scope(true), Rule::OutOfScope);
}

#[test]
fn v202_a_local_is_not_in_scope_before_its_let() {
    let mut c = Ctx::new();
    c.unit_fn(|b, c| {
        let x = b.local("x", c.i32);
        let y = b.local("y", c.i32);
        let r = read(b, c.i32, x);
        let use_x = let_(b, y, r);
        let one = lit_i32(b, c.i32, 1);
        let bind_x = let_(b, x, one);
        vec![use_x, bind_x]
    });
    assert_finds(&c.p, Rule::OutOfScope);
}

fn rebound(broken: bool) -> Program {
    let mut c = Ctx::new();
    c.unit_fn(|b, c| {
        let x = b.local("x", c.i32);
        let y = b.local("y", c.i32);
        let one = lit_i32(b, c.i32, 1);
        let two = lit_i32(b, c.i32, 2);
        let s1 = let_(b, x, one);
        let s2 = let_(b, if broken { x } else { y }, two);
        vec![s1, s2]
    });
    c.p
}

#[test]
fn v203_rebound() {
    assert_passes(&rebound(false));
    assert_finds(&rebound(true), Rule::Rebound);
}

// ---- V205 unset-local: a `Declare`d local is set on every path before it is read ----

/// How a `Declare`d local `x` is set in the two arms of `if c { <then> } else { <els> }`, and what
/// follows the `if`.
#[derive(Clone, Copy)]
enum Branch {
    Set,
    Nothing,
    Return,
}

fn declared(then: Branch, els: Branch, read_after: bool) -> Program {
    let mut c = Ctx::new();
    c.unit_fn(|b, c| {
        let x = b.local("x", c.i32);
        let y = b.local("y", c.i32);
        let decl = b.stmt(StmtKind::Declare(x));
        let cond = lit_bool(b, c.bool_, true);
        let arm = |b: &mut FuncBuilder, a: Branch| match a {
            Branch::Set => {
                let v = lit_i32(b, c.i32, 1);
                let set = b.stmt(StmtKind::Set(Place::local(x), v));
                b.block(vec![set])
            }
            Branch::Nothing => b.block(vec![]),
            Branch::Return => {
                let r = ret_unit(b);
                b.block(vec![r])
            }
        };
        let (then, els) = (arm(b, then), arm(b, els));
        let iff = b.stmt(StmtKind::If { cond, then, els });
        let mut out = vec![decl, iff];
        if read_after {
            let r = read(b, c.i32, x);
            out.push(let_(b, y, r));
        }
        out
    });
    c.p
}

#[test]
fn v205_a_declared_local_is_set_on_every_path_before_a_read() {
    assert_passes(&declared(Branch::Set, Branch::Set, true));
    // A path that leaves the function does not need to set it.
    assert_passes(&declared(Branch::Set, Branch::Return, true));
    assert_passes(&declared(Branch::Nothing, Branch::Nothing, false));
    assert_finds(&declared(Branch::Set, Branch::Nothing, true), Rule::UnsetLocal);
    assert_finds(&declared(Branch::Nothing, Branch::Set, true), Rule::UnsetLocal);
}

#[test]
fn v205_a_read_before_any_set_and_a_partial_store_are_findings() {
    let build = |set_first: bool, partial: bool| {
        let mut c = Ctx::new();
        let tup = c.p.types.tuple(vec![c.i32, c.i32]);
        c.unit_fn(|b, c| {
            let x = b.local("x", tup);
            let y = b.local("y", tup);
            let decl = b.stmt(StmtKind::Declare(x));
            let (a, z) = (lit_i32(b, c.i32, 1), lit_i32(b, c.i32, 2));
            let whole = b.expr(tup, ExprKind::MakeTuple(vec![a, z]));
            let set_whole = b.stmt(StmtKind::Set(Place::local(x), whole));
            let one = lit_i32(b, c.i32, 3);
            let set_item = b.stmt(StmtKind::Set(Place::local(x).with(Step::Item(0)), one));
            let r = read(b, tup, x);
            let use_x = let_(b, y, r);
            let mut out = vec![decl];
            if partial {
                out.push(set_item);
            }
            if set_first {
                out.push(set_whole);
            }
            out.push(use_x);
            out
        });
        c.p
    };
    assert_passes(&build(true, false));
    assert_finds(&build(false, false), Rule::UnsetLocal);
    // `x.0 = 3` reads the rest of an `x` nobody has set.
    assert_finds(&build(false, true), Rule::UnsetLocal);
}

#[test]
fn v205_a_set_inside_a_loop_body_does_not_count_after_the_loop() {
    let build = |in_loop: bool| {
        let mut c = Ctx::new();
        c.unit_fn(|b, c| {
            let x = b.local("x", c.i32);
            let y = b.local("y", c.i32);
            let decl = b.stmt(StmtKind::Declare(x));
            let v = lit_i32(b, c.i32, 1);
            let set = b.stmt(StmtKind::Set(Place::local(x), v));
            let cond = lit_bool(b, c.bool_, true);
            let body = b.block(if in_loop { vec![set] } else { vec![] });
            let test = b.block(vec![]);
            let w = b.stmt(StmtKind::While {
                label: Label(0),
                test,
                cond,
                body,
            });
            let r = read(b, c.i32, x);
            let use_x = let_(b, y, r);
            if in_loop {
                vec![decl, w, use_x]
            } else {
                vec![decl, set, w, use_x]
            }
        });
        c.p
    };
    assert_passes(&build(false));
    assert_finds(&build(true), Rule::UnsetLocal);
}

#[test]
fn v205_a_switch_sets_it_in_every_arm_or_it_is_unset() {
    let build = |skip_default: bool| {
        let mut c = Ctx::new();
        c.unit_fn(|b, c| {
            let x = b.local("x", c.i32);
            let y = b.local("y", c.i32);
            let decl = b.stmt(StmtKind::Declare(x));
            let on = lit_i32(b, c.i32, 1);
            let v = lit_i32(b, c.i32, 1);
            let set = b.stmt(StmtKind::Set(Place::local(x), v));
            let arm_body = b.block(vec![set]);
            let v2 = lit_i32(b, c.i32, 2);
            let set2 = b.stmt(StmtKind::Set(Place::local(x), v2));
            let default = b.block(if skip_default { vec![] } else { vec![set2] });
            let sw = b.stmt(StmtKind::Switch {
                on,
                arms: vec![Arm {
                    pat: Pat::Int(1),
                    binds: vec![],
                    body: arm_body,
                }],
                default: Some(default),
            });
            let r = read(b, c.i32, x);
            vec![decl, sw, let_(b, y, r)]
        });
        c.p
    };
    assert_passes(&build(false));
    assert_finds(&build(true), Rule::UnsetLocal);
}

#[test]
fn v205_a_declare_binds_like_a_let() {
    // Bound twice: V203. Used after its block: V202.
    let mut c = Ctx::new();
    c.unit_fn(|b, c| {
        let x = b.local("x", c.i32);
        vec![b.stmt(StmtKind::Declare(x)), b.stmt(StmtKind::Declare(x))]
    });
    assert_finds(&c.p, Rule::Rebound);
    let mut c = Ctx::new();
    c.unit_fn(|b, c| {
        let (x, y) = (b.local("x", c.i32), b.local("y", c.i32));
        let decl = b.stmt(StmtKind::Declare(x));
        let v = lit_i32(b, c.i32, 1);
        let set = b.stmt(StmtKind::Set(Place::local(x), v));
        let then = b.block(vec![decl, set]);
        let els = b.block(vec![]);
        let cond = lit_bool(b, c.bool_, true);
        let iff = b.stmt(StmtKind::If { cond, then, els });
        let r = read(b, c.i32, x);
        vec![iff, let_(b, y, r)]
    });
    assert_finds(&c.p, Rule::OutOfScope);
}

#[test]
fn v205_a_trycall_arm_that_leaves_does_not_need_the_set() {
    let build = |set_in_ok: bool| {
        let mut c = Ctx::new();
        let risky = risky(&mut c);
        let mut b = c.builder("g", c.unit);
        b.fails(c.i32);
        let x = b.local("x", c.i32);
        let y = b.local("y", c.i32);
        let (ok, err) = (b.local("ok", c.i32), b.local("err", c.i32));
        let decl = b.stmt(StmtKind::Declare(x));
        let one = lit_i32(&mut b, c.i32, 1);
        let call = b.expr(
            c.i32,
            ExprKind::Call {
                func: risky,
                args: vec![Arg::Value(one)],
            },
        );
        let v = read(&mut b, c.i32, ok);
        let set = b.stmt(StmtKind::Set(Place::local(x), v));
        let on_ok = b.block(if set_in_ok { vec![set] } else { vec![] });
        let e = read(&mut b, c.i32, err);
        let fail = b.stmt(StmtKind::Fail(e));
        let on_fail = b.block(vec![fail]);
        let tc = b.stmt(StmtKind::TryCall {
            call,
            ok: Some(ok),
            on_ok,
            err,
            on_fail,
        });
        let r = read(&mut b, c.i32, x);
        let use_x = let_(&mut b, y, r);
        b.body(vec![decl, tc, use_x]);
        c.add(b);
        c.p
    };
    assert_passes(&build(true));
    assert_finds(&build(false), Rule::UnsetLocal);
}

// ---- V204 bad-place ----

/// `fn f(o: Pt?) { o.!.x = 1.0 }`: a store through an optional flow proved present.
#[test]
fn v204_a_place_steps_through_an_optional_to_its_payload() {
    let mut c = Ctx::new();
    let pt = pt(&mut c);
    let opt = c.p.types.opt(pt);
    let mut b = c.builder("f", c.unit);
    let o = b.param("o", opt, ByValue);
    let v = lit_f64(&mut b, c.f64, 1.0);
    let place = Place::local(o).with(Step::Unwrap).with(Step::Field(0));
    let set = b.stmt(StmtKind::Set(place, v));
    b.body(vec![set]);
    c.add(b);
    assert_passes(&c.p);
}

fn bad_place(step: Step) -> Program {
    let mut c = Ctx::new();
    let pt = pt(&mut c);
    let mut b = c.builder("f", c.unit);
    let p = b.param("p", pt, ByValue);
    let v = lit_f64(&mut b, c.f64, 1.0);
    let set = b.stmt(StmtKind::Set(Place::local(p).with(step), v));
    b.body(vec![set]);
    c.add(b);
    c.p
}

#[test]
fn v204_bad_place() {
    assert_passes(&bad_place(Step::Field(1)));
    // A field past the record's last.
    assert_finds(&bad_place(Step::Field(2)), Rule::BadPlace);
    // A tuple item, a component and an entry of a record.
    assert_finds(&bad_place(Step::Item(0)), Rule::BadPlace);
    assert_finds(&bad_place(Step::Comp(0)), Rule::BadPlace);
    // `Unwrap` steps into an optional only.
    assert_finds(&bad_place(Step::Unwrap), Rule::BadPlace);
}

#[test]
fn v204_an_index_and_a_key_are_locals_of_the_right_type() {
    let build = |index_ty_is_int: bool| {
        let mut c = Ctx::new();
        let list = c.p.types.list(c.f64, None);
        let mut b = c.builder("f", c.unit);
        let xs = b.param("xs", list, ByValue);
        let i = b.param("i", if index_ty_is_int { c.i32 } else { c.f64 }, ByValue);
        let v = lit_f64(&mut b, c.f64, 1.0);
        let set = b.stmt(StmtKind::Set(Place::local(xs).with(Step::Index(i)), v));
        b.body(vec![set]);
        c.add(b);
        c.p
    };
    assert_passes(&build(true));
    assert_finds(&build(false), Rule::BadPlace);

    let build = |key_ok: bool| {
        let mut c = Ctx::new();
        let map = c.p.types.map(c.str_, c.i32);
        let mut b = c.builder("f", c.unit);
        let m = b.param("m", map, ByValue);
        let k = b.param("k", if key_ok { c.str_ } else { c.i32 }, ByValue);
        let v = lit_i32(&mut b, c.i32, 1);
        let set = b.stmt(StmtKind::Set(Place::local(m).with(Step::Entry(k)), v));
        b.body(vec![set]);
        c.add(b);
        c.p
    };
    assert_passes(&build(true));
    assert_finds(&build(false), Rule::BadPlace);
}

// ---- V301 type-mismatch ----

fn type_mismatch(broken: bool) -> Program {
    let mut c = Ctx::new();
    c.unit_fn(|b, c| {
        let x = b.local("x", c.i32);
        let v = if broken {
            lit_f64(b, c.f64, 1.0)
        } else {
            lit_i32(b, c.i32, 1)
        };
        vec![let_(b, x, v)]
    });
    c.p
}

#[test]
fn v301_type_mismatch() {
    assert_passes(&type_mismatch(false));
    assert_finds(&type_mismatch(true), Rule::TypeMismatch);
}

/// `[u8] == Bytes` compares (`[decide.bytes-lists]`): the verifier takes the two forms as
/// comparable at any depth, while a `[int]` against a `Bytes` is still one type too many.
#[test]
fn v301_bytes_and_u8_lists_are_comparable() {
    let build = |comparable: bool| {
        let mut c = Ctx::new();
        let list = c.p.types.list(c.u8, None);
        let rhs_ty = if comparable {
            c.p.types.bytes()
        } else {
            c.p.types.list(c.i32, None)
        };
        let rhs = if comparable {
            Value::Bytes(vec![1])
        } else {
            Value::List(vec![Value::Int(1)])
        };
        c.unit_fn(|b, c| {
            let lhs = b.expr(list, ExprKind::Lit(Value::List(vec![Value::Int(1)])));
            let rhs = b.expr(rhs_ty, ExprKind::Lit(rhs));
            let e = b.expr(c.bool_, ExprKind::Eq(lhs, rhs));
            let r = b.local("r", c.bool_);
            vec![let_(b, r, e), ret_unit(b)]
        });
        c.p
    };
    assert_passes(&build(true));
    assert_finds(&build(false), Rule::TypeMismatch);
}

#[test]
fn v301_a_call_argument_and_a_condition_have_their_types() {
    let build = |arg_ok: bool| {
        let mut c = Ctx::new();
        let f = risky(&mut c);
        c.unit_fn(|b, c| {
            let r = b.local("r", c.i32);
            let e = b.local("e", c.i32);
            let a = if arg_ok {
                lit_i32(b, c.i32, 1)
            } else {
                lit_f64(b, c.f64, 1.0)
            };
            let call = b.expr(
                c.i32,
                ExprKind::Call {
                    func: f,
                    args: vec![Arg::Value(a)],
                },
            );
            let on_ok = empty_block(b);
            let fail = ret_unit(b);
            let on_fail = b.block(vec![fail]);
            vec![b.stmt(StmtKind::TryCall {
                call,
                ok: Some(r),
                on_ok,
                err: e,
                on_fail,
            })]
        });
        c.p
    };
    assert_passes(&build(true));
    assert_finds(&build(false), Rule::TypeMismatch);

    let build = |cond_ok: bool| {
        let mut c = Ctx::new();
        c.unit_fn(|b, c| {
            let cond = if cond_ok {
                lit_bool(b, c.bool_, true)
            } else {
                lit_i32(b, c.i32, 1)
            };
            let (then, els) = (empty_block(b), empty_block(b));
            vec![b.stmt(StmtKind::If { cond, then, els })]
        });
        c.p
    };
    assert_passes(&build(true));
    assert_finds(&build(false), Rule::TypeMismatch);
}

// ---- V302 bad-operand ----

fn bad_operand(broken: bool) -> Program {
    let mut c = Ctx::new();
    let t = if broken { c.bool_ } else { c.i32 };
    c.unit_fn(|b, c| {
        let r = b.local("r", c.bool_);
        let lit = |b: &mut FuncBuilder| {
            if broken { lit_bool(b, t, true) } else { lit_i32(b, t, 1) }
        };
        let (x, y) = (lit(b), lit(b));
        let cmp = b.expr(
            c.bool_,
            ExprKind::Cmp {
                op: CmpOp::Lt,
                a: x,
                b: y,
            },
        );
        vec![let_(b, r, cmp)]
    });
    c.p
}

#[test]
fn v302_bad_operand() {
    assert_passes(&bad_operand(false));
    // Ordering booleans.
    assert_finds(&bad_operand(true), Rule::BadOperand);
}

#[test]
fn v302_cross_needs_a_vec3_and_an_integer_op_its_own_type() {
    let mut c = Ctx::new();
    c.unit_fn(|b, c| {
        let r = b.local("r", c.f64);
        let (x, y) = (lit_f64(b, c.f64, 1.0), lit_f64(b, c.f64, 2.0));
        let add = b.expr(
            c.f64,
            ExprKind::Int {
                op: IntOp::Add,
                ity: IntTy::I32,
                a: x,
                b: Some(y),
            },
        );
        vec![let_(b, r, add)]
    });
    assert_finds(&c.p, Rule::TypeMismatch);

    let build = |n: u8| {
        let mut c = Ctx::new();
        let v = c.p.types.vec(n, FloatTy::F64);
        let mut b = c.builder("f", c.unit);
        let (a, bb) = (b.param("a", v, ByValue), b.param("b", v, ByValue));
        let r = b.local("r", v);
        let (ea, eb) = (read(&mut b, v, a), read(&mut b, v, bb));
        let cross = b.expr(
            v,
            ExprKind::Vector {
                op: VecOp::Cross,
                vty: VecTy { n, of: FloatTy::F64 },
                args: vec![ea, eb],
            },
        );
        let s = let_(&mut b, r, cross);
        b.body(vec![s]);
        c.add(b);
        c.p
    };
    assert_passes(&build(3));
    assert_finds(&build(2), Rule::BadOperand);
}

// ---- V303 bad-arity ----

fn bad_arity(broken: bool) -> Program {
    let mut c = Ctx::new();
    let pt = pt(&mut c);
    c.unit_fn(|b, c| {
        let r = b.local("r", pt);
        let mut fields = vec![lit_f64(b, c.f64, 1.0)];
        if !broken {
            fields.push(lit_f64(b, c.f64, 2.0));
        }
        let make = b.expr(pt, ExprKind::Make { fields });
        vec![let_(b, r, make)]
    });
    c.p
}

#[test]
fn v303_bad_arity() {
    assert_passes(&bad_arity(false));
    assert_finds(&bad_arity(true), Rule::BadArity);
}

#[test]
fn v303_a_binary_op_without_its_second_operand() {
    let build = |second: bool| {
        let mut c = Ctx::new();
        c.unit_fn(|b, c| {
            let r = b.local("r", c.i32);
            let x = lit_i32(b, c.i32, 1);
            let y = second.then(|| lit_i32(b, c.i32, 2));
            let add = b.expr(
                c.i32,
                ExprKind::Int {
                    op: IntOp::Add,
                    ity: IntTy::I32,
                    a: x,
                    b: y,
                },
            );
            vec![let_(b, r, add)]
        });
        c.p
    };
    assert_passes(&build(true));
    assert_finds(&build(false), Rule::BadArity);
}

// ---- V304 bad-index ----

fn bad_index(i: u32) -> Program {
    let mut c = Ctx::new();
    let pt = pt(&mut c);
    let mut b = c.builder("f", c.unit);
    let p = b.param("p", pt, ByValue);
    let r = b.local("r", c.f64);
    let ep = read(&mut b, pt, p);
    let field = b.expr(c.f64, ExprKind::Field(ep, i));
    let s = let_(&mut b, r, field);
    b.body(vec![s]);
    c.add(b);
    c.p
}

#[test]
fn v304_bad_index() {
    assert_passes(&bad_index(1));
    assert_finds(&bad_index(2), Rule::BadIndex);
}

// ---- V305 bad-literal ----

fn bad_literal(broken: bool) -> Program {
    let mut c = Ctx::new();
    c.unit_fn(|b, c| {
        let x = b.local("x", c.i32);
        let lit = if broken {
            lit_str(b, c.i32, "no")
        } else {
            lit_i32(b, c.i32, 5)
        };
        vec![let_(b, x, lit)]
    });
    c.p
}

#[test]
fn v305_bad_literal() {
    assert_passes(&bad_literal(false));
    assert_finds(&bad_literal(true), Rule::BadLiteral);
}

#[test]
fn v305_an_integer_literal_fits_its_width_and_a_constant_its_type() {
    let build = |n: i64| {
        let mut c = Ctx::new();
        c.unit_fn(|b, c| {
            let x = b.local("x", c.u8);
            let lit = lit_i32(b, c.u8, n);
            vec![let_(b, x, lit)]
        });
        c.p
    };
    assert_passes(&build(255));
    assert_finds(&build(256), Rule::BadLiteral);

    let build = |value: Value| {
        let mut c = Ctx::new();
        c.p.consts.push(Constant {
            name: "K".into(),
            ty: c.i32,
            value: Some(value),
        });
        c.p
    };
    assert_passes(&build(Value::Int(3)));
    assert_finds(&build(Value::Bool(true)), Rule::BadLiteral);
}

// ---- V306 retype-not-wider ----

fn retype(from: Option<u32>, to: Option<u32>) -> Program {
    let mut c = Ctx::new();
    let a = c.p.types.list(c.i32, from);
    let w = c.p.types.list(c.i32, to);
    let mut b = c.builder("f", c.unit);
    let xs = b.param("xs", a, ByValue);
    let r = b.local("r", w);
    let ex = read(&mut b, a, xs);
    let re = b.expr(w, ExprKind::Retype(ex));
    let s = let_(&mut b, r, re);
    b.body(vec![s]);
    c.add(b);
    c.p
}

#[test]
fn v306_retype_only_to_a_wider_max() {
    assert_passes(&retype(Some(4), Some(8)));
    assert_passes(&retype(Some(4), None));
    assert_finds(&retype(Some(8), Some(4)), Rule::RetypeNotWider);
    assert_finds(&retype(None, Some(4)), Rule::RetypeNotWider);
}

// ---- V401 non-exhaustive, V402 duplicate-arm, V403 bad-pattern ----

fn switch_enum(arms: &[u32], default: bool, pat: impl Fn(u32) -> Pat) -> Program {
    let mut c = Ctx::new();
    let col = color(&mut c);
    let mut b = c.builder("f", c.unit);
    let v = b.param("v", col, ByValue);
    let on = read(&mut b, col, v);
    let arms: Vec<Arm> = arms
        .iter()
        .map(|i| Arm {
            pat: pat(*i),
            binds: vec![],
            body: empty_block(&mut b),
        })
        .collect();
    let default = default.then(|| empty_block(&mut b));
    let sw = b.stmt(StmtKind::Switch { on, arms, default });
    b.body(vec![sw]);
    c.add(b);
    c.p
}

#[test]
fn v401_switch_coverage() {
    assert_passes(&switch_enum(&[0, 1], false, Pat::Tag));
    assert_passes(&switch_enum(&[0], true, Pat::Tag));
    let found = assert_finds(&switch_enum(&[0], false, Pat::Tag), Rule::NonExhaustive);
    assert!(matches!(found[0].node, Node::Stmt(_)));
}

#[test]
fn v401_an_integer_or_string_switch_needs_a_default() {
    let build = |default: bool, on_str: bool| {
        let mut c = Ctx::new();
        let ty = if on_str { c.str_ } else { c.i32 };
        let mut b = c.builder("f", c.unit);
        let v = b.param("v", ty, ByValue);
        let on = read(&mut b, ty, v);
        let pat = if on_str { Pat::Str("a".into()) } else { Pat::Int(1) };
        let body = empty_block(&mut b);
        let arms = vec![Arm {
            pat,
            binds: vec![],
            body,
        }];
        let default = default.then(|| empty_block(&mut b));
        let sw = b.stmt(StmtKind::Switch { on, arms, default });
        b.body(vec![sw]);
        c.add(b);
        c.p
    };
    for on_str in [false, true] {
        assert_passes(&build(true, on_str));
        assert_finds(&build(false, on_str), Rule::NonExhaustive);
    }
}

#[test]
fn v402_duplicate_arm() {
    assert_passes(&switch_enum(&[0, 1], false, Pat::Tag));
    assert_finds(&switch_enum(&[1, 1, 0], false, Pat::Tag), Rule::DuplicateArm);
}

#[test]
fn v403_bad_pattern() {
    // A pattern of another kind, and a tag past the last member.
    assert_finds(&switch_enum(&[0, 1], true, |i| Pat::Int(i as i64)), Rule::BadPattern);
    assert_finds(&switch_enum(&[0, 2], true, Pat::Tag), Rule::BadPattern);
}

#[test]
fn v403_a_union_arm_binds_the_fields_of_its_case() {
    let build = |bind_w_as_f64: bool| {
        let mut c = Ctx::new();
        let sh = shape(&mut c);
        let mut b = c.builder("f", c.unit);
        let v = b.param("v", sh, ByValue);
        let r = b.local("r", c.f64);
        let w = b.local("w", if bind_w_as_f64 { c.f64 } else { c.i32 });
        let h = b.local("h", c.f64);
        let on = read(&mut b, sh, v);
        let (b0, b1) = (empty_block(&mut b), empty_block(&mut b));
        let sw = b.stmt(StmtKind::Switch {
            on,
            arms: vec![
                Arm {
                    pat: Pat::Tag(0),
                    binds: vec![r],
                    body: b0,
                },
                Arm {
                    pat: Pat::Tag(1),
                    binds: vec![w, h],
                    body: b1,
                },
            ],
            default: None,
        });
        b.body(vec![sw]);
        c.add(b);
        c.p
    };
    assert_passes(&build(true));
    assert_finds(&build(false), Rule::BadPattern);

    // Too few binders.
    let mut c = Ctx::new();
    let sh = shape(&mut c);
    let mut b = c.builder("f", c.unit);
    let v = b.param("v", sh, ByValue);
    let on = read(&mut b, sh, v);
    let body = empty_block(&mut b);
    let default = Some(empty_block(&mut b));
    let sw = b.stmt(StmtKind::Switch {
        on,
        arms: vec![Arm {
            pat: Pat::Tag(0),
            binds: vec![],
            body,
        }],
        default,
    });
    b.body(vec![sw]);
    c.add(b);
    assert_finds(&c.p, Rule::BadPattern);
}

// ---- V404 bad-label ----

fn label_program(break_in_loop: bool) -> Program {
    let mut c = Ctx::new();
    c.unit_fn(|b, _| {
        let brk = b.stmt(StmtKind::Break(Label(0)));
        let body = b.block(if break_in_loop { vec![brk] } else { vec![] });
        let lp = b.stmt(StmtKind::Loop { label: Label(0), body });
        if break_in_loop { vec![lp] } else { vec![lp, brk] }
    });
    c.p
}

#[test]
fn v404_bad_label() {
    assert_passes(&label_program(true));
    // A break after its loop ended.
    assert_finds(&label_program(false), Rule::BadLabel);
}

#[test]
fn v404_two_loops_share_no_label_and_a_break_names_an_enclosing_one() {
    let build = |second: u32| {
        let mut c = Ctx::new();
        c.unit_fn(|b, _| {
            let (b1, b2) = (b.block(vec![]), b.block(vec![]));
            let l1 = b.stmt(StmtKind::Loop {
                label: Label(0),
                body: b1,
            });
            let l2 = b.stmt(StmtKind::Loop {
                label: Label(second),
                body: b2,
            });
            vec![l1, l2]
        });
        c.p
    };
    assert_passes(&build(1));
    assert_finds(&build(0), Rule::BadLabel);
}

// ---- V202 and V601 on a `while`'s test block ----

/// `while { let t = true } t { <body> }`; the body block is `body_stmts`, and `after` runs after
/// the loop. The test block's local is `t`.
fn while_test_program(use_in_body: bool, use_after: bool, share_block: bool) -> Program {
    let mut c = Ctx::new();
    c.unit_fn(|b, c| {
        let t = b.local("t", c.bool_);
        let y = b.local("y", c.bool_);
        let lit = lit_bool(b, c.bool_, true);
        let bind = let_(b, t, lit);
        let test = b.block(vec![bind]);
        let cond = read(b, c.bool_, t);
        let mut body_stmts = Vec::new();
        if use_in_body {
            let r = read(b, c.bool_, t);
            body_stmts.push(let_(b, y, r));
        }
        let body = if share_block { test } else { b.block(body_stmts) };
        let w = b.stmt(StmtKind::While {
            label: Label(0),
            test,
            cond,
            body,
        });
        if use_after {
            let r = read(b, c.bool_, t);
            vec![w, let_(b, y, r)]
        } else {
            vec![w]
        }
    });
    c.p
}

#[test]
fn v202_a_whiles_test_locals_reach_its_condition_and_body_and_no_further() {
    assert_passes(&while_test_program(false, false, false));
    assert_passes(&while_test_program(true, false, false));
    assert_finds(&while_test_program(false, true, false), Rule::OutOfScope);
}

#[test]
fn v601_a_whiles_test_block_is_not_its_body() {
    assert_finds(&while_test_program(false, false, true), Rule::SharedNode);
}

#[test]
fn v202_a_whiles_condition_cannot_read_a_local_of_its_body() {
    let mut c = Ctx::new();
    c.unit_fn(|b, c| {
        let t = b.local("t", c.bool_);
        let lit = lit_bool(b, c.bool_, true);
        let bind = let_(b, t, lit);
        let body = b.block(vec![bind]);
        let test = b.block(vec![]);
        let cond = read(b, c.bool_, t);
        vec![b.stmt(StmtKind::While {
            label: Label(0),
            test,
            cond,
            body,
        })]
    });
    assert_finds(&c.p, Rule::OutOfScope);
}

// ---- KeyMissing: the non-trapping test behind a lazy map default ----

/// `fn f(m: [string: i32], k: <key_ty>) { let r = key-missing m, k }` with the result typed `res`.
fn key_missing(key_ty: fn(&Ctx) -> TypeId, res: fn(&Ctx) -> TypeId, over_map: bool) -> Program {
    let mut c = Ctx::new();
    let map = c.p.types.map(c.str_, c.i32);
    let mut b = c.builder("f", c.unit);
    let m = b.param("m", if over_map { map } else { c.i32 }, ByValue);
    let k = b.param("k", key_ty(&c), ByValue);
    let r = b.local("r", res(&c));
    let e = b.expr(
        res(&c),
        ExprKind::KeyMissing {
            place: Place::local(m),
            key: k,
        },
    );
    let s = let_(&mut b, r, e);
    b.body(vec![s]);
    c.add(b);
    c.p
}

#[test]
fn v302_key_missing_asks_a_map_for_a_key_of_its_type_and_gives_a_bool() {
    assert_passes(&key_missing(|c| c.str_, |c| c.bool_, true));
    assert_finds(&key_missing(|c| c.str_, |c| c.bool_, false), Rule::BadOperand);
    assert_finds(&key_missing(|c| c.i32, |c| c.bool_, true), Rule::TypeMismatch);
    assert_finds(&key_missing(|c| c.str_, |c| c.i32, true), Rule::TypeMismatch);
}

// ---- V405 bad-return ----

#[test]
fn v405_bad_return() {
    // A unit function returns nothing; a value function returns its type.
    let build = |with_value: bool| {
        let mut c = Ctx::new();
        c.unit_fn(|b, c| {
            if with_value {
                let v = lit_i32(b, c.i32, 1);
                vec![ret(b, v)]
            } else {
                vec![ret_unit(b)]
            }
        });
        c.p
    };
    assert_passes(&build(false));
    assert_finds(&build(true), Rule::BadReturn);

    // A bare return in a function with a result.
    let mut c = Ctx::new();
    let mut b = c.builder("f", c.i32);
    let r = ret_unit(&mut b);
    b.body(vec![r]);
    c.add(b);
    assert_finds(&c.p, Rule::BadReturn);
}

#[test]
fn v405_fail_needs_a_failing_function_and_its_failure_type() {
    let build = |fails: bool, value_ty_ok: bool| {
        let mut c = Ctx::new();
        let mut b = c.builder("f", c.unit);
        if fails {
            b.fails(c.i32);
        }
        let v = if value_ty_ok {
            lit_i32(&mut b, c.i32, 1)
        } else {
            lit_f64(&mut b, c.f64, 1.0)
        };
        let f = b.stmt(StmtKind::Fail(v));
        b.body(vec![f]);
        c.add(b);
        c.p
    };
    assert_passes(&build(true, true));
    assert_finds(&build(false, true), Rule::BadReturn);
    assert_finds(&build(true, false), Rule::BadReturn);
}

// ---- V501 failing-call-outside-trycall, V502 bad-trycall ----

fn failing_call(in_trycall: bool) -> Program {
    let mut c = Ctx::new();
    let f = risky(&mut c);
    c.unit_fn(|b, c| {
        let a = lit_i32(b, c.i32, 1);
        let call = b.expr(
            c.i32,
            ExprKind::Call {
                func: f,
                args: vec![Arg::Value(a)],
            },
        );
        if in_trycall {
            let (r, e) = (b.local("r", c.i32), b.local("e", c.i32));
            let on_ok = empty_block(b);
            let fail = ret_unit(b);
            let on_fail = b.block(vec![fail]);
            vec![b.stmt(StmtKind::TryCall {
                call,
                ok: Some(r),
                on_ok,
                err: e,
                on_fail,
            })]
        } else {
            vec![b.stmt(StmtKind::Eval(call))]
        }
    });
    c.p
}

#[test]
fn v501_failing_call_outside_trycall() {
    assert_passes(&failing_call(true));
    let found = assert_finds(&failing_call(false), Rule::FailingCallOutsideTryCall);
    assert!(matches!(found[0].node, Node::Expr(_)));
}

#[test]
fn v501_a_failing_call_nested_in_an_expression() {
    let mut c = Ctx::new();
    let f = risky(&mut c);
    c.unit_fn(|b, c| {
        let r = b.local("r", c.i32);
        let a = lit_i32(b, c.i32, 1);
        let call = b.expr(
            c.i32,
            ExprKind::Call {
                func: f,
                args: vec![Arg::Value(a)],
            },
        );
        let one = lit_i32(b, c.i32, 1);
        let add = b.expr(
            c.i32,
            ExprKind::Int {
                op: IntOp::Add,
                ity: IntTy::I32,
                a: call,
                b: Some(one),
            },
        );
        vec![let_(b, r, add)]
    });
    assert_finds(&c.p, Rule::FailingCallOutsideTryCall);
}

#[test]
fn v502_bad_trycall() {
    // The call must fail; `ok` and `err` have the call's result and failure types.
    let build = |callee_fails: bool, ok_ty_f64: bool, err_ty_f64: bool| {
        let mut c = Ctx::new();
        let f = if callee_fails {
            risky(&mut c)
        } else {
            let mut b = c.builder("safe", c.i32);
            let x = b.param("x", c.i32, ByValue);
            let e = read(&mut b, c.i32, x);
            let r = ret(&mut b, e);
            b.body(vec![r]);
            c.add(b)
        };
        c.unit_fn(|b, c| {
            let r = b.local("r", if ok_ty_f64 { c.f64 } else { c.i32 });
            let e = b.local("e", if err_ty_f64 { c.f64 } else { c.i32 });
            let a = lit_i32(b, c.i32, 1);
            let call = b.expr(
                c.i32,
                ExprKind::Call {
                    func: f,
                    args: vec![Arg::Value(a)],
                },
            );
            let on_ok = empty_block(b);
            let fail = ret_unit(b);
            let on_fail = b.block(vec![fail]);
            vec![b.stmt(StmtKind::TryCall {
                call,
                ok: Some(r),
                on_ok,
                err: e,
                on_fail,
            })]
        });
        c.p
    };
    assert_passes(&build(true, false, false));
    assert_finds(&build(false, false, false), Rule::BadTryCall);
    assert_finds(&build(true, true, false), Rule::BadTryCall);
    assert_finds(&build(true, false, true), Rule::BadTryCall);
}

#[test]
fn v502_the_call_of_a_trycall_is_a_call() {
    let mut c = Ctx::new();
    c.unit_fn(|b, c| {
        let e = b.local("e", c.i32);
        let lit = lit_i32(b, c.i32, 1);
        let (on_ok, on_fail) = (empty_block(b), empty_block(b));
        vec![b.stmt(StmtKind::TryCall {
            call: lit,
            ok: None,
            on_ok,
            err: e,
            on_fail,
        })]
    });
    assert_finds(&c.p, Rule::BadTryCall);
}

#[test]
fn trycall_scope_ok_stays_in_scope_after_a_diverging_on_fail_only() {
    let build = |diverges: bool| {
        let mut c = Ctx::new();
        let f = risky(&mut c);
        c.unit_fn(|b, c| {
            let (r, e, after) = (b.local("r", c.i32), b.local("e", c.i32), b.local("after", c.i32));
            let a = lit_i32(b, c.i32, 1);
            let call = b.expr(
                c.i32,
                ExprKind::Call {
                    func: f,
                    args: vec![Arg::Value(a)],
                },
            );
            let on_ok = empty_block(b);
            let on_fail = if diverges {
                let fail = ret_unit(b);
                b.block(vec![fail])
            } else {
                empty_block(b)
            };
            let t = b.stmt(StmtKind::TryCall {
                call,
                ok: Some(r),
                on_ok,
                err: e,
                on_fail,
            });
            let er = read(b, c.i32, r);
            let use_r = let_(b, after, er);
            vec![t, use_r]
        });
        c.p
    };
    assert_passes(&build(true));
    assert_finds(&build(false), Rule::OutOfScope);
}

// ---- V601 shared-node, V602 bad-id, V603 bad-span, V604 bad-entry ----

fn shared_node(broken: bool) -> Program {
    let mut c = Ctx::new();
    c.unit_fn(|b, c| {
        let r = b.local("r", c.i32);
        let x = lit_i32(b, c.i32, 1);
        let y = if broken { x } else { lit_i32(b, c.i32, 1) };
        let add = b.expr(
            c.i32,
            ExprKind::Int {
                op: IntOp::Add,
                ity: IntTy::I32,
                a: x,
                b: Some(y),
            },
        );
        vec![let_(b, r, add)]
    });
    c.p
}

#[test]
fn v601_shared_node() {
    assert_passes(&shared_node(false));
    assert_finds(&shared_node(true), Rule::SharedNode);
}

#[test]
fn v601_a_cycle_ends_in_a_finding_not_a_hang() {
    let mut c = Ctx::new();
    c.unit_fn(|b, c| {
        let r = b.local("r", c.bool_);
        // Expression 0 is its own operand.
        let not = b.expr(c.bool_, ExprKind::Not(ExprId(0)));
        vec![let_(b, r, not)]
    });
    assert_finds(&c.p, Rule::SharedNode);
}

fn bad_id(broken: bool) -> Program {
    let mut c = Ctx::new();
    c.unit_fn(|b, c| {
        let x = b.local("x", c.i32);
        let one = lit_i32(b, c.i32, 1);
        let s = let_(b, x, one);
        if broken { vec![s, StmtId(99)] } else { vec![s] }
    });
    c.p
}

#[test]
fn v602_bad_id() {
    assert_passes(&bad_id(false));
    assert_finds(&bad_id(true), Rule::BadId);

    // An expression, a callee and a constant outside their arenas.
    let mut c = Ctx::new();
    c.unit_fn(|b, c| {
        let x = b.local("x", c.i32);
        let call = b.expr(
            c.i32,
            ExprKind::Call {
                func: FuncId(40),
                args: vec![],
            },
        );
        vec![let_(b, x, call), let_(b, x, ExprId(77))]
    });
    let found = verify(&c.p);
    assert!(found.iter().filter(|f| f.rule == Rule::BadId).count() >= 2, "{found:?}");
    let mut c = Ctx::new();
    c.unit_fn(|b, c| {
        let x = b.local("x", c.i32);
        let k = b.expr(c.i32, ExprKind::Const(ConstId(3)));
        vec![let_(b, x, k)]
    });
    assert_finds(&c.p, Rule::BadId);
}

fn bad_span(file: u32) -> Program {
    let mut c = Ctx::new();
    c.unit_fn(|b, c| {
        let x = b.local("x", c.i32);
        b.span = SrcSpan::new(file, 3, 9);
        let one = lit_i32(b, c.i32, 1);
        vec![let_(b, x, one)]
    });
    c.p
}

#[test]
fn v603_bad_span() {
    assert_passes(&bad_span(0));
    assert_finds(&bad_span(4), Rule::BadSpan);
}

#[test]
fn v604_bad_entry() {
    let build = |f: u32| {
        let mut c = Ctx::new();
        c.unit_fn(|_, _| vec![]);
        c.p.entries.push(("main".into(), FuncId(f)));
        c.p
    };
    assert_passes(&build(0));
    assert_finds(&build(5), Rule::BadEntry);
}

// ---- the rules themselves ----

#[test]
fn every_rule_has_a_unique_code_and_name_and_is_in_the_readme() {
    let readme = include_str!("../../README.md");
    let mut codes = std::collections::HashSet::new();
    let mut names = std::collections::HashSet::new();
    for r in Rule::ALL {
        assert!(codes.insert(r.code()), "duplicate code {}", r.code());
        assert!(names.insert(r.name()), "duplicate name {}", r.name());
        assert!(readme.contains(r.code()), "README lacks {}", r.code());
    }
}

// ---- V605 bad-param ----

#[test]
fn v605_bad_param() {
    // One param over a constant of the given type and place in the table.
    let build = |param_record: bool, konst: u32| {
        let mut c = Ctx::new();
        let kind = if param_record {
            RecordKind::Param
        } else {
            RecordKind::Plain
        };
        let t = c.p.types.declare_record_of(decl(0), "ParamF64", kind);
        c.p.types.define_record(t, vec![Field::new("value", c.f64)]);
        c.p.consts.push(Constant {
            name: "speed".into(),
            ty: t,
            value: Some(Value::Record(vec![Value::F64(1.0)])),
        });
        c.p.params.push(ParamDecl {
            id: bench_rt::ParamId(0),
            konst: ConstId(konst),
        });
        c.p
    };
    assert_passes(&build(true, 0));
    assert_finds(&build(true, 3), Rule::BadParam);
    assert_finds(&build(false, 0), Rule::BadParam);
}
