#![doc = include_str!("../README.md")]

mod build;
mod build_count;
mod call;
mod chain;
mod eval;
mod files;
mod held;
mod interp;
pub mod json;
mod nametype;
mod param_range;
mod path;
mod place;
mod site;
mod stmt;
mod target;
mod ui;
mod writeback;

pub use bench_rt::{
    Budget, Counts, Engine, Execution, HostCalls, Internal, NATIVE_STACK_CAP, Outcome, RunError, Trap, TrapKind,
    WASM_STACK_BYTES, default_stack_bytes,
};
pub use bench_rt::{FuncVal, Key, ParamId, Rec, Val, same_value_zero, val_cmp, val_eq};
pub use bench_rt::{fmt, value};
pub use build::{BuildError, Built, HookRun, Level, Problem, find_programs};
pub use build_count::builds_on_this_thread;
pub use held::{CheckedRef, HeldProgram};
pub use target::TargetError;
pub use ui::{ControlDecl, ControlTarget, LabelTrap, PageTree, UiItem};
pub use writeback::{Literal, WriteRefusal, Written, join_inserts};

use bench_check::{Checked, DeclInfo, DeclRef, FileId};
use bench_rt::Flow;
use bench_syntax::ast::Decl;
use interp::{Frame, Machine};
use wb_base::Span;

/// A checked program ready to run: its constants are computed once, here, before anything runs
/// (`[lines.constants]`).
///
/// The interpreter owns its stack. A call (`Engine::execute`, `call`) runs itself on a thread
/// sized from its budget (`Budget::stack_bytes`), so a caller on a 2 MiB test thread cannot
/// overflow it; a program nested past the budget's depth traps `depth` instead. A wasm build has
/// no threads and runs on the link-time stack (`WASM_STACK_BYTES`).
pub struct Program<'a> {
    m: Machine<'a>,
    /// A stack the host declared in `with_stack`, which replaces the budget's own.
    declared: Option<usize>,
    /// The budget the program was built with: what `call` runs under.
    budget: Budget,
    /// The Programs, by name: top-level `pub let`s of a language's root builder.
    programs: Vec<(String, DeclRef)>,
}

fn run_error(f: Flow) -> RunError {
    match f {
        Flow::Trap(t) => RunError::Trap(*t),
        Flow::Internal(i) => RunError::Internal(i),
        _ => RunError::NotChecked,
    }
}

/// Runs `f` on a new thread with a `bytes` stack and gives what it returns. A panic in `f` is
/// passed on. For a caller who needs a stack of its own size around plain values (a test of a
/// deep value, say); a `Program` does this by itself.
///
/// It is also how a host runs a whole session on one big stack: a `Program` call made on this
/// thread runs in place while the stack has what the call needs left (`with_stack`), instead of
/// on a thread of its own. Give it `NATIVE_STACK_CAP` plus some headroom (`wb` gives 64 MiB) for
/// the largest call and the host's own frames; a call that does not fit still gets its own thread.
#[cfg(not(target_family = "wasm"))]
pub fn run_on_stack<T: Send + 'static>(bytes: usize, f: impl FnOnce() -> T + Send + 'static) -> T {
    let spawned = std::thread::Builder::new().stack_size(bytes).spawn(move || {
        SESSION.set(Some(Session {
            base: interp::stack_here(),
            bytes,
        }));
        f()
    });
    match spawned.expect("a thread for the interpreter").join() {
        Ok(v) => v,
        Err(panic) => std::panic::resume_unwind(panic),
    }
}

/// A thread `run_on_stack` made: where its stack began and how big it is.
#[cfg(not(target_family = "wasm"))]
#[derive(Clone, Copy)]
struct Session {
    base: usize,
    bytes: usize,
}

#[cfg(not(target_family = "wasm"))]
thread_local! {
    /// Set only on a thread `run_on_stack` made, so a caller on any other thread, whose stack
    /// size is unknown, always gets a thread of its own.
    static SESSION: std::cell::Cell<Option<Session>> = const { std::cell::Cell::new(None) };
}

