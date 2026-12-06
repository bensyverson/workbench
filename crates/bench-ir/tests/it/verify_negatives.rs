//! Negative tests the review added: each breaks one rule that no earlier test exercised alone
//! (deleting the rule's check left `verify_rules` green). Each program verifies clean unbroken.

use crate::common;
use bench_ir::*;
use common::*;

/// A `fn f() -> unit` whose body is the statements `f` builds, then a bare `Return`.
fn prog(mut c: Ctx, f: impl FnOnce(&mut FuncBuilder, &mut Ctx) -> Vec<StmtId>) -> Program {
    let mut b = c.builder("f", c.unit);
    let mut stmts = f(&mut b, &mut c);
    stmts.push(ret_unit(&mut b));
    b.body(stmts);
    c.add(b);
    c.p
}

fn check(build: impl Fn(bool) -> Program, rule: Rule) {
    assert_passes(&build(false));
    assert_finds(&build(true), rule);
}

#[test]
fn a_block_with_two_parents_is_shared() {
    check(
        |broken| {
            prog(Ctx::new(), |b, c| {
                let cond = lit_bool(b, c.bool_, true);
                let then = b.block(vec![]);
                let els = if broken { then } else { b.block(vec![]) };
                vec![b.stmt(StmtKind::If { cond, then, els })]
            })
        },
        Rule::SharedNode,
    );
}

#[test]
fn a_statement_in_two_blocks_is_shared() {
    // A statement with no expression, so no other node is shared with it.
    check(
        |broken| {
            prog(Ctx::new(), |b, c| {
                let brk = b.stmt(StmtKind::Break(Label(1)));
                let cond = lit_bool(b, c.bool_, true);
                let then = b.block(vec![brk]);
                let other = if broken { brk } else { b.stmt(StmtKind::Break(Label(1))) };
                let els = b.block(vec![other]);
                let iff = b.stmt(StmtKind::If { cond, then, els });
                let body = b.block(vec![iff]);
                vec![b.stmt(StmtKind::Loop { label: Label(1), body })]
            })
        },
        Rule::SharedNode,
    );
}

#[test]
fn return_gives_the_functions_result_type() {
    check(
        |broken| {
            let mut c = Ctx::new();
            let mut b = c.builder("f", c.i32);
            let ty = if broken { c.str_ } else { c.i32 };
            let v = b.expr(
                ty,
                ExprKind::Lit(if broken { Value::Str("x".into()) } else { Value::Int(1) }),
            );
            let r = ret(&mut b, v);
            b.body(vec![r]);
            c.add(b);
            c.p
        },
        Rule::BadReturn,
    );
}

#[test]
fn a_removed_item_lands_in_a_local_of_the_items_type() {
    check(
        |broken| {
            let mut c = Ctx::new();
            let l = c.p.types.list(c.i32, None);
            prog(c, |b, c| {
                let xs = b.local("xs", l);
                let init = b.expr(l, ExprKind::Lit(Value::List(vec![])));
                let s = let_(b, xs, init);
                let d = b.local("d", if broken { c.str_ } else { c.i32 });
                let rm = b.stmt(StmtKind::Change {
                    place: Place::local(xs),
                    op: ChangeOp::RemoveFirst,
                    args: vec![],
                    dst: Some(d),
                });
                vec![s, rm]
            })
        },
        Rule::TypeMismatch,
    );
}

#[test]
fn a_change_with_no_item_takes_no_destination() {
    check(
        |broken| {
            let mut c = Ctx::new();
            let l = c.p.types.list(c.i32, None);
            prog(c, |b, c| {
                let xs = b.local("xs", l);
                let init = b.expr(l, ExprKind::Lit(Value::List(vec![])));
                let s = let_(b, xs, init);
                let d = b.local("d", c.i32);
                let n = lit_i32(b, c.i32, 0);
                let cut = b.stmt(StmtKind::Change {
                    place: Place::local(xs),
                    op: ChangeOp::Truncate,
                    args: vec![n],
                    dst: if broken { Some(d) } else { None },
                });
                vec![s, cut]
            })
        },
        Rule::BadOperand,
    );
}

