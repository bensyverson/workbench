//! The test-only GPU-LIR interpreter: it gives each node Bench's meaning, rounding to `f32` at each
//! operation and calling the same bench-math as the IR interpreter, so a lowering is held to
//! `bench_ir::interp` bit for bit. It lives with the tests, so the wasm carries none of it. A
//! picture uniform arrives as bytes, and `TexelFetch` reads a texel the way the `shade.texel` body
//! does (the edge held, the empty picture's zero, each byte over 255).

use bench_gpu::*;
use bench_math as m;

#[derive(Clone, Debug)]
pub enum V {
    F(f32),
    I(i32),
    U(u32),
    B(bool),
    Vec(Vec<f32>),
    /// A struct's fields, or an array's elements.
    Agg(Vec<V>),
    /// A data texture: the words the page uploaded, in texel order (zero past them).
    Words(Vec<u32>),
    /// A picture: the bytes the page uploaded and the size the two `int` uniforms hold.
    Tex {
        width: i32,
        height: i32,
        bytes: Vec<u8>,
    },
}

impl V {
    /// Bit-for-bit equality: floats by bits (any NaN equals any NaN).
    pub fn same(&self, other: &V) -> bool {
        let f = |a: f32, b: f32| (a.is_nan() && b.is_nan()) || a.to_bits() == b.to_bits();
        match (self, other) {
            (V::F(a), V::F(b)) => f(*a, *b),
            (V::I(a), V::I(b)) => a == b,
            (V::U(a), V::U(b)) => a == b,
            (V::B(a), V::B(b)) => a == b,
            (V::Vec(a), V::Vec(b)) => a.len() == b.len() && a.iter().zip(b).all(|(x, y)| f(*x, *y)),
            (V::Agg(a), V::Agg(b)) => a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.same(y)),
            (V::Words(a), V::Words(b)) => a == b,
            (
                V::Tex {
                    width: w1,
                    height: h1,
                    bytes: b1,
                },
                V::Tex {
                    width: w2,
                    height: h2,
                    bytes: b2,
                },
            ) => w1 == w2 && h1 == h2 && b1 == b2,
            _ => false,
        }
    }
    fn f(&self) -> f32 {
        match self {
            V::F(x) => *x,
            other => panic!("not an f32: {other:?}"),
        }
    }
    fn b(&self) -> bool {
        match self {
            V::B(x) => *x,
            other => panic!("not a bool: {other:?}"),
        }
    }
    fn v(&self) -> &[f32] {
        match self {
            V::Vec(x) => x,
            other => panic!("not a vector: {other:?}"),
        }
    }
}

enum Flow {
    Next,
    Break,
    Continue,
    Return(V),
}

pub struct LirInterp<'m> {
    pub module: &'m Module,
    pub uniforms: Vec<V>,
}

struct Frame {
    vars: Vec<Option<V>>,
}

fn r(x: f64) -> f32 {
    x as f32
}

