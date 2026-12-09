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
        out.extend(entry_diagnostics(&program, entry, slot.span));
    }
    out
}

/// What the page's compile of one shader refuses, as the page does it: the lowering's refusals, a bug in the lowering, and a
/// param whose value cannot be uploaded. Each stops the surface being drawn, so each is an error at the lambda.
fn entry_diagnostics(
    program: &bench_ir::Program,
    entry: bench_gpu::Entry,
    site: bench_ir::SrcSpan,
) -> Vec<FileDiagnostic> {
    match bench_gpu::compile_framed(program, entry) {
        Err(failure) => failure_diagnostics(site, failure),
        Ok((module, _)) => match wb_ui::surface::fixed_param_words(program, &module) {
            Ok(_) => Vec::new(),
            Err(message) => vec![surface_error(site, SURFACE_NOT_DRAWN, message)],
        },
    }
}

fn failure_diagnostics(site: bench_ir::SrcSpan, failure: bench_gpu::Failure) -> Vec<FileDiagnostic> {
    match failure {
        bench_gpu::Failure::Refused(refused) => refused
            .into_iter()
            .map(|n| surface_error(n.span, n.code.as_str(), n.message))
            .collect(),
        bench_gpu::Failure::KitBug(found) => {
            vec![surface_error(
                site,
                SURFACE_NOT_DRAWN,
                format!("a bug in the GPU lowering: {found:?}"),
            )]
        }
    }
}

/// The page's own code for a surface it does not draw (`wb_core::live::WB_SURFACE`; wb-core depends on this crate).
const SURFACE_NOT_DRAWN: &str = "WB002";

fn surface_error(span: bench_ir::SrcSpan, code: &str, message: String) -> FileDiagnostic {
    FileDiagnostic {
        file: span.file,
        diagnostic: Diagnostic {
            code: code.to_string(),
            severity: Severity::Error,
            message,
            tip: "the page draws nothing for this surface until it is fixed; `wb gpu <file> --grid 8` shows the refusal in place".to_string(),
            range: span.range,
            edits: Vec::new(),
            applicability: Applicability::Safe,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bench_ir::SrcSpan;

    const SHADER: &str = "bench 1\n\
pub builder Shader { pixel: gpu (vec2f) -> vec4f }\n\
pub language Shader {}\n\
let gain = param(0.5, in: 0.0...1.0)\n\
pub let p = Shader().pixel((uv) => vec4f(uv.x * f32(gain.value), uv.y, 0.0, 1.0))\n";

    fn slot_entry(c: &Checked) -> (bench_ir::Program, bench_gpu::Entry, SrcSpan) {
        let (program, slots) = bench_ir::lower_gpu_slots(c).expect("lowers");
        let slot = slots.iter().find(|s| s.func.is_some()).expect("a slot");
        let func = slot.func.expect("func");
        let captures = program.funcs[func.index()].params.len().saturating_sub(1);
        (program, bench_gpu::Entry { func, captures }, slot.span)
    }

    #[test]
    fn a_clean_shader_has_no_entry_diagnostics() {
        let c = bench_check::check_source(SHADER);
        assert!(c.ok(), "{:?}", c.diagnostics);
        let (program, entry, span) = slot_entry(&c);
        assert!(entry_diagnostics(&program, entry, span).is_empty());
    }

    #[test]
    fn a_lowering_bug_is_an_error_at_the_slot() {
        let span = SrcSpan::new(0, 3, 9);
        let bug = bench_gpu::Failure::KitBug(vec![bench_gpu::Finding {
            rule: bench_gpu::Rule::Y001,
            func: None,
            message: "boom".to_string(),
            span: None,
        }]);
        let d = failure_diagnostics(span, bug);
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].diagnostic.severity, Severity::Error);
        assert_eq!(d[0].diagnostic.range, span.range);
        assert!(
            d[0].diagnostic.message.contains("a bug in the GPU lowering"),
            "{}",
            d[0].diagnostic.message
        );
    }

    #[test]
    fn a_param_the_page_cannot_upload_is_an_error_at_the_slot() {
        let c = bench_check::check_source(SHADER);
        let (mut program, entry, span) = slot_entry(&c);
        for k in &mut program.consts {
            k.value = None;
        }
        let d = entry_diagnostics(&program, entry, span);
        assert_eq!(d.len(), 1, "{d:?}");
        assert_eq!(d[0].diagnostic.severity, Severity::Error);
        assert!(d[0].diagnostic.message.contains("gain"), "{}", d[0].diagnostic.message);
    }
}
