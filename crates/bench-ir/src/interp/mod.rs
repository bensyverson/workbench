//! The IR interpreter: bench-rt's values, primitives, traps and counters over Bench IR, with the
//! calls and the nesting of the program kept on the heap. One loop pops a task (run a statement,
//! evaluate an expression, finish one, begin a loop pass); a call pushes a frame; nothing recurses
//! on the host stack, so the whole depth budget holds on any stack, and a trap or a `fail` unwinds
//! by truncating the task stack. See the crate README ("The interpreter").

mod convert;
mod expr;
mod params;
mod place;
mod prim;
mod stmt;
mod trace;

pub use convert::kinds as type_kinds;
pub use prim::call_prim;
pub use trace::{Event, NoTrace, NodeRef, Tracer};

use crate::ir::*;
use crate::span::SrcSpan;
use bench_check::{Checked, FileId, TyId, TyKind};
use bench_rt::{
    Budget, CoreHost, Counts, Engine, Execution, Flow, Internal, Meter, Outcome, R, RunError, Trap, TrapKind, Val,
};
use std::rc::Rc;
use wb_base::Span;

/// What the loop does next. Statements and expressions are both tasks: an expression's value goes
/// on the value stack, and its `Fin` task pops its operands' values.
enum Task {
    /// Runs the block's statements from this index.
    Block(BlockId, u32),
    Expr(ExprId),
    /// Every operand of this expression is evaluated: compute it.
    Fin(ExprId),
    AndRhs(ExprId),
    OrRhs(ExprId),
    SelectArm(ExprId),
    LetFin(StmtId),
    SetFin(StmtId),
    ChangeFin(StmtId),
    EvalFin(StmtId),
    IfFin(StmtId),
    SwitchFin(StmtId),
    ReturnFin(StmtId),
    FailFin(StmtId),
    TryFin(StmtId),
    ForRangeBegin(StmtId),
    ForEachBegin(StmtId),
    /// A loop: popped at the start of each pass, it puts itself back if there is another. A
    /// `break` unwinds to it and drops it; a `continue` unwinds to it and leaves it.
    ForRange {
        stmt: StmtId,
        label: Label,
        cur: i64,
        end: i64,
    },
    ForEach {
        stmt: StmtId,
        label: Label,
        items: Rc<Vec<Val>>,
        next: usize,
    },
    WhileLoop {
        stmt: StmtId,
        label: Label,
    },
    WhileDecide(StmtId),
    PlainLoop {
        stmt: StmtId,
        label: Label,
    },
}

/// One call: the function, its locals, and where its tasks and values begin on the shared stacks.
struct Frame {
    func: FuncId,
    locals: Vec<Val>,
    /// The task stack's length when the call began: the call is over when it is back to this.
    base: usize,
    vbase: usize,
    /// The `Call` expression in the caller, for the `inout` places to store back to.
    call: Option<ExprId>,
    counted: bool,
    /// The call stands in a `TryCall`, so it may end in a failure.
    try_call: bool,
    /// Where an uncounted function (a core body, an `apply`) stands: the call that entered it, or the
    /// site of the uncounted function that called it. Traps inside are reported there.
    site: Option<SrcSpan>,
    /// The call's number among the calls this interpreter made (0 for the first), which a tracer tells calls of one
    /// function apart by.
    serial: u64,
}

/// An interpreter over one IR [`Program`]. `T` is the trace hook; the default [`NoTrace`] compiles
/// every trace call out.
pub struct Interp<'p, T: Tracer = NoTrace> {
    prog: &'p Program,
    checked: Option<&'p Checked>,
    kinds: Vec<TyKind>,
    consts: Vec<Val>,
    /// The live params: a param's constant holds a reference to it (`Val::Param`).
    params: params::Params,
    /// Each function's literals as values, by expression index (`Val::Unit` for the rest).
    lits: Vec<Vec<Val>>,
    meter: Meter,
    tasks: Vec<Task>,
    vals: Vec<Val>,
    frames: Vec<Frame>,
    /// The number the next call gets (`Frame::serial`).
    calls_made: u64,
    /// Set by a call that ended in its failure; read by the `TryFin` that follows.
    failed: bool,
    outcome: Option<Result<Val, Val>>,
    /// Where the running node stands: the span of a trap or an internal error.
    here: SrcSpan,
    scratch: Vec<place::Seg>,
    /// Shared values copied to change them in place (see [`Interp::copies`]).
    copies: u64,
    /// Tasks run, over every run (see [`Interp::operations`]).
    ops: u64,
    /// Set while a push in an uncounted function runs: it charges no cells.
    cells_free: bool,
    /// Between the `hold` and `settle` primitives: the map keys the stores add so far, counted
    /// but not yet charged (bench-eval charges one place walk's keys together, once it is walked).
    held: Option<usize>,
    /// The final value of each `inout` parameter of the last entry call, by position.
    entry_inouts: Vec<(usize, Val)>,
    tracer: T,
}

