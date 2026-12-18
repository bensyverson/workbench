//! Aggregates: the types and values of records, tuples, enums, unions, optionals and bounded lists.
//!
//! A record and a tuple are structs of their fields. An enum is an `i32`. An optional is `{ some: bool, value: T }`
//! (the payload's zero when none). A union is `{ tag: i32, <case>_<field>... }` with every case's fields (the other
//! cases' zeros). A list `[T max n]` is `{ count: i32, items: T[n] }`, the items past the count zeros. A union that
//! contains itself, a list with no `max` and a record with no fields have no form (R002). The proof pass is not
//! involved: the one proof this file makes is that a list index is inside the list (`for <i> in 0 ..< <xs>.count`).

use super::Lowering;
use crate::lir::*;
use crate::refuse::Code;
use bench_ir::{ExprId, Place, SrcSpan, Step, Ty, TypeId, Value};

/// Where a spilled list's words live while a function lowers.
#[derive(Clone, Copy)]
pub(super) enum Data {
    /// A capture's texture uniform; its count is the `int` uniform after it.
    Capture(UniformId),
    /// A function's texture parameter; its count is the parameter beside it (`Fcx::spills`).
    Param(VarId),
}

/// What a struct field is called in a record, tuple, optional, union or list.
const TAG: &str = "tag";
const SOME: &str = "some";
const PAYLOAD: &str = "value";
const COUNT: &str = "count";
const ITEMS: &str = "items";

impl<'p> Lowering<'p> {
    /// The GPU type of a record, tuple, optional, union, closure union or bounded list, made (with the types it holds)
    /// on first use; or the refusal.
    pub(super) fn agg_ty(&mut self, id: TypeId, span: SrcSpan) -> Option<GType> {
        if let Some(t) = self.tymap.get(&id) {
            return Some(*t);
        }
        let shown = self.prog.types.show(id);
        if self.building.contains(&id) {
            self.no_form(
                span,
                &format!("the recursive type {shown} (a shader has no heap, so a type may not hold itself)"),
            );
            return None;
        }
        let Some(ty) = self.prog.types.get(id) else {
            self.no_form(span, "a type the program does not have");
            return None;
        };
        if ty.is_name_value() {
            self.no_form(span, &format!("the typed name's value {shown}"));
            return None;
        }
        self.building.push(id);
        let made = self.struct_of(ty, &shown, span);
        self.building.pop();
        let made = made?;
        self.tymap.insert(id, made);
        Some(made)
    }

    fn push_struct(&mut self, base: String, source: &str, kind: StructKind, fields: Vec<(String, GType)>) -> GType {
        let id = StructId(self.types.structs.len() as u32);
        self.types.structs.push(StructDef {
            name: base,
            source: source.to_string(),
            kind,
            fields: fields.into_iter().map(|(name, ty)| StructField { name, ty }).collect(),
        });
        GType::Struct(id)
    }

    fn struct_of(&mut self, ty: &'p Ty, shown: &str, span: SrcSpan) -> Option<GType> {
        match ty {
            Ty::Record { name, fields, .. } => {
                if fields.is_empty() {
                    self.no_form(
                        span,
                        &format!("the record {name}, which has no fields (GLSL has no empty struct)"),
                    );
                    return None;
                }
                let mut fs = Vec::new();
                let mut ok = true;
                for f in fields {
                    match self.gty(f.ty, span) {
                        Some(t) => fs.push((f.name.clone(), t)),
                        None => ok = false,
                    }
                }
                ok.then(|| self.push_struct(name.clone(), shown, StructKind::Record, fs))
            }
            Ty::Tuple(items) => {
                let mut fs = Vec::new();
                let mut ok = true;
                for (i, t) in items.iter().enumerate() {
                    match self.gty(*t, span) {
                        Some(t) => fs.push((format!("i{i}"), t)),
                        None => ok = false,
                    }
                }
                ok.then(|| self.push_struct(format!("Tuple of {shown}"), shown, StructKind::Tuple, fs))
            }
            Ty::Opt(inner) => {
                let inner = self.gty(*inner, span)?;
                Some(self.push_struct(
                    format!("Optional {shown}"),
                    shown,
                    StructKind::Optional,
                    vec![(SOME.into(), GType::Bool), (PAYLOAD.into(), inner)],
                ))
            }
            Ty::List { elem, max: Some(n) } if *n > 0 => {
                let elem = self.gty(*elem, span)?;
                let array = ArrayId(self.types.arrays.len() as u32);
                self.types.arrays.push(ArrayDef { elem, len: *n });
                Some(self.push_struct(
                    format!("List of {shown}"),
                    shown,
                    StructKind::List,
                    vec![(COUNT.into(), GType::I32), (ITEMS.into(), GType::Array(array))],
                ))
            }
            Ty::List { max: Some(_), .. } => {
                self.no_form(span, &format!("{shown}, a list that can hold nothing"));
                None
            }
            Ty::List { max: None, .. } => {
                self.no_form(
                    span,
                    &format!("{shown}, a list with no `max` (a shader has no heap); write `[<T> max <n>]`"),
                );
                None
            }
            Ty::Union { name, cases, .. } => self.union_of(name, cases, shown, span),
            Ty::Closures { cases, .. } => self.union_of("closures", cases, shown, span),
            _ => {
                self.no_form(span, &format!("a value of type {shown}"));
                None
            }
        }
    }