impl LirInterp<'_> {
    pub fn run(&self, func: usize, args: Vec<V>) -> V {
        let f = &self.module.funcs[func];
        let mut frame = Frame {
            vars: vec![None; f.vars.len()],
        };
        for (i, a) in args.into_iter().enumerate() {
            frame.vars[i] = Some(a);
        }
        match self.block(f, &mut frame, &f.body) {
            Flow::Return(v) => v,
            _ => panic!("`{}` ended without returning", f.name),
        }
    }

    fn block(&self, f: &Func, fr: &mut Frame, stmts: &[Stmt]) -> Flow {
        for s in stmts {
            match self.stmt(f, fr, s) {
                Flow::Next => {}
                other => return other,
            }
        }
        Flow::Next
    }

    fn stmt(&self, f: &Func, fr: &mut Frame, s: &Stmt) -> Flow {
        match &s.kind {
            StmtKind::Let(v, value) => {
                let x = value.as_ref().map(|e| self.eval(f, fr, e));
                fr.vars[v.0 as usize] = x;
            }
            StmtKind::Set {
                var,
                index,
                fields,
                comp,
                value,
            } => {
                let x = self.eval(f, fr, value);
                let k = index.as_ref().map(|i| self.eval(f, fr, i));
                if fields.is_empty() && comp.is_none() && k.is_none() {
                    fr.vars[var.0 as usize] = Some(x);
                    return Flow::Next;
                }
                let mut slot = fr.vars[var.0 as usize]
                    .as_mut()
                    .expect("a store into a variable not yet set");
                if let Some(k) = &k {
                    let V::I(k) = k else { panic!("an index of {k:?}") };
                    let V::Agg(list) = slot else {
                        panic!("an item store to a non-list")
                    };
                    // The list is {count, items}: the store changes an item only, so the count stays, and
                    // the IR interpreter traps past the count (the lowering's proof shows it cannot happen).
                    let n = match &list[0] {
                        V::I(n) => *n,
                        other => panic!("a list's count of {other:?}"),
                    };
                    assert!(
                        *k >= 0 && (*k as usize) < n as usize,
                        "an item store at {k}, the list holds {n}"
                    );
                    let items = match &mut list[1] {
                        V::Agg(items) => items,
                        other => panic!("a list's items of {other:?}"),
                    };
                    slot = &mut items[*k as usize];
                }
                for i in fields {
                    let V::Agg(fs) = slot else {
                        panic!("a field store to a non-struct")
                    };
                    slot = &mut fs[*i as usize];
                }
                match comp {
                    None => *slot = x,
                    Some(i) => {
                        let V::Vec(cs) = slot else {
                            panic!("a component store to a non-vector")
                        };
                        cs[*i as usize] = x.f();
                    }
                }
            }
            StmtKind::If { cond, then, els } => {
                let c = self.eval(f, fr, cond).b();
                return self.block(f, fr, if c { then } else { els });
            }
            StmtKind::For { var, start, end, body } => {
                let (a, b) = (self.eval(f, fr, start), self.eval(f, fr, end));
                match (a, b) {
                    (V::I(a), V::I(b)) => {
                        let mut i = a;
                        while i < b {
                            fr.vars[var.0 as usize] = Some(V::I(i));
                            match self.block(f, fr, body) {
                                Flow::Break => break,
                                Flow::Return(v) => return Flow::Return(v),
                                _ => {}
                            }
                            i += 1;
                        }
                    }
                    (V::U(a), V::U(b)) => {
                        let mut i = a;
                        while i < b {
                            fr.vars[var.0 as usize] = Some(V::U(i));
                            match self.block(f, fr, body) {
                                Flow::Break => break,
                                Flow::Return(v) => return Flow::Return(v),
                                _ => {}
                            }
                            i += 1;
                        }
                    }
                    other => panic!("a loop over {other:?}"),
                }
            }
            StmtKind::Break => return Flow::Break,
            StmtKind::Continue => return Flow::Continue,
            StmtKind::Return(e) => return Flow::Return(self.eval(f, fr, e)),
        }
        Flow::Next
    }

    fn eval(&self, f: &Func, fr: &mut Frame, e: &Expr) -> V {
        match &e.kind {
            ExprKind::F32(x) => V::F(*x),
            ExprKind::I32(x) => V::I(*x),
            ExprKind::U32(x) => V::U(*x),
            ExprKind::Bool(x) => V::B(*x),
            ExprKind::Var(v) => fr.vars[v.0 as usize]
                .clone()
                .unwrap_or_else(|| panic!("`{}` read before it was set", f.vars[v.0 as usize].name)),
            ExprKind::Uniform(u) => self.uniforms[u.0 as usize].clone(),
            ExprKind::Unary(op, a) => {
                let a = self.eval(f, fr, a);
                match (op, a) {
                    (UnOp::Neg, V::F(x)) => V::F(-x),
                    (UnOp::Neg, V::Vec(c)) => V::Vec(c.iter().map(|x| -x).collect()),
                    (UnOp::Not, V::B(x)) => V::B(!x),
                    (UnOp::BitNot, V::I(x)) => V::I(!x),
                    (UnOp::BitNot, V::U(x)) => V::U(!x),
                    other => panic!("{other:?}"),
                }
            }
            ExprKind::Binary(BinOp::And, a, b) => V::B(self.eval(f, fr, a).b() && self.eval(f, fr, b).b()),
            ExprKind::Binary(BinOp::Or, a, b) => V::B(self.eval(f, fr, a).b() || self.eval(f, fr, b).b()),
            ExprKind::Binary(op, a, b) => {
                let (a, b) = (self.eval(f, fr, a), self.eval(f, fr, b));
                binary(*op, a, b)
            }
            ExprKind::Select(c, a, b) => {
                if self.eval(f, fr, c).b() {
                    self.eval(f, fr, a)
                } else {
                    self.eval(f, fr, b)
                }
            }
            ExprKind::Convert(a) => match self.eval(f, fr, a) {
                V::I(x) => V::F(x as f32),
                V::U(x) => V::F(x as f32),
                other => panic!("{other:?}"),
            },
            ExprKind::ToInt(a) => match (self.eval(f, fr, a), e.ty) {
                (V::F(x), GType::I32) => V::I(x as i32),
                (V::F(x), GType::U32) => V::U(x as u32),
                (V::I(x), GType::U32) => V::U(x as u32),
                (V::U(x), GType::I32) => V::I(x as i32),
                (V::I(x), GType::I32) => V::I(x),
                (V::U(x), GType::U32) => V::U(x),
                other => panic!("{other:?}"),
            },
            ExprKind::Call(b, args) => {
                let vs: Vec<V> = args.iter().map(|a| self.eval(f, fr, a)).collect();
                builtin(*b, &vs)
            }
            ExprKind::Helper(i, args) => {
                let vs: Vec<V> = args.iter().map(|a| self.eval(f, fr, a)).collect();
                self.run(*i, vs)
            }
            ExprKind::Vector(items) => V::Vec(items.iter().map(|a| self.eval(f, fr, a).f()).collect()),
            ExprKind::Swizzle(a, i) => V::F(self.eval(f, fr, a).v()[*i as usize]),
            ExprKind::Field(a, i) => match self.eval(f, fr, a) {
                V::Agg(mut fs) => fs.swap_remove(*i as usize),
                other => panic!("a field of {other:?}"),
            },
            ExprKind::Index(a, i) => match (self.eval(f, fr, a), self.eval(f, fr, i)) {
                (V::Agg(mut xs), V::I(i)) => {
                    assert!(
                        (0..xs.len() as i32).contains(&i),
                        "an array index {i} outside 0..{}",
                        xs.len()
                    );
                    xs.swap_remove(i as usize)
                }
                other => panic!("an index {other:?}"),
            },
            ExprKind::MakeStruct(items) | ExprKind::MakeArray(items) => {
                V::Agg(items.iter().map(|a| self.eval(f, fr, a)).collect())
            }
            ExprKind::Zero => zero(self.module, e.ty),
            ExprKind::TexelFetch(t, c) => {
                let t = self.eval(f, fr, t);
                let coords: Vec<V> = match &c.kind {
                    ExprKind::Vector(items) => items.iter().map(|a| self.eval(f, fr, a)).collect(),
                    other => panic!("a fetch of coords {other:?}"),
                };
                self.texel_fetch(&t, &coords)
            }
            // a word outside the uploaded words reads zero, as the page's padded texture does
            ExprKind::DataWord(t, i) => match (self.eval(f, fr, t), self.eval(f, fr, i)) {
                (V::Words(w), V::I(i)) => V::U(usize::try_from(i).ok().and_then(|i| w.get(i)).copied().unwrap_or(0)),
                other => panic!("a word read {other:?}"),
            },
            ExprKind::Bits(a) => match (self.eval(f, fr, a), e.ty) {
                (V::U(w), GType::F32) => V::F(f32::from_bits(w)),
                (V::U(w), GType::I32) => V::I(w as i32),
                other => panic!("bits {other:?}"),
            },
            ExprKind::TextureSize(t) => match self.eval(f, fr, t) {
                V::Tex { width, height, .. } => V::Vec(vec![width as f32, height as f32]),
                other => panic!("the size of {other:?}"),
            },
        }
    }

    /// `texelFetch` read the way the `shade.texel` body reads: the indices held to the edge, the
    /// empty picture's zero, the top row first, each byte over 255.
    fn texel_fetch(&self, t: &V, coords: &[V]) -> V {
        let (V::Tex { width, height, bytes }, V::I(i), V::I(j)) = (t, &coords[0], &coords[1]) else {
            panic!("a fetch of {t:?} at {coords:?}");
        };
        if *width < 1 || *height < 1 {
            return V::Vec(vec![0.0; 4]);
        }
        let x = (*i).clamp(0, *width - 1);
        let y = (*j).clamp(0, *height - 1);
        let o = ((y * *width + x) * 4) as usize;
        let byte = |k: usize| *bytes.get(o + k).unwrap_or(&0) as f32 / 255.0;
        V::Vec(vec![byte(0), byte(1), byte(2), byte(3)])
    }
}

