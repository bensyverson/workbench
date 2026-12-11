//! One function's lowering state: locals, places, assignment, calls and the function frame.

use super::emit::Emit;
use super::own::Held;
use super::shape::{zero, zeros};
use super::{Lowerer, NotCompiled, R, none_span};
use crate::layout::Layout;
use crate::lir::{self, Callee, Op, Operand, ScalarTy, SiteId, Stmt};
use bench_ir::{Arg, ExprId, ExprKind, FuncId, Function, Label, ParamMode, SrcSpan, TypeId};
use bench_rt::TrapKind;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

pub(super) type Vals = Vec<Operand>;

/// The most nested expression the lowering recurses through (it recurses on the host stack).
pub(super) const MAX_EXPR_DEPTH: usize = 160;
/// Control nesting the lowering stops at, short of the LIR's `MAX_NEST`.
const MAX_BLOCKS: usize = 440;

pub(super) struct Fx<'a, 'p> {
    pub lw: &'a mut Lowerer<'p>,
    pub f: &'p Function,
    pub em: Emit,
    pub locals: Vec<Option<Vec<lir::LocalId>>>,
    pub loops: HashMap<Label, (lir::Label, lir::Label)>,
    /// Per loop label: the scope index a `break` drops from, and a `continue` drops from.
    pub loop_scopes: HashMap<Label, (usize, usize)>,
    /// The counted locals of each open scope (see `own.rs`).
    pub scopes: Vec<Vec<Held>>,
    /// IR locals already bound in a scope.
    pub bound: HashSet<bench_ir::LocalId>,
    /// Where a core body was entered: every trap and charge inside reports there.
    pub ctx: Option<SrcSpan>,
    pub fname: String,
    pub depth: usize,
    pub inout_memo: HashMap<ExprId, bool>,
    /// While a place is walked for `KeyMissing`: where a walk that cannot go on leaves to, instead
    /// of trapping.
    pub bail: Option<lir::Label>,
    /// The locals something writes after they are bound (`borrow.rs`).
    pub written: HashSet<bench_ir::LocalId>,
    /// The map entry whose position a `KeyMissing` keeps for the statements after it (`known.rs`).
    pub known: Option<super::known::Known>,
}

/// The slots a call's results come in: the result, the failure, then each `inout` parameter.
pub(super) struct Sig {
    pub params: Vec<Rc<Layout>>,
    pub result: Rc<Layout>,
    pub fail: Option<Rc<Layout>>,
    pub inouts: Vec<usize>,
}

pub(super) fn stripped(name: &str) -> String {
    name.split(['<', '[']).next().unwrap_or("").to_string()
}

impl Lowerer<'_> {
    pub(super) fn sig(&mut self, f: FuncId, at: SrcSpan) -> R<Sig> {
        let ir = self.ir;
        let func = ir
            .funcs
            .get(f.index())
            .ok_or_else(|| NotCompiled::new("call of a missing function", at))?;
        let mut params = Vec::new();
        let mut inouts = Vec::new();
        for (i, p) in func.params.iter().enumerate() {
            let ty = func
                .local(p.local)
                .map(|l| l.ty)
                .ok_or_else(|| NotCompiled::new("bad parameter", at))?;
            params.push(self.lay(ty, at)?);
            if p.mode == ParamMode::Inout {
                inouts.push(i);
            }
        }
        let result = self.lay(func.result, at)?;
        let fail = match func.fails {
            Some(t) => Some(self.lay(t, at)?),
            None => None,
        };
        Ok(Sig {
            params,
            result,
            fail,
            inouts,
        })
    }
}

impl Sig {
    pub fn param_flat(&self) -> Vec<ScalarTy> {
        self.params.iter().flat_map(|l| l.flat.iter().copied()).collect()
    }
    pub fn result_flat(&self) -> Vec<ScalarTy> {
        let mut v = self.result.flat.clone();
        if let Some(f) = &self.fail {
            v.extend(&f.flat);
        }
        for i in &self.inouts {
            v.extend(&self.params[*i].flat);
        }
        v
    }
}

pub(super) fn lower_function(lw: &mut Lowerer<'_>, id: FuncId, ctx: Option<SrcSpan>) -> R<lir::Func> {
    let ir = lw.ir;
    let f = &ir.funcs[id.index()];
    let at = f.locals.first().map_or(none_span(), |l| l.span);
    let sig = lw.sig(id, at)?;
    let mut em = Emit::new(&format!("{}#{}", f.name, id.0), &sig.param_flat(), &sig.result_flat());
    let _ = &mut em;
    let mut fx = Fx {
        lw,
        f,
        em,
        locals: vec![None; f.locals.len()],
        loops: HashMap::new(),
        loop_scopes: HashMap::new(),
        scopes: vec![Vec::new()],
        bound: HashSet::new(),
        ctx,
        fname: stripped(&f.name),
        depth: 0,
        inout_memo: HashMap::new(),
        bail: None,
        written: super::borrow::written(f),
        known: None,
    };
    fx.check_types()?;
    // Parameters are the first locals, in order.
    let mut next = 0u32;
    for (p, l) in f.params.iter().zip(&sig.params) {
        let ids: Vec<lir::LocalId> = (0..l.flat.len() as u32).map(|k| lir::LocalId(next + k)).collect();
        next += l.flat.len() as u32;
        if let Some(slot) = fx.locals.get_mut(p.local.index()) {
            *slot = Some(ids);
        }
    }
    fx.block(f.body)?;
    let r = zeros(&sig.result.flat);
    fx.ret(r, None)?;
    if fx.em.deepest > MAX_BLOCKS {
        return Err(NotCompiled::new("control nesting", at));
    }
    let fname = fx.fname.clone();
    let lw = &mut *fx.lw;
    fx.em.resolve_sites(|span| lw.site(&[TrapKind::Memory], span, &fname));
    Ok(fx.em.finish())
}

