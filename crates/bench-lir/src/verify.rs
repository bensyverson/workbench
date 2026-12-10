//! The verifier: the safety net after the lowering and before any backend. A finding is a kit bug,
//! never the author's. It never panics, and walks a function's control by recursion bounded by
//! [`MAX_NEST`] (deeper is a finding, not a deeper walk).

use bench_rt::TrapKind;

use crate::lir::*;
use crate::ops;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Rule {
    BadId,
    TypeMismatch,
    BadArity,
    BadLabel,
    SharedBlock,
    NoStatus,
    BadSite,
    Unbalanced,
    TooDeep,
    NoRuntime,
    BadOperation,
    NoReturn,
}

impl Rule {
    pub const ALL: [Rule; 12] = [
        Rule::BadId,
        Rule::TypeMismatch,
        Rule::BadArity,
        Rule::BadLabel,
        Rule::SharedBlock,
        Rule::NoStatus,
        Rule::BadSite,
        Rule::Unbalanced,
        Rule::TooDeep,
        Rule::NoRuntime,
        Rule::BadOperation,
        Rule::NoReturn,
    ];
    pub fn code(self) -> &'static str {
        match self {
            Rule::BadId => "L101",
            Rule::TypeMismatch => "L102",
            Rule::BadArity => "L103",
            Rule::BadLabel => "L104",
            Rule::SharedBlock => "L105",
            Rule::NoStatus => "L106",
            Rule::BadSite => "L107",
            Rule::Unbalanced => "L108",
            Rule::TooDeep => "L109",
            Rule::NoRuntime => "L110",
            Rule::BadOperation => "L111",
            Rule::NoReturn => "L112",
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Rule::BadId => "bad-id",
            Rule::TypeMismatch => "type-mismatch",
            Rule::BadArity => "bad-arity",
            Rule::BadLabel => "bad-label",
            Rule::SharedBlock => "shared-block",
            Rule::NoStatus => "no-status",
            Rule::BadSite => "bad-site",
            Rule::Unbalanced => "unbalanced",
            Rule::TooDeep => "too-deep",
            Rule::NoRuntime => "no-runtime",
            Rule::BadOperation => "bad-operation",
            Rule::NoReturn => "no-return",
        }
    }
}

/// One finding: the rule, the function (none for a program-wide one) and a message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub rule: Rule,
    pub func: Option<FuncId>,
    pub message: String,
}

/// Every finding in `prog`, in function order; empty means it passed.
pub fn verify(prog: &Program) -> Vec<Finding> {
    let mut out = Vec::new();
    if let Some(rt) = &prog.runtime {
        let funcs = [
            rt.alloc,
            rt.free,
            rt.dup,
            rt.drop,
            rt.grow,
            rt.walk_push,
            rt.alloc_raw,
            rt.free_raw,
        ];
        let bad_func = funcs.iter().chain(&rt.unique).any(|f| prog.func(*f).is_none());
        let bad_unique = rt.unique.len() != prog.heaps.len();
        if bad_func || bad_unique || prog.imports.get(rt.chunk.0 as usize).is_none() {
            out.push(Finding {
                rule: Rule::BadId,
                func: None,
                message: "the runtime names a function or import that is not there, or not one \
                          unique function per heap"
                    .into(),
            });
        }
    }
    for (i, f) in prog.funcs.iter().enumerate() {
        let mut v = FuncCheck {
            prog,
            f,
            id: FuncId(i as u32),
            out: &mut out,
            seen: vec![false; f.blocks.len()],
            labels: Vec::new(),
            bound: Vec::new(),
        };
        if f.params as usize > f.locals.len() {
            v.find(
                Rule::BadId,
                format!("{} parameters but {} locals", f.params, f.locals.len()),
            );
        }
        let end = v.block(f.body, 0, Some(0));
        if end.is_some() && !f.results.is_empty() {
            v.find(Rule::NoReturn, "the body can end without a return".into());
        }
        if let Some(d) = end.filter(|d| *d != 0) {
            v.find(Rule::Unbalanced, format!("the body ends at depth {d}"));
        }
    }
    out
}

/// An enclosing label: whether it is a loop's, the depth (enter count) at its target, and the
/// depth recorded at a branch out of it (blocks only).
struct Open {
    label: Label,
    is_loop: bool,
    entry: Option<i32>,
    exit: Option<i32>,
    branched: bool,
}