/// The zero of a type, as the emitter's `Zero` is.
pub fn zero(m: &Module, ty: GType) -> V {
    match ty {
        GType::F32 => V::F(0.0),
        GType::I32 => V::I(0),
        GType::U32 => V::U(0),
        GType::Bool => V::B(false),
        GType::Vec(n) => V::Vec(vec![0.0; n as usize]),
        GType::Struct(s) => V::Agg(m.structs[s.0 as usize].fields.iter().map(|f| zero(m, f.ty)).collect()),
        GType::Array(a) => {
            let d = m.arrays[a.0 as usize];
            V::Agg((0..d.len).map(|_| zero(m, d.elem)).collect())
        }
        // a texture is read, never made: the lowering never zeroes one
        GType::Texture(_) => panic!("a texture has no zero"),
    }
}

fn binary(op: BinOp, a: V, b: V) -> V {
    use BinOp::*;
    match (op, &a, &b) {
        (Add | Sub | Mul | Div, V::F(x), V::F(y)) => V::F(r(farith(op, *x as f64, *y as f64))),
        (Add | Sub | Mul | Div, V::Vec(x), V::Vec(y)) => V::Vec(
            x.iter()
                .zip(y)
                .map(|(p, q)| r(farith(op, *p as f64, *q as f64)))
                .collect(),
        ),
        (Mul | Div, V::Vec(x), V::F(t)) => V::Vec(x.iter().map(|p| r(farith(op, *p as f64, *t as f64))).collect()),
        (AddW, V::I(x), V::I(y)) => V::I(x.wrapping_add(*y)),
        (SubW, V::I(x), V::I(y)) => V::I(x.wrapping_sub(*y)),
        (MulW, V::I(x), V::I(y)) => V::I(x.wrapping_mul(*y)),
        (AddW, V::U(x), V::U(y)) => V::U(x.wrapping_add(*y)),
        (SubW, V::U(x), V::U(y)) => V::U(x.wrapping_sub(*y)),
        (MulW, V::U(x), V::U(y)) => V::U(x.wrapping_mul(*y)),
        (DivI, V::I(x), V::I(y)) => V::I(x / y),
        (RemI, V::I(x), V::I(y)) => V::I(x % y),
        (DivI, V::U(x), V::U(y)) => V::U(x / y),
        (RemI, V::U(x), V::U(y)) => V::U(x % y),
        (BitAnd, V::I(x), V::I(y)) => V::I(x & y),
        (BitOr, V::I(x), V::I(y)) => V::I(x | y),
        (BitXor, V::I(x), V::I(y)) => V::I(x ^ y),
        (BitAnd, V::U(x), V::U(y)) => V::U(x & y),
        (BitOr, V::U(x), V::U(y)) => V::U(x | y),
        (BitXor, V::U(x), V::U(y)) => V::U(x ^ y),
        (Shl, V::I(x), V::I(c)) => V::I(((*x as u32) << (*c & 31)) as i32),
        (Shr, V::I(x), V::I(c)) => V::I(x >> (*c & 31)),
        (Shl, V::U(x), V::I(c)) => V::U(x << (*c & 31)),
        (Shr, V::U(x), V::I(c)) => V::U(x >> (*c & 31)),
        (Lt | Le | Gt | Ge, ..) => V::B(order(op, &a, &b)),
        (Eq, ..) => V::B(equal(&a, &b)),
        (Ne, ..) => V::B(!equal(&a, &b)),
        other => panic!("{other:?}"),
    }
}