impl<'p> Interp<'p, NoTrace> {
    /// An interpreter for `prog`. Fails (`RunError::Internal`) only for a literal or constant
    /// that does not fit its type, which the verifier refuses.
    pub fn new(prog: &'p Program) -> Result<Interp<'p, NoTrace>, RunError> {
        Interp::with_tracer(prog, NoTrace)
    }
}

impl<'p, T: Tracer> Interp<'p, T> {
    /// Like `new`, calling `tracer` for each node it runs (see [`Tracer`]).
    pub fn with_tracer(prog: &'p Program, tracer: T) -> Result<Interp<'p, T>, RunError> {
        let bad = |span: SrcSpan| {
            RunError::Internal(Internal {
                file: span.file,
                span: span.range,
            })
        };
        let none = SrcSpan::new(0, 0, 0);
        let mut consts = Vec::new();
        for c in &prog.consts {
            // A constant with no value traps in its initializer before anything reads it.
            consts.push(match &c.value {
                Some(v) => convert::to_val(&prog.types, c.ty, v).ok_or_else(|| bad(none))?,
                None => Val::Unit,
            });
        }
        let mut lits = Vec::new();
        for f in &prog.funcs {
            let mut v = Vec::with_capacity(f.exprs.len());
            for e in &f.exprs {
                v.push(match &e.kind {
                    ExprKind::Lit(value) => convert::to_val(&prog.types, e.ty, value).ok_or_else(|| bad(e.span))?,
                    _ => Val::Unit,
                });
            }
            lits.push(v);
        }
        let params = params::Params::new(prog, &consts);
        for p in &prog.params {
            if let (Some(slot), Some(r)) = (consts.get_mut(p.konst.index()), params.reference(p.id)) {
                *slot = r;
            }
        }
        Ok(Interp {
            prog,
            checked: None,
            kinds: convert::kinds(&prog.types),
            consts,
            params,
            lits,
            meter: Meter::new(Budget::default()),
            tasks: Vec::new(),
            vals: Vec::new(),
            frames: Vec::new(),
            calls_made: 0,
            failed: false,
            outcome: None,
            here: none,
            scratch: Vec::new(),
            copies: 0,
            ops: 0,
            cells_free: false,
            held: None,
            entry_inouts: Vec::new(),
            tracer,
        })
    }

    /// Names a trap's function as bench-eval does (the declaration that holds its span), from the
    /// checked program the IR was lowered from. Without it a trap names the IR function.
    pub fn with_checked(mut self, checked: &'p Checked) -> Self {
        self.checked = Some(checked);
        self
    }

    /// The Program's builder value of a program lowered for a Program (`lower_program`): the `p`
    /// each of its hooks is called with. Its hidden parts are not here, and its function-valued
    /// fields were called where they were read.
    pub fn program_value(&self) -> Option<Val> {
        let (_, cid) = self.prog.program.as_ref()?;
        self.consts.get(cid.index()).cloned()
    }

    /// The final value of each `inout` parameter of the last entry call, by position (a hook
    /// `step`'s state, as bench-eval's `HookRun::inouts`). Empty when the call trapped.
    pub fn inouts(&self) -> &[(usize, Val)] {
        &self.entry_inouts
    }

    /// The `inout` values of the last entry call, moved out: the caller then holds the only
    /// count, so the next call that takes the state back changes it in place.
    pub fn take_inouts(&mut self) -> Vec<(usize, Val)> {
        std::mem::take(&mut self.entry_inouts)
    }

    /// How many times a change through a place copied a value another holder shared, over every
    /// run so far. A loop of `n` pushes onto a list held once copies it no more than a few
    /// times; a copy per push would count `n`.
    pub fn copies(&self) -> u64 {
        self.copies
    }

    /// How many tasks (statements and expression steps) ran over every run so far, a core
    /// body's included, which no budget counts: a test of a core body's work asserts on it
    /// rather than timing the run.
    pub fn operations(&self) -> u64 {
        self.ops
    }

    /// The trace hook, with what it recorded.
    pub fn into_tracer(self) -> T {
        self.tracer
    }
}

/// An interpreter set aside without its program: its constants, live params and counters, so a
/// host that owns the [`Program`] beside it (and cannot hold a borrow of it) resumes the same
/// interpreter for each call, with no conversion of the constants again. Resume it only with
/// the program it was made from.
pub struct Suspended {
    kinds: Vec<TyKind>,
    consts: Vec<Val>,
    params: params::Params,
    lits: Vec<Vec<Val>>,
    meter: Meter,
    copies: u64,
    ops: u64,
    entry_inouts: Vec<(usize, Val)>,
}

/// The plain interpreter's entry points, compiled once here. A generic method called from another crate is copied into
/// that crate, and the interpreter's step is about 30 KB: four hosts in the page's wasm made four copies (a plain
/// `execute` and `init_constants` on `Interp<NoTrace>` shadow the generic ones for them; `scripts/wasm-size/`).
impl Interp<'_, NoTrace> {
    /// Runs `entry` ([`Engine::execute`]).
    #[inline(never)]
    pub fn execute(&mut self, entry: &str, args: Vec<Val>, budget: Budget) -> Execution {
        <Self as Engine>::execute(self, entry, args, budget)
    }

