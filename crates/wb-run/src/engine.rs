//! The engine seam: the run calls a Program's hooks (`clock`, `init`, `step`, `text`) through
//! [`Hooks`], so a build can run them on bench-eval (the tree walker, the reference) or on the IR
//! interpreter, and later on compiled code, with the same record. The engine holds the state and
//! gives back on request its hash and its value; bench-eval stays the build-time engine whatever
//! runs the hooks (constants, a value input's default, the param-rebuild judgment, JSON).

use bench_check::{Checked, DeclRef, TyId};
use bench_eval::{Budget, Outcome, Program};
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
}

impl EngineKind {
    pub fn as_str(self) -> &'static str {
        match self {
            EngineKind::Tree => "tree",
            EngineKind::Ir => "ir",
        }
    }

    pub fn parse(text: &str) -> Option<EngineKind> {
        match text {
            "tree" => Some(EngineKind::Tree),
            "ir" => Some(EngineKind::Ir),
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
    fn clock(&mut self, build: &mut Program<'a>) -> Result<Val, Fault>;
    /// `init(p)`; the engine then holds the state.
    fn init(&mut self, build: &mut Program<'a>) -> Result<(), Fault>;
    /// `step(state, p, ports...)`: the state becomes the step's, and the other `inout`s' final
    /// values (event outputs, the `Rng`) come back in order. After a fault the state is the one
    /// before the step, or gone (`state()` is `None`): the run then restores it.
    fn step(&mut self, build: &mut Program<'a>, ports: Vec<Val>) -> Result<Vec<Val>, Fault>;
    /// `text(state, p)`.
    fn text(&mut self, build: &mut Program<'a>) -> Result<Val, Fault>;
    /// sha256 of the state's canonical binary form (bench-rt's `state_hash`).
    fn hash(&self) -> Result<[u8; 32], String>;
    /// The state as a value: what `state()`, `text()`, JSON and checkpoints read. `None` only
    /// after a step that faulted and lost it.
    fn state(&self) -> Option<Val>;
    /// Puts `state` in force (a checkpoint restored, a lost state recovered).
    fn set_state(&mut self, state: Val);
    /// Sets a top-level param's live value for every later call (`Engine::set_param`).
    fn set_param(&mut self, build: &mut Program<'a>, id: ParamId, value: Val) -> bool;
    /// What the last hook call counted.
    fn counts(&self) -> Counts;
}

/// Builds the hooks of the Program `name` on `requested`, falling back along the chain (the IR
/// interpreter, then bench-eval) with the reason kept. `hooks` are the hooks the language has.
pub(crate) fn hooks_for<'a>(
    requested: EngineKind,
    ck: &'a Checked,
    build: &Program<'a>,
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
            ck,
            language,
            state_ty,
            p: p.clone(),
            state: None,
            counts: Counts::default(),
        });
        (hooks, used)
    };
    match requested {
        EngineKind::Tree => tree(None),
        EngineKind::Ir => match IrHooks::new(ck, build, name, hooks, budget, state_ty) {
            Ok(ir) => (
                Box::new(ir),
                EngineUse {
                    requested,
                    used: EngineKind::Ir,
                    reason: None,
                },
            ),
            Err(why) => tree(Some(format!("the IR interpreter cannot run it: {why}"))),
        },
    }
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
    ck: &'a Checked,
    /// The Program's language block: a workbench's files hold several, each with its own hooks.
    language: DeclRef,
    state_ty: TyId,
    p: Val,
    state: Option<Val>,
    counts: Counts,
}

impl<'a> TreeHooks<'a> {
    fn call(&mut self, build: &mut Program<'a>, hook: &str, args: Vec<Val>) -> Result<bench_eval::HookRun, Fault> {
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

    fn value(&mut self, build: &mut Program<'a>, hook: &str, args: Vec<Val>) -> Result<Val, Fault> {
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
    fn clock(&mut self, build: &mut Program<'a>) -> Result<Val, Fault> {
        let p = self.p.clone();
        self.value(build, "clock", vec![p])
    }

    fn init(&mut self, build: &mut Program<'a>) -> Result<(), Fault> {
        let p = self.p.clone();
        self.state = Some(self.value(build, "init", vec![p])?);
        Ok(())
    }

    fn step(&mut self, build: &mut Program<'a>, ports: Vec<Val>) -> Result<Vec<Val>, Fault> {
        let mut args = vec![self.with_state(), self.p.clone()];
        args.extend(ports);
        let run = self.call(build, "step", args)?;
        let mut inouts = run.inouts.into_iter();
        if let Some(st) = inouts.next() {
            self.state = Some(st);
        }
        Ok(inouts.collect())
    }

    fn text(&mut self, build: &mut Program<'a>) -> Result<Val, Fault> {
        let args = vec![self.with_state(), self.p.clone()];
        self.value(build, "text", args)
    }

    fn hash(&self) -> Result<[u8; 32], String> {
        state_hash(self.ck, self.state_ty, self.state.as_ref())
    }

    fn state(&self) -> Option<Val> {
        self.state.clone()
    }

    fn set_state(&mut self, state: Val) {
        self.state = Some(state);
    }

    fn set_param(&mut self, build: &mut Program<'a>, id: ParamId, value: Val) -> bool {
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
    ck: &'a Checked,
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
        ck: &'a Checked,
        build: &Program<'a>,
        name: &str,
        hooks: &[&str],
        budget: Budget,
        state_ty: TyId,
    ) -> Result<IrHooks<'a>, String> {
        let ir = bench_ir::lower_program_with(ck, name, hooks, build).map_err(|e| e.to_string())?;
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
        let mut it = s.resume(&self.ir, Some(self.ck));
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
    fn clock(&mut self, _build: &mut Program<'a>) -> Result<Val, Fault> {
        let p = self.p.clone();
        Ok(self.call("clock", vec![p])?.0)
    }

    fn init(&mut self, _build: &mut Program<'a>) -> Result<(), Fault> {
        let p = self.p.clone();
        self.state = Some(self.call("init", vec![p])?.0);
        Ok(())
    }

    fn step(&mut self, _build: &mut Program<'a>, ports: Vec<Val>) -> Result<Vec<Val>, Fault> {
        let mut args = vec![self.state.take().unwrap_or(Val::Unit), self.p.clone()];
        args.extend(ports);
        let (_, inouts) = self.call("step", args)?;
        let mut inouts = inouts.into_iter();
        self.state = inouts.next();
        Ok(inouts.collect())
    }

    fn text(&mut self, _build: &mut Program<'a>) -> Result<Val, Fault> {
        let args = vec![self.state.clone().unwrap_or(Val::Unit), self.p.clone()];
        Ok(self.call("text", args)?.0)
    }

    fn hash(&self) -> Result<[u8; 32], String> {
        state_hash(self.ck, self.state_ty, self.state.as_ref())
    }

    fn state(&self) -> Option<Val> {
        self.state.clone()
    }

    fn set_state(&mut self, state: Val) {
        self.state = Some(state);
    }

    fn set_param(&mut self, _build: &mut Program<'a>, id: ParamId, value: Val) -> bool {
        let Some(s) = self.interp.take() else {
            return false;
        };
        let mut it = s.resume(&self.ir, Some(self.ck));
        let done = Engine::set_param(&mut it, id, value);
        self.interp = Some(it.suspend());
        done
    }

    fn counts(&self) -> Counts {
        self.counts
    }
}