#[test]
fn a_change_takes_its_operations_argument_count() {
    check(
        |broken| {
            let mut c = Ctx::new();
            let l = c.p.types.list(c.i32, None);
            prog(c, |b, c| {
                let xs = b.local("xs", l);
                let init = b.expr(l, ExprKind::Lit(Value::List(vec![])));
                let s = let_(b, xs, init);
                let n = lit_i32(b, c.i32, 0);
                let cut = b.stmt(StmtKind::Change {
                    place: Place::local(xs),
                    op: ChangeOp::Truncate,
                    args: if broken { vec![] } else { vec![n] },
                    dst: None,
                });
                vec![s, cut]
            })
        },
        Rule::BadArity,
    );
}

#[test]
fn a_range_counts_with_its_bounds_type() {
    // The counter against the start, and the end against the start.
    for end_broken in [false, true] {
        check(
            |broken| {
                prog(Ctx::new(), |b, c| {
                    let i = b.local("i", if broken && !end_broken { c.u8 } else { c.i32 });
                    let start = lit_i32(b, c.i32, 0);
                    let end = lit_i32(b, if broken && end_broken { c.u8 } else { c.i32 }, 3);
                    let body = b.block(vec![]);
                    vec![b.stmt(StmtKind::ForRange {
                        label: Label(0),
                        counter: i,
                        start,
                        end,
                        body,
                    })]
                })
            },
            Rule::TypeMismatch,
        );
    }
}

#[test]
fn a_for_each_binding_has_the_items_type() {
    check(
        |broken| {
            let mut c = Ctx::new();
            let l = c.p.types.list(c.str_, None);
            prog(c, |b, c| {
                let xs = b.local("xs", l);
                let init = b.expr(l, ExprKind::Lit(Value::List(vec![])));
                let s = let_(b, xs, init);
                let item = b.local("item", if broken { c.i32 } else { c.str_ });
                let src = read(b, l, xs);
                let body = b.block(vec![]);
                vec![
                    s,
                    b.stmt(StmtKind::ForEach {
                        label: Label(0),
                        binding: item,
                        source: src,
                        body,
                    }),
                ]
            })
        },
        Rule::TypeMismatch,
    );
}

#[test]
fn widen_only_goes_to_a_type_that_holds_every_value() {
    check(
        |broken| {
            prog(Ctx::new(), |b, c| {
                let to = if broken { c.u8 } else { c.p.types.int(IntTy::I32) };
                let one = lit_i32(b, c.i32, 1);
                let conv = b.expr(
                    to,
                    ExprKind::Convert {
                        kind: ConvKind::Widen,
                        a: one,
                    },
                );
                vec![b.stmt(StmtKind::Eval(conv))]
            })
        },
        Rule::BadOperand,
    );
}

#[test]
fn a_map_entry_names_a_key_of_the_maps_key_type() {
    check(
        |broken| {
            let mut c = Ctx::new();
            let m = c.p.types.map(c.str_, c.i32);
            prog(c, |b, c| {
                let mp = b.local("m", m);
                let init = b.expr(m, ExprKind::Lit(Value::Map(vec![])));
                let s = let_(b, mp, init);
                let key = b.local("k", if broken { c.i32 } else { c.str_ });
                let ke = if broken {
                    lit_i32(b, c.i32, 1)
                } else {
                    lit_str(b, c.str_, "a")
                };
                let kl = let_(b, key, ke);
                let v = lit_i32(b, c.i32, 1);
                let set = b.stmt(StmtKind::Set(Place::local(mp).with(Step::Entry(key)), v));
                vec![s, kl, set]
            })
        },
        Rule::BadPlace,
    );
}

#[test]
fn cmp_orders_and_never_tests_equality() {
    check(
        |broken| {
            prog(Ctx::new(), |b, c| {
                let (x, y) = (lit_i32(b, c.i32, 1), lit_i32(b, c.i32, 2));
                let cmp = b.expr(
                    c.bool_,
                    ExprKind::Cmp {
                        op: if broken { CmpOp::Eq } else { CmpOp::Lt },
                        a: x,
                        b: y,
                    },
                );
                vec![b.stmt(StmtKind::Eval(cmp))]
            })
        },
        Rule::BadOperand,
    );
}

