//! A package's own checks, the Tests row of the Run pane: each manifest `examples` entry must check clean and each `refusals`
//! entry must be refused with its code. They run one case at a time so the run worker can do them in slices. Logged test
//! expectations (kit/page's H006 to H008) are not carried (wb-package's README).

use bench_check::{MemorySources, check};
use wb_abi::RunDiag;
use wb_abi::schema::severity;
use wb_base::Severity;
use wb_package::{MANIFEST_PATH, check_manifest};

/// What a case checks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A Program that must check clean.
    Example,
    /// A module the checker must refuse with the manifest's code.
    Refusal,
}

/// One case and how it came out: `pass` is `None` until it ran.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub kind: Kind,
    pub path: String,
    /// The code a refusal must be refused with.
    pub code: Option<String>,
    pub pass: Option<bool>,
    /// Why a case failed: the findings of an example, or what a refusal gave instead.
    pub detail: String,
}

/// The cases of one package, with the files they run against.
#[derive(Clone, Debug)]
pub struct PackageTests {
    label: String,
    /// The package's number in the open workbench (see `Text::pkg`); 0 when the files did not say.
    pkg: u32,
    files: Vec<(String, String)>,
    rows: Vec<Row>,
    next: usize,
}

impl PackageTests {
    /// The cases of the package `label` whose files are `files` (path and text, the manifest among them). `None` when the
    /// package has no valid manifest, or it lists no example and no refusal.
    pub fn plan(label: &str, files: &[(String, String)]) -> Option<PackageTests> {
        let manifest_text = &files.iter().find(|(p, _)| p == MANIFEST_PATH)?.1;
        let manifest = check_manifest(manifest_text).ok()?;
        let mut rows: Vec<Row> = manifest
            .examples
            .iter()
            .map(|p| Row {
                kind: Kind::Example,
                path: p.clone(),
                code: None,
                pass: None,
                detail: String::new(),
            })
            .collect();
        rows.extend(manifest.refusals.iter().map(|r| Row {
            kind: Kind::Refusal,
            path: r.module.clone(),
            code: Some(r.code.clone()),
            pass: None,
            detail: String::new(),
        }));
        if rows.is_empty() {
            return None;
        }
        let modules: Vec<(String, String)> = files
            .iter()
            .filter(|(p, _)| p == MANIFEST_PATH || manifest.modules.contains(p))
            .cloned()
            .collect();
        Some(PackageTests {
            label: label.to_owned(),
            pkg: 0,
            files: modules
                .into_iter()
                .chain(files.iter().filter(|(p, _)| rows.iter().any(|r| &r.path == p)).cloned())
                .collect(),
            rows,
            next: 0,
        })
    }

    pub fn label(&self) -> &str {
        &self.label
    }

    /// The package's number in the open workbench: two packages may share a label.
    pub fn pkg(&self) -> u32 {
        self.pkg
    }

    /// This plan for package number `pkg`.
    pub fn for_pkg(mut self, pkg: u32) -> PackageTests {
        self.pkg = pkg;
        self
    }

    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// Whether a case has not run yet.
    pub fn pending(&self) -> bool {
        self.next < self.rows.len()
    }

    /// The examples a person can open alone as the Program, in manifest order.
    pub fn presets(&self) -> Vec<String> {
        self.rows
            .iter()
            .filter(|r| r.kind == Kind::Example)
            .map(|r| r.path.clone())
            .collect()
    }

    /// Runs the next case.
    pub fn step(&mut self) {
        let Some(row) = self.rows.get(self.next) else {
            return;
        };
        let Some(text) = self.files.iter().find(|(p, _)| *p == row.path).map(|(_, t)| t.clone()) else {
            let row = &mut self.rows[self.next];
            row.pass = Some(false);
            row.detail = "the file is not in the package".into();
            self.next += 1;
            return;
        };
        let listed: Vec<(&str, &str)> = self
            .files
            .iter()
            .filter(|(p, _)| *p != row.path)
            .map(|(p, t)| (p.as_str(), t.as_str()))
            .collect();
        let sources = MemorySources::new().with_package_files(&self.label, &listed);
        let checked = check(&row.path, &text, &sources);
        let found: Vec<_> = checked
            .diagnostics
            .iter()
            .filter(|d| d.file.0 == 0 && d.diagnostic.severity == Severity::Error)
            .map(|d| &d.diagnostic)
            .collect();
        let errors: Vec<String> = found.iter().map(|d| d.code.clone()).collect();
        let said: Vec<String> = found.iter().map(|d| format!("{} {}", d.code, d.message)).collect();
        let (pass, detail) = match (row.kind, &row.code) {
            (Kind::Example, _) => (errors.is_empty(), said.join("; ")),
            (Kind::Refusal, Some(want)) => (
                errors.contains(want),
                if errors.is_empty() {
                    format!("expected {want}, the checker found nothing wrong")
                } else {
                    format!("expected {want}, the checker gave {}", said.join("; "))
                },
            ),
            (Kind::Refusal, None) => (!errors.is_empty(), String::new()),
        };
        let row = &mut self.rows[self.next];
        row.pass = Some(pass);
        row.detail = if pass { String::new() } else { detail };
        self.next += 1;
    }

    /// The failed cases as findings for the Diagnostics tests slot.
    pub fn failures(&self) -> Vec<RunDiag> {
        self.rows
            .iter()
            .filter(|r| r.pass == Some(false))
            .map(|r| RunDiag {
                start: 0,
                end: 0,
                severity: severity::ERROR,
                code: "WB006".into(),
                message: format!(
                    "{}: {} {} failed: {}",
                    self.label,
                    match r.kind {
                        Kind::Example => "example",
                        Kind::Refusal => "refusal",
                    },
                    r.path,
                    r.detail
                ),
                tip: String::new(),
            })
            .collect()
    }
}
