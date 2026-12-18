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
    let mut out: Vec<FileDiagnostic> = found.iter().map(crate::target_check::finding_diagnostic).collect();
    out.extend(lowering_refusals(c, &found));
    out
}

/// What the page's own lowering refuses of a function value the slot check passed: its needs are fine, but a core function
/// with no GLSL form (R003) or captures that fill more uniform rows than a fragment shader is promised (R008) are found only
/// when the shader is lowered, which is what the page does for a surface, so the check does it too.
fn lowering_refusals(c: &Checked, found: &[bench_ir::ProfileFinding]) -> Vec<FileDiagnostic> {
    let Ok((program, slots)) = bench_ir::lower_gpu_slots(c) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for slot in slots {
        let Some(func) = slot.func else { continue };
        if found.iter().any(|f| f.site == slot.span) {
            continue;
        }
        let (role, inputs) = role_of(&program, func);
        // the lifted function's leading parameters are the captures; its last `inputs` are what the page calls it with
        let captures = program
            .funcs
            .get(func.index())
            .map_or(0, |f| f.params.len().saturating_sub(inputs));
        let entry = bench_gpu::Entry { func, captures };
        out.extend(entry_diagnostics(&program, entry, role, slot.span));
    }
    out
}

/// Which of a surface's functions a slot holds, and how many parameters the page calls it with, read from its trailing
/// parameters: `(vec2f, int)` is an accumulating surface's shader, `(vec4f)` its `show`, anything else a pixel shader (so a
/// function of no role is refused as one, with the pixel role's message).
fn role_of(program: &bench_ir::Program, func: bench_ir::FuncId) -> (bench_gpu::Role, usize) {
    use bench_ir::{FloatTy, IntTy, Ty};
    let Some(f) = program.funcs.get(func.index()) else {
        return (bench_gpu::Role::Pixel, 1);
    };
    let ty = |i: usize| {
        f.params
            .get(i)
            .and_then(|p| f.local(p.local))
            .and_then(|l| program.types.get(l.ty))
    };
    let n = f.params.len();
    let is_vec = |t: Option<&Ty>, k: u8| matches!(t, Some(Ty::Vec(v)) if v.n == k && v.of == FloatTy::F32);
    if n >= 2 && is_vec(ty(n - 2), 2) && matches!(ty(n - 1), Some(Ty::Int(IntTy::I32))) {
        (bench_gpu::Role::Pass, 2)
    } else if n >= 1 && is_vec(ty(n - 1), 4) {
        (bench_gpu::Role::Show, 1)
    } else {
        (bench_gpu::Role::Pixel, 1)
    }
}

/// What the page's compile of one shader refuses, as the page does it: the lowering's refusals, a bug in the lowering, and a
/// param whose value cannot be uploaded. Each stops the surface being drawn, so each is an error at the lambda.
fn entry_diagnostics(
    program: &bench_ir::Program,
    entry: bench_gpu::Entry,
    role: bench_gpu::Role,
    site: bench_ir::SrcSpan,
) -> Vec<FileDiagnostic> {
    match bench_gpu::compile_role(program, entry, role) {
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
        assert!(entry_diagnostics(&program, entry, bench_gpu::Role::Pixel, span).is_empty());
    }

    #[test]
    fn a_function_held_to_a_role_it_does_not_fit_is_refused_in_that_roles_words() {
        let c = bench_check::check_source(SHADER);
        let (program, entry, span) = slot_entry(&c);
        let d = entry_diagnostics(&program, entry, bench_gpu::Role::Pass, span);
        assert_eq!(d.len(), 1, "{d:?}");
        assert!(
            d[0].diagnostic.message.contains("a vec2f and an int"),
            "{}",
            d[0].diagnostic.message
        );
        assert_eq!(role_of(&program, entry.func), (bench_gpu::Role::Pixel, 1));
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
        let d = entry_diagnostics(&program, entry, bench_gpu::Role::Pixel, span);
        assert_eq!(d.len(), 1, "{d:?}");
        assert_eq!(d[0].diagnostic.severity, Severity::Error);
        assert!(d[0].diagnostic.message.contains("gain"), "{}", d[0].diagnostic.message);
    }
}
