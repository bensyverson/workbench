//! The `gpu` slot check's findings as diagnostics (`[decide.gpu]`): each function value in a
//! `gpu (<P>) -> <R>` place, held to the GPU's subset from its summed needs. The check is
//! `bench_ir::check_gpu_slots`; it runs after the checker (it lowers, which the checker cannot ask
//! of bench-ir), so `wb check` and `wb bench check` join its findings to the checker's.

use bench_check::{Checked, FileDiagnostic};
use wb_base::{Applicability, Diagnostic, Severity};

/// The slot check's findings of a file that checks clean; none while it has errors (lowering reads
/// a checked tree) and none when no function value goes into a `gpu` place.
pub fn gpu_findings(c: &Checked) -> Vec<FileDiagnostic> {
    if !c.ok() {
        return Vec::new();
    }
    let found = bench_ir::check_gpu_slots(c);
    let mut out: Vec<FileDiagnostic> = found
        .iter()
        .map(|f| FileDiagnostic {
            file: f.span.file,
            diagnostic: Diagnostic {
                code: f.code.to_string(),
                severity: Severity::Error,
                message: f.message.clone(),
                tip: f.tip.clone(),
                range: f.span.range,
                edits: Vec::new(),
                applicability: Applicability::Safe,
            },
        })
        .collect();
    out.extend(lowering_refusals(c, &found));
    out
}

/// What the page's own lowering refuses of a function value the slot check passed: its needs are fine, but a core function
/// with no GLSL form (R003) or captures that fill more uniform rows than a fragment shader is promised (R008) are found only
/// when the shader is lowered, which is what the page does for a surface, so the check does it too.
fn lowering_refusals(c: &Checked, found: &[bench_ir::SlotFinding]) -> Vec<FileDiagnostic> {
    let Ok((program, slots)) = bench_ir::lower_gpu_slots(c) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for slot in slots {
        let Some(func) = slot.func else { continue };
        if found.iter().any(|f| f.site == slot.span) {
            continue;
        }
        // the lifted function's leading parameters are the captures; its last is the point the shader is called with
        let captures = program
            .funcs
            .get(func.index())
            .map_or(0, |f| f.params.len().saturating_sub(1));
        let entry = bench_gpu::Entry { func, captures };
        let Err(bench_gpu::Failure::Refused(refused)) = bench_gpu::compile_framed(&program, entry) else {
            continue;
        };
        for n in refused {
            out.push(FileDiagnostic {
                file: n.span.file,
                diagnostic: Diagnostic {
                    code: n.code.as_str().to_string(),
                    severity: Severity::Error,
                    message: n.message,
                    tip: "the page draws nothing for this surface until it is fixed; `wb gpu <file> --grid 8` shows the refusal in place".to_string(),
                    range: n.span.range,
                    edits: Vec::new(),
                    applicability: Applicability::Safe,
                },
            });
        }
    }
    out
}
