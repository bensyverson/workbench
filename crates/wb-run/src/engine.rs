//! The engine seam: the run calls a Program's hooks (`clock`, `init`, `step`, `text`) through
//! [`Hooks`], so a build can run them on bench-eval (the tree walker, the reference) or on the IR
//! interpreter, and later on compiled code, with the same record. The engine holds the state and
//! gives back on request its hash and its value; bench-eval stays the build-time engine whatever
//! runs the hooks (constants, a value input's default, the param-rebuild judgment, JSON).

use bench_check::{Checked, DeclRef, TyId};
use bench_eval::{Budget, CheckedRef, Outcome, Program};
use bench_ir::interp::{Interp, Suspended};
use bench_lir::session::{Backend, HookSession};
use bench_rt::{Counts, Engine, ParamId, RunError as EvalError, Val};

/// Which engine runs a Program's hooks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EngineKind {
    /// bench-eval, the tree walker: the reference, and the last of the fallback chain.
    #[default]
    Tree,
    /// The IR interpreter over `bench_ir::lower_program_with`.
    Ir,
    /// The memory LIR on its interpreter: the hooks compiled (as a native test runs them), the
    /// state resident in a session's region and hashed from the layout.
    Lir,
    /// The hooks compiled to wasm by the host's compiler (`RunOptions::compiler`), the state
    /// resident in the module's memory and hashed there.
    Wasm,
    /// The hooks emitted as C, built by the host's compiler and run as a child process
    /// (`RunOptions::c`), the state resident in the child and read out to be hashed.
    C,
}

impl EngineKind {
    pub fn as_str(self) -> &'static str {
        match self {
            EngineKind::Tree => "tree",
            EngineKind::Ir => "ir",
            EngineKind::Lir => "lir",
            EngineKind::Wasm => "wasm",
            EngineKind::C => "c",
        }
    }

    pub fn parse(text: &str) -> Option<EngineKind> {
        match text {
            "tree" => Some(EngineKind::Tree),
            "ir" => Some(EngineKind::Ir),
            "lir" => Some(EngineKind::Lir),
            "wasm" => Some(EngineKind::Wasm),
            "c" => Some(EngineKind::C),
            _ => None,
        }
    }
}

/// The engine a build runs its hooks on: the one asked for, the one in use, and why they differ
/// (the build fell back along the chain: the requested engine, else the IR interpreter, else
/// bench-eval).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EngineUse {
    pub requested: EngineKind,
    pub used: EngineKind,
    pub reason: Option<String>,
}

/// How a hook call ended without its value.
pub(crate) enum Fault {
    /// A trap, or the engine's internal error.
    Run(EvalError),
    /// The engine itself failed (its process crashed or stopped answering), and why.
    Engine(String),
    /// The hook failed, which hooks cannot (`[settle.hook-shapes]`).
    Failed(Val),
}