    /// Computes every top-level constant under `budget`, in bench-eval's order, then resets the
    /// counts; a trap in one stops the program with no counts. The host of a compiled program runs
    /// this before its own run, since compiled code takes the constants as values.
    #[inline(never)]
    pub fn init_constants(&mut self, budget: Budget) -> Result<(), RunError> {
        self.init_all_constants(budget)
    }
}

impl<'p> Interp<'p, NoTrace> {
    /// Sets the interpreter aside between calls (see [`Suspended`]); the checked program it named
    /// traps' functions from is given again on [`Suspended::resume`].
    pub fn suspend(self) -> Suspended {
        Suspended {
            kinds: self.kinds,
            consts: self.consts,
            params: self.params,
            lits: self.lits,
            meter: self.meter,
            copies: self.copies,
            ops: self.ops,
            entry_inouts: self.entry_inouts,
        }
    }
}

impl Suspended {
    /// The interpreter again, over `prog` (the program it was made from) and naming traps'
    /// functions from `checked` when given.
    pub fn resume<'p>(self, prog: &'p Program, checked: Option<&'p Checked>) -> Interp<'p, NoTrace> {
        Interp {
            prog,
            checked,
            kinds: self.kinds,
            consts: self.consts,
            params: self.params,
            lits: self.lits,
            meter: self.meter,
            tasks: Vec::new(),
            vals: Vec::new(),
            frames: Vec::new(),
            calls_made: 0,
            failed: false,
            outcome: None,
            here: SrcSpan::new(0, 0, 0),
            scratch: Vec::new(),
            copies: self.copies,
            ops: self.ops,
            cells_free: false,
            held: None,
            entry_inouts: self.entry_inouts,
            tracer: NoTrace,
        }
    }
}

impl<'p, T: Tracer> Interp<'p, T> {
    // ---- errors ----

    pub(crate) fn trap(&self, kind: TrapKind) -> Flow {
        let here = self.spot();
        Flow::Trap(Box::new(Trap::new(kind, here.file, here.range)))
    }

    /// Where a trap or an internal error is reported: the node that is running, or, inside a core
    /// body or an `apply` (an uncounted function, which has no source of its own), the call that
    /// entered it, as the design says: the core is opaque, as a primitive is.
    pub(crate) fn spot(&self) -> SrcSpan {
        self.frames.last().and_then(|f| f.site).unwrap_or(self.here)
    }

    pub(crate) fn internal_here(&self) -> Flow {
        let here = self.spot();
        Flow::Internal(Internal {
            file: here.file,
            span: here.range,
        })
    }

    fn charge_here(&mut self, n: usize) -> R<()> {
        if n == 0 {
            return Ok(());
        }
        self.meter.charge(n).map_err(|k| self.trap(k))
    }

    // ---- the running frame ----

    fn frame(&self) -> R<&Frame> {
        self.frames.last().ok_or_else(|| self.internal_here())
    }

    /// The function that is running.
    fn func(&self) -> R<&'p Function> {
        let id = self.frame()?.func;
        self.prog.funcs.get(id.index()).ok_or_else(|| self.internal_here())
    }