    fn union_of(&mut self, name: &str, cases: &[bench_ir::Case], shown: &str, span: SrcSpan) -> Option<GType> {
        let mut fs: Vec<(String, GType)> = vec![(TAG.into(), GType::I32)];
        let mut at: Vec<Vec<usize>> = Vec::new();
        let mut ok = true;
        for c in cases {
            let mut idx = Vec::new();
            for f in &c.fields {
                match self.gty(f.ty, span) {
                    Some(t) => {
                        idx.push(fs.len());
                        fs.push((format!("{}_{}", c.name, f.name), t));
                    }
                    None => ok = false,
                }
            }
            at.push(idx);
        }
        ok.then(|| self.push_struct(name.to_string(), shown, StructKind::Union { cases: at }, fs))
    }

    /// The definition of a struct type.
    fn def(&self, ty: GType) -> Option<&StructDef> {
        match ty {
            GType::Struct(s) => self.types.structs.get(s.0 as usize),
            _ => None,
        }
    }

    /// Whether `e` is the marker of a list held in a data texture: a capture's texture uniform or a
    /// function's texture parameter, typed as the list (or, for its items, as the array).
    pub(super) fn data_marker(&self, e: &Expr) -> Option<Data> {
        match e.kind {
            ExprKind::Uniform(u) if self.uniforms.get(u.0 as usize).is_some_and(|x| x.list.is_some()) => {
                Some(Data::Capture(u))
            }
            ExprKind::Var(v) if self.cur.spills.iter().any(|(_, t, _, _)| *t == v) => Some(Data::Param(v)),
            _ => None,
        }
    }

    /// `<xs>.count` or `<xs>.items` of a list in a data texture: the count is the `int` beside the
    /// texture (the uniform after it, or the parameter beside it) and the items are a marker an
    /// index or a loop reads through [`Self::item_at`].
    pub(super) fn data_field(&self, tex: Data, a: &Expr, index: usize, span: SrcSpan) -> Option<Expr> {
        match index {
            0 => Some(match tex {
                Data::Capture(u) => self.mk(GType::I32, span, ExprKind::Uniform(UniformId(u.0 + 1))),
                Data::Param(v) => {
                    let (_, _, count, _) = *self.cur.spills.iter().find(|(_, t, _, _)| *t == v)?;
                    self.mk(GType::I32, span, ExprKind::Var(count))
                }
            }),
            1 => {
                let GType::Struct(s) = a.ty else { return None };
                let items = self.types.structs.get(s.0 as usize)?.fields.get(1)?.ty;
                Some(match tex {
                    Data::Capture(u) => self.mk(items, span, ExprKind::Uniform(u)),
                    Data::Param(v) => self.mk(items, span, ExprKind::Var(v)),
                })
            }
            _ => None,
        }
    }

