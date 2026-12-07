//! The render check of `wb check`: each part's package's views and panels run on the part's `init` state, the first
//! instants of its run and every `preview` of its `ui` block, and what the checker could not know listed under the
//! view's own file (`[render.check]`). The check builds the file once for all of it: a send is judged by its type and
//! range, never by a build per value (`wb-ui`'s `render_check`).

use bench_check::{Checked, FileDiagnostic, UiEntryKind};
use bench_eval::{Budget, Outcome, Program};
use bench_rt::Val;
use wb_base::{Applicability, Diagnostic, Severity, sha256};
use wb_run::{Composed, Run, RunOptions, language_of};
use wb_ui::render_check::{RenderCheck, Situation};

/// The instants of a run the check looks at after `init`: four display frames (migration plan, question 15).
const INSTANTS: usize = 4;

/// The hash of every text the file and its packages are made of.
fn text_hash(c: &Checked) -> [u8; 32] {
    let mut all = Vec::new();
    for f in &c.files {
        all.extend_from_slice(&(f.text.len() as u64).to_le_bytes());
        all.extend_from_slice(f.text.as_bytes());
    }
    sha256(&all)
}

/// A part's situations: its state at `init` and after each of its first instants, then each `preview` that is of
/// its language.
fn situations(c: &Checked, program: &mut Program, part: &str, root: bench_check::DeclRef) -> Vec<Situation> {
    let Some(p) = program.program_value(part).cloned() else {
        return Vec::new();
    };
    let mut out = Vec::new();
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
        if let Ok(Outcome::Value(Val::Tuple(ref t))) =
            program.call_ui(UiEntryKind::Preview, &item.entry.name, Vec::new())
            && let [state, sample] = t.as_slice()
        {
            out.push(Situation {
                name: format!("preview {}", item.entry.name),
                state: state.clone(),
                program: sample.clone(),
            });
        }
    }
    out
}

/// The findings of the render check over every part of a composed workbench.
pub(crate) fn render_findings(c: &Checked, record: &Composed) -> Vec<FileDiagnostic> {
    let Ok(mut built) = Program::build(c, Budget::default()) else {
        return Vec::new();
    };
    let text = text_hash(c);
    let mut check = RenderCheck::new();
    let mut out: Vec<FileDiagnostic> = Vec::new();
    for part in &record.parts {
        let Some(lang) = language_of(c, &built.program, &part.name) else {
            continue;
        };
        let root = lang.info.root;
        if !c.uis.iter().any(|u| u.root == root) {
            continue;
        }
        let s = situations(c, &mut built.program, &part.name, root);
        // One finding that a view makes on several states is listed once, with the first state and how many more.
        let mut grouped: Vec<(wb_ui::render_check::Found, usize)> = Vec::new();
        for f in check.check(c, &mut built.program, text, root, &s, None) {
            match grouped
                .iter_mut()
                .find(|(g, _)| g.file == f.file && g.span == f.span && g.finding == f.finding && g.view == f.view)
            {
                Some((_, more)) => *more += 1,
                None => grouped.push((f, 0)),
            }
        }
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
                    message: format!(
                        "view `{}` of part `{}` on {on}: {}",
                        f.view, part.name, f.finding.message
                    ),
                    tip: f.finding.fix.clone(),
                    range: f.span,
                    edits: Vec::new(),
                    applicability: Applicability::Safe,
                },
            });
        }
    }
    out
}