/// A Program's hooks on one engine, for one build. The engine holds the state `init` gave and
/// each `step` changed; how (a `Val`, or resident in compiled code's memory) is its own. `build` is
/// bench-eval's program for the build: the tree engine runs on it, the others ignore it.
pub(crate) trait Hooks<'a> {
    /// `clock(p)`.
    fn clock(&mut self, build: &mut Program<'_>) -> Result<Val, Fault>;
    /// `init(p)`; the engine then holds the state.
    fn init(&mut self, build: &mut Program<'_>) -> Result<(), Fault>;
    /// `step(state, p, ports...)`: the state becomes the step's, and the other `inout`s' final
    /// values (event outputs, the `Rng`) come back in order. After a fault the state is the one
    /// before the step, or gone (`state()` is `None`): the run then restores it.
    fn step(&mut self, build: &mut Program<'_>, ports: Vec<Val>) -> Result<Vec<Val>, Fault>;
    /// `text(state, p)`.
    fn text(&mut self, build: &mut Program<'_>) -> Result<Val, Fault>;
    /// sha256 of the state's canonical binary form (bench-rt's `state_hash`).
    fn hash(&self) -> Result<[u8; 32], String>;
    /// The state as a value: what `state()`, `text()`, JSON and checkpoints read. `None` only
    /// after a step that faulted and lost it.
    fn state(&self) -> Option<Val>;
    /// Puts `state` in force (a checkpoint restored, a lost state recovered). False when the engine
    /// could not write it (it then holds no state, as after a fault).
    fn set_state(&mut self, state: Val) -> bool;
    /// Sets a top-level param's live value for every later call (`Engine::set_param`).
    fn set_param(&mut self, build: &mut Program<'_>, id: ParamId, value: Val) -> bool;
    /// The `p` of every later call (a target's write). False when the engine could not write it.
    fn set_builder(&mut self, p: &Val) -> bool;
    /// What the last hook call counted.
    fn counts(&self) -> Counts;
}

/// Builds the hooks of the Program `name` on `requested`, falling back along the chain (the IR
/// interpreter, then bench-eval) with the reason kept. `hooks` are the hooks the language has.
#[allow(clippy::too_many_arguments)]
pub(crate) fn hooks_for<'a>(
    requested: EngineKind,
    compiler: Option<crate::run::CompilerRef<'a>>,
    c: Option<&'a dyn Backend>,
    ck: &CheckedRef<'a>,
    build: &Program<'_>,
    name: &str,
    hooks: &[&str],
    budget: Budget,
    state_ty: TyId,
) -> (Box<dyn Hooks<'a> + 'a>, EngineUse) {
    let p = build.program_value(name).cloned().unwrap_or(Val::Unit);
    let language = crate::ports::language_decl(ck, build, name).unwrap_or(DeclRef {
        file: ck.core_file,
        index: 0,
    });
    let tree = |reason| {
        let used = EngineUse {
            requested,
            used: EngineKind::Tree,
            reason,
        };
        let hooks: Box<dyn Hooks<'a> + 'a> = Box::new(TreeHooks {
            ck: ck.clone(),
            language,
            state_ty,
            p: p.clone(),
            state: None,
            counts: Counts::default(),
        });
        (hooks, used)
    };
    // The chain: the engine asked for, then the IR interpreter, then bench-eval, each refusal
    // kept as the reason.
    let mut reason: Option<String> = None;
    if requested == EngineKind::Wasm {
        match compiler {
            None => reason = Some("the host has no compiler to run the hooks with".to_string()),
            Some(c) => match WasmHooks::new(c, ck.clone(), build, name, hooks, budget, state_ty) {
                Ok(h) => {
                    let used = EngineUse {
                        requested,
                        used: EngineKind::Wasm,
                        reason: None,
                    };
                    return (Box::new(h), used);
                }
                Err(why) => reason = Some(format!("the compiler cannot run it: {why}")),
            },
        }
    }
    if requested == EngineKind::C && c.is_none() {
        reason = Some("the host cannot run a child process to run the hooks in".to_string());
    }
    if requested == EngineKind::Lir || (requested == EngineKind::C && c.is_some()) {
        let backend = c.filter(|_| requested == EngineKind::C);
        match ResidentHooks::new(backend, ck.clone(), build, name, hooks, budget, state_ty) {
            Ok(h) => {
                let used = EngineUse {
                    requested,
                    used: requested,
                    reason: None,
                };
                return (Box::new(h), used);
            }
            Err(why) => reason = Some(format!("the compiler cannot run it: {why}")),
        }
    }
    if requested != EngineKind::Tree {
        match IrHooks::new(ck.clone(), build, name, hooks, budget, state_ty) {
            Ok(ir) => {
                let used = EngineUse {
                    requested,
                    used: EngineKind::Ir,
                    reason,
                };
                return (Box::new(ir), used);
            }
            Err(why) => {
                let ir = format!("the IR interpreter cannot run it: {why}");
                reason = Some(match reason {
                    Some(r) => format!("{r}; {ir}"),
                    None => ir,
                });
            }
        }
    }
    tree(reason)
}

fn state_hash(ck: &Checked, ty: TyId, state: Option<&Val>) -> Result<[u8; 32], String> {
    match state {
        Some(v) => bench_rt::binary::state_hash(ck, ty, v).map_err(|e| e.to_string()),
        None => Err("the state was lost by a step that did not finish".to_string()),
    }
}

/// bench-eval's hooks, on the build's own program. The run keeps a count on the state through a
/// step, so a trapped step leaves it as it was (today's behavior, kept as the reference).
struct TreeHooks<'a> {
    ck: CheckedRef<'a>,
    /// The Program's language block: a workbench's files hold several, each with its own hooks.
    language: DeclRef,
    state_ty: TyId,
    p: Val,
    state: Option<Val>,
    counts: Counts,
}

impl<'a> TreeHooks<'a> {
    fn call(&mut self, build: &mut Program<'_>, hook: &str, args: Vec<Val>) -> Result<bench_eval::HookRun, Fault> {
        let r = build.hook_of(self.language, hook, args);
        self.counts = build.counts();
        match r {
            Ok(run) => match run.outcome {
                Outcome::Failed(v) => Err(Fault::Failed(v)),
                Outcome::Value(_) => Ok(run),
            },
            Err(e) => Err(Fault::Run(e)),
        }
    }

    fn value(&mut self, build: &mut Program<'_>, hook: &str, args: Vec<Val>) -> Result<Val, Fault> {
        match self.call(build, hook, args)?.outcome {
            Outcome::Value(v) => Ok(v),
            Outcome::Failed(v) => Err(Fault::Failed(v)),
        }
    }

    fn with_state(&self) -> Val {
        self.state.clone().unwrap_or(Val::Unit)
    }
}

impl<'a> Hooks<'a> for TreeHooks<'a> {
    fn clock(&mut self, build: &mut Program<'_>) -> Result<Val, Fault> {
        let p = self.p.clone();
        self.value(build, "clock", vec![p])
    }

    fn init(&mut self, build: &mut Program<'_>) -> Result<(), Fault> {
        let p = self.p.clone();
        self.state = Some(self.value(build, "init", vec![p])?);
        Ok(())
    }

    fn step(&mut self, build: &mut Program<'_>, ports: Vec<Val>) -> Result<Vec<Val>, Fault> {
        let mut args = vec![self.with_state(), self.p.clone()];
        args.extend(ports);
        let run = self.call(build, "step", args)?;
        let mut inouts = run.inouts.into_iter();
        if let Some(st) = inouts.next() {
            self.state = Some(st);
        }
        Ok(inouts.collect())
    }

    fn text(&mut self, build: &mut Program<'_>) -> Result<Val, Fault> {
        let args = vec![self.with_state(), self.p.clone()];
        self.value(build, "text", args)
    }

    fn hash(&self) -> Result<[u8; 32], String> {
        state_hash(&self.ck, self.state_ty, self.state.as_ref())
    }

    fn state(&self) -> Option<Val> {
        self.state.clone()
    }

    fn set_state(&mut self, state: Val) -> bool {
        self.state = Some(state);
        true
    }

    fn set_param(&mut self, build: &mut Program<'_>, id: ParamId, value: Val) -> bool {
        Engine::set_param(build, id, value)
    }

    fn set_builder(&mut self, p: &Val) -> bool {
        self.p = p.clone();
        true
    }

    fn counts(&self) -> Counts {
        self.counts
    }
}

/// The IR interpreter's hooks: the build's hooks lowered once, with bench-eval's constants, and
/// one interpreter set aside between calls. The state moves into `step` (the engine holds its only
/// count, so a step changes it in place), so a trapped step loses it and the run restores it.
struct IrHooks<'a> {
    ck: CheckedRef<'a>,
    state_ty: TyId,
    ir: bench_ir::Program,
    interp: Option<Suspended>,
    p: Val,
    budget: Budget,
    state: Option<Val>,
    counts: Counts,
}

