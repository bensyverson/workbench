#![doc = include_str!("../README.md")]

mod call;
mod core;
mod core_list;
mod core_math;
mod core_str;
mod eval;
pub mod fmt;
mod interp;
pub mod json;
mod num;
mod place;
mod stmt;
mod trap;
pub mod value;

pub use trap::{Budget, Internal, Outcome, RunError, Trap, TrapKind, WASM_STACK_BYTES, default_stack_bytes};
pub use value::{FuncVal, Key, Rec, Val, same_value_zero, val_cmp, val_eq};

use bench_check::{Checked, DeclInfo, DeclRef, FileId};
use bench_syntax::ast::Decl;
use interp::{Frame, Machine};
use trap::Flow;
use wb_base::Span;

/// A checked program ready to run: its constants are computed once, here, before anything runs
/// (`[lines.constants]`).
pub struct Program<'a> {
    m: Machine<'a>,
}

fn run_error(f: Flow) -> RunError {
    match f {
        Flow::Trap(t) => RunError::Trap(*t),
        Flow::Internal(i) => RunError::Internal(i),
        _ => RunError::NotChecked,
    }
}

/// Runs `f` on a new thread with a `bytes` stack and gives what it returns: how a native host
/// gives the interpreter the stack its budget needs (`Budget::stack_bytes`), which the main
/// thread's stack (often 8 MiB, a test's 2 MiB) does not hold. A panic in `f` is passed on.
#[cfg(not(target_family = "wasm"))]
pub fn run_on_stack<T: Send + 'static>(bytes: usize, f: impl FnOnce() -> T + Send + 'static) -> T {
    let spawned = std::thread::Builder::new().stack_size(bytes).spawn(f);
    match spawned.expect("a thread for the interpreter").join() {
        Ok(v) => v,
        Err(panic) => std::panic::resume_unwind(panic),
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
    p.m.eval_default(d, e).map_err(run_error)
}

impl<'a> Program<'a> {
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

    /// Tells the interpreter how much stack the host gave it (default: `Budget::stack_bytes`).
    /// With less, a program nested deeply in every call traps `depth` before its budget is
    /// spent, instead of overflowing; it never needs more than the budget's.
    pub fn set_stack_bytes(&mut self, bytes: usize) {
        self.m.set_stack_bytes(bytes);
    }

    /// Refuses a program that has findings; a constant that traps stops the program here.
    pub fn new(checked: &'a Checked, budget: Budget) -> Result<Program<'a>, RunError> {
        Program::on_stack(checked, budget, default_stack_bytes(&budget))
    }

    /// Like `new`, for a host whose stack is `stack_bytes`, not what `budget` needs: the
    /// constants run before any `set_stack_bytes` could be called, and they recurse too.
    pub fn on_stack(checked: &'a Checked, budget: Budget, stack_bytes: usize) -> Result<Program<'a>, RunError> {
        if !checked.ok() {
            return Err(RunError::NotChecked);
        }
        let mut m = Machine::new(checked, budget);
        m.set_stack_bytes(stack_bytes);
        for d in &checked.const_order {
            let Decl::Const { value, .. } = m.decl(*d) else {
                continue;
            };
            let mut fr = Frame::new(checked, d.file, m.nlocals(*d));
            let v = m.eval(&mut fr, *value).map_err(run_error)?;
            m.consts.insert(*d, v);
        }
        Ok(Program { m })
    }

    /// Calls the function `name` of the entry file with `args`; trailing parameters with a
    /// default may be left off. Each call has the full budget.
    pub fn call(&mut self, name: &str, args: Vec<Val>) -> Result<Outcome, RunError> {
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
        self.m.reset();
        let called = self.m.call_fn(d, args, (FileId(0), Span::new(0, 0)));
        match called.r {
            Ok(v) => Ok(Outcome::Value(v)),
            Err(Flow::Fail(v) | Flow::Raise(v)) => Ok(Outcome::Failed(v)),
            Err(Flow::Trap(t)) => Err(RunError::Trap(*t)),
            Err(Flow::Internal(i)) => Err(RunError::Internal(i)),
            Err(_) => Ok(Outcome::Value(Val::Unit)),
        }
    }
}
