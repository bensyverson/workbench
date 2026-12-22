//! Checking a package held as a files map: every check that needs only the files (no I/O).

use crate::codes::{PackageDiagnostic, diag, warn};
use crate::hash::{FileHashes, hash_bytes};
use crate::license::is_license_file;
use crate::manifest::{MANIFEST_PATH, Manifest, manifest_from};
use crate::paths::{is_dot_path, is_module_path};
use wb_base::OrderedMap;

/// A package's files: path to bytes. Text is its UTF-8 bytes, so a file hashes the same whichever way a
/// host held it.
pub type Files = OrderedMap<String, Vec<u8>>;

/// The result of [`check_package`]: the manifest when it was readable (even if the files then disagree
/// with it), and every diagnostic.
pub struct Checked {
    pub manifest: Option<Manifest>,
    pub diagnostics: Vec<PackageDiagnostic>,
}

const REHASH_FIX: &str =
    "run `wb package hash <the package's folder>` to rewrite the manifest's \"files\" from the folder";

fn visible(files: &Files) -> impl Iterator<Item = (&String, &Vec<u8>)> {
    files.iter().filter(|(p, _)| !is_dot_path(p))
}

/// The hash of every file of the package but the manifest and the dotfiles: what the manifest's `files`
/// should hold.
pub fn file_hashes(files: &Files) -> FileHashes {
    visible(files)
        .filter(|(p, _)| p.as_str() != MANIFEST_PATH)
        .map(|(p, b)| (p.clone(), hash_bytes(b)))
        .collect()
}

/// Whether the manifest offers `p`: one of its lists — `modules`, `examples` or `refusals` — names it. A `.bench`
/// file in none of them is held but not offered, and K023 warns of it.
fn is_offered(manifest: &Manifest, p: &str) -> bool {
    manifest.modules.iter().any(|m| m == p)
        || manifest.examples.iter().any(|e| e == p)
        || manifest.refusals.iter().any(|r| r.module == p)
}

fn by_utf16(a: &&String, b: &&String) -> std::cmp::Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

/// Checks a package: the manifest, that the files and the manifest's `files` list the same set, each file's
/// hash (over its bytes), that every `.bench` file is UTF-8 text, (a warning, K024, for an `Authored` package)
/// that no non-text file goes unlisted, and (a warning, K023) that the manifest lists every `.bench` file in one of
/// its lists (`modules`, `examples`, `refusals`). A path with a part starting with "."
/// is ignored (an upload may carry `.DS_Store` and the like). Imports are the checker's, not this crate's.
pub fn check_package(all: &Files) -> Checked {
    check_package_from(all, PackageSource::Delivered)
}

/// Where a checked package came from, which decides what a stale, missing or extra hash means.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PackageSource {
    /// Pasted, dropped, uploaded, bundled or fetched: the hashes are the package's content key and its
    /// integrity check, so K004, K005 and K006 refuse it. This is what [`check_package`] checks; which of the
    /// page's paths call it is the caller's, not this crate's.
    Delivered,
    /// Found on the author's own disk by `use <name>`'s search: `packages/<name>/` in the entry file's folder or
    /// any folder above it, a symlinked one too (the disk host's `find_dir`): the hashes protect nothing, so the same
    /// findings, and the manifest's own K004 (a name `files` does not list), are warnings whose fix is
    /// `wb package hash`.
    Authored,
}

impl PackageSource {
    /// A hash finding as this source reports it: an error, or for an author's own package a warning
    /// whose fix is to rehash.
    pub(crate) fn hash_finding(
        self,
        code: &'static str,
        message: String,
        delivered_fix: &str,
        file: &str,
    ) -> PackageDiagnostic {
        match self {
            PackageSource::Delivered => diag(code, message, delivered_fix, Some(file)),
            PackageSource::Authored => warn(code, message, REHASH_FIX, Some(file)),
        }
    }
}

/// K007 for the `.bench` module at `path` in a package: the one finding every tool gives for it.
pub fn not_utf8_module(path: &str) -> PackageDiagnostic {
    diag(
        "K007",
        format!("{path} is not UTF-8 text, so it cannot be read as a module"),
        format!("save {path} as UTF-8"),
        Some(path),
    )
}

/// The K025 findings for a list of package paths that holds some twice: one per duplicated path, in first-seen
/// order. A package that holds any path twice is refused; no copy of it is picked. A [`Files`] map cannot hold a
/// path twice, so only a caller that keeps a list (the page's documents, `texts::PackageDoc`'s files) can meet this.
pub fn duplicate_paths<'a>(paths: impl IntoIterator<Item = &'a str>) -> Vec<PackageDiagnostic> {
    let mut seen: Vec<&str> = Vec::new();
    let mut dupes: Vec<&str> = Vec::new();
    for p in paths {
        if !seen.contains(&p) {
            seen.push(p);
        } else if !dupes.contains(&p) {
            dupes.push(p);
        }
    }
    dupes
        .into_iter()
        .map(|p| {
            diag(
                "K025",
                format!("{p} appears more than once in the package's file list"),
                format!("remove the extra {p}: a package holds each path once"),
                Some(p),
            )
        })
        .collect()
}

