//! Packages on the command line: what a host that finds `packages/<name>/` folders hands the
//! verbs, the validation of a folder as a package, and how a package that is missing or refused
//! becomes a finding. The host does the file I/O; the decisions are here.

use crate::Host;
use bench_check::{Checked, check};
use wb_base::Severity;
use wb_package::{Files, check_package};

/// One problem with a package folder, in `wb-package`'s terms (a `K` code, what it means, the fix).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackageProblem {
    pub code: String,
    pub message: String,
    pub fix: String,
}

/// Why `use "<name>"` found no usable package; the host remembers one per name it was asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PackageReport {
    /// No `packages/<name>/` folder in any of the folders searched, nearest first.
    NotFound { name: String, searched: Vec<String> },
    /// Two loaded packages hold `path` with different bytes. The checker reads a package's data by
    /// its path inside the package, with no package in the key, so it would serve one package the
    /// other's file; the host cannot tell them apart, so it is refused (`P001`).
    DataClash { path: String, packages: Vec<String> },
    /// The folder `dir` is there but is not a valid package.
    Refused {
        name: String,
        dir: String,
        problems: Vec<PackageProblem>,
    },
}

impl PackageReport {
    fn name(&self) -> &str {
        match self {
            PackageReport::NotFound { name, .. } | PackageReport::Refused { name, .. } => name,
            PackageReport::DataClash { .. } => "",
        }
    }
}

/// Who holds a path, and the bytes each holds.
type Holders<'a> = Vec<(&'a str, &'a [u8])>;

/// The clashes among loaded packages (by name): a package-relative path two of them hold with
/// different bytes, once per path in path order.
pub fn data_clashes(packages: &[(&str, &Package)]) -> Vec<PackageReport> {
    let mut by_path: Vec<(&str, Holders)> = Vec::new();
    for (name, p) in packages {
        for path in p.paths() {
            if path == "wb-package.json" || p.modules.iter().any(|m| m == path) {
                continue;
            }
            let Some(bytes) = p.file(path) else { continue };
            match by_path.iter_mut().find(|(q, _)| *q == path) {
                Some((_, holders)) => holders.push((name, bytes)),
                None => by_path.push((path, vec![(name, bytes)])),
            }
        }
    }
    by_path.sort_by_key(|(path, _)| *path);
    by_path
        .into_iter()
        .filter(|(_, holders)| holders.iter().any(|(_, b)| *b != holders[0].1))
        .map(|(path, mut holders)| {
            holders.sort_by_key(|(n, _)| *n);
            PackageReport::DataClash {
                path: path.to_string(),
                packages: holders.iter().map(|(n, _)| n.to_string()).collect(),
            }
        })
        .collect()
}

/// A package folder that passed `check_package` and whose manifest names the folder.
#[derive(Debug)]
pub struct Package {
    pub dir: String,
    /// The manifest's `modules`, in its order: what `use "<name>"` loads.
    pub modules: Vec<String>,
    files: Files,
}

impl Package {
    /// The text of one module, by a path in `modules`.
    pub fn module(&self, path: &str) -> Option<String> {
        if !self.modules.iter().any(|m| m == path) {
            return None;
        }
        String::from_utf8(self.files.get(path)?.clone()).ok()
    }
    /// The paths of every file the package holds.
    pub fn paths(&self) -> impl Iterator<Item = &str> {
        self.files.iter().map(|(p, _)| p.as_str())
    }
    /// The bytes of any file the package holds, by its package-relative path.
    pub fn file(&self, path: &str) -> Option<&[u8]> {
        self.files.get(path).map(Vec::as_slice)
    }
}

