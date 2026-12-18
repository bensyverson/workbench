//! The verifier: one hand-built broken module per code, and the sound module that passes.

use bench_gpu::*;
use bench_ir::{ConstId, SrcSpan};

fn sp() -> SrcSpan {
    SrcSpan::new(0, 0, 4)
}

fn e(ty: GType, kind: ExprKind) -> Expr {
    Expr { ty, span: sp(), kind }
}

fn st(kind: StmtKind) -> Stmt {
    Stmt { span: sp(), kind }
}

fn f32_(v: f32) -> Expr {
    e(GType::F32, ExprKind::F32(v))
}

fn var(i: u32, ty: GType) -> Expr {
    e(ty, ExprKind::Var(VarId(i)))
}

fn color(items: [Expr; 4]) -> Expr {
    e(GType::Vec(4), ExprKind::Vector(items.to_vec()))
}

/// A helper `h(x) = x` and an entry that uses a uniform, a local, a loop and the helper.
fn sound() -> Module {
    let helper = Func {
        name: "h".into(),
        source: "h".into(),
        span: sp(),
        vars: vec![Var {
            name: "x".into(),
            ty: GType::F32,
        }],
        params: 1,
        ret: GType::F32,
        body: vec![st(StmtKind::Return(var(0, GType::F32)))],
    };
    let entry = Func {
        name: "pixel".into(),
        source: "pixel".into(),
        span: sp(),
        vars: vec![
            Var {
                name: "p".into(),
                ty: GType::Vec(2),
            },
            Var {
                name: "acc".into(),
                ty: GType::F32,
            },
            Var {
                name: "i".into(),
                ty: GType::I32,
            },
        ],
        params: 1,
        ret: GType::Vec(4),
        body: vec![
            st(StmtKind::Let(
                VarId(1),
                Some(e(GType::F32, ExprKind::Uniform(UniformId(0)))),
            )),
            st(StmtKind::For {
                var: VarId(2),
                start: e(GType::I32, ExprKind::I32(0)),
                end: e(GType::I32, ExprKind::I32(3)),
                body: vec![
                    st(StmtKind::Set {
                        var: VarId(1),
                        index: None,
                        fields: vec![],
                        comp: None,
                        value: e(GType::F32, ExprKind::Helper(0, vec![var(1, GType::F32)])),
                    }),
                    st(StmtKind::Break),
                ],
            }),
            st(StmtKind::Return(color([
                var(1, GType::F32),
                e(GType::F32, ExprKind::Swizzle(Box::new(var(0, GType::Vec(2))), 1)),
                f32_(0.0),
                f32_(1.0),
            ]))),
        ],
    };
    Module {
        uniforms: vec![Uniform {
            name: "u_k".into(),
            leaf: "k".into(),
            ty: GType::F32,
            count: 1,
            list: None,
            offset: 0,
            source: UniformSource::Param(ConstId(0)),
        }],
        structs: vec![],
        arrays: vec![],
        funcs: vec![helper, entry],
    }
}

fn rules(m: &Module) -> Vec<Rule> {
    verify(m).iter().map(|f| f.rule).collect()
}

fn broken(mutate: impl FnOnce(&mut Module)) -> Vec<Rule> {
    let mut m = sound();
    mutate(&mut m);
    rules(&m)
}

fn entry(m: &mut Module) -> &mut Func {
    m.funcs.last_mut().unwrap()
}

#[test]
fn the_sound_module_passes() {
    assert_eq!(verify(&sound()), []);
}

