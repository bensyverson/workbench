//! Expressions: Bench IR to LIR trees. Each returns `None` after reporting why it could not; a
//! parent never reports a second time for what a child already did.

use super::CaptureRef;
use super::{Lowering, source_int};
use crate::lir::*;
use crate::refuse::Code;
use bench_ir::{
    CmpOp, ConstId, ConvKind, ExprId, ExprKind as Ik, FloatOp, FloatTy, IntOp, IntTy, Place, SrcSpan, Ty, Value, VecOp,
};

/// The way out named in an integer division's or remainder's refusal.
const DIV_FIX: &str = "it divides by zero when the divisor is 0; divide by a nonzero literal (of a `u32`, or an `int` known to be 0 or more); a test of the divisor before it is not read";

impl<'p> Lowering<'p> {
    pub(super) fn mk(&self, ty: GType, span: SrcSpan, kind: ExprKind) -> Expr {
        Expr { ty, span, kind }
    }

    pub(super) fn expr(&mut self, id: ExprId) -> Option<Expr> {
        let f = self.cur.f?;
        let Some(e) = f.expr(id) else {
            let span = SrcSpan::new(0, 0, 0);
            self.refuse(Code::R004, span, "it names an expression the program does not have");
            return None;
        };
        let span = e.span;
        let proven = self.cur.proven.expr(id);
        match &e.kind {
            Ik::Lit(v) => self.value_expr(v, e.ty, span),
            Ik::Const(c) => self.constant(*c, e.ty, span),
            Ik::Local(l) => self.local(*l, span),
            Ik::Read(place) => self.read(place, span),
            Ik::Int { op, ity, a, b } => self.int_op(*op, *ity, *a, *b, span, proven),
            Ik::Float { op, fty, a, b } => self.float_op(*op, *fty, *a, *b, span),
            Ik::Vector { op, vty, args } => self.vector_op(*op, *vty, args, span),
            Ik::Cmp { op, a, b } => self.compare(cmp_op(*op), *a, *b, span),
            Ik::Eq(a, b) => self.compare(BinOp::Eq, *a, *b, span),
            Ik::Ne(a, b) => self.compare(BinOp::Ne, *a, *b, span),
            Ik::And(a, b) => self.binary(BinOp::And, GType::Bool, *a, *b, span),
            Ik::Or(a, b) => self.binary(BinOp::Or, GType::Bool, *a, *b, span),
            Ik::Not(a) => {
                let a = self.expr(*a)?;
                Some(self.mk(GType::Bool, span, ExprKind::Unary(UnOp::Not, Box::new(a))))
            }
            Ik::Select { cond, a, b } => {
                let (c, a, b) = (self.expr(*cond), self.expr(*a), self.expr(*b));
                let (c, a, b) = (c?, a?, b?);
                Some(self.mk(a.ty, span, ExprKind::Select(Box::new(c), Box::new(a), Box::new(b))))
            }
            Ik::Convert { kind, a } => self.convert(*kind, e.ty, *a, span, proven),
            Ik::Clamp { a, lo, hi } => self.clamp(e.ty, *a, *lo, *hi, span),
            Ik::RangeConvert { .. } => {
                self.refuse(
                    Code::R007,
                    span,
                    "a number range's conversion traps when the value is out of range, and the GPU cannot trap: hold the value to the range with `.clamped()` instead",
                );
                None
            }
            Ik::MakeVec(items) => {
                let ty = self.gty(e.ty, span)?;
                let items: Vec<Option<Expr>> = items.iter().map(|i| self.expr(*i)).collect();
                let items = items.into_iter().collect::<Option<Vec<_>>>()?;
                Some(self.mk(ty, span, ExprKind::Vector(items)))
            }
            Ik::Comp(a, i) => {
                let a = self.expr(*a)?;
                Some(self.mk(GType::F32, span, ExprKind::Swizzle(Box::new(a), *i as u8)))
            }
            Ik::Index(v, i) if self.is_list_expr(*v) => self.list_index(*v, *i, proven, span),
            Ik::Index(v, i) if proven => {
                let k = match f.expr(*i).map(|x| &x.kind) {
                    Some(Ik::Lit(Value::Int(k))) => *k as u8,
                    _ => {
                        self.no_form(span, "this index");
                        return None;
                    }
                };
                let v = self.expr(*v)?;
                Some(self.mk(GType::F32, span, ExprKind::Swizzle(Box::new(v), k)))
            }
            Ik::Index(v, _) => {
                // the base is evaluated first so its own refusal (a picture's bytes have no form,
                // R002) stands beside the index's
                self.expr(*v);
                self.refuse(
                    Code::R007,
                    span,
                    "an index can trap (out of range), and the GPU cannot trap: read a component with `.x`, `.y` ... or index a list inside a loop that bounds it",
                );
                None
            }
            Ik::Call { func, args } => self.call(*func, args, span),
            Ik::Prim { op, args } if proven && op.0 == "abs" && args.len() == 1 => {
                let ty = self.gty(e.ty, span)?;
                self.proven_int_op(IntOp::Abs, ty, args[0], None, span)
            }
            Ik::Prim { op, args } => self.prim(&op.0, args, e.ty, span),
            Ik::KeyMissing { .. } | Ik::MakeMap(_) | Ik::MakeSet(_) => {
                self.no_form(span, "a map or a set");
                None
            }
            Ik::MakeList(items) => self.make_list(e.ty, items, span),
            Ik::Retype(a) => self.retype(e.ty, *a, span),
            Ik::Wrap(a) => self.wrap(e.ty, *a, span),
            Ik::None => self.none(e.ty, span),
            Ik::IsNone(a) => self.is_none(*a, span),
            Ik::Unwrap(a) => self.unwrap(*a, span),
            Ik::Field(p, i) if self.is_param_const(*p) => self.param_value(*p, *i, span, false),
            Ik::Field(a, i) if self.is_picture_local(*a) => self.picture_field(*a, *i, span),
            Ik::Field(a, i) | Ik::Item(a, i) => self.field_of(*a, *i, span),
            Ik::Make { fields } | Ik::MakeTuple(fields) => self.make_struct(e.ty, fields, span),
            Ik::MakeCase { case, fields } => self.make_case(e.ty, *case, fields, span),
            Ik::Member(i) => {
                self.gty(e.ty, span)?;
                Some(self.mk(GType::I32, span, ExprKind::I32(*i as i32)))
            }
            Ik::IsCase(a, i) => self.is_case(*a, *i, span),
        }
    }