    fn local(&self, l: LocalId) -> R<&Val> {
        self.frame()?.locals.get(l.index()).ok_or_else(|| self.internal_here())
    }

    fn set_local(&mut self, l: LocalId, v: Val) -> R<()> {
        let bad = self.internal_here();
        match self.frames.last_mut().and_then(|f| f.locals.get_mut(l.index())) {
            Some(slot) => {
                *slot = v;
                Ok(())
            }
            None => Err(bad),
        }
    }

    fn pop(&mut self) -> R<Val> {
        self.vals.pop().ok_or_else(|| self.internal_here())
    }

    // ---- the loop ----

    fn run(&mut self) -> R<()> {
        loop {
            let Some(fr) = self.frames.last() else {
                return Ok(());
            };
            if self.tasks.len() <= fr.base {
                self.exit_frame(Ok(Val::Unit))?;
                continue;
            }
            let Some(task) = self.tasks.pop() else {
                return Err(self.internal_here());
            };
            self.ops += 1;
            self.step(task)?;
        }
    }

    fn step(&mut self, task: Task) -> R<()> {
        let f = self.func()?;
        match task {
            Task::Block(b, i) => self.run_block(f, b, i),
            Task::Expr(e) => self.start_expr(f, e),
            Task::Fin(e) => self.finish_expr(f, e),
            Task::AndRhs(e) => self.lazy_expr(f, e, expr::Lazy::And),
            Task::OrRhs(e) => self.lazy_expr(f, e, expr::Lazy::Or),
            Task::SelectArm(e) => self.lazy_expr(f, e, expr::Lazy::Select),
            other => self.stmt_task(f, other),
        }
    }

    /// Starts `callee` with `args` (one per parameter): its step and depth are charged, here, after
    /// the arguments are evaluated.
    fn push_frame(&mut self, callee: FuncId, args: Vec<Val>, call: Option<ExprId>) -> R<()> {
        let Some(f) = self.prog.funcs.get(callee.index()) else {
            return Err(self.internal_here());
        };
        if args.len() != f.params.len() {
            return Err(self.internal_here());
        }
        if f.counted {
            self.meter.tick().map_err(|k| self.trap(k))?;
            self.meter.enter().map_err(|k| self.trap(k))?;
        }
        let mut locals = vec![Val::Unit; f.locals.len()];
        for (p, a) in f.params.iter().zip(args) {
            *locals.get_mut(p.local.index()).ok_or_else(|| self.internal_here())? = a;
        }
        let try_call = matches!(self.tasks.last(), Some(Task::TryFin(_)));
        let site = if f.core { Some(self.spot()) } else { None };
        self.frames.push(Frame {
            func: callee,
            locals,
            base: self.tasks.len(),
            vbase: self.vals.len(),
            call,
            counted: f.counted,
            try_call,
            site,
            serial: self.calls_made,
        });
        self.calls_made += 1;
        self.tasks.push(Task::Block(f.body, 0));
        Ok(())
    }

    /// Ends the running call with a value (`Ok`) or its failure (`Err`): its tasks are dropped, the
    /// `inout` values go back to the caller's places, and the result is the caller's next value.
    fn exit_frame(&mut self, res: Result<Val, Val>) -> R<()> {
        let Some(mut fr) = self.frames.pop() else {
            return Err(self.internal_here());
        };
        self.tasks.truncate(fr.base);
        self.vals.truncate(fr.vbase);
        if fr.counted {
            self.meter.leave();
        }
        if let (Some(call), Some(caller)) = (fr.call, self.frames.last()) {
            let cf = self.prog.funcs.get(caller.func.index());
            let callee = self.prog.funcs.get(fr.func.index());
            if let (Some(cf), Some(callee)) = (cf, callee)
                && let Some(ExprKind::Call { args, .. }) = cf.exprs.get(call.index()).map(|e| &e.kind)
            {
                self.here = cf.exprs.get(call.index()).map_or(self.here, |e| e.span);
                for (param, arg) in callee.params.iter().zip(args) {
                    if let (ParamMode::Inout, Arg::Place(place)) = (param.mode, arg) {
                        let v = fr
                            .locals
                            .get_mut(param.local.index())
                            .map(|v| std::mem::replace(v, Val::Unit))
                            .ok_or_else(|| self.internal_here())?;
                        self.place_put(place, v)?;
                    }
                }
            }
        }
        let (v, failed) = match res {
            Ok(v) => (v, false),
            Err(e) => (e, true),
        };
        if self.frames.is_empty() {
            if let Some(f) = self.prog.funcs.get(fr.func.index()) {
                self.entry_inouts = f
                    .params
                    .iter()
                    .enumerate()
                    .filter(|(_, p)| p.mode == ParamMode::Inout)
                    .map(|(i, p)| {
                        (
                            i,
                            fr.locals
                                .get_mut(p.local.index())
                                .map_or(Val::Unit, |v| std::mem::replace(v, Val::Unit)),
                        )
                    })
                    .collect();
            }
            self.outcome = Some(if failed { Err(v) } else { Ok(v) });
            return Ok(());
        }
        if failed && !fr.try_call {
            return Err(self.internal_here());
        }
        self.failed = failed;
        self.vals.push(v);
        Ok(())
    }

