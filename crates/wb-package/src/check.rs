//! Checking a package held as a files map: every check that needs only the files (no I/O).

use crate::codes::{PackageDiagnostic, diag, warn};
use crate::hash::{FileHashes, hash_bytes};
use crate::manifest::{MANIFEST_PATH, Manifest, check_manifest};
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

fn by_utf16(a: &&String, b: &&String) -> std::cmp::Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

/// Checks a package: the manifest, that the files and the manifest's `files` list the same set, each file's
/// hash (over its bytes), that every `.bench` file is UTF-8 text and (a warning, K023) that `modules` lists every
/// `.bench` file. A path with a part starting with "."
/// is ignored (an upload may carry `.DS_Store` and the like). Imports are the checker's, not this crate's.
pub fn check_package(all: &Files) -> Checked {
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
    let manifest = match check_manifest(manifest_text) {
        Ok(m) => m,
        Err(diagnostics) => {
            return Checked {
                manifest: None,
                diagnostics,
            };
        }
    };
    let mut ds = Vec::new();
    let mut listed: Vec<&String> = manifest.files.keys().collect();
    listed.sort_by(by_utf16);
    for p in listed {
        let want = &manifest.files.get(p.as_str()).expect("listed");
        match held.get(p.as_str()) {
            None => ds.push(diag(
                "K004",
                format!("{p} is listed in {MANIFEST_PATH} but the package does not hold it"),
                "add the file, or rewrite \"files\" from the package's files",
                Some(p),
            )),
            Some(bytes) => {
                let got = hash_bytes(bytes);
                if &got != *want {
                    ds.push(diag(
                        "K006",
                        format!("{p} does not match its hash in {MANIFEST_PATH} (the file is {got}, the manifest says {want})"),
                        "the file changed after the package was hashed: get a fresh copy of the package, or, as its author, rehash it",
                        Some(p),
                    ));
                }
            }
        }
    }
    let mut paths: Vec<&String> = held.keys().filter(|p| p.as_str() != MANIFEST_PATH).collect();
    paths.sort_by(by_utf16);
    for p in &paths {
        if !manifest.files.contains_key(p.as_str()) {
            ds.push(diag(
                "K005",
                format!("{p} is in the package but not listed in {MANIFEST_PATH}"),
                "list it with its hash, or remove the file",
                Some(p),
            ));
        }
    }
    for p in &paths {
        if is_module_path(p) && std::str::from_utf8(held.get(p.as_str()).expect("held")).is_err() {
            ds.push(diag(
                "K007",
                format!("{p} is not UTF-8 text, so it cannot be read as a module"),
                format!("save {p} as UTF-8"),
                Some(p),
            ));
        }
    }
    for p in &paths {
        if is_module_path(p) && !manifest.modules.contains(p) {
            ds.push(warn(
                "K023",
                format!("{p} is a .bench file but \"modules\" does not list it, so the package does not offer it"),
                format!("add \"{p}\" to \"modules\", or remove the file"),
                Some(p),
            ));
        }
    }
    Checked {
        manifest: Some(manifest),
        diagnostics: ds,
    }
}