#[test]
fn y001_a_type_that_disagrees() {
    // A return of the wrong type, an operator on mixed types, a select whose sides differ.
    assert!(broken(|m| entry(m).ret = GType::F32).contains(&Rule::Y001));
    assert!(
        broken(|m| {
            entry(m).body[0] = st(StmtKind::Let(
                VarId(1),
                Some(e(
                    GType::F32,
                    ExprKind::Binary(
                        BinOp::Add,
                        Box::new(f32_(1.0)),
                        Box::new(e(GType::I32, ExprKind::I32(1))),
                    ),
                )),
            ));
        })
        .contains(&Rule::Y001)
    );
    assert!(
        broken(|m| {
            entry(m).body[0] = st(StmtKind::Let(
                VarId(1),
                Some(e(
                    GType::F32,
                    ExprKind::Select(
                        Box::new(e(GType::Bool, ExprKind::Bool(true))),
                        Box::new(f32_(1.0)),
                        Box::new(e(GType::I32, ExprKind::I32(1))),
                    ),
                )),
            ));
        })
        .contains(&Rule::Y001)
    );
    // An index store to a scalar: only a list's items may be indexed.
    assert!(
        broken(|m| {
            entry(m).body[0] = st(StmtKind::Set {
                var: VarId(1),
                index: Some(Box::new(e(GType::I32, ExprKind::I32(0)))),
                fields: vec![],
                comp: None,
                value: f32_(1.0),
            });
        })
        .contains(&Rule::Y001)
    );
}

#[test]
fn y002_a_vector_of_the_wrong_size_or_a_component_past_it() {
    assert!(
        broken(|m| {
            let StmtKind::Return(r) = &mut entry(m).body[2].kind else {
                unreachable!()
            };
            let ExprKind::Vector(items) = &mut r.kind else {
                unreachable!()
            };
            items.push(f32_(2.0));
        })
        .contains(&Rule::Y002)
    );
    assert!(
        broken(|m| {
            let StmtKind::Return(r) = &mut entry(m).body[2].kind else {
                unreachable!()
            };
            let ExprKind::Vector(items) = &mut r.kind else {
                unreachable!()
            };
            items[1] = e(GType::F32, ExprKind::Swizzle(Box::new(var(0, GType::Vec(2))), 2));
        })
        .contains(&Rule::Y002)
    );
}

#[test]
fn y003_something_that_does_not_exist() {
    assert!(
        broken(|m| entry(m).body[0] = st(StmtKind::Let(VarId(1), Some(var(99, GType::F32))))).contains(&Rule::Y003)
    );
    assert!(
        broken(|m| {
            entry(m).body[0] = st(StmtKind::Let(
                VarId(1),
                Some(e(GType::F32, ExprKind::Uniform(UniformId(7)))),
            ));
        })
        .contains(&Rule::Y003)
    );
    assert!(
        broken(|m| {
            entry(m).body[0] = st(StmtKind::Let(
                VarId(1),
                Some(e(GType::F32, ExprKind::Helper(0, vec![]))),
            ));
        })
        .contains(&Rule::Y003)
    );
}

#[test]
fn y004_a_value_of_another_type_than_what_it_binds() {
    assert!(
        broken(|m| {
            entry(m).body[0] = st(StmtKind::Let(VarId(1), Some(e(GType::I32, ExprKind::I32(1)))));
        })
        .contains(&Rule::Y004)
    );
    // A store to the loop's own counter.
    assert!(
        broken(|m| {
            let StmtKind::For { body, .. } = &mut entry(m).body[1].kind else {
                unreachable!()
            };
            body.insert(
                0,
                st(StmtKind::Set {
                    var: VarId(2),
                    index: None,
                    fields: vec![],
                    comp: None,
                    value: e(GType::I32, ExprKind::I32(5)),
                }),
            );
        })
        .contains(&Rule::Y004)
    );
}

#[test]
fn y005_a_break_outside_a_loop() {
    assert!(broken(|m| entry(m).body.insert(0, st(StmtKind::Break))).contains(&Rule::Y005));
    assert!(broken(|m| entry(m).body.insert(0, st(StmtKind::Continue))).contains(&Rule::Y005));
}