impl<'a> IrHooks<'a> {
    fn new(
        ck: CheckedRef<'a>,
        build: &Program<'_>,
        name: &str,
        hooks: &[&str],
        budget: Budget,
        state_ty: TyId,
    ) -> Result<IrHooks<'a>, String> {
        let ir = bench_ir::lower_program_with(&ck, name, hooks, build).map_err(|e| e.to_string())?;
        let found = bench_ir::verify(&ir);
        if let Some(f) = found.first() {
            return Err(format!("the lowered program does not verify: {f}"));
        }
        let it = Interp::new(&ir).map_err(|e| format!("{e:?}"))?;
        let p = it.program_value().ok_or("the lowered program holds no Program value")?;
        let interp = Some(it.suspend());
        Ok(IrHooks {
            ck,
            state_ty,
            ir,
            interp,
            p,
            budget,
            state: None,
            counts: Counts::default(),
        })
    }

    /// Runs the entry `hook` and gives its value and its `inout`s' final values, in order.
    fn call(&mut self, hook: &str, args: Vec<Val>) -> Result<(Val, Vec<Val>), Fault> {
        let Some(s) = self.interp.take() else {
            return Err(Fault::Run(EvalError::NoSuchFunction(hook.to_string())));
        };
        let mut it = s.resume(&self.ir, Some(&*self.ck));
        let ex = it.execute(hook, args, self.budget);
        let inouts = it.take_inouts().into_iter().map(|(_, v)| v).collect();
        self.interp = Some(it.suspend());
        self.counts = ex.counts;
        match ex.result {
            Ok(Outcome::Value(v)) => Ok((v, inouts)),
            Ok(Outcome::Failed(v)) => Err(Fault::Failed(v)),
            Err(e) => Err(Fault::Run(e)),
        }
    }
}

