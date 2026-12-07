//! What a panel's solver finds wrong at its pane's real size, as findings of the live views (leaf KPULUy). The render check
//! solves a panel in one default cell, so a panel that overflows only in a narrow pane passes it; the live views solve it
//! in the size the page reports, and say here what that solve found.

use super::{Inner, PANEL_PROBLEM};
use wb_abi::RunDiag;
use wb_abi::schema::severity;
use wb_panel::Problem;

/// The finding a problem of the panel `name`, solved `width` px wide, comes to: at the panel's first problem box,
/// since a finding of the live views has no place in the text.
fn finding(name: &str, width: f64, p: &Problem) -> RunDiag {
    let more = match p.paths.len() {
        0 | 1 => String::new(),
        n => format!(" and {} more", n - 1),
    };
    let unseen = if p.unseen { " (scrolled out of sight)" } else { "" };
    RunDiag {
        start: 0,
        end: 0,
        severity: severity::WARNING,
        code: PANEL_PROBLEM.to_owned(),
        message: format!(
            "The panel `{name}` has a {} problem in a pane {width} px wide, at {}{more}: {}{unseen}",
            p.kind.as_str(),
            p.path,
            p.detail
        ),
        tip: p.fix.clone(),
    }
}

impl Inner<'_> {
    /// Takes the chosen panel's problems, as its last solve left them, for its findings: the ones it had before go, the
    /// ones it has now come, and the page is told only when the list changed. A panel that is not drawn (a mistake, a
    /// hidden pane) has none.
    pub(super) fn panel_solved(&mut self) {
        let now: Vec<RunDiag> = match self.panel.cell() {
            Some((width, _)) => self
                .panel
                .problems()
                .iter()
                .map(|p| finding(&self.views[self.chosen].name, width, p))
                .collect(),
            None => Vec::new(),
        };
        let before = self.panel_found.get(&self.chosen).cloned().unwrap_or_default();
        if before == now {
            return;
        }
        self.findings.retain(|f| !before.contains(f));
        self.late.retain(|f| !before.contains(f));
        for f in &now {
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