/// [`check_package`] for a package of a stated [`PackageSource`].
pub fn check_package_from(all: &Files, source: PackageSource) -> Checked {
    let held: Files = visible(all).map(|(p, b)| (p.clone(), b.clone())).collect();
    let none = |d| Checked {
        manifest: None,
        diagnostics: vec![d],
    };
    let Some(manifest_bytes) = held.get(MANIFEST_PATH) else {
        return none(diag(
            "K001",
            format!("the package has no {MANIFEST_PATH}"),
            format!("add {MANIFEST_PATH}; its \"files\" lists every other file with its hash"),
            None,
        ));
    };
    let Ok(manifest_text) = std::str::from_utf8(manifest_bytes) else {
        return none(diag(
            "K001",
            format!("{MANIFEST_PATH} is not UTF-8 text"),
            format!("write {MANIFEST_PATH} as a JSON object in UTF-8"),
            Some(MANIFEST_PATH),
        ));
    };
    let (manifest, mut ds) = match manifest_from(manifest_text, source) {
        Ok(read) => read,
        Err(diagnostics) => {
            return Checked {
                manifest: None,
                diagnostics,
            };
        }
    };
    let mut listed: Vec<&String> = manifest.files.keys().collect();
    listed.sort_by(by_utf16);
    // An author's edits leave many stale hashes at once, and one command fixes them all: one finding.
    let stale: Vec<&str> = listed
        .iter()
        .filter(|p| {
            held.get(p.as_str())
                .is_some_and(|b| Some(&hash_bytes(b)) != manifest.files.get(p.as_str()))
        })
        .map(|p| p.as_str())
        .collect();
    let together = source == PackageSource::Authored && stale.len() > 1;
    if together {
        ds.push(warn(
            "K006",
            format!(
                "{} files do not match their hashes in {MANIFEST_PATH}: {}",
                stale.len(),
                stale.join(", ")
            ),
            REHASH_FIX,
            None,
        ));
    }
    for p in listed {
        let want = &manifest.files.get(p.as_str()).expect("listed");
        match held.get(p.as_str()) {
            None => ds.push(source.hash_finding(
                "K004",
                format!("{p} is listed in {MANIFEST_PATH} but the package does not hold it"),
                "add the file, or rewrite \"files\" from the package's files",
                p,
            )),
            Some(bytes) => {
                let got = hash_bytes(bytes);
                if &got != *want && !together {
                    ds.push(source.hash_finding(
                        "K006",
                        format!("{p} does not match its hash in {MANIFEST_PATH} (the file is {got}, the manifest says {want})"),
                        "the file changed after the package was hashed: get a fresh copy of the package, or, as its author, rehash it",
                        p,
                    ));
                }
            }
        }
    }
    let mut paths: Vec<&String> = held.keys().filter(|p| p.as_str() != MANIFEST_PATH).collect();
    paths.sort_by(by_utf16);
    for p in &paths {
        if !manifest.files.contains_key(p.as_str()) {
            // A non-text file of an author's package gets K024 instead: `wb package hash` skips it, so
            // K005's "list it with its hash" would name no fix.
            if source == PackageSource::Authored
                && !is_module_path(p)
                && !is_license_file(p)
                && std::str::from_utf8(held.get(p.as_str()).expect("held")).is_err()
            {
                continue;
            }
            ds.push(source.hash_finding(
                "K005",
                format!("{p} is in the package but not listed in {MANIFEST_PATH}"),
                "list it with its hash, or remove the file",
                p,
            ));
        }
    }
    for p in &paths {
        if is_module_path(p) && std::str::from_utf8(held.get(p.as_str()).expect("held")).is_err() {
            ds.push(not_utf8_module(p));
        }
    }
    // A non-text file the manifest does not list is no part of the package (`wb package hash` and `wb bundle` skip it):
    // for an author's own package a warning naming the file. A Delivered package has no K024 (a bundle may carry
    // bytes as base64). A non-text file the manifest lists is the package's own, a picture or a ROM it ships.
    if source == PackageSource::Authored {
        for p in &paths {
            if !is_module_path(p)
                && !is_license_file(p)
                && !manifest.files.contains_key(p.as_str())
                && std::str::from_utf8(held.get(p.as_str()).expect("held")).is_err()
            {
                ds.push(warn(
                    "K024",
                    format!(
                        "{p} is not UTF-8 text and {MANIFEST_PATH} does not list it, so it is no part of the package"
                    ),
                    format!(
                        "list {p} in {MANIFEST_PATH} if the package ships it, or remove it from the package folder"
                    ),
                    Some(p),
                ));
            }
        }
    }
    for p in &paths {
        if is_module_path(p) && !is_offered(&manifest, p) {
            ds.push(warn(
                "K023",
                format!("{p} is a .bench file but no list of the manifest names it, so the package does not offer it"),
                format!("add \"{p}\" to \"modules\", \"examples\" or \"refusals\", or remove the file"),
                Some(p),
            ));
        }
    }
    Checked {
        manifest: Some(manifest),
        diagnostics: ds,
    }
}