impl<'a> Hooks<'a> for IrHooks<'a> {
    fn clock(&mut self, _build: &mut Program<'_>) -> Result<Val, Fault> {
        let p = self.p.clone();
        Ok(self.call("clock", vec![p])?.0)
    }

    fn init(&mut self, _build: &mut Program<'_>) -> Result<(), Fault> {
        let p = self.p.clone();
        self.state = Some(self.call("init", vec![p])?.0);
        Ok(())
    }

    fn step(&mut self, _build: &mut Program<'_>, ports: Vec<Val>) -> Result<Vec<Val>, Fault> {
        let mut args = vec![self.state.take().unwrap_or(Val::Unit), self.p.clone()];
        args.extend(ports);
        let (_, inouts) = self.call("step", args)?;
        let mut inouts = inouts.into_iter();
        self.state = inouts.next();
        Ok(inouts.collect())
    }

    fn text(&mut self, _build: &mut Program<'_>) -> Result<Val, Fault> {
        let args = vec![self.state.clone().unwrap_or(Val::Unit), self.p.clone()];
        Ok(self.call("text", args)?.0)
    }

    fn hash(&self) -> Result<[u8; 32], String> {
        state_hash(&self.ck, self.state_ty, self.state.as_ref())
    }

    fn state(&self) -> Option<Val> {
        self.state.clone()
    }

    fn set_state(&mut self, state: Val) -> bool {
        self.state = Some(state);
        true
    }

    fn set_param(&mut self, _build: &mut Program<'_>, id: ParamId, value: Val) -> bool {
        let Some(s) = self.interp.take() else {
            return false;
        };
        let mut it = s.resume(&self.ir, Some(&*self.ck));
        let done = Engine::set_param(&mut it, id, value);
        self.interp = Some(it.suspend());
        done
    }

    fn set_builder(&mut self, p: &Val) -> bool {
        self.p = p.clone();
        true
    }

    fn counts(&self) -> Counts {
        self.counts
    }
}