struct FuncCheck<'a> {
    prog: &'a Program,
    f: &'a Func,
    id: FuncId,
    out: &'a mut Vec<Finding>,
    seen: Vec<bool>,
    labels: Vec<Open>,
    bound: Vec<Label>,
}

impl FuncCheck<'_> {
    fn find(&mut self, rule: Rule, message: String) {
        self.out.push(Finding {
            rule,
            func: Some(self.id),
            message: format!("{}: {message}", self.f.name),
        });
    }

    fn local_ty(&mut self, l: LocalId) -> Option<ScalarTy> {
        let t = self.f.locals.get(l.0 as usize).copied();
        if t.is_none() {
            self.find(Rule::BadId, format!("no local l{}", l.0));
        }
        t
    }

    fn ty(&mut self, o: &Operand) -> Option<ScalarTy> {
        match o {
            Operand::Const(c) => Some(c.ty()),
            Operand::Local(l) => self.local_ty(*l),
        }
    }

    /// Checks that `o` has type `want`.
    fn expect(&mut self, o: &Operand, want: ScalarTy, what: &str) {
        if let Some(t) = self.ty(o)
            && t != want
        {
            self.find(
                Rule::TypeMismatch,
                format!("{what} is {}, wants {}", t.name(), want.name()),
            );
        }
    }

    fn site(&mut self, s: SiteId, kind: TrapKind) {
        if !self.f.status {
            self.find(Rule::NoStatus, format!("a {} trap", kind.code()));
        }
        match self.prog.sites.get(s.0 as usize) {
            None => self.find(Rule::BadId, format!("no site s{}", s.0)),
            Some(site) if !site.kinds.contains(&kind) => {
                self.find(Rule::BadSite, format!("site s{} cannot raise {}", s.0, kind.code()))
            }
            Some(_) => {}
        }
    }

    fn heap(&mut self, h: HeapId) {
        if self.prog.runtime.is_none() {
            self.find(Rule::NoRuntime, "a heap operation with no prelude".into());
        }
        if self.prog.heaps.get(h.0 as usize).is_none() {
            self.find(Rule::BadId, format!("no heap h{}", h.0));
        }
    }

    fn heap_op(&mut self) {
        if self.prog.runtime.is_none() {
            self.find(Rule::NoRuntime, "a heap operation with no prelude".into());
        }
    }

    fn assign(&mut self, dst: LocalId, t: Option<ScalarTy>) {
        if let (Some(d), Some(t)) = (self.local_ty(dst), t)
            && d != t
        {
            self.find(
                Rule::TypeMismatch,
                format!("l{} is {}, given {}", dst.0, d.name(), t.name()),
            );
        }
    }

    /// The type `op` gives, after checking its operands.
    fn op(&mut self, op: &Op) -> Option<ScalarTy> {
        match op {
            Op::Move(a) => self.ty(a),
            Op::Un(k, t, a) => {
                self.expect(a, *t, "an operand");
                let int = matches!(k, UnKind::Eqz | UnKind::Clz | UnKind::Ctz | UnKind::Popcnt);
                if int != t.is_int() {
                    self.find(Rule::BadOperation, format!("{k:?} on {}", t.name()));
                }
                Some(ops::un_result(*k, *t))
            }
            Op::Bin(k, t, a, b) => {
                self.expect(a, *t, "an operand");
                self.expect(b, *t, "an operand");
                if !k.takes(*t) {
                    self.find(Rule::BadOperation, format!("{k:?} on {}", t.name()));
                }
                Some(ops::bin_result(*k, *t))
            }
            Op::Convert { from, to, a, .. } => {
                self.expect(a, *from, "a conversion's operand");
                if from == to {
                    self.find(Rule::BadOperation, format!("a conversion {0} to {0}", to.name()));
                }
                Some(*to)
            }
            Op::Reinterpret { from, a } => {
                self.expect(a, *from, "a reinterpretation's operand");
                Some(ops::reinterpreted(*from))
            }
            Op::Select { cond, a, b } => {
                self.expect(cond, ScalarTy::I32, "a condition");
                let t = self.ty(a);
                if let Some(t) = t {
                    self.expect(b, t, "a select's second value");
                }
                t
            }
            Op::Load { mem, addr, .. } => {
                self.expect(addr, ScalarTy::I32, "an address");
                Some(mem.ty())
            }
            Op::RunBlock => Some(ScalarTy::I32),
        }
    }

    fn args(&mut self, args: &[Operand], params: &[ScalarTy], what: &str) {
        if args.len() != params.len() {
            self.find(
                Rule::BadArity,
                format!("{what}: {} arguments for {}", args.len(), params.len()),
            );
            return;
        }
        for (a, p) in args.iter().zip(params) {
            self.expect(a, *p, "an argument");
        }
    }

    fn dsts(&mut self, dsts: &[LocalId], results: &[ScalarTy], what: &str) {
        if dsts.len() != results.len() {
            self.find(
                Rule::BadArity,
                format!("{what}: {} results into {} locals", results.len(), dsts.len()),
            );
            return;
        }
        for (d, r) in dsts.iter().zip(results) {
            self.assign(*d, Some(*r));
        }
    }

    fn values(&mut self, vals: &[Operand], what: &str) {
        let results = self.f.results.clone();
        if vals.len() != results.len() {
            self.find(
                Rule::BadArity,
                format!("{what} gives {} values for {}", vals.len(), results.len()),
            );
            return;
        }
        for (v, r) in vals.iter().zip(&results) {
            self.expect(v, *r, "a result");
        }
    }

    /// Marks a branch to `label` at depth `bal`.
    fn branch(&mut self, label: Label, bal: Option<i32>) {
        let Some(open) = self.labels.iter_mut().rev().find(|o| o.label == label) else {
            self.find(
                Rule::BadLabel,
                format!("a branch to L{}, which no block encloses", label.0),
            );
            return;
        };
        let want = if open.is_loop { open.entry } else { open.exit };
        let mismatch = match (want, bal) {
            (Some(w), Some(b)) => w != b,
            _ => false,
        };
        if !open.is_loop && open.exit.is_none() {
            open.exit = bal;
        }
        open.branched = true;
        if mismatch {
            self.find(Rule::Unbalanced, format!("a branch to L{} at another depth", label.0));
        }
    }

    fn bind(&mut self, label: Label) {
        if self.bound.contains(&label) {
            self.find(Rule::BadLabel, format!("L{} is bound twice", label.0));
        }
        self.bound.push(label);
    }

    /// Checks a block entered at enter-depth `bal` (`None` when unreachable); returns the depth at
    /// its end, or `None` when control cannot fall off its end.
    fn block(&mut self, b: BlockId, nest: usize, mut bal: Option<i32>) -> Option<i32> {
        if nest > MAX_NEST {
            self.find(Rule::TooDeep, format!("control nested past {MAX_NEST}"));
            return None;
        }
        match self.seen.get_mut(b.0 as usize) {
            None => {
                self.find(Rule::BadId, format!("no block b{}", b.0));
                return None;
            }
            Some(true) => {
                self.find(Rule::SharedBlock, format!("b{} has two parents", b.0));
                return None;
            }
            Some(s) => *s = true,
        }
        let f = self.f;
        let stmts = f.block(b)?;
        for s in stmts {
            bal = self.stmt(s, nest, bal);
        }
        bal
    }

    fn stmt(&mut self, s: &Stmt, nest: usize, bal: Option<i32>) -> Option<i32> {
        let i32_ = ScalarTy::I32;
        match s {
            Stmt::Set { dst, op } => {
                let t = self.op(op);
                self.assign(*dst, t);
            }
            Stmt::Store { mem, addr, value, .. } => {
                self.expect(addr, i32_, "an address");
                self.expect(value, mem.ty(), "a stored value");
            }
            Stmt::Copy { dst, src, len } => {
                for o in [dst, src, len] {
                    self.expect(o, i32_, "a copy's operand");
                }
            }
            Stmt::Fill { dst, byte, len } => {
                for o in [dst, byte, len] {
                    self.expect(o, i32_, "a fill's operand");
                }
            }
            Stmt::Call { dsts, callee, args } => self.call(dsts, callee, args),
            Stmt::Block { label, body } => {
                self.bind(*label);
                self.labels.push(Open {
                    label: *label,
                    is_loop: false,
                    entry: bal,
                    exit: None,
                    branched: false,
                });
                let end = self.block(*body, nest + 1, bal);
                let open = self.labels.pop()?;
                if let (Some(e), Some(x)) = (end, open.exit)
                    && e != x
                {
                    self.find(Rule::Unbalanced, format!("L{} is left at two depths", label.0));
                }
                return if open.branched { open.exit.or(end) } else { end };
            }
            Stmt::Loop { label, body } => {
                self.bind(*label);
                self.labels.push(Open {
                    label: *label,
                    is_loop: true,
                    entry: bal,
                    exit: None,
                    branched: false,
                });
                let end = self.block(*body, nest + 1, bal);
                self.labels.pop();
                return end;
            }
            Stmt::If { cond, then, els } => {
                self.expect(cond, i32_, "a condition");
                let a = self.block(*then, nest + 1, bal);
                let b = match els {
                    Some(e) => self.block(*e, nest + 1, bal),
                    None => bal,
                };
                if let (Some(x), Some(y)) = (a, b)
                    && x != y
                {
                    self.find(Rule::Unbalanced, "an if's arms end at two depths".into());
                }
                return a.or(b);
            }
            Stmt::Br(label) => {
                self.branch(*label, bal);
                return None;
            }
            Stmt::BrIf { cond, label } => {
                self.expect(cond, i32_, "a condition");
                self.branch(*label, bal);
            }
            Stmt::BrTable { index, labels, default } => {
                self.expect(index, i32_, "a table index");
                for l in labels.iter().chain([default]) {
                    self.branch(*l, bal);
                }
                return None;
            }
            Stmt::Return(vals) | Stmt::Fail(vals) => {
                let fail = matches!(s, Stmt::Fail(_));
                if fail && !self.f.status {
                    self.find(Rule::NoStatus, "a fail".into());
                }
                self.values(vals, if fail { "a fail" } else { "a return" });
                if let Some(d) = bal.filter(|d| *d != 0) {
                    self.find(Rule::Unbalanced, format!("a return at depth {d}"));
                }
                return None;
            }
            Stmt::Tick(site) => self.site(*site, TrapKind::Steps),
            Stmt::Enter(site) => {
                self.site(*site, TrapKind::Depth);
                return bal.map(|d| d + 1);
            }
            Stmt::Leave => {
                if bal == Some(0) {
                    self.find(Rule::Unbalanced, "a leave with no enter".into());
                }
                return bal.map(|d| (d - 1).max(0));
            }
            Stmt::Charge { n, site } | Stmt::Reserve { n, site } => {
                self.expect(n, i32_, "a cell count");
                self.site(*site, TrapKind::Cells);
            }
            Stmt::Hold | Stmt::Halt => {}
            Stmt::Site(s) => match self.prog.sites.get(s.0 as usize) {
                None => self.find(Rule::BadId, format!("no site s{}", s.0)),
                Some(site) if !site.kinds.contains(&TrapKind::Memory) => {
                    self.find(Rule::BadSite, format!("site s{} cannot raise memory", s.0))
                }
                Some(_) => {}
            },
            Stmt::Settle(site) => self.site(*site, TrapKind::Cells),
            Stmt::TrapIf { cond, kind, site } => {
                self.expect(cond, i32_, "a condition");
                self.site(*site, *kind);
            }
            Stmt::Alloc { dst, size } => {
                self.heap_op();
                self.expect(size, i32_, "a size");
                self.assign(*dst, Some(i32_));
            }
            Stmt::Dup(v) => {
                self.heap_op();
                self.expect(v, i32_, "a pointer");
            }
            Stmt::Drop { value, heap } => {
                self.heap(*heap);
                self.expect(value, i32_, "a pointer");
            }
            Stmt::Unique { dst, value, heap } => {
                self.heap(*heap);
                self.expect(value, i32_, "a pointer");
                self.assign(*dst, Some(i32_));
            }
        }
        bal
    }

    fn call(&mut self, dsts: &[LocalId], callee: &Callee, args: &[Operand]) {
        match callee {
            Callee::Func(id) => {
                let Some(g) = self.prog.func(*id) else {
                    self.find(Rule::BadId, format!("no function f{}", id.0));
                    return;
                };
                let name = g.name.clone();
                self.args(args, g.param_tys(), &name);
                let mut results = g.results.clone();
                if g.status {
                    results.insert(0, ScalarTy::I32);
                    if !self.f.status {
                        self.find(Rule::NoStatus, format!("a call of {name}, which has a status"));
                    }
                }
                self.dsts(dsts, &results, &name);
            }
            Callee::Import(id) => {
                let Some(i) = self.prog.imports.get(id.0 as usize) else {
                    self.find(Rule::BadId, format!("no import i{}", id.0));
                    return;
                };
                let name = i.name.clone();
                self.args(args, &i.params, &name);
                let mut results = i.results.clone();
                if i.status {
                    results.insert(0, ScalarTy::I32);
                    if !self.f.status {
                        self.find(Rule::NoStatus, format!("a call of import {name}, which has a status"));
                    }
                }
                self.dsts(dsts, &results, &name);
            }
        }
    }
}
