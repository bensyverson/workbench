//! A manifest's `origin`: what a package was when it arrived from elsewhere, one entry for each pair of hands, oldest
//! first. The kit writes it on arrival and never per edit; "modified" is derived from it. It records what the kit saw
//! and proves nothing about who made a package.

use crate::check::{Files, PackageSource, check_package};
use crate::codes::{PackageDiagnostic, diag};
use crate::hash::FileHashes;
use crate::manifest::{MANIFEST_PATH, Manifest, OriginEntry, is_source, manifest_from};
use crate::paths::is_dot_path;
use crate::pretty::pretty;
use wb_base::json::{Value, parse};

/// A manifest field an arrival records besides the files.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Name,
    Version,
    License,
}

/// How a package differs from what last arrived.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OriginChanges {
    pub fields: Vec<Field>,
    pub changed: Vec<String>,
    pub added: Vec<String>,
    pub removed: Vec<String>,
}

impl OriginChanges {
    /// Whether anything an arrival records differs. Reverting an edit makes this false again.
    pub fn modified(&self) -> bool {
        !(self.fields.is_empty() && self.changed.is_empty() && self.added.is_empty() && self.removed.is_empty())
    }
}

/// A package arriving from elsewhere ([`record_arrival`]).
pub struct Arrival {
    /// The files to write, the manifest among them; `None` when the package was refused.
    pub files: Option<Files>,
    pub manifest: Option<Manifest>,
    /// The entry added; `None` when the package already matched its last one.
    pub appended: Option<OriginEntry>,
    /// Why it was refused.
    pub errors: Vec<PackageDiagnostic>,
    /// What is wrong with a package that arrived all the same.
    pub warnings: Vec<PackageDiagnostic>,
}

/// A manifest without its last origin entry ([`remove_last_origin`]).
#[derive(Debug)]
pub struct Removal {
    /// The manifest to write; `None` when there was no origin to remove.
    pub text: Option<String>,
    pub removed: Option<OriginEntry>,
    pub remaining: usize,
}

/// A module that is not text does not stop an arrival: the manifest describes its files all the same.
const ARRIVES_WITH: &str = "K007";

/// How `hashes`, the files as they are now, the manifest's name, version and license differ from what last arrived.
/// `None` for a package with no origin, which has nothing to differ from.
pub fn origin_changes(manifest: &Manifest, hashes: &FileHashes) -> Option<OriginChanges> {
    let last = manifest.origin.last()?;
    Some(changes_from(
        last,
        (&manifest.name, &manifest.version, manifest.license.as_deref(), hashes),
    ))
}

/// How an origin entry differs from the one before it: what was changed between the two arrivals.
pub fn entry_changes(before: &OriginEntry, entry: &OriginEntry) -> OriginChanges {
    changes_from(
        before,
        (&entry.name, &entry.version, entry.license.as_deref(), &entry.files),
    )
}

/// How a name, version, license and files differ from those `last` recorded.
fn changes_from(last: &OriginEntry, now: (&str, &str, Option<&str>, &FileHashes)) -> OriginChanges {
    let (name, version, license, hashes) = now;
    let fields = [
        (Field::Name, name != last.name),
        (Field::Version, version != last.version),
        (Field::License, license != last.license.as_deref()),
    ];
    let sorted = |mut v: Vec<String>| {
        v.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
        v
    };
    let paths = |of: &FileHashes, keep: &dyn Fn(&String, &String) -> bool| {
        sorted(of.iter().filter(|(p, h)| keep(p, h)).map(|(p, _)| p.clone()).collect())
    };
    OriginChanges {
        fields: fields.iter().filter(|(_, d)| *d).map(|(f, _)| *f).collect(),
        changed: paths(hashes, &|p, h| last.files.get(p).is_some_and(|was| was != h)),
        added: paths(hashes, &|p, _| !last.files.contains_key(p)),
        removed: paths(&last.files, &|p, _| !hashes.contains_key(p)),
    }
}

/// A manifest's text with `edit` applied to its object; every other value, the keys' order and a byte order mark are
/// kept. `None` when the text is not a JSON object.
fn rewrite(text: &str, edit: impl FnOnce(&mut wb_base::OrderedMap<String, Value>)) -> Option<String> {
    let bare = text.strip_prefix('\u{feff}').unwrap_or(text);
    let Ok(Value::Object(mut m)) = parse(bare) else {
        return None;
    };
    edit(&mut m);
    let mark = if bare.len() < text.len() { "\u{feff}" } else { "" };
    Some(format!("{mark}{}", pretty(&Value::Object(m))))
}

fn entry_value(e: &OriginEntry) -> Value {
    Value::object([
        ("source", Value::string(&e.source)),
        ("name", Value::string(&e.name)),
        ("version", Value::string(&e.version)),
        ("license", e.license.as_ref().map_or(Value::Null, Value::string)),
        (
            "files",
            Value::object(e.files.iter().map(|(p, h)| (p.clone(), Value::string(h)))),
        ),
    ])
}

fn refused(errors: Vec<PackageDiagnostic>, warnings: Vec<PackageDiagnostic>) -> Arrival {
    Arrival {
        files: None,
        manifest: None,
        appended: None,
        errors,
        warnings,
    }
}