/// The hooks on a resident session, the LIR interpreter's (`bench_lir::LirSession`) or a host's
/// [`Backend`]'s: the build's hooks lowered once as entries of one module, `p` and the state kept in
/// the session's region, the state
/// hashed from the layout without a `Val` made, and read out only for a checkpoint or a read. A
/// trap or a throw discards the session; the run's `recover` then writes a base state into a
/// session made again (`set_state`) and steps the kept steps over it.
struct ResidentHooks<'a> {
    /// The host's backend; `None` runs on the LIR interpreter.
    backend: Option<&'a dyn Backend>,
    ck: CheckedRef<'a>,
    state_ty: TyId,
    ir: std::rc::Rc<bench_ir::Program>,
    hooks: Vec<String>,
    /// Replaced when its backend fails (`revive`), from a read as from a call.
    session: std::cell::RefCell<Box<dyn HookSession>>,
    /// How the state in the session was made, to make it again in another.
    since: std::cell::RefCell<Since>,
    /// The live params set so far, written into a session made again.
    params: Vec<(ParamId, Val)>,
    /// The `p` set since the session's lowering, written into a session made again.
    builder: Option<Val>,
    budget: Budget,
    counts: Counts,
}

/// What one step was given: its ports and the live params then.
type StepGiven = (Vec<Val>, Vec<(ParamId, Val)>);

/// What makes a session's state from nothing: `init` or a state written in, then the steps since. Every read of the
/// state makes a new base, so the steps are no more than a run keeps between two of them.
#[derive(Default)]
struct Since {
    /// The state written in or last read; `None` is `init`'s.
    base: Option<Val>,
    made: bool,
    steps: Vec<StepGiven>,
}

fn open_session(
    backend: Option<&dyn Backend>,
    ir: std::rc::Rc<bench_ir::Program>,
    hooks: &[&str],
) -> Result<Box<dyn HookSession>, String> {
    match backend {
        Some(b) => b.open(ir, hooks),
        None => bench_lir::LirSession::open(ir, hooks)
            .map(|s| Box::new(s) as Box<dyn HookSession>)
            .map_err(|e| e.to_string()),
    }
}

impl<'a> ResidentHooks<'a> {
    fn new(
        backend: Option<&'a dyn Backend>,
        ck: CheckedRef<'a>,
        build: &Program<'_>,
        name: &str,
        hooks: &[&str],
        budget: Budget,
        state_ty: TyId,
    ) -> Result<ResidentHooks<'a>, String> {
        let ir = bench_ir::lower_program_with(&ck, name, hooks, build).map_err(|e| e.to_string())?;
        let found = bench_ir::verify(&ir);
        if let Some(f) = found.first() {
            return Err(format!("the lowered program does not verify: {f}"));
        }
        let ir = std::rc::Rc::new(ir);
        let session = open_session(backend, ir.clone(), hooks)?;
        Ok(ResidentHooks {
            backend,
            ck,
            state_ty,
            ir,
            hooks: hooks.iter().map(|h| h.to_string()).collect(),
            session: std::cell::RefCell::new(session),
            since: Default::default(),
            params: Vec::new(),
            builder: None,
            budget,
            counts: Counts::default(),
        })
    }

    /// Runs `hook`; a discarded session is not an engine error to the run, which restores the
    /// state and steps again.
    fn call(&mut self, hook: &str, ports: Vec<Val>) -> Result<bench_lir::session::Done, Fault> {
        use bench_lir::session::CallError;
        let session = self.session.get_mut();
        let called = session.call(hook, ports, self.budget, Some(&*self.ck));
        self.counts = called.counts;
        if called.result.is_err()
            && let Some(why) = session.failure()
        {
            return Err(Fault::Engine(why));
        }
        called.result.map_err(|e| match e {
            CallError::Run(e) => Fault::Run(e),
            CallError::Threw | CallError::Discarded | CallError::Over(_) => {
                Fault::Run(EvalError::Internal(bench_rt::Internal {
                    file: bench_check::FileId(0),
                    span: wb_base::Span::new(0, 0),
                }))
            }
        })
    }

    /// A session made again over the same hooks, for a state to be written into after a discard.
    fn reopen(&mut self) -> bool {
        let Ok(session) = self.open() else {
            return false;
        };
        *self.session.get_mut() = session;
        true
    }

    /// A session over the hooks with the live params set.
    fn open(&self) -> Result<Box<dyn HookSession>, String> {
        let hooks: Vec<&str> = self.hooks.iter().map(String::as_str).collect();
        let mut session = open_session(self.backend, self.ir.clone(), &hooks)?;
        for (id, v) in &self.params {
            session.set_param(*id, v);
        }
        if let Some(p) = &self.builder
            && !session.set_builder(p)
        {
            return Err("the engine could not write the Program's value".to_string());
        }
        Ok(session)
    }

    /// When the backend itself failed (a child process gone between two requests), the state is made again in a
    /// new one, so that no read of it comes back empty. False when the backend did not fail or cannot make it.
    fn revive(&self) -> bool {
        let since = self.since.borrow();
        if self.session.borrow().failure().is_none() || !since.made {
            return false;
        }
        let Ok(mut session) = self.open() else {
            return false;
        };
        let call = |session: &mut Box<dyn HookSession>, hook: &str, ports: Vec<Val>| {
            session.call(hook, ports, self.budget, Some(&*self.ck)).result.is_ok()
        };
        let based = match &since.base {
            Some(state) => session.set_state(state),
            None => call(&mut session, "init", Vec::new()),
        };
        if !based {
            return false;
        }
        for (ports, params) in &since.steps {
            for (id, v) in params {
                session.set_param(*id, v);
            }
            if !call(&mut session, "step", ports.clone()) {
                return false;
            }
        }
        for (id, v) in &self.params {
            session.set_param(*id, v);
        }
        *self.session.borrow_mut() = session;
        true
    }

    /// The failed backend, said as itself rather than as a state that is missing.
    fn lost<T>(&self, why: String) -> Result<T, String> {
        Err(self.session.borrow().failure().unwrap_or(why))
    }
}