#[test]
fn select_arms_have_the_selects_type() {
    check(
        |broken| {
            prog(Ctx::new(), |b, c| {
                let cond = lit_bool(b, c.bool_, true);
                let x = lit_i32(b, c.i32, 1);
                let y = if broken {
                    lit_str(b, c.str_, "no")
                } else {
                    lit_i32(b, c.i32, 2)
                };
                let sel = b.expr(c.i32, ExprKind::Select { cond, a: x, b: y });
                vec![b.stmt(StmtKind::Eval(sel))]
            })
        },
        Rule::TypeMismatch,
    );
}

#[test]
fn a_float_negation_takes_one_operand() {
    check(
        |broken| {
            prog(Ctx::new(), |b, c| {
                let x = lit_f64(b, c.f64, 1.0);
                let y = lit_f64(b, c.f64, 2.0);
                let neg = b.expr(
                    c.f64,
                    ExprKind::Float {
                        op: FloatOp::Neg,
                        fty: FloatTy::F64,
                        a: x,
                        b: if broken { Some(y) } else { None },
                    },
                );
                vec![b.stmt(StmtKind::Eval(neg))]
            })
        },
        Rule::BadArity,
    );
}

fn span_at(file: u32, build: impl Fn(&mut FuncBuilder, &Ctx, SrcSpan, SrcSpan)) -> Program {
    let mut c = Ctx::new();
    let mut b = c.builder("f", c.unit);
    build(&mut b, &c, SrcSpan::new(file, 0, 1), SrcSpan::new(0, 0, 1));
    let r = ret_unit(&mut b);
    let mut f = b.finish();
    f.blocks[0].push(r);
    c.p.funcs.push(f);
    c.p
}

#[test]
fn a_bad_span_on_a_statement_a_local_or_an_expression_is_found_at_that_node() {
    // Only the node under test gets the bad span; the others keep file 0.
    let p = span_at(9, |b, c, bad, _good| {
        let x = b.local("x", c.i32);
        let one = lit_i32(b, c.i32, 1);
        b.span = bad;
        let s = let_(b, x, one);
        b.body(vec![s]);
    });
    let found = assert_finds(&p, Rule::BadSpan);
    assert!(found.iter().any(|f| f.node == Node::Stmt(StmtId(0))), "{found:?}");

    let p = span_at(9, |b, c, bad, good| {
        b.span = bad;
        let x = b.local("x", c.i32);
        b.span = good;
        let one = lit_i32(b, c.i32, 1);
        let s = let_(b, x, one);
        b.body(vec![s]);
    });
    let found = assert_finds(&p, Rule::BadSpan);
    assert!(found.iter().any(|f| f.node == Node::Local(LocalId(0))), "{found:?}");

    let p = span_at(9, |b, c, bad, good| {
        let x = b.local("x", c.i32);
        b.span = bad;
        let one = lit_i32(b, c.i32, 1);
        b.span = good;
        let s = let_(b, x, one);
        b.body(vec![s]);
    });
    let found = assert_finds(&p, Rule::BadSpan);
    assert!(found.iter().any(|f| f.node == Node::Expr(ExprId(0))), "{found:?}");
}

#[test]
fn a_bad_span_on_a_place_is_found_at_the_statement_that_holds_it() {
    let build = |file: u32| {
        span_at(file, |b, c, bad, _good| {
            let x = b.local("x", c.i32);
            let one = lit_i32(b, c.i32, 1);
            let s = let_(b, x, one);
            let two = lit_i32(b, c.i32, 2);
            let set = b.stmt(StmtKind::Set(Place::local(x).at(bad), two));
            b.body(vec![s, set]);
        })
    };
    assert_passes(&build(0));
    let found = assert_finds(&build(9), Rule::BadSpan);
    assert!(found.iter().any(|f| f.node == Node::Stmt(StmtId(1))), "{found:?}");
}

fn callee_i32_of_i32(c: &mut Ctx) -> FuncId {
    let mut b = c.builder("g", c.i32);
    let x = b.param("x", c.i32, ParamMode::Value);
    let v = read(&mut b, c.i32, x);
    let r = ret(&mut b, v);
    b.body(vec![r]);
    c.add(b)
}

