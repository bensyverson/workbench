//! Constants: each source constant becomes one IR const holding the value bench-eval computed
//! when it built the program (a constant runs once, before anything else, and may call
//! functions or build collections). A use is then a `Const` read, free of steps, depth and
//! cells, as in bench-eval. A constant that traps stops bench-eval's program: its IR const has
//! no value, and the initializers trap at run.

use super::fx::Fx;
use super::shape::{FnSig, Shape, Target};
use super::{LowerError, Lowerer, R, Src, Subst, src_span};
use crate::ir::*;
use crate::span::SrcSpan;
use crate::types::{FloatTy, Ty, TypeId};
use bench_check::{DeclRef, Res, TyKind};
use bench_eval::{Key, Val};
use bench_rt::value::FuncVal;

/// The parts bench-eval's builder value holds after the builder's declared fields: the Program's
/// name, the site of the chain and the field sites (`bench-eval/src/chain.rs`).
const BUILDER_HIDDEN: usize = 3;

impl<'a> Lowerer<'a> {
    /// The IR const for the source constant `d` of IR type `ty`, made the first time it is asked
    /// for.
    pub fn const_id(&mut self, d: DeclRef, ty: TypeId, at: SrcSpan) -> R<ConstId> {
        if let Some(id) = self.const_ids.get(&d) {
            return Ok(*id);
        }
        self.eval_program(at)?;
        let value = match self.given.or(self.eval.as_ref().and_then(|p| p.as_ref())) {
            None => None,
            Some(p) => {
                let Some(val) = p.constant_value(d) else {
                    return Err(LowerError {
                        internal: true,
                        message: "bench-eval holds no value for a constant".into(),
                        span: at,
                    });
                };
                let val = val.clone();
                Some(self.value_of(&val, ty, at)?)
            }
        };
        let name = self.decl_name(d).to_string();
        let id = ConstId(self.prog.consts.len() as u32);
        self.prog.consts.push(Constant { name, ty, value });
        self.const_ids.insert(d, id);
        Ok(id)
    }