    /// `<x>.clamped()`: `x` held to `lo ..= hi`, `lo` for a `nan` (`[settle.clamped]`). Written as two selects over
    /// comparisons, since a `nan` fails the first and so falls to `lo`; GLSL's own `clamp` leaves it undefined.
    fn clamp(&mut self, ty: bench_ir::TypeId, a: ExprId, lo: f64, hi: f64, span: SrcSpan) -> Option<Expr> {
        let g = self.gty(ty, span)?;
        let x = self.expr(a)?;
        let lit = |this: &Self, v: f64| {
            let kind = match g {
                GType::F32 => ExprKind::F32(v as f32),
                GType::I32 => ExprKind::I32(v as i32),
                _ => ExprKind::U32(v as u32),
            };
            this.mk(g, span, kind)
        };
        let (lo, hi) = (lit(self, lo), lit(self, hi));
        let le = self.mk(
            GType::Bool,
            span,
            ExprKind::Binary(BinOp::Le, Box::new(x.clone()), Box::new(hi.clone())),
        );
        let upper = self.mk(
            g,
            span,
            ExprKind::Select(Box::new(le), Box::new(x.clone()), Box::new(hi)),
        );
        let ge = self.mk(
            GType::Bool,
            span,
            ExprKind::Binary(BinOp::Ge, Box::new(x), Box::new(lo.clone())),
        );
        Some(self.mk(g, span, ExprKind::Select(Box::new(ge), Box::new(upper), Box::new(lo))))
    }

    pub(super) fn local(&mut self, l: bench_ir::LocalId, span: SrcSpan) -> Option<Expr> {
        if let Some(c) = self.cur.captures.get(&l).copied() {
            return match c {
                CaptureRef::Plain(u) => Some(self.uniform_ref(u, span)),
                CaptureRef::Picture { .. } => {
                    self.no_form(span, "a picture value");
                    None
                }
                // the list's marker: only `.count`, an index and a loop take it apart (`agg.rs`); any other use
                // is refused when the module is whole
                CaptureRef::Data { tex, list } => Some(self.mk(list, span, ExprKind::Uniform(tex))),
            };
        }
        // a spilled-list parameter's marker: the same reads as a capture's, refused anywhere else by
        // `escape::stray_texture`
        if let Some((_, tex, _, list)) = self.cur.spills.iter().find(|(pl, ..)| *pl == l).copied() {
            return Some(self.mk(list, span, ExprKind::Var(tex)));
        }
        let v = self.var_of(l, span)?;
        let ty = self.cur.vars[v.0 as usize].ty;
        Some(self.mk(ty, span, ExprKind::Var(v)))
    }

    /// Whether `a` reads a `Picture`: a captured one or the function's own picture parameter.
    fn is_picture_local(&self, a: ExprId) -> bool {
        let Some(f) = self.cur.f else {
            return false;
        };
        let Some(Ik::Local(l)) = f.expr(a).map(|x| &x.kind) else {
            return false;
        };
        matches!(self.cur.captures.get(l), Some(CaptureRef::Picture { .. }))
            || self.cur.pictures.iter().any(|(pl, ..)| *pl == *l)
    }