impl<'a> Hooks<'a> for ResidentHooks<'a> {
    fn clock(&mut self, _build: &mut Program<'_>) -> Result<Val, Fault> {
        Ok(self.call("clock", Vec::new())?.value)
    }

    fn init(&mut self, _build: &mut Program<'_>) -> Result<(), Fault> {
        self.call("init", Vec::new())?;
        *self.since.get_mut() = Since {
            made: true,
            ..Since::default()
        };
        Ok(())
    }

    fn step(&mut self, _build: &mut Program<'_>, ports: Vec<Val>) -> Result<Vec<Val>, Fault> {
        let given = ports.clone();
        let done = self.call("step", ports)?;
        self.since.get_mut().steps.push((given, self.params.clone()));
        Ok(done.inouts)
    }

    fn text(&mut self, _build: &mut Program<'_>) -> Result<Val, Fault> {
        // `text` is a call, not a read of the state: it can be the first to find a child gone between two
        // requests, after reads answered from held pages succeeded (leaf EVt2aa). Revive and answer once, as
        // `hash` and `state` do, rather than failing the call
        match self.call("text", Vec::new()) {
            Ok(done) => Ok(done.value),
            Err(Fault::Engine(_)) if self.revive() => Ok(self.call("text", Vec::new())?.value),
            Err(fault) => Err(fault),
        }
    }

    fn hash(&self) -> Result<[u8; 32], String> {
        let read = || {
            let session = self.session.borrow();
            if session.discarded() {
                return Err("the state was lost by a step that did not finish".to_string());
            }
            session.hash(&self.ck, self.state_ty)
        };
        match read() {
            Ok(h) => Ok(h),
            Err(why) if self.revive() => read().or_else(|_| self.lost(why)),
            Err(why) => self.lost(why),
        }
    }

    fn state(&self) -> Option<Val> {
        let mut state = self.session.borrow().state();
        if state.is_none() && self.revive() {
            state = self.session.borrow().state();
        }
        if let Some(v) = &state {
            *self.since.borrow_mut() = Since {
                base: Some(v.clone()),
                made: true,
                steps: Vec::new(),
            };
        }
        state
    }

    fn set_state(&mut self, state: Val) -> bool {
        let gone = {
            let session = self.session.get_mut();
            session.discarded() || session.failure().is_some()
        };
        if gone && !self.reopen() {
            return false;
        }
        let mut written = self.session.get_mut().set_state(&state);
        // a child gone unnoticed is only found out by the write: made again, and written once more
        if !written && self.session.get_mut().failure().is_some() && self.reopen() {
            written = self.session.get_mut().set_state(&state);
        }
        if written {
            *self.since.get_mut() = Since {
                base: Some(state),
                made: true,
                steps: Vec::new(),
            };
        }
        written
    }

    fn set_param(&mut self, _build: &mut Program<'_>, id: ParamId, value: Val) -> bool {
        let done = self.session.get_mut().set_param(id, &value);
        if done {
            self.params.retain(|(p, _)| *p != id);
            self.params.push((id, value));
        }
        done
    }

    fn set_builder(&mut self, p: &Val) -> bool {
        // the steps kept for making the state again ran on the value before: the state now is the new base
        self.state();
        self.builder = Some(p.clone());
        let session = self.session.get_mut();
        // a session gone is made again, with this value, when a state is written
        session.discarded() || session.failure().is_some() || session.set_builder(p)
    }

    fn counts(&self) -> Counts {
        self.counts
    }
}