    /// bench-eval's program, built the first time it is asked for: `None` when building it
    /// trapped (a constant that traps).
    pub(super) fn eval_program(&mut self, at: SrcSpan) -> R<Option<&bench_eval::Program<'a>>> {
        if let Some(p) = self.given {
            return Ok(Some(p));
        }
        if self.eval.is_none() {
            let built = bench_eval::Program::new(self.c, bench_eval::Budget::default());
            self.eval = Some(match built {
                Ok(p) => Some(p),
                // A constant that traps stops the program at run: the initializers say so.
                Err(bench_eval::RunError::Trap(_)) => None,
                Err(e) => {
                    return Err(LowerError {
                        internal: matches!(e, bench_eval::RunError::NotChecked | bench_eval::RunError::Internal(_)),
                        message: format!("a constant cannot be computed: {}", run_error_text(&e)),
                        span: at,
                    });
                }
            });
        }
        Ok(self.eval.as_ref().and_then(|p| p.as_ref()))
    }

    /// The names of a data name kind (`name Lang from catalog.languages[].id`) as one constant
    /// list of strings, which `<Name>(<text>)` looks its text up in. `None` for a kind a Program
    /// declares: its names belong to each Program, not to data.
    pub fn data_names_const(&mut self, kind: DeclRef) -> Option<(ConstId, TypeId)> {
        let c = self.c;
        let names = c.data_names.get(&kind)?;
        let str_ = self.prog.types.str_();
        let ty = self.prog.types.list(str_, None);
        if let Some(id) = self.name_consts.get(&kind) {
            return Some((*id, ty));
        }
        let value = Value::List(names.iter().map(|n| Value::Str(n.clone())).collect());
        let id = ConstId(self.prog.consts.len() as u32);
        let name = format!("names of {}", self.decl_name(kind));
        self.prog.consts.push(Constant {
            name,
            ty,
            value: Some(value),
        });
        self.name_consts.insert(kind, id);
        Some((id, ty))
    }

    /// The types each name of the typed kind `kind` carries for the lowered Program, as a constant
    /// map from the name to the forms (bench-rt's form byte) a value written under it may have:
    /// what the `nameType` primitive checks a `<Name>.Value` write against. A name of an enum
    /// type has no form here (`<Name>.Value` has no case for one), so a kind that has any is refused.
    pub fn name_type_table(&mut self, kind: DeclRef, at: SrcSpan) -> R<(ConstId, TypeId)> {
        let i32_ = self.prog.types.int(crate::types::IntTy::I32);
        let forms = self.prog.types.list(i32_, None);
        let str_ = self.prog.types.str_();
        let ty = self.prog.types.map(str_, forms);
        if let Some(id) = self.name_type_tables.get(&kind) {
            return Ok((*id, ty));
        }
        let program = self.program.map(|d| self.decl_name(d).to_string());
        let Some(p) = self.eval_program(at)? else {
            return Err(LowerError {
                internal: false,
                message: "a write of a typed name's value where building the program traps".into(),
                span: at,
            });
        };
        let rows = p.name_value_types(kind, program.as_deref());
        let c = self.c;
        let mut entries = Vec::new();
        for (name, wants) in rows {
            let mut fs = Vec::new();
            for w in wants {
                fs.push(Value::Int(match c.types.kind(w) {
                    TyKind::Int(_) => 0,
                    TyKind::Float(_) => 1,
                    TyKind::String => 2,
                    TyKind::Bool => 3,
                    TyKind::Char => 4,
                    _ => {
                        return Err(LowerError {
                            internal: false,
                            message: "a typed name of a type that has no form in `<Name>.Value`".into(),
                            span: at,
                        });
                    }
                }));
            }
            entries.push((Value::Str(name), Value::List(fs)));
        }
        let id = self.anon_const("name types", ty, Value::Map(entries));
        self.name_type_tables.insert(kind, id);
        Ok((id, ty))
    }

    /// `<n>.entry` of the data kind `kind`: a constant map from each name to the entry bench-eval
    /// reads for it (`[dataname.entry]`), of the entry's IR type `entry_ty`. `Ok(None)` for a kind
    /// that is not data.
    pub fn name_entries_const(&mut self, kind: DeclRef, entry_ty: TypeId, at: SrcSpan) -> R<Option<(ConstId, TypeId)>> {
        let c = self.c;
        let Some(names) = c.data_names.get(&kind) else {
            return Ok(None);
        };
        let str_ = self.prog.types.str_();
        let ty = self.prog.types.map(str_, entry_ty);
        if let Some(id) = self.entry_consts.get(&kind) {
            return Ok(Some((*id, ty)));
        }
        let Some(p) = self.eval_program(at)? else {
            return Err(LowerError {
                internal: false,
                message: "`.entry` where building the program traps".into(),
                span: at,
            });
        };
        let mut found = Vec::new();
        for n in names {
            let Some(v) = p.name_entry_value(kind, n) else {
                return Err(LowerError {
                    internal: true,
                    message: format!("name `{n}` has no entry"),
                    span: at,
                });
            };
            found.push((n.clone(), v));
        }
        let mut pairs = Vec::new();
        for (n, v) in &found {
            pairs.push((Value::Str(n.clone()), self.value_of(v, entry_ty, at)?));
        }
        let id = ConstId(self.prog.consts.len() as u32);
        let name = format!("entries of {}", self.decl_name(kind));
        self.prog.consts.push(Constant {
            name,
            ty,
            value: Some(Value::Map(pairs)),
        });
        self.entry_consts.insert(kind, id);
        Ok(Some((id, ty)))
    }

    /// A constant of no source declaration: a value lowering holds for a use (a name-type table).
    pub(super) fn anon_const(&mut self, name: &str, ty: TypeId, value: Value) -> ConstId {
        let id = ConstId(self.prog.consts.len() as u32);
        self.prog.consts.push(Constant {
            name: name.to_string(),
            ty,
            value: Some(value),
        });
        id
    }

    /// bench-eval's value as the IR's, by the type it has: an optional is `Some` or `None` here,
    /// an `f32` is rounded, and a function is a case of its closure union.
    pub(super) fn value_of(&mut self, v: &Val, ty: TypeId, at: SrcSpan) -> R<Value> {
        self.check_stack(at)?;
        let bad = |this: &Self, what: &str| LowerError {
            internal: true,
            message: format!(
                "a constant's value ({what}) does not fit its type {}",
                this.prog.types.show(ty)
            ),
            span: at,
        };
        let Some(t) = self.prog.types.get(ty).cloned() else {
            return Err(bad(self, "a type outside the table"));
        };
        Ok(match (&t, v) {
            (Ty::Opt(_), Val::None) => Value::None,
            (Ty::Opt(inner), _) => Value::Some(Box::new(self.value_of(v, *inner, at)?)),
            (Ty::Bool, Val::Bool(b)) => Value::Bool(*b),
            (Ty::Int(_), Val::Int(n)) => Value::Int(*n),
            (Ty::Float(FloatTy::F64), Val::F64(x)) => Value::F64(*x),
            (Ty::Float(FloatTy::F32), Val::F64(x)) => Value::F32(*x as f32),
            (Ty::Char, Val::Char(c)) => Value::Char(*c),
            (Ty::Str, Val::Str(s)) => Value::Str(s.to_string()),
            (Ty::Bytes, Val::Bytes(b)) => Value::Bytes(b.to_vec()),
            (Ty::Vec(vt), Val::Vec(n, a) | Val::VecF(n, a)) if *n == vt.n => Value::Vec(a[..*n as usize].to_vec()),
            (Ty::List { elem, .. }, Val::List(xs)) => {
                let mut out = Vec::with_capacity(xs.len());
                for x in xs.iter() {
                    out.push(self.value_of(x, *elem, at)?);
                }
                Value::List(out)
            }
            (Ty::Set { elem }, Val::Set(m)) => {
                let mut out = Vec::with_capacity(m.len());
                for Key(k) in m.keys() {
                    out.push(self.value_of(k, *elem, at)?);
                }
                Value::Set(out)
            }
            (Ty::Map { key, val, .. }, Val::Map(m)) => {
                let mut out = Vec::with_capacity(m.len());
                for (Key(k), x) in m.iter() {
                    out.push((self.value_of(k, *key, at)?, self.value_of(x, *val, at)?));
                }
                Value::Map(out)
            }
            (Ty::Tuple(tys), Val::Tuple(xs)) if tys.len() == xs.len() => self.items(xs, tys, at).map(Value::Tuple)?,
            // A builder value (`pub let p = B().t(1)`) holds three parts after its declared fields:
            // the Program's name, the chain's site and the field sites. The record keeps the name
            // as its last field and drops the other two (`site` is build-time only).
            (Ty::Record { fields, .. }, Val::Record(r))
                if self.c.builders.contains_key(&r.decl) && self.slots.contains_key(&ty) =>
            {
                let slots = self.slots[&ty].clone();
                if slots.len() + BUILDER_HIDDEN != r.fields.len() {
                    return Err(bad(self, "a builder value with another number of parts"));
                }
                let mut out: Vec<Value> = Vec::with_capacity(fields.len());
                for (j, f) in fields.iter().enumerate() {
                    let from = if j + 1 == fields.len() {
                        slots.len()
                    } else {
                        match slots.iter().position(|s| *s == Some(j as u32)) {
                            Some(i) => i,
                            None => return Err(bad(self, "a builder field with no slot")),
                        }
                    };
                    out.push(self.value_of(&r.fields[from], f.ty, at)?);
                }
                Value::Record(out)
            }
            // A reference to a top-level param stays one: its value is read from the live param.
            (
                Ty::Record {
                    kind: crate::types::RecordKind::Param,
                    ..
                },
                Val::Param(id, r),
            ) => {
                let copy = self.value_of(&Val::Record(r.clone()), ty, at)?;
                Value::Param(*id, Box::new(copy))
            }
            (Ty::Record { fields, .. }, Val::Record(r)) if fields.len() == r.fields.len() => {
                let tys: Vec<TypeId> = fields.iter().map(|f| f.ty).collect();
                Value::Record(self.items(&r.fields, &tys, at)?)
            }
            (Ty::Enum { members, .. }, Val::Enum(_, i)) if (*i as usize) < members.len() => Value::Enum(*i),
            (Ty::Union { cases, .. }, Val::Case(r)) => {
                let Some(case) = cases.get(r.index as usize) else {
                    return Err(bad(self, "a case out of range"));
                };
                let tys: Vec<TypeId> = case.fields.iter().map(|f| f.ty).collect();
                if tys.len() != r.fields.len() {
                    return Err(bad(self, "a case with the wrong number of fields"));
                }
                Value::Case(r.index, self.items(&r.fields, &tys, at)?)
            }
            (Ty::Closures { .. }, Val::Func(f)) => self.closure_value(f, ty, at)?,
            _ => return Err(bad(self, "another kind of value")),
        })
    }

    fn items(&mut self, xs: &[Val], tys: &[TypeId], at: SrcSpan) -> R<Vec<Value>> {
        let mut out = Vec::with_capacity(xs.len());
        for (x, t) in xs.iter().zip(tys) {
            out.push(self.value_of(x, *t, at)?);
        }
        Ok(out)
    }

    /// A function value a constant holds, as a case of the closure union `ty` (the case for its
    /// lambda is added the first time): its captured values are the case's fields.
    fn closure_value(&mut self, f: &FuncVal, ty: TypeId, at: SrcSpan) -> R<Value> {
        let Some(u) = self.union_of_ty(ty) else {
            return Err(LowerError {
                internal: true,
                message: "a function value in a type that is no closure union".into(),
                span: at,
            });
        };
        let sig = self.unions[u].sig.clone();
        let (shape, fields) = self.shape_of_value(f, &sig, at)?;
        let case = self.union_case(u, &shape);
        Ok(Value::Case(case, fields))
    }

    /// A function value bench-eval holds, of signature `sig`, as its shape and the values the
    /// shape needs in the order of `flat_types`: the captures that are not functions, then what
    /// each captured function value needs.
    fn shape_of_value(&mut self, f: &FuncVal, sig: &FnSig, at: SrcSpan) -> R<(Shape, Vec<Value>)> {
        let c = self.c;
        match f {
            FuncVal::Fn(d) => Ok((Shape::leaf(Target::Named { decl: *d }), Vec::new())),
            FuncVal::Core(d) => {
                let name = self.decl_name(*d).to_string();
                let (params, ret) = (sig.params.clone(), sig.ret);
                Ok((Shape::leaf(Target::Core { name, params, ret }), Vec::new()))
            }
            FuncVal::Lambda {
                file, expr, captures, ..
            } => {
                let Some(decl) = self.decl_holding(*file, *expr) else {
                    return Err(LowerError {
                        internal: true,
                        message: "a lambda that no declaration holds".into(),
                        span: at,
                    });
                };
                let Some(Res::Lambda(li)) = c.file(*file).expr(*expr).map(|i| &i.res) else {
                    return Err(LowerError {
                        internal: true,
                        message: "a lambda value for an expression that is no lambda".into(),
                        span: at,
                    });
                };
                let body = &c.file(decl.file).bodies[decl.index as usize];
                let (mut fields, mut fcaps, mut fvals) = (Vec::new(), Vec::new(), Vec::new());
                for l in &li.captures {
                    let info = &body.locals[l.0 as usize];
                    let Some((_, v)) = captures.iter().find(|(cl, _)| cl == l) else {
                        return Err(LowerError {
                            internal: true,
                            message: "a lambda value without one of its captures".into(),
                            span: at,
                        });
                    };
                    if matches!(c.types.kind(info.ty), TyKind::Func { .. }) {
                        let Val::Func(inner) = v else {
                            return Err(LowerError {
                                internal: true,
                                message: "a captured function that is no function value".into(),
                                span: at,
                            });
                        };
                        let inner_sig = self.fn_sig(Src::User, info.ty, &Default::default(), at)?;
                        let (shape, held) = self.shape_of_value(inner, &inner_sig, at)?;
                        fcaps.push(shape);
                        fvals.extend(held);
                    } else {
                        let cty = self.ir_ty_in(c, info.ty, &Default::default(), at)?;
                        fields.push(self.value_of(v, cty, at)?);
                    }
                }
                fields.extend(fvals);
                let target = Target::Lambda {
                    src: Src::User,
                    file: *file,
                    expr: *expr,
                    decl,
                    targs: Vec::new(),
                };
                Ok((Shape { target, fcaps }, fields))
            }
        }
    }

    /// The top-level declaration whose initializer (or, for a builder, whose field default) holds
    /// the lambda `expr` of `file`.
    pub(super) fn decl_holding(&self, file: bench_check::FileId, expr: bench_syntax::ast::ExprId) -> Option<DeclRef> {
        use bench_syntax::ast::Decl;
        let cf = self.c.file(file);
        let at = cf.parsed.ast[expr].span;
        let holds = |e: bench_syntax::ast::ExprId| {
            let s = cf.parsed.ast[e].span;
            s.start <= at.start && at.end <= s.end
        };
        cf.parsed.file.decls.iter().enumerate().find_map(|(i, d)| {
            let found = match d {
                Decl::Const { value, .. } => holds(*value),
                Decl::Builder { fields, .. } => fields.iter().any(|f| f.default.is_some_and(holds)),
                // A function that builds the builder value (`fn mk(k: f64) -> B { return B().f((x) => x * k) }`):
                // its lambda captures the function's own locals. A generic function has no one
                // instance to lift the lambda from.
                Decl::Fn(f) if f.type_params.is_empty() => {
                    let s = cf.parsed.ast[f.body].span;
                    s.start <= at.start && at.end <= s.end
                }
                _ => false,
            };
            found.then_some(DeclRef { file, index: i as u32 })
        })
    }
}