    /// Item `i` of a list's `items`: an index of the array, or for a list in a data texture its words read from the
    /// texture. Item `i` starts at word `i * words_per_item`; each word is read exact, as the type says
    /// (`f32` and `i32` by their bits, a `bool` as nonzero, a vector by components), in the word order of the list
    /// uniform. The index expression is cloned into every word's read (it is pure, so the result is the same); today's
    /// proof admits only a loop counter as the index, a variable, so the clone costs nothing.
    pub(super) fn item_at(&mut self, items: Expr, i: Expr, elem: GType, span: SrcSpan) -> Expr {
        let Some(tex) = self.data_marker(&items) else {
            return self.mk(elem, span, ExprKind::Index(Box::new(items), Box::new(i)));
        };
        let per = self.types.words_of(elem);
        let base = if per == 1 {
            i
        } else {
            let k = self.mk(GType::I32, span, ExprKind::I32(per as i32));
            self.mk(
                GType::I32,
                span,
                ExprKind::Binary(BinOp::MulW, Box::new(i), Box::new(k)),
            )
        };
        let texture = match tex {
            Data::Capture(u) => self.mk(self.uniforms[u.0 as usize].ty, span, ExprKind::Uniform(u)),
            Data::Param(v) => self.mk(self.cur.vars[v.0 as usize].ty, span, ExprKind::Var(v)),
        };
        let mut at = 0;
        self.read_words(&texture, &base, elem, &mut at, span)
    }

    /// The value of type `ty` whose words start `at` words after `base`.
    fn read_words(&mut self, tex: &Expr, base: &Expr, ty: GType, at: &mut u32, span: SrcSpan) -> Expr {
        match ty {
            GType::Struct(s) => {
                let fields: Vec<GType> = self.types.structs[s.0 as usize].fields.iter().map(|f| f.ty).collect();
                let items = fields
                    .into_iter()
                    .map(|t| self.read_words(tex, base, t, at, span))
                    .collect();
                self.mk(ty, span, ExprKind::MakeStruct(items))
            }
            GType::Array(a) => {
                let d = self.types.arrays[a.0 as usize];
                let items = (0..d.len)
                    .map(|_| self.read_words(tex, base, d.elem, at, span))
                    .collect();
                self.mk(ty, span, ExprKind::MakeArray(items))
            }
            GType::Vec(n) => {
                let items = (0..n)
                    .map(|_| self.read_words(tex, base, GType::F32, at, span))
                    .collect();
                self.mk(ty, span, ExprKind::Vector(items))
            }
            _ => {
                let index = if *at == 0 {
                    base.clone()
                } else {
                    let k = self.mk(GType::I32, span, ExprKind::I32(*at as i32));
                    self.mk(
                        GType::I32,
                        span,
                        ExprKind::Binary(BinOp::AddW, Box::new(base.clone()), Box::new(k)),
                    )
                };
                *at += 1;
                let word = self.mk(
                    GType::U32,
                    span,
                    ExprKind::DataWord(Box::new(tex.clone()), Box::new(index)),
                );
                match ty {
                    GType::U32 => word,
                    GType::Bool => {
                        let zero = self.mk(GType::U32, span, ExprKind::U32(0));
                        self.mk(
                            GType::Bool,
                            span,
                            ExprKind::Binary(BinOp::Ne, Box::new(word), Box::new(zero)),
                        )
                    }
                    _ => self.mk(ty, span, ExprKind::Bits(Box::new(word))),
                }
            }
        }
    }

    /// The LIR expression `a.<field>`.
    fn field(&mut self, a: Expr, index: usize, span: SrcSpan) -> Option<Expr> {
        if let Some(tex) = self.data_marker(&a) {
            return self.data_field(tex, &a, index, span);
        }
        let ty = self.def(a.ty)?.fields.get(index)?.ty;
        Some(self.mk(ty, span, ExprKind::Field(Box::new(a), index as u32)))
    }

    fn zero(&self, ty: GType, span: SrcSpan) -> Expr {
        self.mk(ty, span, ExprKind::Zero)
    }

    fn lower_all(&mut self, items: &[ExprId]) -> Option<Vec<Expr>> {
        let lowered: Vec<Option<Expr>> = items.iter().map(|i| self.expr(*i)).collect();
        lowered.into_iter().collect()
    }

    /// A record or a tuple from its fields.
    pub(super) fn make_struct(&mut self, ty: TypeId, items: &[ExprId], span: SrcSpan) -> Option<Expr> {
        let g = self.gty(ty, span)?;
        let items = self.lower_all(items)?;
        Some(self.mk(g, span, ExprKind::MakeStruct(items)))
    }

    /// A field of a record, a tuple (or an optional or union through a path step): `a.<index>`.
    pub(super) fn field_of(&mut self, a: ExprId, index: u32, span: SrcSpan) -> Option<Expr> {
        let a = self.expr(a)?;
        self.field_or_refuse(a, index as usize, span)
    }

