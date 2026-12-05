//! Build time's values (MODULES.md "Builders", "The builder value", "Checks and problems"): a
//! chain evaluates to a builder value, step by step, and the names a Program writes. `site` and
//! `reads` are in `site.rs`, the types typed names carry in `nametype.rs`.
//!
//! **A builder value is a `Val::Record`** of the builder's declaration whose fields are the
//! builder's fields, in declaration order, followed by three the checker never names: the
//! Program's name (`[value.name]`), the site of the whole chain, and a tuple of each field's
//! item sites (an `Int` site id, or `none`, for a once field; a list of them for a list field; a
//! map from name to site for a map field). A field read (`Res::Field(i)`) and `with` see a record
//! as any other; a value is frozen because nothing but a step makes a new one.

use crate::interp::{Frame, Machine};

use bench_check::{DeclInfo, DeclRef, FieldSig, Res, StepForm, StepRes, TyKind};
use bench_rt::R;
use bench_rt::value::{Key, Rec, Val};
use bench_syntax::ast::{Arg, ExprId, ExprKind};
use bench_syntax::lexer::TokenKind;
use std::rc::Rc;
use wb_base::{OrderedMap, Span};

impl<'a> Machine<'a> {
    /// The number of fields a builder declares: its value's hidden parts follow them.
    pub(crate) fn builder_fields(&self, v: &Val) -> Option<usize> {
        match v {
            Val::Record(r) => self.ck.builders.get(&r.decl).map(|s| s.len()),
            _ => None,
        }
    }

    /// A site id for a chain written at build time. A chain a hook builds at run time records
    /// none (`building` is clear then) and gets `-1`, which names no site: the table would
    /// otherwise grow with every call.
    pub(crate) fn new_site(&mut self, fid: bench_check::FileId, span: Span) -> Val {
        if self.building.is_none() {
            return Val::Int(-1);
        }
        self.sites.push((fid, span));
        Val::Int(self.sites.len() as i64 - 1)
    }

    /// The kit's `Site` value for site id `id`.
    pub(crate) fn site_value(&self, id: &Val) -> Val {
        let core = self.ck.core_file;
        let index = self
            .ck
            .file(core)
            .parsed
            .file
            .decls
            .iter()
            .position(|d| d.head().name == "Site")
            .unwrap_or(0);
        Val::Record(Rc::new(Rec {
            decl: DeclRef {
                file: core,
                index: index as u32,
            },
            index: 0,
            fields: vec![id.clone()],
        }))
    }

    /// A chain: its start (`Res::Chain`) or a step function's result, then each builder step in
    /// the order written. Iterative, so a long chain costs no stack.
    pub(crate) fn eval_chain(&mut self, fr: &mut Frame<'a>, id: ExprId) -> R {
        let ast = &fr.file.parsed.ast;
        let mut steps: Vec<(ExprId, ExprId, StepRes)> = Vec::new();
        let mut cur = id;
        while let Some(Res::Step(sr)) = fr.info(cur).map(|i| &i.res) {
            let ExprKind::Call { callee, .. } = &ast[cur].kind else {
                return Err(self.internal(fr.fid, fr.span(cur)));
            };
            let ExprKind::Member { object, .. } = &ast[*callee].kind else {
                return Err(self.internal(fr.fid, fr.span(cur)));
            };
            steps.push((cur, *object, *sr));
            cur = *object;
        }
        let mut b = match fr.info(cur).map(|i| &i.res) {
            Some(Res::Chain(d)) => self.empty_builder(fr, *d, cur)?,
            _ => self.eval(fr, cur)?,
        };
        for (call, object, sr) in steps.into_iter().rev() {
            b = self.apply_step(fr, b, call, object, sr)?;
        }
        Ok(b)
    }

    /// `<B>()`: every field empty, `none`, or its default (`[value.fields]`), so a step function
    /// sees the chain so far (`[decide.partial-builder]`).
    fn empty_builder(&mut self, fr: &mut Frame<'a>, d: DeclRef, call: ExprId) -> R {
        let ck = self.ck;
        let (Some(sigs), Some(DeclInfo::Record { fields })) = (ck.builders.get(&d), ck.decl(d)) else {
            return Err(self.internal(fr.fid, fr.span(call)));
        };
        let mut vals = Vec::with_capacity(fields.len() + 3);
        let mut sites = Vec::with_capacity(fields.len());
        for (sig, f) in sigs.iter().zip(fields) {
            let (v, s) = match sig.form {
                StepForm::Map => (
                    Val::Map(Rc::new(OrderedMap::new())),
                    Val::Map(Rc::new(OrderedMap::new())),
                ),
                StepForm::Once | StepForm::Lambda => match f.default {
                    Some(e) => (self.eval_default(d, e)?, Val::None),
                    None => (Val::None, Val::None),
                },
                _ => (Val::List(Rc::new(Vec::new())), Val::List(Rc::new(Vec::new()))),
            };
            vals.push(v);
            sites.push(s);
        }
        let name = self.building.clone().unwrap_or_default();
        vals.push(Val::Str(name));
        let whole = self.new_site(fr.fid, fr.span(call));
        vals.push(whole);
        vals.push(Val::Tuple(Rc::new(sites)));
        Ok(Val::Record(Rc::new(Rec {
            decl: d,
            index: 0,
            fields: vals,
        })))
    }