impl Fx<'_, '_> {
    pub fn err<T>(&self, form: impl Into<String>, span: SrcSpan) -> R<T> {
        Err(NotCompiled::new(form, span))
    }

    /// Every local and expression type is one the lowering compiles (`lay` refuses the rest).
    fn check_types(&mut self) -> R<()> {
        let f = self.f;
        for l in &f.locals {
            self.lw.lay(l.ty, l.span)?;
        }
        for e in &f.exprs {
            self.lw.lay(e.ty, e.span)?;
        }
        Ok(())
    }

    /// The span a trap or charge is reported at.
    pub fn at(&self, span: SrcSpan) -> SrcSpan {
        self.ctx.unwrap_or(span)
    }

    pub fn site(&mut self, kinds: &[TrapKind], span: SrcSpan) -> SiteId {
        let at = self.at(span);
        let name = self.fname.clone();
        self.lw.site(kinds, at, &name)
    }

    pub fn trap_if(&mut self, cond: Operand, kind: TrapKind, span: SrcSpan) {
        let site = self.site(&[kind], span);
        self.em.emit(Stmt::TrapIf { cond, kind, site });
    }

    pub fn lay_of(&mut self, ty: TypeId, at: SrcSpan) -> R<Rc<Layout>> {
        self.lw.lay(ty, at)
    }

    /// The LIR locals of an IR local, made on first use.
    pub fn local_slots(&mut self, l: bench_ir::LocalId, at: SrcSpan) -> R<Vec<lir::LocalId>> {
        if let Some(Some(v)) = self.locals.get(l.index()) {
            return Ok(v.clone());
        }
        let ty = self
            .f
            .local(l)
            .map(|x| x.ty)
            .ok_or_else(|| NotCompiled::new("bad local", at))?;
        let lay = self.lw.lay(ty, at)?;
        let ids = self.em.locals_of(&lay.flat);
        if let Some(slot) = self.locals.get_mut(l.index()) {
            *slot = Some(ids.clone());
        }
        Ok(ids)
    }

    /// Moves `vals` into `targets`, through temporaries when an earlier move would clobber a value
    /// a later one reads.
    pub fn assign(&mut self, targets: &[lir::LocalId], vals: &[Operand]) {
        let hazard = vals.iter().enumerate().any(|(i, v)| {
            matches!(v, Operand::Local(l) if targets.iter().take(i).enumerate().any(|(j, t)| t == l && vals[j] != Operand::Local(*t)))
        });
        let vals: Vals = if hazard { self.snapshot(vals) } else { vals.to_vec() };
        for (t, v) in targets.iter().zip(vals) {
            if v != Operand::Local(*t) {
                self.em.set(*t, Op::Move(v));
            }
        }
    }

    /// Copies each local operand into a new local, so a later statement cannot change it.
    pub fn snapshot(&mut self, vals: &[Operand]) -> Vals {
        vals.iter()
            .map(|v| match v {
                Operand::Local(l) => {
                    let ty = self.em.locals[l.0 as usize];
                    self.em.tmp(ty, Op::Move(*v))
                }
                c => *c,
            })
            .collect()
    }

    /// Whether evaluating `e` may change a local of this function (a call with an `inout` place).
    pub fn mutates(&mut self, e: ExprId) -> bool {
        if let Some(b) = self.inout_memo.get(&e) {
            return *b;
        }
        let Some(x) = self.f.expr(e) else { return false };
        let own = matches!(&x.kind, ExprKind::Call { args, .. } if args.iter().any(|a| matches!(a, Arg::Place(_))));
        let r = own || x.kind.children().into_iter().any(|c| self.mutates(c));
        self.inout_memo.insert(e, r);
        r
    }

    /// The `inout` slots a call hands back, then the function's `Return`/`Fail` operands.
    fn inout_now(&mut self) -> R<Vals> {
        let f = self.f;
        let mut out = Vec::new();
        for p in f.params.iter().filter(|p| p.mode == ParamMode::Inout) {
            let ids = self.local_slots(p.local, none_span())?;
            out.extend(ids.into_iter().map(Operand::Local));
        }
        Ok(out)
    }