    /// A `Picture` as its three LIR expressions: the texture and the two `int`s of its size. A
    /// picture is a capture or a function's parameter; nowhere else can one be.
    fn picture_value(&mut self, a: ExprId, span: SrcSpan) -> Option<(Expr, Expr, Expr)> {
        let f = self.cur.f?;
        let Some(Ik::Local(l)) = f.expr(a).map(|x| &x.kind) else {
            self.refuse(
                Code::R002,
                span,
                "a picture goes into a function only as it was captured or as the function's own parameter; read it with `texel` or `sample`",
            );
            return None;
        };
        if let Some(CaptureRef::Picture { tex, width, height }) = self.cur.captures.get(l).copied() {
            return Some((
                self.uniform_ref(tex, span),
                self.uniform_ref(width, span),
                self.uniform_ref(height, span),
            ));
        }
        if let Some((_, tex, width, height)) = self.cur.pictures.iter().find(|(pl, ..)| *pl == *l).copied() {
            let var = |id: VarId, ty: GType| Expr {
                ty,
                span,
                kind: ExprKind::Var(id),
            };
            return Some((
                var(tex, GType::Texture(TexFormat::Rgba8)),
                var(width, GType::I32),
                var(height, GType::I32),
            ));
        }
        self.refuse(Code::R002, span, "this picture");
        None
    }

    /// A field of a `Picture`: `width` and `height` are the two `int`s beside its texture; the
    /// bytes have no form on the GPU (a direct read stays R002).
    fn picture_field(&mut self, a: ExprId, i: u32, span: SrcSpan) -> Option<Expr> {
        if i > 1 {
            self.refuse(
                Code::R002,
                span,
                "a picture's bytes have no form on the GPU; read it with `texel` or `sample`",
            );
            return None;
        }
        let (_tex, width, height) = self.picture_value(a, span)?;
        Some(if i == 0 { width } else { height })
    }

    /// `shade.texel` lowered: the Bench body's meaning -- an empty picture reads zero, the
    /// indices are held to the edge, and the texel is the texture's.
    fn texel_call(&mut self, args: &[bench_ir::Arg], span: SrcSpan) -> Option<Expr> {
        let [
            bench_ir::Arg::Value(pic),
            bench_ir::Arg::Value(i),
            bench_ir::Arg::Value(j),
        ] = args
        else {
            self.no_form(span, "a call of `texel`");
            return None;
        };
        let (tex, w, h) = self.picture_value(*pic, span)?;
        let i = self.expr(*i)?;
        let j = self.expr(*j)?;
        Some(self.mk_texel(tex, w, h, i, j, span))
    }

    /// The LIR of `texel(pic, i, j)`: `min(max(<i>, 0), <width> -% 1)` held to the edge, the
    /// fetch, and the empty picture's zero. The wrapping subtraction never wraps: the fetch runs
    /// only when the size is 1 or more.
    fn mk_texel(&self, tex: Expr, w: Expr, h: Expr, i: Expr, j: Expr, span: SrcSpan) -> Expr {
        let lit = |v: i32| Expr {
            ty: GType::I32,
            span,
            kind: ExprKind::I32(v),
        };
        let hold = |x: Expr, hi: Expr| {
            let maxed = Expr {
                ty: GType::I32,
                span,
                kind: ExprKind::Call(Builtin::Max, vec![x, lit(0)]),
            };
            Expr {
                ty: GType::I32,
                span,
                kind: ExprKind::Call(Builtin::Min, vec![maxed, hi]),
            }
        };
        let minus1 = |x: Expr| Expr {
            ty: GType::I32,
            span,
            kind: ExprKind::Binary(BinOp::SubW, Box::new(x), Box::new(lit(1))),
        };
        let x = hold(i, minus1(w.clone()));
        let y = hold(j, minus1(h.clone()));
        let coords = Expr {
            ty: GType::Vec(2),
            span,
            kind: ExprKind::Vector(vec![x, y]),
        };
        let fetch = Expr {
            ty: GType::Vec(4),
            span,
            kind: ExprKind::TexelFetch(Box::new(tex), Box::new(coords)),
        };
        let under = |d: Expr| Expr {
            ty: GType::Bool,
            span,
            kind: ExprKind::Binary(BinOp::Lt, Box::new(d), Box::new(lit(1))),
        };
        let empty = Expr {
            ty: GType::Bool,
            span,
            kind: ExprKind::Binary(BinOp::Or, Box::new(under(w)), Box::new(under(h))),
        };
        let zero = Expr {
            ty: GType::Vec(4),
            span,
            kind: ExprKind::Zero,
        };
        Expr {
            ty: GType::Vec(4),
            span,
            kind: ExprKind::Select(Box::new(empty), Box::new(zero), Box::new(fetch)),
        }
    }