    /// One builder step: its item, added to its field as the field's form says (`[builder.*]`).
    fn apply_step(&mut self, fr: &mut Frame<'a>, b: Val, call: ExprId, object: ExprId, sr: StepRes) -> R {
        let ck = self.ck;
        let span = fr.span(call);
        let ExprKind::Call { args, .. } = &fr.file.parsed.ast[call].kind else {
            return Err(self.internal(fr.fid, span));
        };
        let Val::Record(rc) = &b else {
            return Err(self.internal(fr.fid, span));
        };
        let mut rc = rc.clone();
        drop(b);
        let Some(sig) = ck.builders.get(&rc.decl).and_then(|s| s.get(sr.field as usize)) else {
            return Err(self.internal(fr.fid, span));
        };
        // The step's own text: from its `.` (the first token after the chain so far) to its `)`.
        let after = fr.span(object).end;
        let tokens = &fr.file.parsed.tokens;
        let at = tokens.partition_point(|t| t.start < after);
        let start = tokens[at..]
            .iter()
            .find(|t| !matches!(t.kind, TokenKind::Comment | TokenKind::DocComment))
            .map_or(after, |t| t.start);
        let site = self.new_site(fr.fid, Span::new(start, span.end));
        let case_fields = match (sig.form, sr.case, sig.item.map(|t| self.kind(t))) {
            (StepForm::UnionList, Some(ci), Some(TyKind::Union(u))) => match ck.decl(*u) {
                Some(DeclInfo::Union { cases }) => cases.get(ci as usize).map(|c| c.fields.as_slice()),
                _ => None,
            },
            _ => None,
        };
        self.learn_step(fr, sig, case_fields, args)?;
        let mut key = None;
        let item = match (sig.form, sr.case) {
            (StepForm::UnionList, Some(ci)) => {
                let Some(TyKind::Union(u)) = sig.item.map(|t| self.kind(t)) else {
                    return Err(self.internal(fr.fid, span));
                };
                let Some(DeclInfo::Union { cases }) = ck.decl(*u) else {
                    return Err(self.internal(fr.fid, span));
                };
                let fields = self.fill(fr, *u, &cases[ci as usize].fields, args)?;
                Val::Case(Rc::new(Rec {
                    decl: *u,
                    index: ci,
                    fields,
                }))
            }
            (StepForm::Map, _) => {
                let Some((first, rest)) = args.split_first() else {
                    return Err(self.internal(fr.fid, span));
                };
                key = Some(self.eval(fr, first.value)?);
                self.item(fr, sig.item, rest, span, &site)?
            }
            (StepForm::Once | StepForm::List, _) => self.item(fr, sig.item, args, span, &site)?,
            _ => match args.first() {
                Some(a) => self.eval(fr, a.value)?,
                None => return Err(self.internal(fr.fid, span)),
            },
        };
        let n = ck.builders.get(&rc.decl).map_or(0, |s| s.len());
        let i = sr.field as usize;
        let form = sig.form;
        let r = Rc::make_mut(&mut rc);
        let (own, hidden) = r.fields.split_at_mut(n);
        let Val::Tuple(sites) = &mut hidden[2] else {
            return Err(self.internal(fr.fid, span));
        };
        let field_sites = &mut Rc::make_mut(sites)[i];
        match (form, key) {
            (StepForm::Once | StepForm::Lambda, _) => {
                own[i] = item;
                *field_sites = site;
            }
            (StepForm::Map, Some(k)) => {
                if let (Val::Map(m), Val::Map(s)) = (&mut own[i], field_sites) {
                    Rc::make_mut(m).insert(Key(k.clone()), item);
                    Rc::make_mut(s).insert(Key(k), site);
                }
            }
            _ => {
                if let (Val::List(xs), Val::List(s)) = (&mut own[i], field_sites) {
                    Rc::make_mut(xs).push(item);
                    Rc::make_mut(s).push(site);
                }
            }
        }
        Ok(Val::Record(rc))
    }