#[test]
fn a_call_has_the_callees_arity_and_result_type() {
    check(
        |broken| {
            let mut c = Ctx::new();
            let g = callee_i32_of_i32(&mut c);
            prog(c, |b, c| {
                let a = lit_i32(b, c.i32, 1);
                let call = b.expr(
                    c.i32,
                    ExprKind::Call {
                        func: g,
                        args: if broken { vec![] } else { vec![Arg::Value(a)] },
                    },
                );
                vec![b.stmt(StmtKind::Eval(call))]
            })
        },
        Rule::BadArity,
    );
    check(
        |broken| {
            let mut c = Ctx::new();
            let g = callee_i32_of_i32(&mut c);
            prog(c, |b, c| {
                let a = lit_i32(b, c.i32, 1);
                let call = b.expr(
                    if broken { c.u8 } else { c.i32 },
                    ExprKind::Call {
                        func: g,
                        args: vec![Arg::Value(a)],
                    },
                );
                vec![b.stmt(StmtKind::Eval(call))]
            })
        },
        Rule::TypeMismatch,
    );
}

#[test]
fn wrap_and_unwrap_agree_with_the_optionals_inner_type() {
    check(
        |broken| {
            let mut c = Ctx::new();
            let o = c.p.types.opt(c.i32);
            prog(c, |b, c| {
                let x = if broken {
                    lit_str(b, c.str_, "x")
                } else {
                    lit_i32(b, c.i32, 1)
                };
                let w = b.expr(o, ExprKind::Wrap(x));
                vec![b.stmt(StmtKind::Eval(w))]
            })
        },
        Rule::TypeMismatch,
    );
    check(
        |broken| {
            let mut c = Ctx::new();
            let o = c.p.types.opt(c.i32);
            prog(c, |b, c| {
                let n = b.expr(o, ExprKind::None);
                let u = b.expr(if broken { c.str_ } else { c.i32 }, ExprKind::Unwrap(n));
                vec![b.stmt(StmtKind::Eval(u))]
            })
        },
        Rule::TypeMismatch,
    );
}

#[test]
fn a_constant_and_a_local_expression_have_their_declared_type() {
    check(
        |broken| {
            let mut c = Ctx::new();
            c.p.consts.push(Constant {
                name: "K".into(),
                ty: c.i32,
                value: Some(Value::Int(1)),
            });
            let ty = if broken { c.u8 } else { c.i32 };
            prog(c, |b, _| {
                let k = b.expr(ty, ExprKind::Const(ConstId(0)));
                vec![b.stmt(StmtKind::Eval(k))]
            })
        },
        Rule::TypeMismatch,
    );
    check(
        |broken| {
            prog(Ctx::new(), |b, c| {
                let x = b.local("x", c.i32);
                let one = lit_i32(b, c.i32, 1);
                let s = let_(b, x, one);
                let rd = read(b, if broken { c.u8 } else { c.i32 }, x);
                vec![s, b.stmt(StmtKind::Eval(rd))]
            })
        },
        Rule::TypeMismatch,
    );
}

#[test]
fn a_read_and_a_set_have_their_places_type() {
    let build = |broken: bool, set: bool| {
        let mut c = Ctx::new();
        let r = c.p.types.declare_record(decl(0), "P");
        c.p.types.define_record(r, vec![Field::new("a", c.i32)]);
        prog(c, |b, c| {
            let p = b.local("p", r);
            let init = b.expr(r, ExprKind::Lit(Value::Record(vec![Value::Int(1)])));
            let s = let_(b, p, init);
            let place = Place::local(p).with(Step::Field(0));
            let want = if broken { c.u8 } else { c.i32 };
            if set {
                let v = b.expr(want, ExprKind::Lit(Value::Int(1)));
                vec![s, b.stmt(StmtKind::Set(place, v))]
            } else {
                let rd = b.expr(want, ExprKind::Read(place));
                vec![s, b.stmt(StmtKind::Eval(rd))]
            }
        })
    };
    for set in [false, true] {
        assert_passes(&build(false, set));
        assert_finds(&build(true, set), Rule::TypeMismatch);
    }
}