fn run_error_text(e: &bench_eval::RunError) -> String {
    match e {
        bench_eval::RunError::Trap(t) => format!("it traps `{}` in {}", t.kind.code(), t.function),
        other => format!("{other:?}"),
    }
}

impl<'a> Lowerer<'a> {
    /// One uncounted function per defaulted parameter of the entry `decl`, in its place among the
    /// parameters (`None` for a parameter with no default): an engine runs those for the
    /// arguments a host left off, before the entry call is charged, as bench-eval's `call_fn`
    /// does. Each is lowered in the declaring body, as a default at a call site is.
    pub fn lower_entry_defaults(&mut self, decl: DeclRef, name: &str) -> R<Vec<Option<FuncId>>> {
        let c = self.c;
        let Some(bench_check::DeclInfo::Fn(sig)) = c.decl(decl) else {
            return Ok(Vec::new());
        };
        let mut out = Vec::new();
        for (i, p) in sig.params.iter().enumerate() {
            let Some(dflt) = p.default else {
                out.push(None);
                continue;
            };
            let span = src_span(decl.file, c.file(decl.file).parsed.ast[dflt].span);
            let want = self.ir_ty(p.ty, &Subst::new(), span)?;
            let fname = format!("default {name}#{i}");
            let mut fx = Fx::new(
                self,
                Src::User,
                decl,
                Vec::new(),
                Subst::new(),
                &fname,
                want,
                None,
                span,
            );
            fx.fb.counted(false);
            let v = fx.expr_as(dflt, want)?;
            fx.at(fx.espan(dflt));
            fx.emit(StmtKind::Return(Some(v)));
            let stmts = fx.cur.pop().unwrap_or_default();
            fx.fb.body(stmts);
            let f = fx.fb.finish();
            let id = FuncId(self.prog.funcs.len() as u32);
            self.prog.funcs.push(f);
            out.push(Some(id));
        }
        Ok(out)
    }