/// A package arriving from elsewhere: its files unchanged (dotfiles left behind), with an origin entry appended to the
/// manifest unless it already matches the last one. A package whose manifest does not describe its files is refused,
/// since an entry would not say what arrived. `source` is one line saying where it was taken from.
pub fn record_arrival(all: &Files, source: &str) -> Arrival {
    if !is_source(source) {
        let d = diag(
            "K002",
            "the source must be one line that says something".to_string(),
            "give one line saying where the package is from",
            None,
        );
        return refused(vec![d], vec![]);
    }
    let checked = check_package(all);
    let (errors, warnings): (Vec<_>, Vec<_>) = checked
        .diagnostics
        .into_iter()
        .partition(|d| d.severity == wb_base::Severity::Error && d.code != ARRIVES_WITH);
    let Some(mut manifest) = checked.manifest.filter(|_| errors.is_empty()) else {
        return refused(errors, warnings);
    };
    let mut files: Files = all
        .iter()
        .filter(|(p, _)| !is_dot_path(p))
        .map(|(p, b)| (p.clone(), b.clone()))
        .collect();
    let last_hashes = manifest.files.clone();
    let appended = origin_changes(&manifest, &last_hashes)
        .is_none_or(|c| c.modified())
        .then(|| OriginEntry {
            source: source.to_string(),
            name: manifest.name.clone(),
            version: manifest.version.clone(),
            license: manifest.license.clone(),
            files: manifest.files.clone(),
        });
    if let Some(entry) = &appended {
        manifest.origin.push(entry.clone());
        let list = Value::Array(manifest.origin.iter().map(entry_value).collect());
        let text = files
            .get(MANIFEST_PATH)
            .and_then(|b| std::str::from_utf8(b).ok())
            .and_then(|t| rewrite(t, |m| m.insert("origin".to_string(), list).map_or((), drop)))
            .expect("a checked manifest is a JSON object in UTF-8");
        files.insert(MANIFEST_PATH.to_string(), text.into_bytes());
    }
    Arrival {
        files: Some(files),
        manifest: Some(manifest),
        appended,
        errors: vec![],
        warnings,
    }
}

/// A person marking a package as theirs: its manifest without the last origin entry (without `origin` when that was
/// the only one). What earlier hands recorded stays.
pub fn remove_last_origin(text: &str) -> Result<Removal, Vec<PackageDiagnostic>> {
    let (manifest, _) = manifest_from(text, PackageSource::Authored)?;
    let mut origin = manifest.origin;
    let Some(removed) = origin.pop() else {
        return Ok(Removal {
            text: None,
            removed: None,
            remaining: 0,
        });
    };
    let remaining = origin.len();
    let text = rewrite(text, |m| {
        if origin.is_empty() {
            m.remove("origin");
        } else {
            m.insert(
                "origin".to_string(),
                Value::Array(origin.iter().map(entry_value).collect()),
            );
        }
    });
    Ok(Removal {
        text,
        removed: Some(removed),
        remaining,
    })
}

/// The last part of a path, `/` or `\` separated, trailing separators aside; and the part before it.
fn last_parts(path: &str) -> (Option<&str>, Option<&str>) {
    let mut parts = path.split(['/', '\\']).filter(|p| !p.is_empty()).rev();
    (parts.next(), parts.next())
}

/// The source to record when none is given: the folder's own name, never its path. "a local folder" for a name that
/// may be a user's: the home folder, any folder of `Users` or `home`, or a name holding the home folder's.
pub fn folder_source(folder: &str, home: Option<&str>) -> String {
    let unnamed = || "a local folder".to_string();
    let (Some(name), parent) = last_parts(folder) else {
        return unnamed();
    };
    let of_users = parent.is_some_and(|p| p.eq_ignore_ascii_case("users") || p.eq_ignore_ascii_case("home"));
    let holds_user = home.and_then(|h| last_parts(h).0).is_some_and(|user| {
        let user = user.to_lowercase();
        let name = name.to_lowercase();
        name == user || name.split(|c: char| !c.is_alphanumeric()).any(|w| w == user)
    });
    if of_users || holds_user || !is_source(name) {
        unnamed()
    } else {
        name.to_string()
    }
}

/// Whether a source given by hand reads as a path of this machine, which a manifest must not carry: an absolute,
/// home-relative or dot-relative path, a `file:` URL, a drive or a share, as the whole text or as a word of it (between
/// spaces, brackets and quotes), or text holding the home folder's path.
pub fn is_local_path(source: &str, home: Option<&str>) -> bool {
    let s = source.trim().to_lowercase();
    let drive = |t: &str| matches!(t.as_bytes(), [d, b':', b'/' | b'\\', ..] if d.is_ascii_alphabetic());
    let starts = ["/", "~", "./", "../", "\\", "file:"].iter().any(|p| s.starts_with(p));
    // a word alone may be punctuation or "about": "MIT / Apache-2.0", "~5 files", "one file: this"
    let word = |t: &str| {
        let rooted = (t.starts_with('/') || t.starts_with('\\')) && t.chars().any(char::is_alphanumeric);
        let home_relative = t.starts_with('~') && t.contains(['/', '\\']);
        let url = t.strip_prefix("file:").is_some_and(|rest| !rest.is_empty());
        drive(t) || rooted || home_relative || url || t.starts_with("./") || t.starts_with("../")
    };
    let apart = |c: char| c.is_whitespace() || "()[]{}<>\"'`,;".contains(c);
    let home = home
        .map(|h| h.trim_end_matches(['/', '\\']).to_lowercase())
        .filter(|h| h.len() > 1);
    drive(&s) || starts || s == "." || s == ".." || s.split(apart).any(word) || home.is_some_and(|h| s.contains(&h))
}