    fn field_or_refuse(&mut self, a: Expr, index: usize, span: SrcSpan) -> Option<Expr> {
        let shown = self.types.show(a.ty);
        match self.field(a, index, span) {
            Some(e) => Some(e),
            None => {
                self.no_form(span, &format!("a field of {shown}"));
                None
            }
        }
    }

    /// An optional holding `value`.
    pub(super) fn wrap(&mut self, ty: TypeId, a: ExprId, span: SrcSpan) -> Option<Expr> {
        let g = self.gty(ty, span)?;
        let value = self.expr(a)?;
        let some = self.mk(GType::Bool, span, ExprKind::Bool(true));
        Some(self.mk(g, span, ExprKind::MakeStruct(vec![some, value])))
    }

    /// The optional with nothing in it.
    pub(super) fn none(&mut self, ty: TypeId, span: SrcSpan) -> Option<Expr> {
        let g = self.gty(ty, span)?;
        let payload = self.def(g)?.fields.get(1)?.ty;
        let some = self.mk(GType::Bool, span, ExprKind::Bool(false));
        let zero = self.zero(payload, span);
        Some(self.mk(g, span, ExprKind::MakeStruct(vec![some, zero])))
    }

    /// `<opt> == none`.
    pub(super) fn is_none(&mut self, a: ExprId, span: SrcSpan) -> Option<Expr> {
        let a = self.expr(a)?;
        let some = self.field_or_refuse(a, 0, span)?;
        Some(self.mk(GType::Bool, span, ExprKind::Unary(UnOp::Not, Box::new(some))))
    }

    /// The payload of an optional that flow proved present.
    pub(super) fn unwrap(&mut self, a: ExprId, span: SrcSpan) -> Option<Expr> {
        let a = self.expr(a)?;
        self.field_or_refuse(a, 1, span)
    }

    /// A union (or closure union) of case `case`: the tag, this case's fields, and zeros for every other case's.
    pub(super) fn make_case(&mut self, ty: TypeId, case: u32, items: &[ExprId], span: SrcSpan) -> Option<Expr> {
        let g = self.gty(ty, span)?;
        let items = self.lower_all(items)?;
        self.case_of(g, case, items, span)
    }

    /// Whether `a` (a union value, or an enum's `i32`) is case or member `index`.
    pub(super) fn is_case(&mut self, a: ExprId, index: u32, span: SrcSpan) -> Option<Expr> {
        let a = self.expr(a)?;
        let tag = self.tag_of(a, span)?;
        let want = self.mk(GType::I32, span, ExprKind::I32(index as i32));
        Some(self.mk(
            GType::Bool,
            span,
            ExprKind::Binary(BinOp::Eq, Box::new(tag), Box::new(want)),
        ))
    }

    /// The `i32` that says which case a union is, or the enum itself.
    pub(super) fn tag_of(&mut self, a: Expr, span: SrcSpan) -> Option<Expr> {
        if a.ty == GType::I32 {
            return Some(a);
        }
        self.field_or_refuse(a, 0, span)
    }

    /// The item of a bounded list literal: its count and its items padded with zeros to the max.
    pub(super) fn make_list(&mut self, ty: TypeId, items: &[ExprId], span: SrcSpan) -> Option<Expr> {
        let g = self.gty(ty, span)?;
        let items = self.lower_all(items)?;
        self.list_of(g, items, span)
    }

    fn list_of(&mut self, g: GType, mut items: Vec<Expr>, span: SrcSpan) -> Option<Expr> {
        let def = self.def(g)?;
        let GType::Array(a) = def.fields.get(1)?.ty else {
            return None;
        };
        let (elem, len) = {
            let d = self.types.arrays.get(a.0 as usize)?;
            (d.elem, d.len as usize)
        };
        if items.len() > len {
            self.no_form(span, "a list literal with more items than its `max`");
            return None;
        }
        let count = self.mk(GType::I32, span, ExprKind::I32(items.len() as i32));
        while items.len() < len {
            items.push(self.zero(elem, span));
        }
        let array = self.mk(GType::Array(a), span, ExprKind::MakeArray(items));
        Some(self.mk(g, span, ExprKind::MakeStruct(vec![count, array])))
    }

