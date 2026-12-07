//! A Program's build-time problems as the page's findings (leaf dzJcwU): what a language's `check` finds
//! (`[check.list]`, `[settle.build-errors]`) reaches the Diagnostics pane at its place, as the checker's findings do. An
//! error-level problem stops the build, so a text it refuses opens no run and says why; a warning rides beside a run.

use bench_check::{Checked, FileId, MemorySources, check};
use bench_eval::{Budget, BuildError, Level, Problem, Program};
use wb_abi::RunDiag;
use wb_abi::schema::severity;

/// A problem of the entry file as the report's diagnostic.
pub fn problem_diag(p: &Problem) -> RunDiag {
    RunDiag {
        start: p.span.start as u32,
        end: p.span.end as u32,
        severity: match p.level {
            Level::Error => severity::ERROR,
            Level::Warning => severity::WARNING,
        },
        code: p.code.clone(),
        message: p.message.clone(),
        tip: p.tip.clone().unwrap_or_default(),
    }
}

/// The problems of the entry file among `ps`, as the report's diagnostics.
pub fn entry_diags(ps: &[Problem]) -> Vec<RunDiag> {
    ps.iter().filter(|p| p.file == FileId(0)).map(problem_diag).collect()
}

/// Why a text that checks opens no run: every problem its build reports, when one is an error. Empty when the text
/// does not check (the checker's findings say why) or builds.
pub fn refused(name: &str, text: &str, provider: &MemorySources) -> Vec<RunDiag> {
    let ck: Checked = check(name, text, provider);
    if !ck.ok() {
        return Vec::new();
    }
    match Program::build(&ck, Budget::default()) {
        Err(BuildError::Problems(ps)) => entry_diags(&ps),
        _ => Vec::new(),
    }
}
