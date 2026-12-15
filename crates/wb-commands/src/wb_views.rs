//! The render check of `wb check`: each part's package's views and panels run on the part's `init` state, the first
//! instants of its run and every `preview` of its `ui` block, and what the checker could not know listed under the
//! view's own file (`[render.check]`). The check builds the file once for all of it: a send is judged by its type and
//! range, never by a build per value (`wb-ui`'s `render_check`).

use bench_check::{Checked, FileDiagnostic, UiEntryKind};
use bench_eval::{Budget, Outcome, Program};
use bench_rt::Val;
use wb_base::{Applicability, Diagnostic, Severity, sha256};
use wb_run::{Composed, Run, RunOptions, language_of};
pub use wb_ui::render_check::RenderCheck;
use wb_ui::render_check::{Situation, place, trap_finding};

/// The instants of a run the check looks at after `init`: four display frames (migration plan, question 15).
const INSTANTS: usize = 4;

/// The hash of every text the file and its packages are made of.
pub fn text_hash(c: &Checked) -> [u8; 32] {
    let mut all = Vec::new();
    for f in &c.files {
        all.extend_from_slice(&(f.text.len() as u64).to_le_bytes());
        all.extend_from_slice(f.text.as_bytes());
    }
    sha256(&all)
}

/// A part's situations: its state at `init` and after each of its first instants, then each `preview` that is of
/// its language.
/// A `preview` that does not run is no situation, and is said so: a view it would have been checked on is not
/// clean for it.
fn situations(
    c: &Checked,
    program: &mut Program,
    part: &str,
    root: bench_check::DeclRef,
) -> (Vec<Situation>, Vec<FileDiagnostic>) {
    let Some(p) = program.program_value(part).cloned() else {
        return (Vec::new(), Vec::new());
    };
    let mut out = Vec::new();
    let mut skipped = Vec::new();
    if let Ok(mut run) = Run::start(c, part, RunOptions::default()) {
        out.push(Situation {
            name: "init".into(),
            state: run.state(),
            program: p.clone(),
        });
        for _ in 0..INSTANTS {
            match run.step() {
                Ok(Some(t)) => out.push(Situation {
                    name: format!("t={}", t.text()),
                    state: run.state(),
                    program: p.clone(),
                }),
                _ => break,
            }
        }
    }
    for item in program.ui_items() {
        let of_language = c.uis.iter().any(|u| u.decl == item.block && u.root == root);
        if item.entry.kind != UiEntryKind::Preview || !of_language {
            continue;
        }
        let said = |message: String| {
            let (file, range) = place(c, &item);
            FileDiagnostic {
                file,
                diagnostic: Diagnostic {
                    code: "W001".to_string(),
                    severity: Severity::Error,
                    message: format!(
                        "preview `{}` of part `{part}` {message}: no view was checked on it",
                        item.entry.name
                    ),
                    tip: "a preview is a situation a view is checked on: make it return its state and Program".into(),
                    range,
                    edits: Vec::new(),
                    applicability: Applicability::Safe,
                },
            }
        };
        match program.call_ui(root, UiEntryKind::Preview, &item.entry.name, Vec::new()) {
            Ok(Outcome::Value(Val::Tuple(ref t))) if t.len() == 2 => out.push(Situation {
                name: format!("preview {}", item.entry.name),
                state: t[0].clone(),
                program: t[1].clone(),
            }),
            Ok(Outcome::Value(_)) => skipped.push(said("does not return a state and a Program".into())),
            Ok(Outcome::Failed(v)) => skipped.push(said(format!("failed ({})", v.show()))),
            Err(e) => skipped.push(said(format!("stopped ({})", trap_finding(e).message))),
        }
    }
    (out, skipped)
}

/// The findings of the render check over every part of a composed workbench.
pub(crate) fn render_findings(c: &Checked, record: &Composed) -> Vec<FileDiagnostic> {
    let Ok(mut built) = Program::build(c, Budget::default()) else {
        return Vec::new();
    };
    let text = text_hash(c);
    // the parts' views are drawn in the workbench's panes, which ask the GPU for no program: a surface in one
    // draws nothing, and the check says so (`[gpu.surface-workbench]`, W017)
    let mut check = RenderCheck::for_workbench();
    let mut out: Vec<FileDiagnostic> = Vec::new();
    for part in &record.parts {
        out.extend(part_findings(c, &mut built.program, &mut check, text, &part.name));
    }
    out
}

/// The render check's findings of one Program of a built file (a workbench's part, or a Program the page runs
/// alone): its language's views on its `init` state, its first instants and its `preview`s, under the view's own
/// file. Nothing when the Program's language declares no views. `text` is [`text_hash`] of the checked file.
pub fn part_findings(
    c: &Checked,
    program: &mut Program,
    check: &mut RenderCheck,
    text: [u8; 32],
    part: &str,
) -> Vec<FileDiagnostic> {
    let Some(lang) = language_of(c, program, part) else {
        return Vec::new();
    };
    let root = lang.info.root;
    if !c.uis.iter().any(|u| u.root == root) {
        return Vec::new();
    }
    let (s, skipped) = situations(c, program, part, root);
    // One finding that a view makes on several states is listed once, with the first state and how many more.
    let mut grouped: Vec<(wb_ui::render_check::Found, usize)> = Vec::new();
    for f in check.check(c, program, text, root, &s, None) {
        match grouped
            .iter_mut()
            .find(|(g, _)| g.file == f.file && g.span == f.span && g.finding == f.finding && g.view == f.view)
        {
            Some((_, more)) => *more += 1,
            None => grouped.push((f, 0)),
        }
    }
    let mut out = skipped;
    for (f, more) in grouped {
        let on = match more {
            0 => f.situation.clone(),
            n => format!("{} and {n} more", f.situation),
        };
        out.push(FileDiagnostic {
            file: f.file,
            diagnostic: Diagnostic {
                code: f.finding.code.to_string(),
                severity: if f.finding.is_warning() {
                    Severity::Warning
                } else {
                    Severity::Error
                },
                message: format!("view `{}` of part `{part}` on {on}: {}", f.view, f.finding.message),
                tip: f.finding.fix.clone(),
                range: f.span,
                edits: Vec::new(),
                applicability: Applicability::Safe,
            },
        });
    }
    out
}
