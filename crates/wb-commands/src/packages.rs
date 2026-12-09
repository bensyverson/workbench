//! Packages on the command line: what a host that finds `packages/<name>/` folders hands the
//! verbs, the validation of a folder as a package, and how a package that is missing or refused
//! becomes a finding. The host does the file I/O; the decisions are here.

use bench_check::PackageNote;
use wb_base::Severity;
use wb_package::{Files, PackageSource, check_package_from};

/// One problem with a package folder, in `wb-package`'s terms (a `K` code, what it means, the fix).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackageProblem {
    pub code: String,
    pub message: String,
    pub fix: String,
}

/// Why `use <name>` found no usable package; the host remembers one per name it was asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PackageReport {
    /// No `packages/<name>/` folder in any of the folders searched, nearest first.
    NotFound { name: String, searched: Vec<String> },
    /// The folder `dir` is there but is not a valid package.
    Refused {
        name: String,
        dir: String,
        problems: Vec<PackageProblem>,
    },
}

impl PackageReport {
    /// What the checker reports at the `use` in place of its own `A005` (`SourceProvider::package_notes`):
    /// where the host looked, or one finding per problem the folder has, each with its fix.
    pub fn notes(&self) -> Vec<PackageNote> {
        match self {
            PackageReport::NotFound { name, searched } => vec![PackageNote::error(
                bench_check::codes::USE_UNRESOLVED,
                format!("No package named `{name}`."),
                format!(
                    "Looked for `packages/{name}/wb-package.json` in: {}. Put the package in a `packages/{name}/` folder beside the program or in a folder above it, then run this again.",
                    searched.join(", ")
                ),
            )],
            PackageReport::Refused { name, dir, problems } => problems
                .iter()
                .map(|p| {
                    PackageNote::error(
                        &p.code,
                        format!(
                            "Package `{name}` ({dir}) is refused: {}.",
                            p.message.trim_end_matches('.')
                        ),
                        p.fix.clone(),
                    )
                })
                .collect(),
        }
    }
}

/// A package folder that passed `check_package` and whose manifest names the folder.
#[derive(Debug)]
pub struct Package {
    pub dir: String,
    /// The manifest's `modules`, in its order: what `use <name>` loads.
    pub modules: Vec<String>,
    /// What the check found that does not refuse the package (a stale hash on the author's own).
    warnings: Vec<PackageProblem>,
    files: Files,
}

impl Package {
    /// The findings on a package that loaded, each a warning at the `use` (`SourceProvider::package_notes`).
    pub fn notes(&self) -> Vec<PackageNote> {
        self.warnings
            .iter()
            .map(|p| PackageNote::warning(&p.code, p.message.clone(), p.fix.clone()))
            .collect()
    }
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
/// `name` is the folder's, since `use <name>` finds the package by the folder. `source` says whether a bad
/// hash refuses the package (`Delivered`) or only warns (`Authored`, found under the entry file's folder).
pub fn load_package(name: &str, dir: &str, files: Files, source: PackageSource) -> Result<Package, PackageReport> {
    let checked = check_package_from(&files, source);
    let found = |severity: Severity| -> Vec<PackageProblem> {
        checked
            .diagnostics
            .iter()
            .filter(|d| d.severity == severity)
            .map(|d| PackageProblem {
                code: d.code.to_string(),
                message: match &d.file {
                    Some(f) => format!("{} ({f})", d.message),
                    None => d.message.clone(),
                },
                fix: d.fix.clone(),
            })
            .collect()
    };
    let warnings = found(Severity::Warning);
    let mut problems = found(Severity::Error);
    let manifest = checked.manifest;
    if let Some(m) = manifest.as_ref().filter(|m| m.name != name) {
        problems.push(PackageProblem {
            code: "K002".to_string(),
            message: format!(
                "the manifest names the package `{}` but its folder is `{name}`, and `use {name}` finds it by the folder",
                m.name
            ),
            fix: format!("Rename the folder to `{}` or set `name` to `{name}` in wb-package.json.", m.name),
        });
    }
    match manifest {
        Some(m) if problems.is_empty() => Ok(Package {
            dir: dir.to_string(),
            modules: m.modules,
            warnings,
            files,
        }),
        _ => Err(PackageReport::Refused {
            name: name.to_string(),
            dir: dir.to_string(),
            problems,
        }),
    }
}
