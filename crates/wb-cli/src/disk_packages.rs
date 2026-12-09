//! Finding packages on disk: `use <name>` is the folder `packages/<name>/`, searched from the
//! entry file's folder upward (the first match wins, as `node_modules` does). This file only finds
//! and reads folders; whether one is a valid package is `wb_commands::load_package`'s decision.

use bench_check::PackageNote;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use wb_commands::{Package, PackageProblem, PackageReport, load_package};
use wb_package::{Files, PackageSource};

/// What the search for one name ended in.
enum Found {
    Package(&'static Package),
    Report(PackageReport),
}

/// The packages a command asked for. Each is searched once and leaked: `data_file` lends bytes for
/// as long as the host lives, and the process runs one command and exits.
#[derive(Default)]
pub struct DiskPackages {
    entry_dir: RefCell<Option<PathBuf>>,
    found: RefCell<HashMap<String, Found>>,
}

/// `^[a-z][a-z0-9]*$`, the manifest's rule for a name: also keeps a `use` from reaching out of `packages/`.
fn is_package_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_ascii_lowercase()) && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
}

impl DiskPackages {
    /// Remembers where the search starts: the folder of the file the command was given.
    pub fn set_entry(&self, path: &str) {
        let abs = std::path::absolute(Path::new(path)).ok();
        *self.entry_dir.borrow_mut() = abs.and_then(|p| p.parent().map(Path::to_path_buf));
    }

    /// Whether `path` really lies under the entry file's folder, links followed: `[settle.file-paths]`
    /// says a path may not leave the package, through a link either. A path that cannot be resolved
    /// is not held. (A resolved package's files are read without following links, `read_folder`.)
    pub fn holds(&self, path: &Path) -> bool {
        let root = self
            .entry_dir
            .borrow()
            .clone()
            .or_else(|| std::env::current_dir().ok())
            .and_then(|r| r.canonicalize().ok());
        match (root, path.canonicalize()) {
            (Some(root), Ok(real)) => real.starts_with(root),
            _ => false,
        }
    }

    /// The package `use <name>` finds, or `None` (and a report says why).
    pub fn get(&self, name: &str) -> Option<&'static Package> {
        let mut found = self.found.borrow_mut();
        let entry = found.entry(name.to_string()).or_insert_with(|| self.search(name));
        match entry {
            Found::Package(p) => Some(p),
            Found::Report(_) => None,
        }
    }

    /// What to report for a package that was asked for and was not usable: where the search looked,
    /// or what is wrong with the folder; for one that loaded, its warnings. Empty for one never asked for.
    pub fn notes(&self, name: &str) -> Vec<PackageNote> {
        match self.found.borrow().get(name) {
            Some(Found::Report(r)) => r.notes(),
            Some(Found::Package(p)) => p.notes(),
            None => Vec::new(),
        }
    }

    /// The `packages/<name>/` folder `use <name>` finds, searched from the entry file's folder upward, and every
    /// folder the search looked in.
    fn find_dir(&self, name: &str) -> (Option<PathBuf>, Vec<String>) {
        let mut searched = Vec::new();
        let start = self
            .entry_dir
            .borrow()
            .clone()
            .or_else(|| std::env::current_dir().ok())
            .unwrap_or_default();
        if is_package_name(name) {
            for dir in start.ancestors() {
                searched.push(dir.display().to_string());
                let candidate = dir.join("packages").join(name);
                if candidate.is_dir() {
                    return (Some(candidate), searched);
                }
            }
        }
        (None, searched)
    }

    /// The folder `use <name>` finds, by the search `get` makes: for a command that carries the package's files
    /// along (`wb bundle`).
    pub fn dir_of(&self, name: &str) -> Option<PathBuf> {
        self.find_dir(name).0
    }

    fn search(&self, name: &str) -> Found {
        match self.find_dir(name) {
            (Some(dir), _) => load(name, &dir),
            (None, searched) => Found::Report(PackageReport::NotFound {
                name: name.to_string(),
                searched,
            }),
        }
    }
}

fn load(name: &str, dir: &Path) -> Found {
    let shown = dir.display().to_string();
    let mut files = Files::new();
    if let Err((path, why)) = read_folder(dir, "", &mut files) {
        return Found::Report(PackageReport::Refused {
            name: name.to_string(),
            dir: shown,
            problems: vec![PackageProblem {
                code: "K004".to_string(),
                message: format!("cannot read `{path}`: {why}"),
                fix: "Check that the folder and its files are readable, then run this again.".to_string(),
            }],
        });
    }
    // A folder found under the entry file's folder is the author's own: its hashes protect nothing.
    match load_package(name, &shown, files, PackageSource::Authored) {
        Ok(p) => Found::Package(Box::leak(Box::new(p))),
        Err(r) => Found::Report(r),
    }
}

/// Every regular file under `dir`, by `/`-separated path relative to it. A symlink is not followed.
pub fn read_folder(dir: &Path, prefix: &str, files: &mut Files) -> Result<(), (String, String)> {
    let shown = |p: &Path| p.display().to_string();
    let rd = std::fs::read_dir(dir).map_err(|e| (shown(dir), e.to_string()))?;
    for entry in rd {
        let entry = entry.map_err(|e| (shown(dir), e.to_string()))?;
        let Ok(name) = entry.file_name().into_string() else {
            return Err((shown(&entry.path()), "the name is not UTF-8".to_string()));
        };
        let rel = format!("{prefix}{name}");
        let kind = entry.file_type().map_err(|e| (shown(&entry.path()), e.to_string()))?;
        if kind.is_dir() {
            read_folder(&entry.path(), &format!("{rel}/"), files)?;
        } else if kind.is_file() {
            let bytes = std::fs::read(entry.path()).map_err(|e| (shown(&entry.path()), e.to_string()))?;
            files.insert(rel, bytes);
        }
    }
    Ok(())
}