fn farith(op: BinOp, x: f64, y: f64) -> f64 {
    match op {
        BinOp::Add => x + y,
        BinOp::Sub => x - y,
        BinOp::Mul => x * y,
        _ => x / y,
    }
}

fn order(op: BinOp, a: &V, b: &V) -> bool {
    use std::cmp::Ordering::*;
    let o = match (a, b) {
        (V::F(x), V::F(y)) => x.partial_cmp(y),
        (V::I(x), V::I(y)) => Some(x.cmp(y)),
        (V::U(x), V::U(y)) => Some(x.cmp(y)),
        other => panic!("{other:?}"),
    };
    matches!(
        (op, o),
        (BinOp::Lt, Some(Less))
            | (BinOp::Gt, Some(Greater))
            | (BinOp::Le, Some(Less | Equal))
            | (BinOp::Ge, Some(Greater | Equal))
    )
}

fn equal(a: &V, b: &V) -> bool {
    match (a, b) {
        (V::F(x), V::F(y)) => x == y,
        (V::I(x), V::I(y)) => x == y,
        (V::U(x), V::U(y)) => x == y,
        (V::B(x), V::B(y)) => x == y,
        (V::Vec(x), V::Vec(y)) => x == y,
        other => panic!("{other:?}"),
    }
}

