//! The two compiled-form engines of `wb bench run`: `lir` (the LIR interpreter, any host) and
//! `wasm` (the module the core emits, run through the host's instantiator). Both answer as the
//! tree walker does; a program the lowering refuses runs on the IR interpreter under `wasm` and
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

/// One call on the LIR interpreter; a form the lowering does not compile is exit 5.
pub(crate) fn run_lir(c: &Checked, func: &str, vals: Vec<bench_eval::Val>, budget: Budget) -> Result<Ran, Output> {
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
    Ok(e.execute(func, vals, budget).result)
}

/// One call as compiled code, or on the IR interpreter when it cannot be compiled; the second
/// value is the line for stderr saying which and why.
pub(crate) fn run_wasm(
    c: &Checked,
    func: &str,
    vals: Vec<bench_eval::Val>,
    budget: Budget,
    host: &dyn Host,
) -> Result<(Ran, String), Output> {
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
    Ok((ran.execution.result, note))
}
