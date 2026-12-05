//! A hand-built program that uses every kind of node, for the printer's golden and the verifier.

use super::*;
use ExprKind as E;
use ParamMode::{Inout, Value as ByValue};
use StmtKind as S;

/// Every `ExprKind` variant name, so a test can see the program uses each.
pub const EXPR_KINDS: &[&str] = &[
    "Lit",
    "Const",
    "Local",
    "Read",
    "KeyMissing",
    "Int",
    "Float",
    "Vector",
    "Cmp",
    "CmpNum",
    "Eq",
    "Ne",
    "And",
    "Or",
    "Not",
    "Select",
    "Convert",
    "Wrap",
    "None",
    "IsNone",
    "Unwrap",
    "Make",
    "MakeCase",
    "Member",
    "MakeTuple",
    "MakeVec",
    "MakeList",
    "MakeMap",
    "MakeSet",
    "Field",
    "Item",
    "Comp",
    "Index",
    "IsCase",
    "Retype",
    "Call",
    "Prim",
];

/// Every `StmtKind` variant name.
pub const STMT_KINDS: &[&str] = &[
    "Let", "Declare", "Set", "Change", "Eval", "If", "Switch", "ForRange", "ForEach", "While", "Loop", "Break",
    "Continue", "Return", "Fail", "TryCall",
];

fn rd(b: &mut FuncBuilder, ty: TypeId, l: LocalId) -> ExprId {
    read(b, ty, l)
}

/// Makes a local, binds it to the expression `f` builds, and returns the local.
fn bind(
    b: &mut FuncBuilder,
    s: &mut Vec<StmtId>,
    name: &str,
    ty: TypeId,
    f: impl FnOnce(&mut FuncBuilder) -> ExprKind,
) -> LocalId {
    let l = b.local(name, ty);
    // Each binding gets its own span, so the golden pins spans as well as shapes.
    b.span = SrcSpan::new(0, 10 + l.index() * 3, 12 + l.index() * 3);
    let kind = f(b);
    let e = b.expr(ty, kind);
    s.push(let_(b, l, e));
    l
}