/// Validates the files of `packages/<name>/` (path to bytes, the manifest among them): the
/// manifest, the file set, the hashes and the modules (`check_package`), and that the manifest's
/// `name` is the folder's, since `use "<name>"` finds the package by the folder.
pub fn load_package(name: &str, dir: &str, files: Files) -> Result<Package, PackageReport> {
    let checked = check_package(&files);
    let mut problems: Vec<PackageProblem> = checked
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| PackageProblem {
            code: d.code.to_string(),
            message: match &d.file {
                Some(f) => format!("{} ({f})", d.message),
                None => d.message.clone(),
            },
            fix: d.fix.clone(),
        })
        .collect();
    let manifest = checked.manifest;
    if let Some(m) = manifest.as_ref().filter(|m| m.name != name) {
        problems.push(PackageProblem {
            code: "K002".to_string(),
            message: format!(
                "the manifest names the package `{}` but its folder is `{name}`, and `use \"{name}\"` finds it by the folder",
                m.name
            ),
            fix: format!("Rename the folder to `{}` or set `name` to `{name}` in wb-package.json.", m.name),
        });
    }
    match manifest {
        Some(m) if problems.is_empty() => Ok(Package {
            dir: dir.to_string(),
            modules: m.modules,
            files,
        }),
        _ => Err(PackageReport::Refused {
            name: name.to_string(),
            dir: dir.to_string(),
            problems,
        }),
    }
}

/// Checks like `bench_check::check`, then turns the host's package reports into findings: the
/// checker says only "No package named `x`" (A005), which this replaces with where the host looked
/// or with the package's own `K` findings and their fixes.
pub(crate) fn check_with_packages(file: &str, text: &str, host: &dyn Host) -> Checked {
    let mut c = check(file, text, host);
    let reports = host.package_reports();
    if reports.is_empty() {
        return c;
    }
    let mut extra = Vec::new();
    for r in &reports {
        if let PackageReport::DataClash { path, packages } = r {
            let names: Vec<String> = packages.iter().map(|n| format!("`{n}`")).collect();
            extra.push(bench_check::FileDiagnostic {
                file: bench_check::FileId(0),
                diagnostic: wb_base::Diagnostic {
                    code: "P001".to_string(),
                    severity: Severity::Error,
                    message: format!(
                        "The packages {} each hold `{path}` with different contents, and a package's data is read by its path inside the package, so one would be given the other's file.",
                        names.join(" and ")
                    ),
                    tip: format!("Give the files different paths inside their packages (for example `data/<package>-{}`), then run this again.", path.rsplit('/').next().unwrap_or(path)),
                    range: wb_base::Span::new(0, 0),
                    edits: Vec::new(),
                    applicability: wb_base::Applicability::Safe,
                },
            });
        }
    }
    for d in &mut c.diagnostics {
        if d.diagnostic.code != bench_check::codes::USE_UNRESOLVED {
            continue;
        }
        let Some(r) = reports
            .iter()
            .find(|r| d.diagnostic.message == format!("No package named `{}`.", r.name()))
        else {
            continue;
        };
        match r {
            PackageReport::DataClash { .. } => {}
            PackageReport::NotFound { name, searched } => {
                d.diagnostic.tip = format!(
                    "Looked for `packages/{name}/wb-package.json` in: {}. Put the package in a `packages/{name}/` folder beside the program or in a folder above it, then run this again.",
                    searched.join(", ")
                );
            }
            PackageReport::Refused { name, dir, problems } => {
                let base = d.diagnostic.clone();
                let mut rows = problems.iter().map(|p| {
                    let mut diag = base.clone();
                    diag.code = p.code.clone();
                    diag.message = format!(
                        "Package `{name}` ({dir}) is refused: {}.",
                        p.message.trim_end_matches('.')
                    );
                    diag.tip = p.fix.clone();
                    diag
                });
                if let Some(first) = rows.next() {
                    d.diagnostic = first;
                }
                extra.extend(rows.map(|diagnostic| bench_check::FileDiagnostic {
                    file: d.file,
                    diagnostic,
                }));
            }
        }
    }
    c.diagnostics.extend(extra);
    c
}