    /// Computes every top-level constant under `budget`, in bench-eval's order, then resets the
    /// counts; a trap in one stops the program with no counts. The host of a compiled program runs
    /// this before its own run, since compiled code takes the constants as values.
    fn init_all_constants(&mut self, budget: Budget) -> Result<(), RunError> {
        // The constants first, in bench-eval's order and under the budget: one that traps stops
        // the program (with no counts, as bench-eval's `Program::new` gives none); the counts
        // start over for the run.
        // While they run, a param reads its build-time value, as bench-eval builds them.
        self.meter.reset(budget);
        self.params.building = true;
        for (cid, init) in &self.prog.inits {
            self.here = SrcSpan::new(0, 0, 0);
            let ran = self.push_frame(*init, Vec::new(), None).and_then(|()| self.run());
            let value = match (ran, self.outcome.take()) {
                (Ok(()), Some(Ok(v))) => v,
                (Err(Flow::Trap(t)), _) => {
                    let t = self.named(*t);
                    self.meter.reset(budget);
                    self.params.building = false;
                    return Err(RunError::Trap(t));
                }
                _ => {
                    self.meter.reset(budget);
                    self.params.building = false;
                    return Err(RunError::Internal(Internal {
                        file: self.here.file,
                        span: self.here.range,
                    }));
                }
            };
            // A param's constant holds a reference to the param, never its record.
            let value = match self.prog.params.iter().find(|p| p.konst == *cid) {
                Some(p) => {
                    self.params.built(p.id, value);
                    self.params.reference(p.id).unwrap_or(Val::Unit)
                }
                None => value,
            };
            if let Some(slot) = self.consts.get_mut(cid.index()) {
                *slot = value;
            }
            self.tasks.clear();
            self.vals.clear();
            self.frames.clear();
        }
        self.params.building = false;
        self.meter.reset(budget);
        Ok(())
    }

    fn run_entry(&mut self, entry: &str, args: Vec<Val>, budget: Budget) -> Result<Outcome, RunError> {
        let Some(at) = self.prog.entries.iter().position(|(n, _)| n == entry) else {
            return Err(RunError::NoSuchFunction(entry.to_string()));
        };
        let id = self.prog.entries[at].1;
        let Some(f) = self.prog.funcs.get(id.index()) else {
            return Err(RunError::NoSuchFunction(entry.to_string()));
        };
        // The arguments a host left off must each have a default (the trailing ones).
        let defaults: Vec<FuncId> = (args.len()..f.params.len())
            .filter_map(|i| self.prog.entry_defaults.get(at)?.get(i).copied().flatten())
            .collect();
        if args.len() > f.params.len() || args.len() + defaults.len() != f.params.len() {
            return Err(RunError::Arity {
                expected: f.params.len(),
                got: args.len(),
            });
        }
        self.init_all_constants(budget)?;
        self.params.building = false;
        self.refresh_params();
        self.meter.reset(budget);
        self.held = None;
        // The arguments the host left off, from their defaults, under the run's budget and
        // before the entry call is charged, as bench-eval's `call_fn` does.
        let mut args = args;
        for d in defaults {
            self.here = SrcSpan::new(0, 0, 0);
            let ran = self.push_frame(d, Vec::new(), None).and_then(|()| self.run());
            match (ran, self.outcome.take()) {
                (Ok(()), Some(Ok(v))) => args.push(v),
                (Err(Flow::Trap(t)), _) => return Err(RunError::Trap(self.named(*t))),
                _ => {
                    return Err(RunError::Internal(Internal {
                        file: self.here.file,
                        span: self.here.range,
                    }));
                }
            }
            self.tasks.clear();
            self.vals.clear();
            self.frames.clear();
        }
        // The entry call's own step and depth are charged at the host's site, as bench-eval does.
        self.here = SrcSpan::new(self.prog.entry_files.get(at).copied().unwrap_or(0), 0, 0);
        let ran = self.push_frame(id, args, None).and_then(|()| self.run());
        match ran {
            Ok(()) => match self.outcome.take() {
                Some(Ok(v)) => Ok(Outcome::Value(v)),
                Some(Err(v)) => Ok(Outcome::Failed(v)),
                None => Err(RunError::Internal(Internal {
                    file: self.here.file,
                    span: self.here.range,
                })),
            },
            Err(Flow::Trap(t)) => Err(RunError::Trap(self.named(*t))),
            Err(Flow::Internal(i)) => Err(RunError::Internal(i)),
            Err(_) => Err(RunError::Internal(Internal {
                file: self.here.file,
                span: self.here.range,
            })),
        }
    }

