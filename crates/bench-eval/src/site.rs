//! `site` and `reads`, the build-time helpers of `check` (MODULES.md "Checks and problems").

use crate::interp::{Frame, Machine};
use bench_check::visit::{Visitor, walk_block, walk_expr};
use bench_check::{DeclRef, Res, TyKind};
use bench_rt::R;
use bench_rt::value::{FuncVal, Key, Val};
use bench_syntax::ast::{Decl, ExprId, ExprKind};
use std::rc::Rc;

/// One part of a `site` path.
pub(crate) enum Proj {
    Field(usize),
    Index(ExprId),
    /// An index already evaluated: a list position or a map's key.
    Key(Val),
    Other,
}

struct Collect(Vec<ExprId>);

impl Visitor for Collect {
    fn expr(&mut self, id: ExprId) {
        self.0.push(id);
    }
}

impl<'a> Machine<'a> {
    /// `site(<path>)` (`[check.site]`, `[settle.site-paths]`): the site of the deepest builder
    /// field or item the path reaches. It stops at what is no builder value: a record item's
    /// field is its own argument's, or the item's call when defaulted. An index the Program does not have gives the field's site.
    pub(crate) fn eval_site(&mut self, fr: &mut Frame<'a>, path: ExprId) -> R {
        let ast = &fr.file.parsed.ast;
        let mut projs: Vec<Proj> = Vec::new();
        let mut cur = path;
        loop {
            match &ast[cur].kind {
                ExprKind::Member { object, .. } => {
                    projs.push(match fr.info(cur).map(|i| &i.res) {
                        Some(Res::Field(i)) => Proj::Field(*i as usize),
                        _ => Proj::Other,
                    });
                    cur = *object;
                }
                ExprKind::Index { object, index, .. } => {
                    projs.push(Proj::Index(*index));
                    cur = *object;
                }
                ExprKind::Paren(inner) => cur = *inner,
                _ => break,
            }
        }
        projs.reverse();
        let v = self.eval(fr, cur)?;
        let Some((site, _, _)) = self.site_walk(Some(fr), v, &projs)? else {
            return Err(self.internal(fr.fid, fr.span(path)));
        };
        Ok(self.site_value(&site))
    }

    /// The walk of a site path down a builder value (`[settle.site-paths]`): the site reached, how
    /// many projections it took and the value there. `None` when `v` is no builder value. An index
    /// the Program does not have stops the walk at the field's site, short of the end. `fr` is
    /// needed only for an index written as an expression; a `Proj::Key` is already a value.
    pub(crate) fn site_walk(
        &mut self,
        mut fr: Option<&mut Frame<'a>>,
        mut v: Val,
        projs: &[Proj],
    ) -> R<Option<(Val, usize, Val)>> {
        let Some(n) = self.builder_fields(&v) else {
            return Ok(None);
        };
        let Val::Record(r) = &v else {
            return Ok(None);
        };
        let mut site = r.fields[n + 1].clone();
        let mut i = 0;
        while i < projs.len() {
            if let (Val::Record(r), Proj::Field(f), Val::Int(id)) = (&v, &projs[i], &site)
                && self.builder_fields(&v).is_none()
                && let Some(own) = self.item_sites.get(id)
                && let (Some(s), Some(x)) = (own.get(*f), r.fields.get(*f))
            {
                site = s.clone();
                v = x.clone();
                i += 1;
                continue;
            }
            let (Some(n), Val::Record(r), Proj::Field(f)) = (self.builder_fields(&v), &v, &projs[i]) else {
                break;
            };
            let Val::Tuple(sites) = &r.fields[n + 2] else { break };
            let (field_sites, item) = (sites[*f].clone(), r.fields[*f].clone());
            let owner = site.clone();
            site = match &field_sites {
                Val::Int(_) => field_sites.clone(),
                Val::List(ss) => ss.first().cloned().unwrap_or(site),
                Val::Map(ss) => ss.values().next().cloned().unwrap_or(site),
                _ => site,
            };
            let k = match projs.get(i + 1) {
                Some(Proj::Index(e)) => match fr.as_deref_mut() {
                    Some(f) => self.eval(f, *e)?,
                    None => return Ok(None),
                },
                Some(Proj::Key(k)) => k.clone(),
                _ => {
                    v = item;
                    i += 1;
                    continue;
                }
            };
            let found = match (&field_sites, &item) {
                (Val::List(ss), Val::List(xs)) => usize::try_from(k.as_int())
                    .ok()
                    .and_then(|j| Some((ss.get(j)?.clone(), xs.get(j)?.clone()))),
                (Val::Map(ss), Val::Map(m)) => {
                    let key = Key(k);
                    ss.get(&key).cloned().zip(m.get(&key).cloned())
                }
                _ => None,
            };
            let Some((s, x)) = found else {
                site = owner;
                break;
            };
            site = s;
            v = x;
            i += 2;
        }
        Ok(Some((site, i, v)))
    }

