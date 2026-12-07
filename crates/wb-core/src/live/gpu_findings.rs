//! What the page can say about a surface the GPU will not draw (leaf 8xWEYJ): the `gpu` slot check's refusals (R codes, at
//! the lambda) as the render check's findings are, once at open; a surface the check let through but that could not be
//! made into a draw, and a program the browser could not build (the page's answer), at the lambda that was drawn.

use super::{Inner, WB_SURFACE};
use bench_check::{Checked, FileDiagnostic, FileId};
use bench_rt::{FuncVal, Val};
use wb_abi::schema::severity;
use wb_abi::{GpuAnswer, GpuOutcome, RunDiag};
use wb_base::Severity;
use wb_ui::surface::Refusal;

/// A diagnostic of the entry file as the report's.
pub(super) fn run_diag(d: &FileDiagnostic) -> RunDiag {
    RunDiag {
        start: d.diagnostic.range.start as u32,
        end: d.diagnostic.range.end as u32,
        severity: match d.diagnostic.severity {
            Severity::Error => severity::ERROR,
            Severity::Warning => severity::WARNING,
        },
        code: d.diagnostic.code.clone(),
        message: d.diagnostic.message.clone(),
        tip: d.diagnostic.tip.clone(),
    }
}

/// The `gpu` slot check's findings in the entry file, for the report.
pub(super) fn slot_findings(ck: &Checked) -> Vec<RunDiag> {
    wb_commands::gpu_findings(ck)
        .iter()
        .filter(|d| d.file == FileId(0))
        .map(run_diag)
        .collect()
}

/// Where a shader is written in the entry file: the range of its lambda, or of nothing (0..0) when it is a named
/// function or lives in another file.
fn lambda_range(ck: &Checked, shader: &Val) -> (u32, u32) {
    if let Val::Func(f) = shader
        && let FuncVal::Lambda { file, expr, .. } = &**f
        && *file == FileId(0)
        && let Some(f) = ck.files.get(file.0 as usize)
    {
        let span = f.parsed.ast[*expr].span;
        return (span.start as u32, span.end as u32);
    }
    (0, 0)
}

impl<'a> Inner<'a> {
    /// Where the surface on canvas `node` is written, whichever view it is in (every view is drawn at once).
    fn canvas_range(&self, ck: &Checked, node: u32) -> (u32, u32) {
        let views = std::iter::once(&self.view).chain(self.parked.iter().flatten().map(|p| &p.view));
        for view in views {
            if let Some(c) = view.canvases().iter().find(|c| c.id == node) {
                return lambda_range(ck, &c.canvas.shader);
            }
        }
        (0, 0)
    }

    /// Adds a finding the page learned of while it ran, once.
    fn add_finding(&mut self, found: RunDiag) {
        if !self.findings.contains(&found) {
            self.findings.push(found.clone());
            self.late.push(found);
            self.late_told = false;
        }
    }

    /// The surfaces an update could not make into a draw. The slot check at open already says what the GPU refuses (an R
    /// code at the lambda), so these add only what it could not know: a captured value that cannot be uploaded, a
    /// function value it cannot follow.
    pub(super) fn surfaces_refused(&mut self, refused: &[Refusal]) {
        if self.slot_refused {
            return;
        }
        let ck = self.cache.checked();
        let found: Vec<RunDiag> = refused
            .iter()
            .map(|r| {
                let (start, end) = self.canvas_range(&ck, r.node);
                RunDiag {
                    start,
                    end,
                    severity: severity::ERROR,
                    code: WB_SURFACE.to_owned(),
                    message: format!("A surface is not drawn: {}", r.message),
                    tip: "Fix the shader so the GPU accepts it; nothing is drawn until then.".to_owned(),
                }
            })
            .collect();
        drop(ck);
        for f in found {
            self.add_finding(f);
        }
    }

    /// The page's answer to a program it could not build becomes a finding at the lambda of a surface that program draws.
    pub(super) fn gpu_answered(&mut self, answer: &GpuAnswer) {
        let GpuOutcome::CompileFailed(log) = &answer.outcome else {
            return;
        };
        let Some(&node) = self.program_nodes.get(&answer.tag).and_then(|n| n.first()) else {
            return;
        };
        let (start, end) = {
            let ck = self.cache.checked();
            self.canvas_range(&ck, node)
        };
        self.add_finding(RunDiag {
            start,
            end,
            severity: severity::ERROR,
            code: WB_SURFACE.to_owned(),
            message: format!("The browser could not build this surface's shader: {}", log.trim()),
            tip: "The GLSL the kit made did not compile or link; this is a bug in the GPU lowering to report."
                .to_owned(),
        });
    }
}