    fn uniform_ref(&self, u: UniformId, span: SrcSpan) -> Expr {
        let ty = self.uniforms[u.0 as usize].ty;
        self.mk(ty, span, ExprKind::Uniform(u))
    }

    fn read(&mut self, place: &Place, span: SrcSpan) -> Option<Expr> {
        self.read_path(place, span)
    }

    pub(super) fn literal(&mut self, v: &Value, ty: GType, span: SrcSpan) -> Option<Expr> {
        let kind = match (ty, v) {
            (GType::F32, Value::F32(x)) => ExprKind::F32(*x),
            (GType::I32, Value::Int(i)) => ExprKind::I32(*i as i32),
            (GType::U32, Value::Int(i)) => ExprKind::U32(*i as u32),
            (GType::Bool, Value::Bool(b)) => ExprKind::Bool(*b),
            (GType::Vec(n), Value::Vec(cs)) if cs.len() == n as usize => {
                let items = cs
                    .iter()
                    .map(|c| self.mk(GType::F32, span, ExprKind::F32(*c as f32)))
                    .collect();
                ExprKind::Vector(items)
            }
            _ => {
                self.no_form(span, "this literal");
                return None;
            }
        };
        Some(self.mk(ty, span, kind))
    }

    /// A top-level constant: a scalar or vector is inlined as its value; the top-level `Param` is
    /// read through `Field` only (see [`Lowering::param_value`]).
    fn constant(&mut self, c: ConstId, ty: bench_ir::TypeId, span: SrcSpan) -> Option<Expr> {
        let value = self.prog.consts.get(c.index()).and_then(|k| k.value.clone());
        match value {
            Some(v) => self.value_expr(&v, ty, span),
            None => {
                self.no_form(span, "a constant that has no value");
                None
            }
        }
    }

    /// `<param>.value` where `<param>` is a top-level param constant: an `int` one is an `i32`
    /// uniform; an `f64` one is only allowed under `f32(...)`, so it is refused here.
    /// Whether `a` is the constant of a top-level param (whose `value` is a uniform).
    fn is_param_const(&self, a: ExprId) -> bool {
        match self.cur.f.and_then(|f| f.expr(a)).map(|x| &x.kind) {
            Some(Ik::Const(c)) => self.prog.params.iter().any(|p| p.konst == *c),
            _ => false,
        }
    }

    fn param_value(&mut self, a: ExprId, field: u32, span: SrcSpan, narrowed: bool) -> Option<Expr> {
        let f = self.cur.f?;
        let konst = match f.expr(a).map(|x| &x.kind) {
            Some(Ik::Const(c)) if field == 0 && self.prog.params.iter().any(|p| p.konst == *c) => *c,
            _ => {
                self.no_form(span, "a record or tuple field");
                return None;
            }
        };
        let field_ty = f.expr(a).and_then(|x| match self.prog.types.get(x.ty) {
            Some(Ty::Record { .. }) => self.field_type(x.ty, field),
            _ => None,
        });
        match field_ty.and_then(|t| self.prog.types.get(t)) {
            Some(Ty::Float(FloatTy::F64)) if narrowed => {
                let u = self.param_uniform(konst, GType::F32);
                Some(self.uniform_ref(u, span))
            }
            Some(Ty::Float(FloatTy::F64)) => {
                self.refuse(
                    Code::R001,
                    span,
                    "it reads a param's f64 value without narrowing it; write `f32(<param>.value)`, which is rounded when the uniform is uploaded",
                );
                None
            }
            Some(Ty::Int(IntTy::I32)) => {
                let u = self.param_uniform(konst, GType::I32);
                Some(self.uniform_ref(u, span))
            }
            _ => {
                self.no_form(span, "this param");
                None
            }
        }
    }

    fn field_type(&self, record: bench_ir::TypeId, field: u32) -> Option<bench_ir::TypeId> {
        match self.prog.types.get(record)? {
            Ty::Record { fields, .. } => fields.get(field as usize).map(|f| f.ty),
            _ => None,
        }
    }