/// True when the calling thread is a `run_on_stack` one with `bytes` of stack left, plus the
/// margin for the thread's own frames below the base.
#[cfg(not(target_family = "wasm"))]
fn room_here(bytes: usize) -> bool {
    const MARGIN: usize = 1 << 20;
    SESSION.get().is_some_and(|s| {
        let used = s.base.abs_diff(interp::stack_here());
        s.bytes.saturating_sub(used) >= bytes.saturating_add(MARGIN)
    })
}

/// Moves a value to another thread that is joined before the first one runs again.
#[cfg(not(target_family = "wasm"))]
struct Lent<T>(T);

// SAFETY: a `Lent` crosses to a scoped thread that the lending thread joins before it touches
// anything again, so the `Rc`s inside (not `Send`) are never used by two threads at once, and
// the join orders every non-atomic count update before the lender's next one.
#[cfg(not(target_family = "wasm"))]
#[allow(unsafe_code)]
unsafe impl<T> Send for Lent<T> {}

/// Runs `f` with a stack of `bytes`: in place when the calling thread is a `run_on_stack` one with
/// that much left, else on a thread of that size natively, and in place in wasm (whose stack is
/// the link-time one). The machine measures its stack from where the call starts, so a call in
/// place traps `depth` where a call on its own thread does. `f` borrows the program and its values, which are not `Send`;
/// the calling thread waits for it, so none is ever used by two threads at once.
fn with_stack<T>(bytes: usize, f: impl FnOnce() -> T) -> T {
    #[cfg(target_family = "wasm")]
    {
        let _ = bytes;
        f()
    }
    #[cfg(not(target_family = "wasm"))]
    {
        if room_here(bytes) {
            return f();
        }
        let f = Lent(f);
        let done = std::thread::scope(|scope| {
            let spawned = std::thread::Builder::new()
                .stack_size(bytes)
                .spawn_scoped(scope, move || {
                    let f = f;
                    Lent((f.0)())
                });
            match spawned.expect("a thread for the interpreter").join() {
                Ok(v) => v,
                Err(panic) => std::panic::resume_unwind(panic),
            }
        });
        done.0
    }
}

/// A function's parameters, return type and failure type, for a host that converts values.
#[derive(Clone, Debug)]
pub struct Signature {
    pub params: Vec<(String, bench_check::TyId)>,
    pub ret: bench_check::TyId,
    pub fails: bench_check::Fails,
    /// How many parameters have no default (the fewest arguments a call needs).
    pub required: usize,
}

/// A field or parameter default, run as the language runs it (constants computed first).
pub(crate) fn run_default(ck: &Checked, d: DeclRef, e: bench_syntax::ast::ExprId) -> Result<Val, RunError> {
    let mut p = Program::new(ck, Budget::default())?;
    let bytes = p.stack_bytes();
    let r = with_stack(bytes, || {
        p.m.reset(Budget::default());
        p.m.set_stack_bytes(bytes);
        p.m.eval_default(d, e).map_err(run_error)
    });
    r.map_err(|e| p.named(e))
}