    /// `reads(<f>, <Name>)` (`[check.reads]`, `[settle.reads-results]`): the names of the kind the
    /// function's body writes, each once, in the order written, nested lambdas included.
    pub(crate) fn eval_reads(&mut self, fr: &mut Frame<'a>, f: ExprId, kind: DeclRef) -> R {
        let ck = self.ck;
        let fv = self.eval(fr, f)?;
        let Val::Func(func) = &fv else {
            return Err(self.internal(fr.fid, fr.span(f)));
        };
        let func = func.clone();
        let (file, mut seen) = (
            match &*func {
                FuncVal::Lambda { file, .. } => *file,
                FuncVal::Fn(d) => d.file,
                FuncVal::Core(_) => return Ok(Val::List(Rc::new(Vec::new()))),
            },
            Collect(Vec::new()),
        );
        let cf = ck.file(file);
        match &*func {
            FuncVal::Lambda { expr, .. } => walk_expr(&cf.parsed, *expr, &mut seen),
            FuncVal::Fn(d) => {
                if let Decl::Fn(fd) = self.decl(*d) {
                    walk_block(&cf.parsed, fd.body, &mut seen);
                }
            }
            FuncVal::Core(_) => {}
        }
        let mut out: Vec<Val> = Vec::new();
        for id in seen.0 {
            let Some(info) = cf.expr(id) else { continue };
            let of_kind = match ck.types.kind(info.ty) {
                TyKind::NameKind(k) | TyKind::TypedName(k, _) => *k == kind,
                _ => false,
            };
            if !(of_kind && matches!(info.res, Res::Name)) {
                continue;
            }
            let text = match &cf.parsed.ast[id].kind {
                ExprKind::Ident(n) | ExprKind::Member { name: n, .. } | ExprKind::Dot { name: n, .. } => n.clone(),
                _ => continue,
            };
            let v = Val::Str(Rc::new(text));
            if !out.iter().any(|x| bench_rt::val_eq(x, &v)) {
                out.push(v);
            }
        }
        Ok(Val::List(Rc::new(out)))
    }
}

impl<'a> Machine<'a> {
    /// The calls (file and span) that wrote a list field of a builder value, one per item, in order; empty when `v` is
    /// no builder value or the field has none (`Program::write_back` of a whole list).
    pub(crate) fn step_sites(&self, v: &Val, field: usize) -> Vec<(bench_check::FileId, wb_base::Span)> {
        let (Some(n), Val::Record(r)) = (self.builder_fields(v), v) else {
            return Vec::new();
        };
        let Some(Val::Tuple(sites)) = r.fields.get(n + 2) else {
            return Vec::new();
        };
        let Some(Val::List(ss)) = sites.get(field) else {
            return Vec::new();
        };
        ss.iter()
            .filter_map(|s| match s {
                Val::Int(id) => usize::try_from(*id).ok().and_then(|i| self.sites.get(i)).copied(),
                _ => None,
            })
            .collect()
    }
}
