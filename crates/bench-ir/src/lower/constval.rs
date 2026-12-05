//! Constants: each source constant becomes one IR const holding the value bench-eval computed
//! when it built the program (a constant runs once, before anything else, and may call
//! functions or build collections). A use is then a `Const` read, free of steps, depth and
//! cells, as in bench-eval. A constant that traps stops bench-eval's program: its IR const has
//! no value, and the initializers trap at run.

use super::fx::Fx;
use super::{LowerError, Lowerer, R, Src, Subst, src_span};
use crate::ir::*;
use crate::span::SrcSpan;
use crate::types::{FloatTy, Ty, TypeId};
use bench_check::DeclRef;
use bench_eval::{Key, Val};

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
        let value = match self.eval.as_ref().and_then(|p| p.as_ref()) {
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
                Some(self.to_value(&val, ty, at)?)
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
            pairs.push((Value::Str(n.clone()), self.to_value(v, entry_ty, at)?));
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

    /// bench-eval's value as the IR's, by the type it has: an optional is `Some` or `None` here,
    /// and an `f32` is rounded.
    /// A constant of no source declaration: a value lowering holds for a use (a lambda's capture).
    pub(super) fn anon_const(&mut self, name: &str, ty: TypeId, value: Value) -> ConstId {
        let id = ConstId(self.prog.consts.len() as u32);
        self.prog.consts.push(Constant {
            name: name.to_string(),
            ty,
            value: Some(value),
        });
        id
    }

    pub(super) fn to_value(&self, v: &Val, ty: TypeId, at: SrcSpan) -> R<Value> {
        self.check_stack(at)?;
        let bad = |what: &str| LowerError {
            internal: true,
            message: format!(
                "a constant's value ({what}) does not fit its type {}",
                self.prog.types.show(ty)
            ),
            span: at,
        };
        let Some(t) = self.prog.types.get(ty) else {
            return Err(bad("a type outside the table"));
        };
        let items = |xs: &[Val], tys: &[TypeId]| -> R<Vec<Value>> {
            xs.iter().zip(tys).map(|(x, t)| self.to_value(x, *t, at)).collect()
        };
        Ok(match (t, v) {
            (Ty::Opt(_), Val::None) => Value::None,
            (Ty::Opt(inner), _) => Value::Some(Box::new(self.to_value(v, *inner, at)?)),
            (Ty::Bool, Val::Bool(b)) => Value::Bool(*b),
            (Ty::Int(_), Val::Int(n)) => Value::Int(*n),
            (Ty::Float(FloatTy::F64), Val::F64(x)) => Value::F64(*x),
            (Ty::Float(FloatTy::F32), Val::F64(x)) => Value::F32(*x as f32),
            (Ty::Char, Val::Char(c)) => Value::Char(*c),
            (Ty::Str, Val::Str(s)) => Value::Str(s.to_string()),
            (Ty::Bytes, Val::List(xs)) => Value::Bytes(
                xs.iter()
                    .map(|x| match x {
                        Val::Int(n) => u8::try_from(*n).map_err(|_| bad("a byte out of range")),
                        _ => Err(bad("a byte that is not an integer")),
                    })
                    .collect::<R<Vec<u8>>>()?,
            ),
            (Ty::Vec(vt), Val::Vec(n, a) | Val::VecF(n, a)) if *n == vt.n => Value::Vec(a[..*n as usize].to_vec()),
            (Ty::List { elem, .. }, Val::List(xs)) => {
                Value::List(xs.iter().map(|x| self.to_value(x, *elem, at)).collect::<R<_>>()?)
            }
            (Ty::Set { elem }, Val::Set(m)) => {
                Value::Set(m.keys().map(|Key(k)| self.to_value(k, *elem, at)).collect::<R<_>>()?)
            }
            (Ty::Map { key, val }, Val::Map(m)) => Value::Map(
                m.iter()
                    .map(|(Key(k), x)| Ok((self.to_value(k, *key, at)?, self.to_value(x, *val, at)?)))
                    .collect::<R<_>>()?,
            ),
            (Ty::Tuple(tys), Val::Tuple(xs)) if tys.len() == xs.len() => Value::Tuple(items(xs, tys)?),
            // A builder value (`pub let p = B().t(1)`) holds three parts after its declared fields:
            // the Program's name, the chain's site and the field sites. The record keeps the name
            // as its last field and drops the other two (`site` is build-time only), and omits
            // the function-valued fields (`mod.rs`, `slots`).
            (Ty::Record { fields, .. }, Val::Record(r))
                if self.c.builders.contains_key(&r.decl) && self.slots.contains_key(&ty) =>
            {
                let slots = &self.slots[&ty];
                if slots.len() + BUILDER_HIDDEN != r.fields.len() {
                    return Err(bad("a builder value with another number of parts"));
                }
                let mut out: Vec<Value> = Vec::with_capacity(fields.len());
                for (j, f) in fields.iter().enumerate() {
                    let from = if j + 1 == fields.len() {
                        slots.len()
                    } else {
                        match slots.iter().position(|s| *s == Some(j as u32)) {
                            Some(i) => i,
                            None => return Err(bad("a builder field with no slot")),
                        }
                    };
                    out.push(self.to_value(&r.fields[from], f.ty, at)?);
                }
                Value::Record(out)
            }
            (Ty::Record { fields, .. }, Val::Record(r)) if fields.len() == r.fields.len() => {
                let tys: Vec<TypeId> = fields.iter().map(|f| f.ty).collect();
                Value::Record(items(&r.fields, &tys)?)
            }
            (Ty::Enum { members, .. }, Val::Enum(_, i)) if (*i as usize) < members.len() => Value::Enum(*i),
            (Ty::Union { cases, .. }, Val::Case(r)) => {
                let Some(case) = cases.get(r.index as usize) else {
                    return Err(bad("a case out of range"));
                };
                let tys: Vec<TypeId> = case.fields.iter().map(|f| f.ty).collect();
                if tys.len() != r.fields.len() {
                    return Err(bad("a case with the wrong number of fields"));
                }
                Value::Case(r.index, items(&r.fields, &tys)?)
            }
            (Ty::Closures { .. }, _) | (_, Val::Func(_)) => {
                return Err(LowerError {
                    internal: false,
                    message: "a constant that holds a function (leaf Z2u2WW)".into(),
                    span: at,
                });
            }
            _ => return Err(bad("another kind of value")),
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
        for d in c.const_order.clone() {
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
            let want = self.ir_ty(*ty, &Subst::new(), span)?;
            let cid = self.const_id(d, want, span)?;
            // A builder value is a chain written for build time (`B().t(1)`): bench-eval froze it
            // then, so it stays a constant with its value and has no initializer to run.
            if matches!(c.types.kind(*ty), bench_check::TyKind::Record(b) if c.builders.contains_key(b)) {
                continue;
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