    /// One call's item (`[arg.labels]`, `[arg.one-field]`, `[arg.tuple]`, `[arg.single]`).
    fn item(&mut self, fr: &mut Frame<'a>, ty: Option<bench_check::TyId>, args: &[Arg], span: Span, site: &Val) -> R {
        let ck = self.ck;
        let kind = ty.map(|t| self.kind(t));
        match kind {
            Some(TyKind::Record(r)) if !ck.builders.contains_key(r) && r.file != ck.core_file => {
                let Some(DeclInfo::Record { fields }) = ck.decl(*r) else {
                    return Err(self.internal(fr.fid, span));
                };
                let (vals, spans) = self.fill_spans(fr, *r, fields, args)?;
                // `[settle.site-paths]`: a field's site is its own argument's text, or the item's
                // call when the field was defaulted.
                if let Val::Int(id) = site
                    && *id >= 0
                {
                    let own = spans
                        .iter()
                        .map(|s| s.map_or_else(|| site.clone(), |sp| self.new_site(fr.fid, sp)))
                        .collect();
                    self.item_sites.insert(*id, own);
                }
                Ok(Val::Record(Rc::new(Rec {
                    decl: *r,
                    index: 0,
                    fields: vals,
                })))
            }
            Some(TyKind::Tuple(_)) if args.len() > 1 => {
                let mut parts = Vec::with_capacity(args.len());
                for a in args {
                    parts.push(self.eval(fr, a.value)?);
                }
                Ok(Val::Tuple(Rc::new(parts)))
            }
            _ => match args.first() {
                Some(a) => self.eval(fr, a.value),
                None => Err(self.internal(fr.fid, span)),
            },
        }
    }

    /// A record's or case's fields from a step's arguments: by label, or by position for the
    /// name a case declares first (`[case.new-name]`) and a one-field item; the rest take their
    /// defaults (`[case.default]`) or `none`. Arguments run in the order written.
    fn fill(&mut self, fr: &mut Frame<'a>, decl: DeclRef, fields: &[FieldSig], args: &[Arg]) -> R<Vec<Val>> {
        Ok(self.fill_spans(fr, decl, fields, args)?.0)
    }

    /// `fill`, and where each field's argument was written (`None` for a defaulted field).
    fn fill_spans(
        &mut self,
        fr: &mut Frame<'a>,
        decl: DeclRef,
        fields: &[FieldSig],
        args: &[Arg],
    ) -> R<(Vec<Val>, Vec<Option<Span>>)> {
        let mut vals: Vec<Option<Val>> = vec![None; fields.len()];
        let mut spans: Vec<Option<Span>> = vec![None; fields.len()];
        let mut next = 0;
        for a in args {
            let v = self.eval(fr, a.value)?;
            let at = match &a.label {
                Some(l) => fields.iter().position(|f| &f.name == l),
                None => {
                    let declares = fields
                        .iter()
                        .enumerate()
                        .position(|(i, f)| f.declares && vals[i].is_none());
                    let at = declares.unwrap_or(next);
                    next = at + 1;
                    Some(at)
                }
            };
            if let Some(slot) = at.and_then(|i| vals.get_mut(i)) {
                *slot = Some(v);
                spans[at.unwrap_or(0)] = Some(a.span);
            }
        }
        let mut out = Vec::with_capacity(fields.len());
        for (v, f) in vals.into_iter().zip(fields) {
            out.push(match (v, f.default) {
                (Some(v), _) => v,
                (None, Some(e)) => self.eval_default(decl, e)?,
                (None, None) => Val::None,
            });
        }
        Ok((out, spans))
    }

    /// A name written in a Program or module code: its identifier's text (`[name.text]`); a bare
    /// name for a union of names is the case its kind picks (`[arg.name-union]`).
    pub(crate) fn eval_name_res(&mut self, fr: &Frame<'a>, id: ExprId) -> Option<R> {
        let info = fr.info(id)?;
        let text = || match &fr.file.parsed.ast[id].kind {
            ExprKind::Ident(n) | ExprKind::Member { name: n, .. } | ExprKind::Dot { name: n, .. } => n.clone(),
            _ => String::new(),
        };
        match &info.res {
            Res::Name => Some(Ok(Val::Str(Rc::new(text())))),
            Res::NameCase { case } => {
                let TyKind::Union(u) = self.kind(info.ty) else {
                    return Some(Err(self.internal(fr.fid, fr.span(id))));
                };
                Some(Ok(Val::Case(Rc::new(Rec {
                    decl: *u,
                    index: *case,
                    fields: vec![Val::Str(Rc::new(text()))],
                }))))
            }
            _ => None,
        }
    }
}