    fn int_op(
        &mut self,
        op: IntOp,
        ity: IntTy,
        a: ExprId,
        b: Option<ExprId>,
        span: SrcSpan,
        proven: bool,
    ) -> Option<Expr> {
        let ty = match ity {
            IntTy::I32 => GType::I32,
            IntTy::U32 => GType::U32,
            t => {
                self.refuse(
                    Code::R002,
                    span,
                    format!("it computes in {}, and the GPU holds only int and u32", source_int(t)),
                );
                return None;
            }
        };
        let t = source_int(ity);
        if proven {
            return self.proven_int_op(op, ty, a, b, span);
        }
        let trap = |this: &mut Self, what: &str, fix: &str| {
            this.refuse(
                Code::R007,
                span,
                format!("`{what}` on {t} can trap, and the GPU cannot trap; {fix}"),
            );
            None
        };
        let bin = match op {
            IntOp::AddW => BinOp::AddW,
            IntOp::SubW => BinOp::SubW,
            IntOp::MulW => BinOp::MulW,
            IntOp::And => BinOp::BitAnd,
            IntOp::Or => BinOp::BitOr,
            IntOp::Xor => BinOp::BitXor,
            IntOp::Shl => BinOp::Shl,
            IntOp::Shr => BinOp::Shr,
            IntOp::Not => {
                let a = self.expr(a)?;
                return Some(self.mk(ty, span, ExprKind::Unary(UnOp::BitNot, Box::new(a))));
            }
            IntOp::Add => return trap(self, "+", "use `+%`, which wraps"),
            IntOp::Sub => return trap(self, "-", "use `-%`, which wraps"),
            IntOp::Mul => return trap(self, "*", "use `*%`, which wraps"),
            IntOp::Neg => return trap(self, "-x", "use `0 -% x`, which wraps"),
            IntOp::Div => return trap(self, "/", DIV_FIX),
            IntOp::Rem => return trap(self, "%", DIV_FIX),
            IntOp::Pow => return trap(self, "**", "it overflows or has a negative exponent"),
            IntOp::Abs => return trap(self, "abs", "the most negative value has no absolute value"),
            IntOp::AddS | IntOp::SubS => {
                self.no_form(span, "a saturating operation");
                return None;
            }
        };
        let Some(b) = b else {
            self.no_form(span, "this integer operation");
            return None;
        };
        let (x, y) = (self.expr(a), self.expr(b));
        Some(self.mk(ty, span, ExprKind::Binary(bin, Box::new(x?), Box::new(y?))))
    }

    /// An integer operation the proof pass shows cannot trap, written as the wrapping form that agrees with it.
    fn proven_int_op(&mut self, op: IntOp, ty: GType, a: ExprId, b: Option<ExprId>, span: SrcSpan) -> Option<Expr> {
        let zero = |this: &Self| match ty {
            GType::U32 => this.mk(ty, span, ExprKind::U32(0)),
            _ => this.mk(ty, span, ExprKind::I32(0)),
        };
        let bin = match op {
            IntOp::Add => BinOp::AddW,
            IntOp::Sub => BinOp::SubW,
            IntOp::Mul => BinOp::MulW,
            IntOp::Div => BinOp::DivI,
            IntOp::Rem => BinOp::RemI,
            IntOp::Neg => {
                let x = self.expr(a)?;
                let z = zero(self);
                return Some(self.mk(ty, span, ExprKind::Binary(BinOp::SubW, Box::new(z), Box::new(x))));
            }
            IntOp::Abs if ty == GType::I32 => {
                let x = self.expr(a)?;
                let neg = self.mk(
                    ty,
                    span,
                    ExprKind::Binary(BinOp::SubW, Box::new(zero(self)), Box::new(x.clone())),
                );
                let below = self.mk(
                    GType::Bool,
                    span,
                    ExprKind::Binary(BinOp::Lt, Box::new(x.clone()), Box::new(zero(self))),
                );
                return Some(self.mk(ty, span, ExprKind::Select(Box::new(below), Box::new(neg), Box::new(x))));
            }
            _ => {
                self.no_form(span, "this integer operation");
                return None;
            }
        };
        let Some(b) = b else {
            self.no_form(span, "this integer operation");
            return None;
        };
        let (x, y) = (self.expr(a), self.expr(b));
        Some(self.mk(ty, span, ExprKind::Binary(bin, Box::new(x?), Box::new(y?))))
    }

    fn float_op(&mut self, op: FloatOp, fty: FloatTy, a: ExprId, b: Option<ExprId>, span: SrcSpan) -> Option<Expr> {
        if fty == FloatTy::F64 {
            self.refuse(
                Code::R001,
                span,
                "it computes in f64, so its meaning depends on f64 precision and a GPU has none; compute in f32",
            );
            return None;
        }
        let bin = match op {
            FloatOp::Add => BinOp::Add,
            FloatOp::Sub => BinOp::Sub,
            FloatOp::Mul => BinOp::Mul,
            FloatOp::Div => BinOp::Div,
            FloatOp::Neg => {
                let a = self.expr(a)?;
                return Some(self.mk(GType::F32, span, ExprKind::Unary(UnOp::Neg, Box::new(a))));
            }
            FloatOp::Rem => {
                self.refuse(
                    Code::R006,
                    span,
                    "it uses % on f32, and GLSL cannot reproduce Bench's truncating remainder (its mod floors); write x - n * floor(x / n) for a floored one",
                );
                return None;
            }
        };
        let Some(b) = b else {
            self.no_form(span, "this float operation");
            return None;
        };
        self.binary_of(bin, GType::F32, a, b, span)
    }