impl<'a> Program<'a> {
    /// The checked program it runs.
    pub fn checked(&self) -> &'a Checked {
        self.m.ck
    }

    /// The value of the entry program's constant `d`, as computed once when the program was
    /// built (a constant that traps never gets here: `new` refuses the program). `None` for a
    /// declaration that is not a constant of the checked files, and for the core's constants,
    /// which are not run.
    pub fn constant_value(&self, d: DeclRef) -> Option<&Val> {
        self.m.consts.get(&d)
    }

    /// Every constant of the checked files with its declaration, in no order.
    pub fn constants(&self) -> impl Iterator<Item = (bench_check::DeclRef, &bench_rt::value::Val)> {
        self.m.consts.iter().map(|(d, v)| (*d, v))
    }

    /// The value of every constant of the checked files, in no order.
    pub fn constant_values(&self) -> impl Iterator<Item = &bench_rt::value::Val> {
        self.m.consts.values()
    }

    /// Which top-level params each constant's computation read the value of while the program was
    /// built, as `(the constant's let, the param's let)` pairs: every read that ran, through the
    /// functions the constant called and the records and references it held. A constant whose
    /// computation never read a param's value does not depend on it, whatever value the param
    /// takes (the reads that run are the same until the first one), so moving the param leaves the
    /// constant as it is; a constant in this list is one `wb-run` computes again.
    pub fn param_reads(&self) -> Vec<(DeclRef, DeclRef)> {
        self.m
            .param_reads
            .iter()
            .filter_map(|(c, pid)| Some((*c, *self.m.ck.const_order.get(*pid)?)))
            .collect()
    }

    /// Sets a top-level param's live value (`[param.id]`): a param is an id of a value the host
    /// owns, so every later read of the `let` (a lambda's, a hook's) reads `value`. Constants
    /// computed from it at build time keep what they were built with. `false`, and nothing
    /// changes, unless `d` is a constant holding a `Param` record and `value` is one of its type.
    pub fn set_param(&mut self, d: DeclRef, value: Val) -> bool {
        let same_kind = match (self.m.consts.get(&d), &value) {
            (Some(Val::Record(old)), Val::Record(new)) => {
                old.accepts_param(new)
                    && old.decl.file == self.m.ck.core_file
                    && matches!(self.m.decl(old.decl).head().name.as_str(), "ParamF64" | "ParamInt")
            }
            _ => false,
        };
        if same_kind {
            // A reference to the param (a Param held in a field) resolves through `consts`, so it
            // reads this value too; the reference a read of the `let` gives carries a fresh copy.
            if let (Some(Val::Param(id, _)), Val::Record(new)) = (self.m.param_refs.get(&d), &value) {
                let made = Val::Param(*id, new.clone());
                self.m.param_refs.insert(d, made);
            }
            self.m.consts.insert(d, value);
        }
        same_kind
    }

    /// Whether the Program `program` declared `text` as a name of the kind `kind` at build time
    /// (`[name.kind]`): what a host reading a name from JSON checks it against.
    pub fn declares_name(&self, program: &str, kind: DeclRef, text: &str) -> bool {
        self.m
            .declared_names
            .get(&(kind, text.to_string()))
            .is_some_and(|ps| ps.iter().any(|p| p.as_str() == program))
    }

    /// A value of type `ty` from JSON (`json::json_to_val`), where a name of a kind a Program
    /// declares reads when `program` declared it.
    pub fn json_to_val(&self, program: &str, ty: bench_check::TyId, j: &wb_base::Value) -> Result<Val, String> {
        let ck = self.m.ck;
        bench_rt::json::json_to_val_names(
            ck,
            ty,
            j,
            &mut |decl, e| run_default(ck, decl, e).map_err(|e| format!("{e:?}")),
            &mut |kind, text| self.declares_name(program, kind, text),
        )
    }

    /// A field's or parameter's default expression `e`, declared in `d`'s file, run on this
    /// program (its constants as they stand): a host filling a `step` value input nothing set.
    pub fn default_value(&mut self, d: DeclRef, e: bench_syntax::ast::ExprId) -> Result<Val, RunError> {
        let budget = self.budget;
        let bytes = self.stack_bytes();
        let r = with_stack(bytes, || {
            self.m.reset(budget);
            self.m.set_stack_bytes(bytes);
            self.m.eval_default(d, e).map_err(run_error)
        });
        r.map_err(|e| self.named(e))
    }

    /// The parameters (name and type) and return type of the entry file's function `name`.
    pub fn signature(&self, name: &str) -> Option<Signature> {
        let ck = self.m.ck;
        let index = ck
            .file(FileId(0))
            .parsed
            .file
            .decls
            .iter()
            .position(|d| matches!(d, Decl::Fn(f) if f.head.name == name))?;
        let d = DeclRef {
            file: FileId(0),
            index: index as u32,
        };
        match ck.decl(d)? {
            DeclInfo::Fn(sig) => Some(Signature {
                params: sig.params.iter().map(|p| (p.name.clone(), p.ty)).collect(),
                ret: sig.ret,
                fails: sig.fails,
                required: sig.params.iter().filter(|p| !p.has_default).count(),
            }),
            _ => None,
        }
    }

    /// The names of the entry file's functions, in the order written.
    pub fn functions(&self) -> Vec<String> {
        let file = self.m.ck.file(FileId(0));
        file.parsed
            .file
            .decls
            .iter()
            .filter_map(|d| match d {
                Decl::Fn(f) => Some(f.head.name.clone()),
                _ => None,
            })
            .collect()
    }

    /// The stack a call runs on: what the host declared, else what the budget needs.
    fn stack_bytes(&self) -> usize {
        self.declared
            .unwrap_or_else(|| default_stack_bytes(&self.m.meter.budget))
    }

    /// Names the function in a trap leaving the run.
    fn named(&self, e: RunError) -> RunError {
        match e {
            RunError::Trap(t) => RunError::Trap(t.name_function(self.m.ck)),
            other => other,
        }
    }

    /// Gives the program the host that answers the functions it added to the core file (`HostCalls`).
    pub fn set_host(&mut self, host: std::rc::Rc<dyn HostCalls + 'a>) {
        self.m.host = Some(host);
    }

    /// Refuses a program that has findings; a constant that traps stops the program here. The
    /// constants run on a stack of their own, sized from `budget`.
    pub fn new(checked: &'a Checked, budget: Budget) -> Result<Program<'a>, RunError> {
        Program::start(checked, budget, None, &[])
    }

    /// Like `new`, with each param in `params` (a `let` holding a `ParamF64` or `ParamInt`) taking
    /// the number given (`Val::F64` or `Val::Int`) in place of its source's, as the constants
    /// computed from it are built, so they read it. Anything else in `params` is ignored.
    pub fn new_with_params(
        checked: &'a Checked,
        budget: Budget,
        params: &[(DeclRef, Val)],
    ) -> Result<Program<'a>, RunError> {
        Program::start(checked, budget, None, params)
    }

    /// Like `new`, for a host that declares its stack: a wasm host whose link-time stack is not
    /// `WASM_STACK_BYTES`, or a test that wants a small one. A native build runs on a thread of
    /// `stack_bytes`; a program nested too deep for it traps `depth` before it overflows.
    pub fn with_stack(checked: &'a Checked, budget: Budget, stack_bytes: usize) -> Result<Program<'a>, RunError> {
        Program::start(checked, budget, Some(stack_bytes), &[])
    }

    fn start(
        checked: &'a Checked,
        budget: Budget,
        declared: Option<usize>,
        params: &[(DeclRef, Val)],
    ) -> Result<Program<'a>, RunError> {
        if !checked.ok() {
            return Err(RunError::NotChecked);
        }
        build_count::note_build();
        let mut p = Program {
            m: Machine::new(checked, budget),
            declared,
            budget,
            programs: build::find_programs(checked),
        };
        let bytes = p.stack_bytes();
        let ran = with_stack(bytes, || {
            p.m.reset(budget);
            p.m.set_stack_bytes(bytes);
            for d in &checked.const_order {
                if matches!(p.m.decl(*d), Decl::File { .. }) {
                    p.m.build_file(*d)?;
                    continue;
                }
                let Decl::Const { value, .. } = p.m.decl(*d) else {
                    continue;
                };
                let mut fr = Frame::new(checked, d.file, p.m.nlocals(*d));
                p.m.building = Some(std::rc::Rc::new(p.m.decl(*d).head().name.clone()));
                p.m.building_decl = Some(*d);
                let mut v = p.m.eval(&mut fr, *value).map_err(run_error)?;
                if let (Some((_, n)), Val::Record(old)) = (params.iter().find(|(o, _)| o == d), &v)
                    && matches!(n, Val::F64(_) | Val::Int(_))
                    && old.decl.file == checked.core_file
                    && matches!(p.m.decl(old.decl).head().name.as_str(), "ParamF64" | "ParamInt")
                {
                    v = Val::Record(std::rc::Rc::new(Rec {
                        decl: old.decl,
                        index: 0,
                        fields: vec![n.clone()],
                    }));
                }
                // A top-level param: a read of its `let` is a reference to it, so a Param stored
                // in a field is an id and not a copy (native definitions design, rule 4).
                if let Val::Record(r) = &v
                    && r.decl.file == checked.core_file
                    && matches!(p.m.decl(r.decl).head().name.as_str(), "ParamF64" | "ParamInt")
                    && let Some(pos) = checked.const_order.iter().position(|c| c == d)
                {
                    let made = Val::Param(bench_rt::ParamId(pos as u32), r.clone());
                    p.m.param_refs.insert(*d, made);
                }
                p.m.consts.insert(*d, v);
            }
            p.m.building = None;
            p.m.building_decl = None;
            Ok(())
        });
        ran.map_err(|e| p.named(e))?;
        Ok(p)
    }

    /// `<n>.entry` of the name `name` of the data kind `kind` (`[dataname.entry]`): the value the
    /// program's own `.entry` reads, for a host that holds the entries as data.
    pub fn name_entry_value(&self, kind: DeclRef, name: &str) -> Option<Val> {
        self.m.name_entry(kind, name)
    }

    /// The types each name of the typed kind `kind` carries, as a write under an untyped name is
    /// checked against them (`[decide.value-write]`): the types `program` declared for the name, or
    /// every Program's when it declared none (or none is given). A name no Program typed is absent.
    pub fn name_value_types(&self, kind: DeclRef, program: Option<&str>) -> Vec<(String, Vec<bench_check::TyId>)> {
        let mut out = Vec::new();
        for ((k, name), declared) in self.m.name_types.iter() {
            if *k != kind {
                continue;
            }
            let own: Vec<bench_check::TyId> = declared
                .iter()
                .filter(|(p, _)| program.is_some_and(|q| p.as_str() == q))
                .map(|(_, t)| *t)
                .collect();
            let wants = if own.is_empty() {
                declared.iter().map(|(_, t)| *t).collect()
            } else {
                own
            };
            out.push((name.clone(), wants));
        }
        out
    }

    /// The step, depth and cell counts of the last call or hook run, whether it ended in a value,
    /// a failure or a trap (`execute` returns them with its result; a hook does not).
    pub fn counts(&self) -> bench_rt::Counts {
        self.m.meter.counts()
    }

    /// The budget the program was built with, which `call` and every hook run under.
    pub fn budget(&self) -> Budget {
        self.budget
    }

    /// Calls the function `name` of the entry file with `args`; trailing parameters with a
    /// default may be left off. Each call has the full budget the program was built with.
    pub fn call(&mut self, name: &str, args: Vec<Val>) -> Result<Outcome, RunError> {
        let budget = self.budget;
        self.execute(name, args, budget).result
    }

    /// Runs one call on its own stack, under `budget`.
    fn run(&mut self, name: &str, args: Vec<Val>, budget: Budget) -> Result<Outcome, RunError> {
        // A call that never starts counts nothing, not what the last one did.
        self.m.meter.reset(budget);
        let ck = self.m.ck;
        let file = ck.file(FileId(0));
        let found = file
            .parsed
            .file
            .decls
            .iter()
            .position(|d| matches!(d, Decl::Fn(f) if f.head.name == name));
        let Some(index) = found else {
            return Err(RunError::NoSuchFunction(name.to_string()));
        };
        let d = DeclRef {
            file: FileId(0),
            index: index as u32,
        };
        let Some(DeclInfo::Fn(sig)) = ck.decl(d) else {
            return Err(RunError::NoSuchFunction(name.to_string()));
        };
        let required = sig.params.iter().filter(|p| !p.has_default).count();
        if args.len() < required || args.len() > sig.params.len() {
            return Err(RunError::Arity {
                expected: sig.params.len(),
                got: args.len(),
            });
        }
        let bytes = self.declared.unwrap_or_else(|| default_stack_bytes(&budget));
        let r = with_stack(bytes, || {
            self.m.reset(budget);
            self.m.set_stack_bytes(bytes);
            let called = self.m.call_fn(d, args, (FileId(0), Span::new(0, 0)));
            match called.r {
                Ok(v) => Ok(Outcome::Value(v)),
                Err(Flow::Fail(v) | Flow::Raise(v)) => Ok(Outcome::Failed(v)),
                Err(Flow::Trap(t)) => Err(RunError::Trap(*t)),
                Err(Flow::Internal(i)) => Err(RunError::Internal(i)),
                Err(_) => Ok(Outcome::Value(Val::Unit)),
            }
        });
        r.map_err(|e| self.named(e))
    }
}

impl Engine for Program<'_> {
    fn execute(&mut self, entry: &str, args: Vec<Val>, budget: Budget) -> Execution {
        let result = self.run(entry, args, budget);
        Execution {
            result,
            counts: self.m.meter.counts(),
        }
    }

    /// [`Program::set_param`] of the `let` the id names.
    fn set_param(&mut self, id: bench_rt::ParamId, value: Val) -> bool {
        match self.m.ck.const_order.get(id.index()) {
            Some(d) => Program::set_param(self, *d, value),
            None => false,
        }
    }
}