    /// Every constant of the program as an initializer function, in the order bench-eval
    /// computes them (`Checked::const_order`): an engine runs these first under the run's
    /// budget, so a constant that traps stops the program as it does in bench-eval. The values
    /// lowering computed stay in `consts` for a backend that does not run them.
    pub fn lower_const_inits(&mut self) -> R<()> {
        let c = self.c;
        for (pos, d) in c.const_order.clone().into_iter().enumerate() {
            if d.file == c.core_file {
                continue;
            }
            let Some(bench_check::DeclInfo::Const { ty }) = c.decl(d) else {
                continue;
            };
            let Some(bench_syntax::ast::Decl::Const { head, value, .. }) =
                c.file(d.file).parsed.file.decls.get(d.index as usize)
            else {
                continue;
            };
            let span = src_span(d.file, head.span);
            // A builder value is a chain written for build time (`B().t(1)`): bench-eval froze it
            // then, so it stays a constant with its value and has no initializer to run. It is
            // made where a hook reads it (`const_id`), not here: another Program of the file may
            // hold a lambda this lowering does not take (a core function), and no hook reads it. Its type
            // is not lowered either: a workbench's `Workbench()` holds handles, which no backend runs.
            if matches!(c.types.kind(*ty), bench_check::TyKind::Record(b) if c.builders.contains_key(b)) {
                continue;
            }
            let want = self.ir_ty(*ty, &Subst::new(), span)?;
            let cid = self.const_id(d, want, span)?;
            // A top-level param (`let <n> = param(..)`, `[param.make]`): the engines keep its live
            // value. A `let` that reads another param holds a reference to that one instead.
            let plain = matches!(self.prog.consts[cid.index()].value, Some(Value::Record(_)));
            if self.prog.types.is_param_record(want) && plain {
                self.prog.params.push(ParamDecl {
                    id: bench_rt::ParamId(pos as u32),
                    konst: cid,
                });
            }
            let name = format!("init {}", head.name);
            let mut fx = Fx::new(self, Src::User, d, Vec::new(), Subst::new(), &name, want, None, span);
            fx.fb.counted(false);
            let v = fx.expr_as(*value, want)?;
            fx.at(fx.espan(*value));
            fx.emit(StmtKind::Return(Some(v)));
            let stmts = fx.cur.pop().unwrap_or_default();
            fx.fb.body(stmts);
            let f = fx.fb.finish();
            let id = FuncId(self.prog.funcs.len() as u32);
            self.prog.funcs.push(f);
            self.prog.inits.push((cid, id));
        }
        Ok(())
    }
}
