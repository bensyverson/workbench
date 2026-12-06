//! What every check shares: the checked files, the workbench read back, its parts and the
//! findings so far.

use crate::parts::PartInfo;
use crate::value::{Site, WorkbenchIn};
use bench_check::{Checked, FileDiagnostic, FileId};
use wb_base::{Applicability, Diagnostic, Severity, Span};

pub struct Cx<'a> {
    pub ck: &'a Checked,
    pub wb: &'a WorkbenchIn,
    pub parts: Vec<PartInfo>,
    pub diags: Vec<FileDiagnostic>,
}

/// A finding at `site`, else at the start of the entry file.
pub fn finding(site: Site, severity: Severity, code: &str, message: String, tip: String) -> FileDiagnostic {
    let (file, range) = site.unwrap_or((FileId(0), Span::new(0, 0)));
    FileDiagnostic {
        file,
        diagnostic: Diagnostic {
            code: code.to_string(),
            severity,
            message,
            tip,
            range,
            edits: Vec::new(),
            applicability: Applicability::Safe,
        },
    }
}

impl Cx<'_> {
    /// A finding at the step that caused it (`site`), else at the workbench's `let`.
    pub fn report(&mut self, site: Site, severity: Severity, code: &str, message: String, tip: String) {
        self.diags
            .push(finding(site.or(self.wb.site), severity, code, message, tip));
    }

    pub fn error(&mut self, site: Site, code: &str, message: impl Into<String>, tip: impl Into<String>) {
        self.report(site, Severity::Error, code, message.into(), tip.into());
    }

    pub fn warn(&mut self, site: Site, code: &str, message: impl Into<String>, tip: impl Into<String>) {
        self.report(site, Severity::Warning, code, message.into(), tip.into());
    }

    /// The closest of `names` to `wanted`, for a "did you mean".
    pub fn list(names: &[String]) -> String {
        if names.is_empty() {
            "none".to_string()
        } else {
            names.iter().map(|n| format!("`{n}`")).collect::<Vec<_>>().join(", ")
        }
    }
}