#[test]
fn y006_a_helper_not_listed_before_its_caller() {
    // The helper calling itself, and the entry-order reversed.
    assert!(
        broken(|m| {
            m.funcs[0].body = vec![st(StmtKind::Return(e(
                GType::F32,
                ExprKind::Helper(0, vec![var(0, GType::F32)]),
            )))];
        })
        .contains(&Rule::Y006)
    );
    assert!(broken(|m| m.funcs.reverse()).contains(&Rule::Y006));
}

#[test]
fn y007_a_name_that_is_not_legal_or_is_taken_twice() {
    assert!(broken(|m| entry(m).name = "float".into()).contains(&Rule::Y007));
    assert!(broken(|m| entry(m).vars[1].name = "gl_x".into()).contains(&Rule::Y007));
    assert!(broken(|m| entry(m).vars[1].name = "has space".into()).contains(&Rule::Y007));
    assert!(broken(|m| entry(m).vars[1].name = "p".into()).contains(&Rule::Y007));
    assert!(broken(|m| entry(m).vars[1].name = "h".into()).contains(&Rule::Y007));
    assert!(broken(|m| m.uniforms[0].name = "k".into()).contains(&Rule::Y007));
    assert!(broken(|m| entry(m).vars[1].name = "u_k".into()).contains(&Rule::Y007));
}

#[test]
fn y008_a_span_that_ends_before_it_starts() {
    assert!(broken(|m| entry(m).body[0].span = SrcSpan::new(0, 9, 3)).contains(&Rule::Y008));
}

#[test]
fn y009_a_function_that_can_end_without_returning() {
    assert!(
        broken(|m| {
            entry(m).body.pop();
        })
        .contains(&Rule::Y009)
    );
    // Only one branch returns.
    assert!(
        broken(|m| {
            let ret = entry(m).body.pop().unwrap();
            entry(m).body.push(st(StmtKind::If {
                cond: e(GType::Bool, ExprKind::Bool(true)),
                then: vec![ret],
                els: vec![],
            }));
        })
        .contains(&Rule::Y009)
    );
}

#[test]
fn y010_a_variable_outside_its_block_or_bound_twice() {
    // `acc` is read where only the loop's block bound `t`.
    assert!(
        broken(|m| {
            let f = entry(m);
            f.vars.push(Var {
                name: "t".into(),
                ty: GType::F32,
            });
            let StmtKind::For { body, .. } = &mut f.body[1].kind else {
                unreachable!()
            };
            body.insert(0, st(StmtKind::Let(VarId(3), Some(f32_(1.0)))));
            f.body.insert(2, st(StmtKind::Let(VarId(1), Some(var(3, GType::F32)))));
        })
        .contains(&Rule::Y010)
    );
    // Two lets of one variable.
    assert!(
        broken(|m| {
            let again = entry(m).body[0].clone();
            entry(m).body.insert(1, again);
        })
        .contains(&Rule::Y010)
    );
    // A read before the let.
    assert!(
        broken(|m| {
            entry(m)
                .body
                .insert(0, st(StmtKind::Let(VarId(1), Some(var(1, GType::F32)))));
            entry(m).body.remove(1);
        })
        .contains(&Rule::Y010)
    );
}

#[test]
fn a_verifier_failure_is_a_kit_bug_in_its_words() {
    let found = verify(&{
        let mut m = sound();
        entry(&mut m).ret = GType::F32;
        m
    });
    assert!(found[0].to_string().contains("kit bug"), "{}", found[0]);
}

#[test]
fn y001_a_vector_of_integers_is_only_a_texel_fetch_coordinate() {
    // a bare vector of ints (anywhere but `TexelFetch`'s coordinate) has no LIR meaning
    assert!(
        broken(|m| {
            let StmtKind::Return(r) = &mut entry(m).body[2].kind else {
                unreachable!()
            };
            let ExprKind::Vector(items) = &mut r.kind else {
                unreachable!()
            };
            for item in items.iter_mut() {
                *item = e(GType::I32, ExprKind::I32(0));
            }
        })
        .contains(&Rule::Y001)
    );
}