    /// A list widened to a larger `max` (`[T max 4]` where `[T max 16]` is wanted): the same items, more zeros. The source
    /// is written once per item it holds, so it must be a variable or a uniform (or a field of one).
    pub(super) fn retype(&mut self, ty: TypeId, a: ExprId, span: SrcSpan) -> Option<Expr> {
        let g = self.gty(ty, span)?;
        let src = self.expr(a)?;
        if !is_simple(&src) {
            self.no_form(
                span,
                "a list computed here and widened to a larger `max`; bind it with `let` first",
            );
            return None;
        }
        let (src_len, elem) = match self.def(src.ty).and_then(|d| d.fields.get(1)) {
            Some(StructField {
                ty: GType::Array(a), ..
            }) => {
                let d = self.types.arrays.get(a.0 as usize)?;
                (d.len, d.elem)
            }
            _ => {
                self.no_form(span, "this conversion");
                return None;
            }
        };
        let count = self.field(src.clone(), 0, span)?;
        let items = self.field(src, 1, span)?;
        let want = match self.def(g).and_then(|d| d.fields.get(1)).map(|f| f.ty) {
            Some(GType::Array(a)) => self.types.arrays.get(a.0 as usize)?.len,
            _ => return None,
        };
        let mut out = Vec::new();
        for i in 0..want {
            out.push(if i < src_len {
                let at = self.mk(GType::I32, span, ExprKind::I32(i as i32));
                self.mk(elem, span, ExprKind::Index(Box::new(items.clone()), Box::new(at)))
            } else {
                self.zero(elem, span)
            });
        }
        let GType::Array(arr) = self.def(g)?.fields[1].ty else {
            return None;
        };
        let array = self.mk(GType::Array(arr), span, ExprKind::MakeArray(out));
        Some(self.mk(g, span, ExprKind::MakeStruct(vec![count, array])))
    }

    /// Whether the expression is a list (a struct that is a bounded list).
    pub(super) fn is_list_expr(&self, id: ExprId) -> bool {
        let Some(e) = self.cur.f.and_then(|f| f.expr(id)) else {
            return false;
        };
        matches!(self.prog.types.get(e.ty), Some(Ty::List { max: Some(_), .. }))
    }

    /// `<xs>.count`.
    pub(super) fn list_count(&mut self, list: Expr, span: SrcSpan) -> Option<Expr> {
        self.field_or_refuse(list, 0, span)
    }

    /// `<xs>[<i>]` for a list the proof pass shows in range (`<i>` counts from 0 or more below `<xs>.count`); else R007.
    pub(super) fn list_index(&mut self, list: ExprId, index: ExprId, proven: bool, span: SrcSpan) -> Option<Expr> {
        if !proven {
            self.refuse(
                Code::R007,
                span,
                "a list index can trap (out of range), and the GPU cannot trap: index a list inside `for <i> in 0 ..< <xs>.count` with `<xs>[<i>]`, or loop with `for <x> in <xs>`",
            );
            return None;
        }
        let l = self.expr(list)?;
        let i = self.expr(index)?;
        self.index_expr(l, i, span)
    }

    /// The element `<list>[<i>]` of a list value.
    fn index_expr(&mut self, list: Expr, i: Expr, span: SrcSpan) -> Option<Expr> {
        let items = self.field_or_refuse(list, 1, span)?;
        let GType::Array(a) = items.ty else {
            self.no_form(span, "this index");
            return None;
        };
        let elem = self.types.arrays.get(a.0 as usize)?.elem;
        Some(self.item_at(items, i, elem, span))
    }

    /// A read through a place: a field, a tuple item, a vector component, an optional's payload
    /// (proved in range).
    pub(super) fn read_path(&mut self, place: &Place, span: SrcSpan) -> Option<Expr> {
        let mut at = self.local(place.local, span)?;
        for step in &place.path {
            at = match step {
                Step::Field(i) | Step::Item(i) => self.field_or_refuse(at, *i as usize, span)?,
                Step::Comp(i) => self.mk(GType::F32, span, ExprKind::Swizzle(Box::new(at), *i as u8)),
                Step::Unwrap => self.field_or_refuse(at, 1, span)?,
                Step::Index(_) => {
                    self.refuse(
                        Code::R007,
                        span,
                        "a list index through a place can trap (out of range), and the GPU cannot trap: read `<xs>[<i>]` inside `for <i> in 0 ..< <xs>.count`, or loop with `for <x> in <xs>`",
                    );
                    return None;
                }
                Step::Entry(_) => {
                    self.no_form(span, "a read through a map");
                    return None;
                }
            };
        }
        Some(at)
    }