/// The hooks on the page's compiled engine: a session of the host's `Compiler` holds `p` and the
/// state in the module's memory (bench-wasm's README, "Resident sessions"), and a trap or a throw
/// discards it, as on the LIR interpreter. The compiler is the host's, shared (a `RefCell`): it is
/// borrowed for one call at a time, and compiled code reaches it again only through the core's
/// own exports, which do not borrow it.
struct WasmHooks<'a> {
    compiler: &'a std::cell::RefCell<bench_wasm::engine::Compiler>,
    ck: CheckedRef<'a>,
    state_ty: TyId,
    ir: std::rc::Rc<bench_ir::Program>,
    hooks: Vec<String>,
    depth: u32,
    id: bench_wasm::session::SessionId,
    params: Vec<(ParamId, Val)>,
    builder: Option<Val>,
    budget: Budget,
    counts: Counts,
}

impl<'a> WasmHooks<'a> {
    fn new(
        compiler: crate::run::CompilerRef<'a>,
        ck: CheckedRef<'a>,
        build: &Program<'_>,
        name: &str,
        hooks: &[&str],
        budget: Budget,
        state_ty: TyId,
    ) -> Result<WasmHooks<'a>, String> {
        let ir = bench_ir::lower_program_with(&ck, name, hooks, build).map_err(|e| e.to_string())?;
        if let Some(f) = bench_ir::verify(&ir).first() {
            return Err(format!("the lowered program does not verify: {f}"));
        }
        let ir = std::rc::Rc::new(ir);
        let id = {
            let mut k = compiler.0.borrow_mut();
            close_deferred(compiler.0, &mut k);
            k.session_open(ir.clone(), hooks, budget.depth)
                .map_err(|why| why.to_string())?
        };
        Ok(WasmHooks {
            compiler: compiler.0,
            ck,
            state_ty,
            ir,
            hooks: hooks.iter().map(|h| h.to_string()).collect(),
            depth: budget.depth,
            id,
            params: Vec::new(),
            builder: None,
            budget,
            counts: Counts::default(),
        })
    }

    fn call(&mut self, hook: &str, ports: Vec<Val>) -> Result<bench_lir::session::Done, Fault> {
        use bench_lir::session::CallError;
        let called = self
            .compiler
            .borrow_mut()
            .session_call(self.id, hook, ports, self.budget, Some(&*self.ck));
        self.counts = called.counts;
        called.result.map_err(|e| match e {
            CallError::Run(e) => Fault::Run(e),
            CallError::Threw | CallError::Discarded | CallError::Over(_) => {
                Fault::Run(EvalError::Internal(bench_rt::Internal {
                    file: bench_check::FileId(0),
                    span: wb_base::Span::new(0, 0),
                }))
            }
        })
    }

    /// A session made again over the same hooks, for a state to be written into after a discard.
    fn reopen(&mut self) -> bool {
        let hooks: Vec<&str> = self.hooks.iter().map(String::as_str).collect();
        let mut k = self.compiler.borrow_mut();
        k.session_close(self.id);
        let Ok(id) = k.session_open(self.ir.clone(), &hooks, self.depth) else {
            return false;
        };
        self.id = id;
        for (p, v) in &self.params {
            k.session_set_param(id, *p, v);
        }
        self.builder.as_ref().is_none_or(|p| k.session_set_builder(id, p))
    }
}