    fn vector_op(&mut self, op: VecOp, vty: bench_ir::VecTy, args: &[ExprId], span: SrcSpan) -> Option<Expr> {
        if vty.of == FloatTy::F64 {
            self.refuse(
                Code::R001,
                span,
                "it computes on a vector of f64; use vec2f, vec3f or vec4f",
            );
            return None;
        }
        let lowered: Vec<Option<Expr>> = args.iter().map(|a| self.expr(*a)).collect();
        let lowered = lowered.into_iter().collect::<Option<Vec<_>>>()?;
        let vt = GType::Vec(vty.n);
        let mk = |this: &Self, ty, kind| Some(this.mk(ty, span, kind));
        let mut it = lowered.into_iter();
        let (a, b, c) = (it.next(), it.next(), it.next());
        match (op, a, b, c) {
            (VecOp::Add, Some(a), Some(b), _) => mk(self, vt, ExprKind::Binary(BinOp::Add, Box::new(a), Box::new(b))),
            (VecOp::Sub, Some(a), Some(b), _) => mk(self, vt, ExprKind::Binary(BinOp::Sub, Box::new(a), Box::new(b))),
            (VecOp::Mul | VecOp::ScaleMul, Some(a), Some(b), _) => {
                mk(self, vt, ExprKind::Binary(BinOp::Mul, Box::new(a), Box::new(b)))
            }
            (VecOp::Div | VecOp::ScaleDiv, Some(a), Some(b), _) => {
                mk(self, vt, ExprKind::Binary(BinOp::Div, Box::new(a), Box::new(b)))
            }
            (VecOp::Neg, Some(a), _, _) => mk(self, vt, ExprKind::Unary(UnOp::Neg, Box::new(a))),
            (VecOp::Dot, Some(a), Some(b), _) => mk(self, GType::F32, ExprKind::Call(Builtin::Dot, vec![a, b])),
            (VecOp::Length, Some(a), _, _) => mk(self, GType::F32, ExprKind::Call(Builtin::Length, vec![a])),
            (VecOp::Normalize, Some(a), _, _) => mk(self, vt, ExprKind::Call(Builtin::Normalize, vec![a])),
            (VecOp::Mix, Some(a), Some(b), Some(t)) => mk(self, vt, ExprKind::Call(Builtin::Mix, vec![a, b, t])),
            (VecOp::Cross, Some(a), Some(b), _) => mk(self, vt, ExprKind::Call(Builtin::Cross, vec![a, b])),
            _ => {
                self.no_form(span, "this vector operation");
                None
            }
        }
    }

    fn binary(&mut self, op: BinOp, ty: GType, a: ExprId, b: ExprId, span: SrcSpan) -> Option<Expr> {
        self.binary_of(op, ty, a, b, span)
    }

    fn binary_of(&mut self, op: BinOp, ty: GType, a: ExprId, b: ExprId, span: SrcSpan) -> Option<Expr> {
        let (x, y) = (self.expr(a), self.expr(b));
        Some(self.mk(ty, span, ExprKind::Binary(op, Box::new(x?), Box::new(y?))))
    }

    fn compare(&mut self, op: BinOp, a: ExprId, b: ExprId, span: SrcSpan) -> Option<Expr> {
        let (x, y) = (self.expr(a), self.expr(b));
        let (x, y) = (x?, y?);
        if x.ty.is_aggregate() {
            self.no_form(
                span,
                &format!(
                    "a comparison of {} (compare its fields one by one; only numbers, booleans, vectors and enums compare)",
                    self.types.show(x.ty)
                ),
            );
            return None;
        }
        if x.ty != y.ty {
            self.no_form(span, &format!("a comparison of {} with {}", x.ty.show(), y.ty.show()));
            return None;
        }
        Some(self.mk(GType::Bool, span, ExprKind::Binary(op, Box::new(x), Box::new(y))))
    }

