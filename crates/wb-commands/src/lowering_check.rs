//! `wb bench check`'s lowering warning: the checker can accept what lowering refuses, and
//! nothing said so: `wb bench run` and `wb bench play` default to the tree walker, and the page
//! keeps its engine's reason and shows it nowhere. Each Program's run hooks are lowered here the
//! way the engines lower them — first to the IR (the IR interpreter's own lowering) and, when that
//! passes, to the LIR (what every compiled engine compiles) — and a refusal prints beside the
//! findings as a warning, with the reason and the span.

use bench_check::{Checked, FileDiagnostic};
use wb_base::{Applicability, Diagnostic, Severity};

/// The run's hooks, in the order the run calls them: what a Program runs is these and everything
/// they call. Its views are UI, and its `check` and `describe` run at build time on the host that
/// builds it, so none of them count. The same list `target_check.rs` holds.
const RUN_HOOKS: [&str; 4] = ["clock", "init", "step", "text"];

/// A Program that checks but does not lower: no compiled engine can run it, and it falls back to
/// the tree walker.
const PROGRAM_NOT_LOWERED: &str = "W018";

/// Whether `root` is the kit's `Workbench` builder (`workbench` package, `[wb.file]`).
fn is_workbench_composition(c: &Checked, root: bench_check::DeclRef) -> bool {
    c.files
        .get(root.file.0 as usize)
        .is_some_and(|f| f.pkg.as_deref() == Some("workbench"))
        && c.decl_name(root) == Some("Workbench")
}

/// One warning per Program of `c` whose run hooks do not lower, in file and declaration order
/// (`bench_eval::find_programs`, the list the tree engine runs). None while `c` has errors:
/// lowering reads the checked tree.
pub(crate) fn lowering_warnings(c: &Checked) -> Vec<FileDiagnostic> {
    if !c.ok() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (name, decl) in bench_eval::find_programs(c) {
        let Some(lang) = wb_host::language_of(c, decl) else {
            continue;
        };
        // The kit's `Workbench` composition value is no Program that runs: the workbench engine
        // runs its parts, each a Program of its own that is walked here.
        if is_workbench_composition(c, lang.root) {
            continue;
        }
        let hooks: Vec<&str> = RUN_HOOKS
            .into_iter()
            .filter(|h| lang.hooks.iter().any(|x| x.name == *h))
            .collect();
        // The two stages, in the order the engines run them: the IR refusal leaves the tree walker
        // as the only engine; the LIR refusal leaves the IR interpreter as the best one.
        let refused = match bench_ir::lower_program(c, &name, &hooks) {
            Err(e) => Some((e.span, e.message, false)),
            Ok(ir) => bench_lir::lower::lower(&ir, &hooks)
                .err()
                .map(|e| (e.span, e.form, true)),
        };
        if let Some((span, why, compiled)) = refused {
            let message = if compiled {
                format!(
                    "Program `{name}` does not compile, so no compiled engine can run it and the page falls back to the IR interpreter: {why}"
                )
            } else {
                format!("Program `{name}` does not lower, so no engine but the tree walker can run it: {why}")
            };
            let tip = if compiled {
                "the IR interpreter still runs the Program; fix the form the refusal names to compile it".to_string()
            } else {
                "the tree walker still runs the Program; fix the form the refusal names to run it compiled".to_string()
            };
            out.push(FileDiagnostic {
                file: span.file,
                diagnostic: Diagnostic {
                    code: PROGRAM_NOT_LOWERED.to_string(),
                    severity: Severity::Warning,
                    message,
                    tip,
                    range: span.range,
                    edits: Vec::new(),
                    applicability: Applicability::Suggested,
                },
            });
        }
    }
    out
}