thread_local! {
    /// Sessions whose hooks dropped while the host held their compiler borrowed (a panic unwinding
    /// through a host call): the compiler's address and the session, closed at its next use.
    static DEFERRED_CLOSES: std::cell::RefCell<Vec<(usize, bench_wasm::session::SessionId)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// Closes the sessions a drop could not, now that `k` (the compiler at `at`) is borrowed.
fn close_deferred(at: &std::cell::RefCell<bench_wasm::engine::Compiler>, k: &mut bench_wasm::engine::Compiler) {
    let key = std::ptr::from_ref(at) as usize;
    let mine: Vec<_> = DEFERRED_CLOSES.with(|d| {
        let mut d = d.borrow_mut();
        let (mine, rest) = d.drain(..).partition(|(c, _)| *c == key);
        *d = rest;
        mine
    });
    for (_, id) in mine {
        k.session_close(id);
    }
}

impl Drop for WasmHooks<'_> {
    fn drop(&mut self) {
        match self.compiler.try_borrow_mut() {
            Ok(mut k) => {
                k.session_close(self.id);
                close_deferred(self.compiler, &mut k);
            }
            Err(_) => {
                let key = std::ptr::from_ref(self.compiler) as usize;
                DEFERRED_CLOSES.with(|d| d.borrow_mut().push((key, self.id)));
            }
        }
    }
}

impl<'a> Hooks<'a> for WasmHooks<'a> {
    fn clock(&mut self, _build: &mut Program<'_>) -> Result<Val, Fault> {
        Ok(self.call("clock", Vec::new())?.value)
    }

    fn init(&mut self, _build: &mut Program<'_>) -> Result<(), Fault> {
        self.call("init", Vec::new())?;
        Ok(())
    }

    fn step(&mut self, _build: &mut Program<'_>, ports: Vec<Val>) -> Result<Vec<Val>, Fault> {
        Ok(self.call("step", ports)?.inouts)
    }

    fn text(&mut self, _build: &mut Program<'_>) -> Result<Val, Fault> {
        Ok(self.call("text", Vec::new())?.value)
    }

    fn hash(&self) -> Result<[u8; 32], String> {
        let k = self.compiler.borrow();
        if k.session_discarded(self.id) {
            return Err("the state was lost by a step that did not finish".to_string());
        }
        k.session_hash(self.id, &self.ck, self.state_ty)
    }

    fn state(&self) -> Option<Val> {
        self.compiler.borrow().session_state(self.id)
    }

    fn set_state(&mut self, state: Val) -> bool {
        let discarded = self.compiler.borrow().session_discarded(self.id);
        if discarded && !self.reopen() {
            return false;
        }
        self.compiler.borrow_mut().session_set_state(self.id, &state)
    }

    fn set_param(&mut self, _build: &mut Program<'_>, id: ParamId, value: Val) -> bool {
        let done = self.compiler.borrow_mut().session_set_param(self.id, id, &value);
        if done {
            self.params.retain(|(p, _)| *p != id);
            self.params.push((id, value));
        }
        done
    }

    fn set_builder(&mut self, p: &Val) -> bool {
        self.builder = Some(p.clone());
        let discarded = self.compiler.borrow().session_discarded(self.id);
        discarded || self.compiler.borrow_mut().session_set_builder(self.id, p)
    }

    fn counts(&self) -> Counts {
        self.counts
    }
}