#[test]
fn a_component_step_stays_inside_the_vector() {
    check(
        |broken| {
            let mut c = Ctx::new();
            let v = c.p.types.vec(3, FloatTy::F64);
            prog(c, |b, c| {
                let x = b.local("v", v);
                let init = b.expr(v, ExprKind::Lit(Value::Vec(vec![0.0, 0.0, 0.0])));
                let s = let_(b, x, init);
                let rd = b.expr(
                    c.f64,
                    ExprKind::Read(Place::local(x).with(Step::Comp(if broken { 3 } else { 2 }))),
                );
                vec![s, b.stmt(StmtKind::Eval(rd))]
            })
        },
        Rule::BadPlace,
    );
}

#[test]
fn cmp_orders_two_values_of_one_type() {
    check(
        |broken| {
            prog(Ctx::new(), |b, c| {
                let x = lit_i32(b, c.i32, 1);
                let y = lit_i32(b, if broken { c.u8 } else { c.i32 }, 2);
                let cmp = b.expr(
                    c.bool_,
                    ExprKind::Cmp {
                        op: CmpOp::Lt,
                        a: x,
                        b: y,
                    },
                );
                vec![b.stmt(StmtKind::Eval(cmp))]
            })
        },
        Rule::TypeMismatch,
    );
}

#[test]
fn eq_compares_two_values_of_one_type() {
    check(
        |broken| {
            prog(Ctx::new(), |b, c| {
                let x = lit_i32(b, c.i32, 1);
                let y = if broken {
                    lit_str(b, c.str_, "1")
                } else {
                    lit_i32(b, c.i32, 1)
                };
                let eq = b.expr(c.bool_, ExprKind::Eq(x, y));
                vec![b.stmt(StmtKind::Eval(eq))]
            })
        },
        Rule::TypeMismatch,
    );
}

#[test]
fn is_case_and_make_vec_stay_in_range() {
    check(
        |broken| {
            let mut c = Ctx::new();
            let u = c.p.types.declare_union(decl(0), "U");
            c.p.types
                .define_cases(u, vec![Case::new("a", vec![]), Case::new("b", vec![])]);
            prog(c, |b, c| {
                let m = b.expr(
                    u,
                    ExprKind::MakeCase {
                        case: 0,
                        fields: vec![],
                    },
                );
                let is = b.expr(c.bool_, ExprKind::IsCase(m, if broken { 2 } else { 1 }));
                vec![b.stmt(StmtKind::Eval(is))]
            })
        },
        Rule::BadIndex,
    );
    check(
        |broken| {
            let mut c = Ctx::new();
            let v = c.p.types.vec(2, FloatTy::F64);
            prog(c, |b, c| {
                let x = lit_f64(b, c.f64, 1.0);
                let y = lit_f64(b, c.f64, 2.0);
                let mv = b.expr(v, ExprKind::MakeVec(if broken { vec![x] } else { vec![x, y] }));
                vec![b.stmt(StmtKind::Eval(mv))]
            })
        },
        Rule::BadArity,
    );
}

#[test]
fn an_integer_arm_fits_the_switched_width() {
    check(
        |broken| {
            prog(Ctx::new(), |b, c| {
                let on = lit_i32(b, c.u8, 1);
                let body = b.block(vec![]);
                let dflt = b.block(vec![]);
                vec![b.stmt(StmtKind::Switch {
                    on,
                    arms: vec![Arm {
                        pat: Pat::Int(if broken { 300 } else { 200 }),
                        binds: vec![],
                        body,
                    }],
                    default: Some(dflt),
                })]
            })
        },
        Rule::BadPattern,
    );
}