    fn convert(
        &mut self,
        kind: ConvKind,
        to: bench_ir::TypeId,
        a: ExprId,
        span: SrcSpan,
        proven: bool,
    ) -> Option<Expr> {
        let f = self.cur.f?;
        match kind {
            ConvKind::Checked if proven => {
                let want = self.gty(to, span)?;
                let inner = self.expr(a)?;
                match inner.ty {
                    GType::F32 | GType::I32 | GType::U32 if inner.ty == want => Some(inner),
                    GType::F32 | GType::I32 | GType::U32 => Some(self.mk(want, span, ExprKind::ToInt(Box::new(inner)))),
                    _ => {
                        self.no_form(span, "this conversion");
                        None
                    }
                }
            }
            ConvKind::Checked => {
                let shown = match self.prog.types.get(to) {
                    Some(Ty::Int(t)) => source_int(*t).to_string(),
                    _ => self.prog.types.show(to),
                };
                self.refuse(
                    Code::R007,
                    span,
                    format!(
                        "`{shown}(<x>)` can trap (not whole or out of range), and the GPU cannot trap; take a float to a whole number in three steps: `floor(<x>)`, held to a range with `.clamped()` into a `f32 in <lo>...<hi>`, then the conversion (`[gpu.whole]` in reference/MODULES.md; the proof that lets `{shown}(<x>)` stand alone is not built yet)"
                    ),
                );
                None
            }
            ConvKind::Round => self.narrow(a, span),
            ConvKind::Widen | ConvKind::ExactFloat => {
                // Reached outside an f32(...): the value is an f64, or an int of a narrower type.
                if matches!(self.prog.types.get(to), Some(Ty::Float(FloatTy::F64))) {
                    self.refuse(
                        Code::R001,
                        span,
                        "it widens to f64, so its meaning depends on f64 precision and a GPU has none; compute in f32",
                    );
                    return None;
                }
                let inner = self.expr(a)?;
                let want = self.gty(to, span)?;
                if inner.ty != want {
                    let _ = f;
                    self.no_form(span, "this conversion");
                    return None;
                }
                Some(inner)
            }
        }
    }

    /// `f32(<x>)` of an `f64`: the one place an `f64` may appear. It takes a literal (rounded
    /// here), a top-level param's `value` (rounded at upload), or the widening of an `f32` or of
    /// an `i32` or `u32` (which makes an `f64` first only because Bench's `f32(<int>)` is written
    /// that way).
    fn narrow(&mut self, a: ExprId, span: SrcSpan) -> Option<Expr> {
        let f = self.cur.f?;
        let inner = f.expr(a)?;
        match &inner.kind {
            Ik::Lit(Value::F64(v)) => {
                let x = *v as f32;
                if !x.is_finite() && v.is_finite() {
                    self.refuse(Code::R001, inner.span, "this literal is out of the range of an f32");
                    return None;
                }
                Some(self.mk(GType::F32, span, ExprKind::F32(x)))
            }
            // A top-level `let` of an `f64`, known at build time: rounded once, here.
            Ik::Const(c) => {
                let value = self.prog.consts.get(c.index()).and_then(|k| k.value.clone());
                match value {
                    Some(Value::F64(v)) => {
                        let x = v as f32;
                        if !x.is_finite() && v.is_finite() {
                            self.refuse(Code::R001, inner.span, "this constant is out of the range of an f32");
                            return None;
                        }
                        Some(self.mk(GType::F32, span, ExprKind::F32(x)))
                    }
                    _ => {
                        self.no_form(inner.span, "a constant that has no value");
                        None
                    }
                }
            }
            Ik::Field(p, i) if self.is_param_const(*p) => self.param_value(*p, *i, span, true),
            Ik::Convert {
                kind: ConvKind::Widen | ConvKind::ExactFloat,
                a: x,
            } => {
                let src = self.expr(*x)?;
                match src.ty {
                    GType::F32 => Some(src),
                    GType::I32 | GType::U32 => Some(self.mk(GType::F32, span, ExprKind::Convert(Box::new(src)))),
                    _ => {
                        self.no_form(span, "this conversion");
                        None
                    }
                }
            }
            _ => {
                self.refuse(
                    Code::R001,
                    inner.span,
                    "it narrows an f64 computed here with f32(...); only a literal, a param's value or a widened f32 or integer may be narrowed, since a computed f64's meaning is its precision",
                );
                None
            }
        }
    }

