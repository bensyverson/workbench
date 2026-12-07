//! The `gpu` slot check's findings as diagnostics (`[decide.gpu]`): each function value in a
//! `gpu (<P>) -> <R>` place, held to the GPU's subset from its summed needs. The check is
//! `bench_ir::check_gpu_slots`; it runs after the checker (it lowers, which the checker cannot ask
//! of bench-ir), so `wb check` and `wb bench check` join its findings to the checker's.

use bench_check::{Checked, FileDiagnostic};
use wb_base::{Applicability, Diagnostic, Severity};

/// The slot check's findings of a file that checks clean; none while it has errors (lowering reads
/// a checked tree) and none when no function value goes into a `gpu` place.
pub(crate) fn gpu_findings(c: &Checked) -> Vec<FileDiagnostic> {
    if !c.ok() {
        return Vec::new();
    }
    bench_ir::check_gpu_slots(c)
        .into_iter()
        .map(|f| FileDiagnostic {
            file: f.span.file,
            diagnostic: Diagnostic {
                code: f.code.to_string(),
                severity: Severity::Error,
                message: f.message,
                tip: f.tip,
                range: f.span.range,
                edits: Vec::new(),
                applicability: Applicability::Safe,
            },
        })
        .collect()
}