    /// A value the program holds (a constant's or a literal's) as an expression, of any type it can have on the GPU.
    pub(super) fn value_expr(&mut self, v: &Value, ty: TypeId, span: SrcSpan) -> Option<Expr> {
        let prog = self.prog;
        match (prog.types.get(ty), v) {
            (Some(Ty::Record { fields, .. }), Value::Record(vs)) if fields.len() == vs.len() => {
                let g = self.gty(ty, span)?;
                let items: Vec<Option<Expr>> = fields
                    .iter()
                    .zip(vs)
                    .map(|(f, v)| self.value_expr(v, f.ty, span))
                    .collect();
                let items = items.into_iter().collect::<Option<Vec<_>>>()?;
                Some(self.mk(g, span, ExprKind::MakeStruct(items)))
            }
            (Some(Ty::Tuple(ts)), Value::Tuple(vs)) if ts.len() == vs.len() => {
                let g = self.gty(ty, span)?;
                let items: Vec<Option<Expr>> = ts.iter().zip(vs).map(|(t, v)| self.value_expr(v, *t, span)).collect();
                let items = items.into_iter().collect::<Option<Vec<_>>>()?;
                Some(self.mk(g, span, ExprKind::MakeStruct(items)))
            }
            (Some(Ty::Enum { .. }), Value::Enum(i)) => {
                self.gty(ty, span)?;
                Some(self.mk(GType::I32, span, ExprKind::I32(*i as i32)))
            }
            (Some(Ty::Opt(_)), Value::None) => self.none(ty, span),
            (Some(Ty::Opt(inner)), Value::Some(x)) => {
                let g = self.gty(ty, span)?;
                let value = self.value_expr(x, *inner, span)?;
                let some = self.mk(GType::Bool, span, ExprKind::Bool(true));
                Some(self.mk(g, span, ExprKind::MakeStruct(vec![some, value])))
            }
            (Some(Ty::Union { cases, .. } | Ty::Closures { cases, .. }), Value::Case(k, vs)) => {
                let g = self.gty(ty, span)?;
                let case = cases.get(*k as usize)?;
                if case.fields.len() != vs.len() {
                    return None;
                }
                let items: Vec<Option<Expr>> = case
                    .fields
                    .iter()
                    .zip(vs)
                    .map(|(f, v)| self.value_expr(v, f.ty, span))
                    .collect();
                let items = items.into_iter().collect::<Option<Vec<_>>>()?;
                self.case_of(g, *k, items, span)
            }
            (Some(Ty::List { elem, max: Some(_) }), Value::List(vs)) => {
                let g = self.gty(ty, span)?;
                let items: Vec<Option<Expr>> = vs.iter().map(|v| self.value_expr(v, *elem, span)).collect();
                let items = items.into_iter().collect::<Option<Vec<_>>>()?;
                self.list_of(g, items, span)
            }
            _ => {
                let g = self.gty(ty, span)?;
                self.literal(v, g, span)
            }
        }
    }

    fn case_of(&mut self, g: GType, case: u32, items: Vec<Expr>, span: SrcSpan) -> Option<Expr> {
        let def = self.def(g)?;
        let StructKind::Union { cases } = &def.kind else {
            return None;
        };
        let slots = cases.get(case as usize)?.clone();
        let types: Vec<GType> = def.fields.iter().map(|f| f.ty).collect();
        let mut out: Vec<Expr> = types.iter().map(|t| self.zero(*t, span)).collect();
        out[0] = self.mk(GType::I32, span, ExprKind::I32(case as i32));
        for (slot, value) in slots.into_iter().zip(items) {
            out[slot] = value;
        }
        Some(self.mk(g, span, ExprKind::MakeStruct(out)))
    }

    /// The field of a union value that a `match` arm's binder reads: case `case`'s field `j`.
    pub(super) fn case_field(&mut self, subject: &Expr, case: u32, j: usize, span: SrcSpan) -> Option<Expr> {
        let def = self.def(subject.ty)?;
        let StructKind::Union { cases } = &def.kind else {
            return None;
        };
        let at = *cases.get(case as usize)?.get(j)?;
        self.field(subject.clone(), at, span)
    }
}

/// A variable, a uniform or a field of one: cheap, and with no effect, so a lowering may write it twice.
pub(super) fn is_simple(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Var(_) | ExprKind::Uniform(_) => true,
        ExprKind::Field(a, _) => is_simple(a),
        _ => false,
    }
}
