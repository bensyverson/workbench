//! The engine seam: the run calls a Program's hooks (`clock`, `init`, `step`, `text`) through
//! [`Hooks`], so a build can run them on bench-eval (the tree walker, the reference) or on the IR
//! interpreter, and later on compiled code, with the same record. The engine holds the state and
//! gives back on request its hash and its value; bench-eval stays the build-time engine whatever
//! runs the hooks (constants, a value input's default, the param-rebuild judgment, JSON).

use bench_check::{Checked, DeclRef, TyId};
use bench_eval::{Budget, CheckedRef, Outcome, Program};
use bench_ir::interp::{Interp, Suspended};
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
}

impl EngineKind {
    pub fn as_str(self) -> &'static str {
        match self {
            EngineKind::Tree => "tree",
            EngineKind::Ir => "ir",
            EngineKind::Lir => "lir",
            EngineKind::Wasm => "wasm",
        }
    }

    pub fn parse(text: &str) -> Option<EngineKind> {
        match text {
            "tree" => Some(EngineKind::Tree),
            "ir" => Some(EngineKind::Ir),
            "lir" => Some(EngineKind::Lir),
            "wasm" => Some(EngineKind::Wasm),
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
    /// What the last hook call counted.
    fn counts(&self) -> Counts;
}

/// Builds the hooks of the Program `name` on `requested`, falling back along the chain (the IR
/// interpreter, then bench-eval) with the reason kept. `hooks` are the hooks the language has.
#[allow(clippy::too_many_arguments)]
pub(crate) fn hooks_for<'a>(
    requested: EngineKind,
    compiler: Option<crate::run::CompilerRef<'a>>,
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
    if requested == EngineKind::Lir {
        match LirHooks::new(ck.clone(), build, name, hooks, budget, state_ty) {
            Ok(h) => {
                let used = EngineUse {
                    requested,
                    used: EngineKind::Lir,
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

    fn counts(&self) -> Counts {
        self.counts
    }
}

/// The hooks on the LIR interpreter, state resident: the build's hooks lowered once as entries of
/// one module, `p` and the state kept in a session's region (`bench_lir::LirSession`), the state
/// hashed from the layout without a `Val` made, and read out only for a checkpoint or a read. A
/// trap or a throw discards the session; the run's `recover` then writes a base state into a
/// session made again (`set_state`) and steps the kept steps over it.
struct LirHooks<'a> {
    ck: CheckedRef<'a>,
    state_ty: TyId,
    ir: std::rc::Rc<bench_ir::Program>,
    hooks: Vec<String>,
    session: bench_lir::LirSession,
    /// The live params set so far, written into a session made again.
    params: Vec<(ParamId, Val)>,
    budget: Budget,
    counts: Counts,
}

impl<'a> LirHooks<'a> {
    fn new(
        ck: CheckedRef<'a>,
        build: &Program<'_>,
        name: &str,
        hooks: &[&str],
        budget: Budget,
        state_ty: TyId,
    ) -> Result<LirHooks<'a>, String> {
        let ir = bench_ir::lower_program_with(&ck, name, hooks, build).map_err(|e| e.to_string())?;
        let found = bench_ir::verify(&ir);
        if let Some(f) = found.first() {
            return Err(format!("the lowered program does not verify: {f}"));
        }
        let ir = std::rc::Rc::new(ir);
        let session = bench_lir::LirSession::open(ir.clone(), hooks).map_err(|e| e.to_string())?;
        Ok(LirHooks {
            ck,
            state_ty,
            ir,
            hooks: hooks.iter().map(|h| h.to_string()).collect(),
            session,
            params: Vec::new(),
            budget,
            counts: Counts::default(),
        })
    }

    /// Runs `hook`; a discarded session is not an engine error to the run, which restores the
    /// state and steps again.
    fn call(&mut self, hook: &str, ports: Vec<Val>) -> Result<bench_lir::session::Done, Fault> {
        use bench_lir::session::CallError;
        let called = self.session.call(hook, ports, self.budget, Some(&*self.ck));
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
        let Ok(session) = bench_lir::LirSession::open(self.ir.clone(), &hooks) else {
            return false;
        };
        self.session = session;
        for (id, v) in &self.params {
            self.session.set_param(*id, v);
        }
        true
    }
}

impl<'a> Hooks<'a> for LirHooks<'a> {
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
        if self.session.discarded() {
            return Err("the state was lost by a step that did not finish".to_string());
        }
        self.session.hash(&self.ck, self.state_ty)
    }

    fn state(&self) -> Option<Val> {
        self.session.state()
    }

    fn set_state(&mut self, state: Val) -> bool {
        if self.session.discarded() && !self.reopen() {
            return false;
        }
        self.session.set_state(&state)
    }

    fn set_param(&mut self, _build: &mut Program<'_>, id: ParamId, value: Val) -> bool {
        let done = self.session.set_param(id, &value);
        if done {
            self.params.retain(|(p, _)| *p != id);
            self.params.push((id, value));
        }
        done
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
        true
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

    fn counts(&self) -> Counts {
        self.counts
    }
}