pub fn every_node() -> Program {
    let mut c = Ctx::new();
    let (i32_, f64_, f32_, bool_, str_, unit) = (c.i32, c.f64, c.f32, c.bool_, c.str_, c.unit);
    let ty = &mut c.p.types;
    let vec3 = ty.vec(3, FloatTy::F64);
    let _vec2f = ty.vec(2, FloatTy::F32);
    let _bytes = ty.bytes();
    let list = ty.list(i32_, None);
    let capped = ty.list(i32_, Some(4));
    let map = ty.map(str_, i32_);
    let set = ty.set(i32_);
    let tup = ty.tuple(vec![i32_, f64_]);
    let opt = ty.opt(i32_);
    let pt = ty.declare_record(decl(0), "Pt");
    ty.define_record(pt, vec![Field::new("x", f64_), Field::new("y", f64_)]);
    let color = ty.enum_(decl(1), "Color", &["red", "green"]);
    let shape = ty.declare_union(decl(2), "Shape");
    let shapes = ty.list(shape, None);
    ty.define_cases(
        shape,
        vec![
            Case::new("circle", vec![Field::new("r", f64_)]),
            Case::new("rect", vec![Field::new("w", f64_), Field::new("h", f64_)]),
            Case::new("group", vec![Field::new("kids", shapes)]),
        ],
    );
    let tree = ty.declare_record(decl(3), "Tree");
    let trees = ty.list(tree, None);
    ty.define_record(tree, vec![Field::new("kids", trees)]);
    let clos = ty.declare_closures(SrcSpan::new(0, 40, 60));
    ty.define_cases(clos, vec![Case::new("lambda", vec![Field::new("k", i32_)])]);

    c.p.consts.push(Constant {
        name: "K".into(),
        ty: i32_,
        value: Value::Int(7),
    });
    c.p.consts.push(Constant {
        name: "Names".into(),
        ty: c.p.types.list(str_, None),
        value: Value::List(vec![Value::Str("a".into()), Value::Str("b".into())]),
    });

    // f0: a helper that is not counted.
    let mut b = c.builder("helper", i32_);
    b.counted(false);
    let x = b.param("x", i32_, ByValue);
    let e = rd(&mut b, i32_, x);
    let r = ret(&mut b, e);
    b.body(vec![r]);
    let helper = c.add(b);

    // f1: a failing function.
    let mut b = c.builder("risky", i32_);
    b.fails(str_);
    let x = b.param("x", i32_, ByValue);
    let ex = rd(&mut b, i32_, x);
    let zero = lit_i32(&mut b, i32_, 0);
    let cond = b.expr(
        bool_,
        E::Cmp {
            op: CmpOp::Lt,
            a: ex,
            b: zero,
        },
    );
    let msg = lit_str(&mut b, str_, "negative");
    let fail = b.stmt(S::Fail(msg));
    let then = b.block(vec![fail]);
    let els = b.block(vec![]);
    let iff = b.stmt(S::If { cond, then, els });
    let ex = rd(&mut b, i32_, x);
    let r = ret(&mut b, ex);
    b.body(vec![iff, r]);
    let risky = c.add(b);

    // f2: an inout parameter.
    let mut b = c.builder("bump", unit);
    let n = b.param("n", i32_, Inout);
    let en = rd(&mut b, i32_, n);
    let one = lit_i32(&mut b, i32_, 1);
    let add = b.expr(
        i32_,
        E::Int {
            op: IntOp::Add,
            ity: IntTy::I32,
            a: en,
            b: Some(one),
        },
    );
    let bump_set = b.stmt(S::Set(Place::local(n), add));
    b.body(vec![bump_set]);
    let bump = c.add(b);

    // f3: everything else.
    let mut b = c.builder("main", i32_);
    b.span = SrcSpan::new(0, 10, 90);
    let pa = b.param("a", i32_, ByValue);
    let pb = b.param("b", f64_, ByValue);
    let mut s = Vec::new();
    let li = |b: &mut FuncBuilder, n: i64| lit_i32(b, i32_, n);
    let lf = |b: &mut FuncBuilder, x: f64| lit_f64(b, f64_, x);

    let sum = bind(&mut b, &mut s, "sum", i32_, |b| E::Int {
        op: IntOp::Add,
        ity: IntTy::I32,
        a: rd(b, i32_, pa),
        b: Some(li(b, 2)),
    });
    bind(&mut b, &mut s, "neg", i32_, |b| E::Int {
        op: IntOp::Neg,
        ity: IntTy::I32,
        a: rd(b, i32_, pa),
        b: None,
    });
    let prod = bind(&mut b, &mut s, "prod", f64_, |b| E::Float {
        op: FloatOp::Mul,
        fty: FloatTy::F64,
        a: rd(b, f64_, pb),
        b: Some(lf(b, 1.5)),
    });
    let v = bind(&mut b, &mut s, "v", vec3, |b| {
        E::MakeVec(vec![rd(b, f64_, pb), lf(b, 1.0), lf(b, 2.0)])
    });
    let vty = VecTy { n: 3, of: FloatTy::F64 };
    let v2 = bind(&mut b, &mut s, "v2", vec3, |b| E::Vector {
        op: VecOp::Add,
        vty,
        args: vec![rd(b, vec3, v), rd(b, vec3, v)],
    });
    bind(&mut b, &mut s, "dot", f64_, |b| E::Vector {
        op: VecOp::Dot,
        vty,
        args: vec![rd(b, vec3, v), rd(b, vec3, v2)],
    });
    bind(&mut b, &mut s, "cx", f64_, |b| E::Comp(rd(b, vec3, v), 1));
    let lt = bind(&mut b, &mut s, "lt", bool_, |b| E::Cmp {
        op: CmpOp::Lt,
        a: rd(b, i32_, pa),
        b: li(b, 3),
    });
    bind(&mut b, &mut s, "mixed", bool_, |b| E::CmpNum {
        op: CmpOp::Lt,
        a: rd(b, i32_, pa),
        b: rd(b, f64_, prod),
    });
    let eq = bind(&mut b, &mut s, "eq", bool_, |b| E::Eq(rd(b, i32_, pa), li(b, 1)));
    let ne = bind(&mut b, &mut s, "ne", bool_, |b| E::Ne(rd(b, i32_, pa), li(b, 2)));
    let logic = bind(&mut b, &mut s, "logic", bool_, |b| {
        let lt_e = rd(b, bool_, lt);
        let eq_e = rd(b, bool_, eq);
        let not = b.expr(bool_, E::Not(eq_e));
        let or = b.expr(bool_, E::Or(lt_e, not));
        E::And(or, rd(b, bool_, ne))
    });
    bind(&mut b, &mut s, "pick", i32_, |b| E::Select {
        cond: rd(b, bool_, logic),
        a: rd(b, i32_, sum),
        b: li(b, 0),
    });
    bind(&mut b, &mut s, "wid", f64_, |b| E::Convert {
        kind: ConvKind::Widen,
        a: rd(b, i32_, pa),
    });
    bind(&mut b, &mut s, "chk", i32_, |b| E::Convert {
        kind: ConvKind::Checked,
        a: rd(b, f64_, prod),
    });
    let low = bind(&mut b, &mut s, "low", f32_, |b| E::Convert {
        kind: ConvKind::Round,
        a: rd(b, f64_, prod),
    });
    bind(&mut b, &mut s, "up", f64_, |b| E::Convert {
        kind: ConvKind::ExactFloat,
        a: rd(b, f32_, low),
    });
    let some = bind(&mut b, &mut s, "some", opt, |b| E::Wrap(rd(b, i32_, pa)));
    bind(&mut b, &mut s, "nothing", opt, |_| E::None);
    bind(&mut b, &mut s, "isn", bool_, |b| E::IsNone(rd(b, opt, some)));
    bind(&mut b, &mut s, "un", i32_, |b| E::Unwrap(rd(b, opt, some)));
    let rec = bind(&mut b, &mut s, "rec", pt, |b| E::Make {
        fields: vec![lf(b, 1.0), lf(b, 2.0)],
    });
    bind(&mut b, &mut s, "fx", f64_, |b| E::Field(rd(b, pt, rec), 0));
    bind(&mut b, &mut s, "col", color, |_| E::Member(1));
    let sh = bind(&mut b, &mut s, "sh", shape, |b| E::MakeCase {
        case: 0,
        fields: vec![lf(b, 1.0)],
    });
    bind(&mut b, &mut s, "isc", bool_, |b| E::IsCase(rd(b, shape, sh), 0));
    let tp = bind(&mut b, &mut s, "tp", tup, |b| {
        E::MakeTuple(vec![rd(b, i32_, pa), rd(b, f64_, pb)])
    });
    bind(&mut b, &mut s, "it", f64_, |b| E::Item(rd(b, tup, tp), 1));
    let lst = bind(&mut b, &mut s, "lst", list, |b| {
        E::MakeList(vec![li(b, 1), li(b, 2), li(b, 3)])
    });
    let cap = bind(&mut b, &mut s, "cap", capped, |b| E::MakeList(vec![li(b, 1), li(b, 2)]));
    bind(&mut b, &mut s, "wide", list, |b| E::Retype(rd(b, capped, cap)));
    bind(&mut b, &mut s, "idx", i32_, |b| E::Index(rd(b, list, lst), li(b, 0)));
    let m = bind(&mut b, &mut s, "m", map, |b| {
        E::MakeMap(vec![(lit_str(b, str_, "k"), li(b, 1))])
    });
    bind(&mut b, &mut s, "st", set, |b| E::MakeSet(vec![li(b, 1), li(b, 2)]));
    bind(&mut b, &mut s, "k", i32_, |_| E::Const(ConstId(0)));
    bind(&mut b, &mut s, "ry", f64_, |_| {
        E::Read(Place::local(rec).with(Step::Field(1)))
    });
    bind(&mut b, &mut s, "hp", i32_, |b| E::Call {
        func: helper,
        args: vec![Arg::Value(rd(b, i32_, pa))],
    });
    bind(&mut b, &mut s, "cnt", i32_, |b| E::Prim {
        op: PrimOp::new("count"),
        args: vec![rd(b, list, lst)],
    });

    // Statements.
    let five = li(&mut b, 5);
    s.push(b.stmt(S::Set(Place::local(sum), five)));
    let x3 = lf(&mut b, 3.0);
    s.push(b.stmt(S::Set(Place::local(rec).with(Step::Field(0)), x3)));
    let four = li(&mut b, 4);
    s.push(b.stmt(S::Change {
        place: Place::local(lst),
        op: ChangeOp::Push,
        args: vec![four],
        dst: None,
    }));
    let first = b.local("first", i32_);
    s.push(b.stmt(S::Change {
        place: Place::local(lst),
        op: ChangeOp::RemoveFirst,
        args: vec![],
        dst: Some(first),
    }));
    let call = b.expr(
        unit,
        E::Call {
            func: bump,
            args: vec![Arg::Place(Place::local(sum))],
        },
    );
    s.push(b.stmt(S::Eval(call)));
    let i = bind(&mut b, &mut s, "i", i32_, |_| E::Lit(Value::Int(0)));
    let nine = li(&mut b, 9);
    s.push(b.stmt(S::Set(Place::local(lst).with(Step::Index(i)), nine)));
    let key = bind(&mut b, &mut s, "key", str_, |_| E::Lit(Value::Str("k".into())));
    let dflt = bind(&mut b, &mut s, "dflt", i32_, |_| E::Lit(Value::Int(0)));
    bind(&mut b, &mut s, "miss", bool_, |_| E::KeyMissing {
        place: Place::local(m),
        key,
    });
    let five = li(&mut b, 5);
    let entry = Step::Entry {
        key,
        default: Some(dflt),
    };
    s.push(b.stmt(S::Set(Place::local(m).with(entry), five)));

    let cond = rd(&mut b, bool_, lt);
    let six = li(&mut b, 6);
    let set6 = b.stmt(S::Set(Place::local(sum), six));
    let then = b.block(vec![set6]);
    let els = b.block(vec![]);
    s.push(b.stmt(S::If { cond, then, els }));

    let which = match_local(&mut b, color, &mut s);
    let on = rd(&mut b, color, which);
    let (b0, b1) = (b.block(vec![]), b.block(vec![]));
    s.push(b.stmt(S::Switch {
        on,
        arms: vec![
            Arm {
                pat: Pat::Tag(0),
                binds: vec![],
                body: b0,
            },
            Arm {
                pat: Pat::Tag(1),
                binds: vec![],
                body: b1,
            },
        ],
        default: None,
    }));

    let (r, w, h, kids) = (
        b.local("r", f64_),
        b.local("w", f64_),
        b.local("h", f64_),
        b.local("kids", shapes),
    );
    let on = rd(&mut b, shape, sh);
    let (b0, b1, b2) = (b.block(vec![]), b.block(vec![]), b.block(vec![]));
    s.push(b.stmt(S::Switch {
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
            Arm {
                pat: Pat::Tag(2),
                binds: vec![kids],
                body: b2,
            },
        ],
        default: None,
    }));

    let on = rd(&mut b, i32_, pa);
    let (b0, bd) = (b.block(vec![]), b.block(vec![]));
    s.push(b.stmt(S::Switch {
        on,
        arms: vec![Arm {
            pat: Pat::Int(1),
            binds: vec![],
            body: b0,
        }],
        default: Some(bd),
    }));

    let counter = b.local("n", i32_);
    let (start, end) = (li(&mut b, 0), rd(&mut b, i32_, pa));
    let cont = b.stmt(S::Continue(Label(0)));
    let body = b.block(vec![cont]);
    s.push(b.stmt(S::ForRange {
        label: Label(0),
        counter,
        start,
        end,
        body,
    }));

    let binding = b.local("item", i32_);
    let source = rd(&mut b, list, lst);
    let brk = b.stmt(S::Break(Label(1)));
    let body = b.block(vec![brk]);
    s.push(b.stmt(S::ForEach {
        label: Label(1),
        binding,
        source,
        body,
    }));

    let cond = rd(&mut b, bool_, lt);
    let brk = b.stmt(S::Break(Label(2)));
    let body = b.block(vec![brk]);
    let test = b.block(vec![]);
    s.push(b.stmt(S::While {
        label: Label(2),
        test,
        cond,
        body,
    }));

    let brk = b.stmt(S::Break(Label(3)));
    let body = b.block(vec![brk]);
    s.push(b.stmt(S::Loop { label: Label(3), body }));

    let (ok, err, after) = (b.local("ok", i32_), b.local("err", str_), b.local("after", i32_));
    let arg = rd(&mut b, i32_, pa);
    let call = b.expr(
        i32_,
        E::Call {
            func: risky,
            args: vec![Arg::Value(arg)],
        },
    );
    let on_ok = b.block(vec![]);
    let zero = li(&mut b, 0);
    let bail = ret(&mut b, zero);
    let on_fail = b.block(vec![bail]);
    s.push(b.stmt(S::TryCall {
        call,
        ok: Some(ok),
        on_ok,
        err,
        on_fail,
    }));
    let eok = rd(&mut b, i32_, ok);
    s.push(let_(&mut b, after, eok));

    let late = b.local("late", i32_);
    s.push(b.stmt(S::Declare(late)));
    let eight = li(&mut b, 8);
    s.push(b.stmt(S::Set(Place::local(late), eight)));

    let esum = rd(&mut b, i32_, sum);
    s.push(ret(&mut b, esum));
    b.body(s);
    let main = c.add(b);

    c.p.entries.push(("main".into(), main));
    c.p
}

/// A local of `ty` bound to a `Member(0)` (the switch scrutinee for an enum).
fn match_local(b: &mut FuncBuilder, ty: TypeId, s: &mut Vec<StmtId>) -> LocalId {
    bind(b, s, "which", ty, |_| ExprKind::Member(0))
}