fn f1(a: &[V], g: fn(f64) -> f64) -> V {
    V::F(r(g(a[0].f() as f64)))
}

fn dot(a: &[f32], b: &[f32]) -> f32 {
    (1..a.len()).fold(r(a[0] as f64 * b[0] as f64), |acc, i| {
        r(acc as f64 + r(a[i] as f64 * b[i] as f64) as f64)
    })
}

fn builtin(b: Builtin, a: &[V]) -> V {
    match b {
        Builtin::Abs => f1(a, m::abs),
        Builtin::Floor => f1(a, m::floor),
        Builtin::Ceil => f1(a, m::ceil),
        Builtin::Trunc => f1(a, m::trunc),
        Builtin::Sqrt => f1(a, m::sqrt),
        Builtin::Exp => f1(a, m::exp),
        Builtin::Log => f1(a, m::log),
        Builtin::Sin => f1(a, m::sin),
        Builtin::Cos => f1(a, m::cos),
        Builtin::Tan => f1(a, m::tan),
        Builtin::Sign => f1(a, m::sign),
        Builtin::RoundHalfUp => f1(a, m::round_half_up),
        Builtin::RoundHalfAway => f1(a, m::round_half_away),
        Builtin::RoundHalfEven => f1(a, m::round_half_even),
        Builtin::Asin => f1(a, m::asin),
        Builtin::Acos => f1(a, m::acos),
        Builtin::Cbrt => f1(a, m::cbrt),
        Builtin::Atan2 => V::F(r(m::atan2(a[0].f() as f64, a[1].f() as f64))),
        Builtin::Pow => V::F(r(m::pow(a[0].f() as f64, a[1].f() as f64))),
        Builtin::Hypot => {
            let (x, y) = (a[0].f() as f64, a[1].f() as f64);
            V::F(r(match a.get(2) {
                Some(z) => m::hypot3(x, y, z.f() as f64),
                None => m::hypot(x, y),
            }))
        }
        Builtin::Min | Builtin::Max => {
            let min = b == Builtin::Min;
            match (&a[0], &a[1]) {
                (V::F(x), V::F(y)) => {
                    let (x, y) = (*x as f64, *y as f64);
                    V::F(r(if min { m::min(x, y) } else { m::max(x, y) }))
                }
                (V::I(x), V::I(y)) => V::I(if min { *x.min(y) } else { *x.max(y) }),
                (V::U(x), V::U(y)) => V::U(if min { *x.min(y) } else { *x.max(y) }),
                other => panic!("{other:?}"),
            }
        }
        Builtin::Mix => {
            let t = a[2].f() as f64;
            match (&a[0], &a[1]) {
                (V::F(x), V::F(y)) => {
                    let (x, y) = (*x as f64, *y as f64);
                    V::F(r(x + r(r(y - x) as f64 * t) as f64))
                }
                (V::Vec(x), V::Vec(y)) => V::Vec(
                    x.iter()
                        .zip(y)
                        .map(|(p, q)| r(*p as f64 + r(r(*q as f64 - *p as f64) as f64 * t) as f64))
                        .collect(),
                ),
                other => panic!("{other:?}"),
            }
        }
        Builtin::Dot => V::F(dot(a[0].v(), a[1].v())),
        Builtin::Length => V::F(r(m::sqrt(dot(a[0].v(), a[0].v()) as f64))),
        Builtin::Normalize => {
            let v = a[0].v();
            let len = r(m::sqrt(dot(v, v) as f64)) as f64;
            V::Vec(v.iter().map(|x| r(*x as f64 / len)).collect())
        }
        Builtin::Cross => {
            let (x, y) = (a[0].v(), a[1].v());
            let p = |p: f32, q: f32| r(p as f64 * q as f64) as f64;
            V::Vec(vec![
                r(p(x[1], y[2]) - p(x[2], y[1])),
                r(p(x[2], y[0]) - p(x[0], y[2])),
                r(p(x[0], y[1]) - p(x[1], y[0])),
            ])
        }
    }
}
