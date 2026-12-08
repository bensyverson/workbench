//! What a panel's solver finds wrong at its pane's real size, as findings of the live views (leaf KPULUy). The render check
//! solves a panel in one default cell, so a panel that overflows only in a narrow pane passes it; the live views solve it
//! in the size the page reports, and say here what that solve found.

use super::{Inner, PANEL_PROBLEM};
use wb_abi::RunDiag;
use wb_abi::schema::severity;
use wb_panel::Problem;
use wb_panel::declared::Fault;

/// The finding a problem of the panel `name`, solved `width` px wide, comes to: at the panel's first problem box,
/// since a finding of the live views has no place in the text.
///
/// A note, since a crowded interface may expect an overflow (Ben, 2026-12-08); a warning only where the author wrote
/// that the box must fit (`fault`: a `.fit` box that overflows, a `.px(n)` box squeezed).
fn finding(name: &str, width: f64, p: &Problem, fault: Option<&Fault>) -> RunDiag {
    let more = match p.paths.len() {
        0 | 1 => String::new(),
        n => format!(" and {} more", n - 1),
    };
    let unseen = if p.unseen { " (scrolled out of sight)" } else { "" };
    let declared = fault.map_or_else(String::new, |f| format!(" (you wrote {} on {})", f.declared, f.path));
    RunDiag {
        start: 0,
        end: 0,
        severity: if fault.is_some() {
            severity::WARNING
        } else {
            severity::NOTE
        },
        code: PANEL_PROBLEM.to_owned(),
        message: format!(
            "The panel `{name}` has a {} problem in a pane {width} px wide, at {}{more}: {}{unseen}{declared}",
            p.kind.as_str(),
            p.path,
            p.detail
        ),
        tip: p.fix.clone(),
    }
}

/// What makes a problem the same finding at another width: its kind and where it is. The pane's width and what the
/// solver measured there change with every pixel of a drag, so they stay out of it.
pub(super) type Key = (&'static str, String);

impl Inner<'_> {
    /// Takes the chosen panel's problems, as its last solve left them, for its findings: the ones it had before go, the
    /// ones it has now come, and the page is told only when the (kind, path) list changed; the same problems at another
    /// width update the findings' text in place and tell no one. A panel that is not drawn (a mistake) has none.
    pub(super) fn panel_solved(&mut self) {
        let now: Vec<(Key, RunDiag)> = match self.panel.cell() {
            Some((width, _)) => self
                .panel
                .problems()
                .iter()
                .map(|p| {
                    let key = (p.kind.as_str(), p.path.clone());
                    let fault = self.panel.fault_of(p);
                    (key, finding(&self.views[self.chosen].name, width, p, fault.as_ref()))
                })
                .collect(),
            None => Vec::new(),
        };
        self.panel_found_now(now);
    }

    /// The pane has no size (a hidden tab): what the panel found at its last size is not found now.
    pub(super) fn panel_hidden(&mut self) {
        self.panel_found_now(Vec::new());
    }

    fn panel_found_now(&mut self, now: Vec<(Key, RunDiag)>) {
        let before = self.panel_found.get(&self.chosen).cloned().unwrap_or_default();
        let same = before.len() == now.len() && before.iter().zip(&now).all(|(b, n)| b.0 == n.0);
        if same {
            for ((_, old), (_, new)) in before.iter().zip(&now) {
                for list in [&mut self.findings, &mut self.late] {
                    if let Some(f) = list.iter_mut().find(|f| *f == old) {
                        *f = new.clone();
                    }
                }
            }
            if !now.is_empty() {
                self.panel_found.insert(self.chosen, now);
            }
            return;
        }
        let gone: Vec<&RunDiag> = before.iter().map(|(_, d)| d).collect();
        self.findings.retain(|f| !gone.contains(&f));
        self.late.retain(|f| !gone.contains(&f));
        for (_, f) in &now {
            if !self.findings.contains(f) {
                self.findings.push(f.clone());
            }
            if !self.late.contains(f) {
                self.late.push(f.clone());
            }
        }
        self.late_told = false;
        if now.is_empty() {
            self.panel_found.remove(&self.chosen);
        } else {
            self.panel_found.insert(self.chosen, now);
        }
    }
}
