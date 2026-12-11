//! The compiled-form engines of `wb bench run`: `lir` (the LIR interpreter, any host), `wasm`
//! (the module the core emits, run through the host's instantiator) and `c` (emitted C, built by
//! the host's compiler and run as a child process). All answer as the tree walker does; a program the lowering refuses runs on the IR interpreter under `wasm` and
//! the run says so on stderr.

use crate::{Exit, Host, Output};
use bench_check::Checked;
use bench_eval::{Budget, Outcome, RunError};
use bench_wasm::engine::Used;

type Ran = Result<Outcome, RunError>;

fn lowered(c: &Checked, func: &str, engine: &str) -> Result<bench_ir::Program, Output> {
    let refuse = |why: String| {
        Output::fail(
            Exit::Env,
            format!("`--engine {engine}` cannot run `{func}`: {why}. Run it with `--engine tree`.\n"),
        )
    };
    let prog = bench_ir::lower(c, &[func]).map_err(|e| refuse(e.to_string()))?;
    if let Some(f) = bench_ir::verify(&prog).first() {
        return Err(Output::fail(
            Exit::Env,
            format!(
                "internal error: the lowered program fails its own verifier ({f}). This is a kit bug; please report it.\n"
            ),
        ));
    }
    Ok(prog)
}

/// One call on the LIR interpreter; a form the lowering does not compile is exit 5. The call's
/// result and what it counted.
pub(crate) fn run_lir(
    c: &Checked,
    func: &str,
    vals: Vec<bench_eval::Val>,
    budget: Budget,
) -> Result<(Ran, bench_rt::Counts), Output> {
    use bench_rt::Engine as _;
    let ir = lowered(c, func, "lir")?;
    let mut e = bench_lir::lower::LirEngine::new(&ir, &[func])
        .map_err(|n| {
            Output::fail(
                Exit::Env,
                format!("`--engine lir` cannot run `{func}`: {n}. Run it with `--engine tree`.\n"),
            )
        })?
        .with_checked(c);
    let ex = e.execute(func, vals, budget);
    Ok((ex.result, ex.counts))
}

/// One call as C in a child process; a host with no C compiler, or a form the C build does not
/// take, is exit 5.
pub(crate) fn run_c(
    c: &Checked,
    func: &str,
    vals: Vec<bench_eval::Val>,
    budget: Budget,
    host: &dyn Host,
) -> Result<(Ran, bench_rt::Counts), Output> {
    let ir = lowered(c, func, "c")?;
    let backend = host
        .c_engine()
        .map_err(|why| Output::fail(Exit::Env, format!("`--engine c`: {why}\n")))?;
    backend
        .run(&ir, func, vals, budget, Some(c))
        .map(|ran| (ran.result, ran.counts))
        .map_err(|why| {
            Output::fail(
                Exit::Env,
                format!("`--engine c` cannot run `{func}`: {why}. Run it with `--engine tree`.\n"),
            )
        })
}

/// One call as compiled code, or on the IR interpreter when it cannot be compiled; the second
/// value is the line for stderr saying which and why, and the third is what the call counted.
pub(crate) fn run_wasm(
    c: &Checked,
    func: &str,
    vals: Vec<bench_eval::Val>,
    budget: Budget,
    host: &dyn Host,
) -> Result<(Ran, bench_rt::Counts, String), Output> {
    let ir = lowered(c, func, "wasm")?;
    let Some(compiler) = host.compiler() else {
        return Err(Output::fail(
            Exit::Env,
            "`--engine wasm` needs a host that instantiates compiled code (the page's core); this one does not. Use `--engine lir` here.\n".to_string(),
        ));
    };
    let ran = compiler.borrow_mut().run(c, &ir, func, vals, budget);
    let note = match ran.used {
        Used::Compiled => String::new(),
        Used::Interpreted(why) => format!("note: `{func}` ran on the IR interpreter: {why}.\n"),
    };
    Ok((ran.execution.result, ran.execution.counts, note))
}