/// One literal of each shape, with a counted or indexed part that is right and then wrong.
#[test]
fn a_literal_has_the_counts_and_indexes_its_type_asks_for() {
    let build = |which: usize, broken: bool| {
        let mut c = Ctx::new();
        let v3 = c.p.types.vec(3, FloatTy::F64);
        let tup = c.p.types.tuple(vec![c.i32, c.str_]);
        let rec = c.p.types.declare_record(decl(0), "R");
        c.p.types.define_record(rec, vec![Field::new("a", c.i32)]);
        let en = c.p.types.enum_(decl(1), "E", &["x", "y"]);
        let un = c.p.types.declare_union(decl(2), "U");
        c.p.types
            .define_cases(un, vec![Case::new("k", vec![Field::new("a", c.i32)])]);
        let capped = c.p.types.list(c.i32, Some(1));
        let (ty, value) = match (which, broken) {
            (0, b) => (v3, Value::Vec(vec![0.0; if b { 2 } else { 3 }])),
            (1, b) => (
                tup,
                Value::Tuple(vec![Value::Int(1), Value::Str("a".into())][..if b { 1 } else { 2 }].to_vec()),
            ),
            (2, b) => (rec, Value::Record(vec![Value::Int(1); if b { 2 } else { 1 }])),
            (3, b) => (en, Value::Enum(if b { 2 } else { 1 })),
            (4, b) => (un, Value::Case(if b { 1 } else { 0 }, vec![Value::Int(1)])),
            (5, b) => (un, Value::Case(0, vec![Value::Int(1); if b { 0 } else { 1 }])),
            (_, b) => (capped, Value::List(vec![Value::Int(1); if b { 2 } else { 1 }])),
        };
        prog(c, |b, _| {
            let e = b.expr(ty, ExprKind::Lit(value));
            vec![b.stmt(StmtKind::Eval(e))]
        })
    };
    for which in 0..7 {
        assert_passes(&build(which, false));
        assert_finds(&build(which, true), Rule::BadLiteral);
    }
}

/// A map entry carries no default (lowering stores it first), so a plain store, a read, a changing
/// call and a store through it all name the same place and verify.
#[test]
fn an_entry_is_a_place_in_a_store_a_read_a_change_and_a_store_through_it() {
    let build = |use_: u8| {
        let mut c = Ctx::new();
        let ints = c.p.types.list(c.i32, None);
        let map = c.p.types.map(c.str_, ints);
        let mut b = c.builder("f", c.unit);
        let m = b.param("m", map, ParamMode::Value);
        let k = b.param("k", c.str_, ParamMode::Value);
        let i = b.param("i", c.i32, ParamMode::Value);
        let step = Step::Entry(k);
        let stmt = match use_ {
            // m[k] = []: a plain store.
            0 => {
                let v = b.expr(ints, ExprKind::Lit(Value::List(vec![])));
                b.stmt(StmtKind::Set(Place::local(m).with(step), v))
            }
            // let r = m[k]: a read.
            1 => {
                let r = b.local("r", ints);
                let e = b.expr(ints, ExprKind::Read(Place::local(m).with(step)));
                b.stmt(StmtKind::Let(r, e))
            }
            // m[k].push(1): a change.
            2 => {
                let one = lit_i32(&mut b, c.i32, 1);
                b.stmt(StmtKind::Change {
                    place: Place::local(m).with(step),
                    op: ChangeOp::Push,
                    args: vec![one],
                    dst: None,
                })
            }
            // m[k][i] = 1: a store through the entry.
            _ => {
                let one = lit_i32(&mut b, c.i32, 1);
                b.stmt(StmtKind::Set(Place::local(m).with(step).with(Step::Index(i)), one))
            }
        };
        b.body(vec![stmt]);
        c.add(b);
        c.p
    };
    for use_ in 0..=3 {
        assert_passes(&build(use_));
    }
}

#[test]
fn an_initializer_names_a_constant_and_a_function_that_exist() {
    let build = |bad_const: bool, bad_func: bool| {
        let mut c = Ctx::new();
        c.p.consts.push(Constant {
            name: "K".into(),
            ty: c.i32,
            value: None,
        });
        let mut p = prog(c, |_, _| vec![]);
        let k = if bad_const { ConstId(7) } else { ConstId(0) };
        let f = if bad_func { FuncId(99) } else { FuncId(0) };
        p.inits.push((k, f));
        p
    };
    assert_passes(&build(false, false));
    assert_finds(&build(true, false), Rule::BadId);
    assert_finds(&build(false, true), Rule::BadId);
}