    /// Each param's constant: a reference carrying the param's value as it is now.
    fn refresh_params(&mut self) {
        for p in &self.prog.params {
            if let (Some(slot), Some(r)) = (self.consts.get_mut(p.konst.index()), self.params.reference(p.id)) {
                *slot = r;
            }
        }
    }

    /// The trap with its function named: by the declaration that holds the span when the checked
    /// program is known, else the IR function that was running (without its type arguments).
    fn named(&self, t: Trap) -> Trap {
        match self.checked {
            Some(c) => t.name_function(c),
            None => {
                let name = self
                    .frames
                    .last()
                    .and_then(|f| self.prog.funcs.get(f.func.index()))
                    .map_or("", |f| f.name.split(['<', '[']).next().unwrap_or(""));
                Trap {
                    function: name.to_string(),
                    ..t
                }
            }
        }
    }
}

impl<T: Tracer> Engine for Interp<'_, T> {
    fn execute(&mut self, entry: &str, args: Vec<Val>, budget: Budget) -> Execution {
        self.meter.reset(budget);
        self.held = None;
        self.tasks.clear();
        self.vals.clear();
        self.frames.clear();
        self.failed = false;
        self.outcome = None;
        self.entry_inouts.clear();
        let result = self.run_entry(entry, args, budget);
        let counts: Counts = self.meter.counts();
        // The frames of a run that stopped are dropped here, not on the next call.
        self.tasks.clear();
        self.vals.clear();
        self.frames.clear();
        Execution { result, counts }
    }

    fn set_param(&mut self, id: bench_rt::ParamId, value: Val) -> bool {
        let done = self.params.set(id, value);
        if done {
            self.refresh_params();
        }
        done
    }
}

impl<T: Tracer> CoreHost for Interp<'_, T> {
    fn charge(&mut self, n: usize, fid: FileId, span: Span) -> R<()> {
        if self.cells_free {
            return Ok(());
        }
        self.meter.charge(n).map_err(|k| self.trap_at(fid, k, span))
    }
    fn guard(&self, n: usize, fid: FileId, span: Span) -> R<()> {
        self.meter.guard(n).map_err(|k| self.trap_at(fid, k, span))
    }
    fn trap_at(&self, fid: FileId, kind: TrapKind, span: Span) -> Flow {
        Flow::Trap(Box::new(Trap::new(kind, fid, span)))
    }
    fn internal(&self, fid: FileId, span: Span) -> Flow {
        Flow::Internal(Internal { file: fid, span })
    }
    /// The core's higher-order functions are not lowered yet, so no primitive calls a function.
    fn call_value(&mut self, _f: &Val, _args: Vec<Val>, site: (FileId, Span)) -> R {
        Err(self.internal(site.0, site.1))
    }
    fn kind(&self, t: TyId) -> &TyKind {
        const ERROR: TyKind = TyKind::Error;
        let k = self.kinds.get(t.0 as usize).unwrap_or(&ERROR);
        match k {
            TyKind::Optional(inner) => self.kinds.get(inner.0 as usize).unwrap_or(&ERROR),
            other => other,
        }
    }
    fn core_name(&self, _d: bench_check::DeclRef) -> String {
        String::new()
    }
    fn first_param_ty(&self, _d: bench_check::DeclRef) -> Option<TyId> {
        None
    }
}