    fn call(&mut self, func: bench_ir::FuncId, args: &[bench_ir::Arg], span: SrcSpan) -> Option<Expr> {
        if self.prog.funcs.get(func.index()).is_none() {
            self.refuse(Code::R004, span, "it calls a function that is not in the program");
            return None;
        }
        let name = self.prog.funcs[func.index()].name.clone();
        if self.stack.contains(&func) {
            self.refuse(
                Code::R004,
                span,
                format!("it calls {name} from within {name}'s own calls, and a shader has no recursion"),
            );
            return None;
        }
        // `shade.texel` is the lowering's texture fetch: its Bench body is the CPU's meaning, and
        // the call goes to `TexelFetch` instead of to a helper.
        if bench_ir::is_texel(self.prog, func) {
            return self.texel_call(args, span);
        }
        let callee = &self.prog.funcs[func.index()];
        // The list parameters whose argument holds a data texture: a helper takes those lists as
        // their texture and count (the way a `Picture` goes as three). The first call fixes the
        // helper's form; a later call with the other form is refused, for a parameter has one form.
        let mut spills: Vec<usize> = Vec::new();
        for (ai, a) in args.iter().enumerate() {
            let bench_ir::Arg::Value(e) = a else { continue };
            let is_list = callee
                .params
                .get(ai)
                .and_then(|p| callee.local(p.local))
                .is_some_and(|l| matches!(self.prog.types.get(l.ty), Some(Ty::List { max: Some(_), .. })));
            if is_list && self.spill_source(*e).is_some() {
                spills.push(ai);
            }
        }
        if let Some(recorded) = self.list_spills.get(&func)
            && *recorded != spills
        {
            self.refuse(
                Code::R002,
                span,
                format!(
                    "it calls {name} with a list held in a data texture at one call and a plain list at another, and a helper's parameter has one form; read the list where it is captured, or give the plain call its own helper"
                ),
            );
            return None;
        }
        let mut lowered = Vec::new();
        let mut ok = true;
        for (ai, a) in args.iter().enumerate() {
            match a {
                bench_ir::Arg::Value(e) => {
                    // A `Picture` parameter takes three LIR arguments: the texture and the two ints
                    let picture = callee
                        .params
                        .get(ai)
                        .and_then(|p| callee.local(p.local))
                        .is_some_and(|l| bench_ir::is_picture(self.prog, l.ty));
                    if picture {
                        match self.picture_value(*e, span) {
                            Some((t, w, h)) => {
                                lowered.push(t);
                                lowered.push(w);
                                lowered.push(h);
                            }
                            None => ok = false,
                        }
                    } else if spills.contains(&ai) {
                        // A spilled list takes two LIR arguments: its texture and its count
                        match self.spill_source(*e) {
                            Some(SpillSource::Capture(tex)) => {
                                lowered.push(self.uniform_ref(tex, span));
                                lowered.push(self.uniform_ref(UniformId(tex.0 + 1), span));
                            }
                            Some(SpillSource::Param(tex, count)) => {
                                lowered.push(self.mk(GType::Texture(TexFormat::Rgba32UI), span, ExprKind::Var(tex)));
                                lowered.push(self.mk(GType::I32, span, ExprKind::Var(count)));
                            }
                            None => ok = false,
                        }
                    } else {
                        match self.expr(*e) {
                            Some(x) => lowered.push(x),
                            None => ok = false,
                        }
                    }
                }
                bench_ir::Arg::Place(_) => {
                    self.refuse(
                        Code::R002,
                        span,
                        "an `inout` argument has no form on the GPU: take it by value and return the new value",
                    );
                    ok = false;
                }
            }
        }
        let idx = self.function(func, None, &spills);
        let idx = idx?;
        if !ok {
            return None;
        }
        let ty = self.funcs[idx].ret;
        Some(self.mk(ty, span, ExprKind::Helper(idx, lowered)))
    }
}

impl<'p> Lowering<'p> {
    /// Where an argument's list lives: a capture's data texture or the current function's own
    /// spilled-list parameter, also seen through the `retype` that widens it into a helper's larger
    /// `max` (the items are the same words, so the helper reads the source's texture as it is). A
    /// list anywhere else is not spilled.
    fn spill_source(&self, mut e: ExprId) -> Option<SpillSource> {
        let f = self.cur.f?;
        while let Some(x) = f.expr(e)
            && let Ik::Retype(inner) = x.kind
            && f.expr(inner).is_some_and(|i| self.same_items(i.ty, x.ty))
        {
            e = inner;
        }
        let Ik::Local(l) = f.expr(e).map(|x| &x.kind)? else {
            return None;
        };
        if let Some(CaptureRef::Data { tex, .. }) = self.cur.captures.get(l).copied() {
            return Some(SpillSource::Capture(tex));
        }
        self.cur
            .spills
            .iter()
            .find(|(pl, ..)| *pl == *l)
            .map(|(_, tex, count, _)| SpillSource::Param(*tex, *count))
    }

    /// Whether two types are lists of one item type, so their items are the same words.
    fn same_items(&self, a: bench_ir::TypeId, b: bench_ir::TypeId) -> bool {
        matches!(
            (self.prog.types.get(a), self.prog.types.get(b)),
            (Some(Ty::List { elem: x, .. }), Some(Ty::List { elem: y, .. })) if x == y
        )
    }
}

/// Where an argument's list lives while it goes to a helper: a capture's data texture, or the
/// current function's own spilled-list parameter (its texture and count variables).
enum SpillSource {
    Capture(UniformId),
    Param(VarId, VarId),
}

fn cmp_op(op: CmpOp) -> BinOp {
    match op {
        CmpOp::Eq => BinOp::Eq,
        CmpOp::Ne => BinOp::Ne,
        CmpOp::Lt => BinOp::Lt,
        CmpOp::Le => BinOp::Le,
        CmpOp::Gt => BinOp::Gt,
        CmpOp::Ge => BinOp::Ge,
    }
}