    /// The site of the drops that end the function (a drop may allocate): the statement that
    /// returns, or the body's last where it ends without one.
    fn site_of_the_end(&mut self) {
        if self.scopes.iter().all(Vec::is_empty) {
            return;
        }
        let f = self.f;
        let last = || {
            let s = f.blocks.get(f.body.index())?.last()?;
            f.stmt(*s).map(|st| self.at(st.span))
        };
        if let Some(at) = self.em.op_at.or_else(last) {
            self.em.mark_site(at);
        }
    }

    /// Returns `value` (or fails with `fail`): the result's slots, the failure's, the inouts'.
    pub fn ret(&mut self, value: Vals, fail: Option<Vals>) -> R<()> {
        let sig_fail = match self.f.fails {
            Some(t) => Some(self.lw.lay(t, none_span())?),
            None => None,
        };
        let res_len = value.len();
        let mut ops = value;
        if let Some(l) = &sig_fail {
            match &fail {
                Some(v) => ops.extend(v.iter().copied()),
                None => ops.extend(zeros(&l.flat)),
            }
        }
        ops.extend(self.inout_now()?);
        self.site_of_the_end();
        self.drop_scopes(0, false, none_span());
        if fail.is_some() {
            // The result part is zero on a failure.
            let rty = self.lw.lay(self.f.result, none_span())?;
            for (i, t) in rty.flat.iter().enumerate().take(res_len) {
                ops[i] = zero(*t);
            }
            self.em.emit(Stmt::Fail(ops));
        } else {
            self.em.emit(Stmt::Return(ops));
        }
        Ok(())
    }

    /// A call: evaluates its arguments, charges a counted callee at the call's span, calls,
    /// writes the `inout` places back, and gives (status, result, failure).
    pub fn call(&mut self, func: FuncId, args: &[Arg], span: SrcSpan) -> R<(Operand, Vals, Vals)> {
        let ir = self.lw.ir;
        let callee: &Function = ir
            .funcs
            .get(func.index())
            .ok_or_else(|| NotCompiled::new("call of a missing function", span))?;
        let sig = self.lw.sig(func, span)?;
        let mut argv: Vals = Vec::new();
        let value_exprs: Vec<ExprId> = args
            .iter()
            .filter_map(|a| if let Arg::Value(e) = a { Some(*e) } else { None })
            .collect();
        let evaluated = self.evs(&value_exprs)?;
        // An owned temporary is released after the call: a callee borrows its arguments.
        let temps: Vec<(super::own::Ev, TypeId)> = evaluated
            .iter()
            .zip(&value_exprs)
            .filter(|(ev, _)| ev.owned)
            .map(|(ev, e)| (ev.clone(), self.ty_of(*e)))
            .collect();
        let mut evaluated = evaluated.into_iter();
        for a in args {
            match a {
                Arg::Value(_) => argv.extend(evaluated.next().map(|ev| ev.vals).unwrap_or_default()),
                Arg::Place(p) => argv.extend(self.take_place(p, span)?),
            }
        }
        let cspan = self.at(span);
        let target = self.lw.inst(func, cspan);
        let counted = callee.counted;
        if counted {
            let site = self.site(&[TrapKind::Steps, TrapKind::Depth], span);
            self.em.emit(Stmt::Tick(site));
            self.em.emit(Stmt::Enter(site));
        }
        let res_flat = sig.result_flat();
        let status = self.em.local(ScalarTy::I32);
        let mut dsts = vec![status];
        let outs = self.em.locals_of(&res_flat);
        dsts.extend(&outs);
        self.em.emit_bench_call(Stmt::Call {
            dsts,
            callee: Callee::Func(target),
            args: argv,
        });
        if counted {
            self.em.emit(Stmt::Leave);
        }
        for (ev, ty) in &temps {
            self.release(ev, *ty, span)?;
        }
        let mut at = sig.result.flat.len();
        let result: Vals = outs[..at].iter().map(|l| Operand::Local(*l)).collect();
        let fail: Vals = match &sig.fail {
            Some(l) => {
                let v = outs[at..at + l.flat.len()].iter().map(|l| Operand::Local(*l)).collect();
                at += l.flat.len();
                v
            }
            None => Vec::new(),
        };
        let mut place_args = args
            .iter()
            .filter_map(|a| if let Arg::Place(p) = a { Some(p) } else { None });
        for pi in &sig.inouts {
            let n = sig.params[*pi].flat.len();
            let back: Vals = outs[at..at + n].iter().map(|l| Operand::Local(*l)).collect();
            at += n;
            if let Some(p) = place_args.next() {
                self.write_back_place(p, &back, span)?;
            }
            let _ = pi;
        }
        Ok((Operand::Local(status), result, fail))
    }
}

/// The name of an expression form, for a refusal.
pub(super) fn kind_name(k: &ExprKind) -> String {
    let s = format!("{k:?}");
    s.split(|c: char| !c.is_alphanumeric()).next().unwrap_or("").to_string()
}
