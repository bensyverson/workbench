//! The notices report of the packages a workbench is made of: what each declares, where it came from, whether it was
//! modified since, and the license texts. It lists; it computes no license for the workbench, and it refuses nothing.
//! Nothing in a package may forge or reorder a line of it: every such character is spelled out, and a license's text is
//! set in from the margin.

use crate::check::{Files, PackageSource, file_hashes};
use crate::codes::{PackageDiagnostic, diag};
use crate::license::{LICENSE_PATH, LicenseName, is_license_file, is_license_text, license_name};
use crate::manifest::{MANIFEST_PATH, Manifest, OriginEntry, manifest_from};
use crate::origin::{Field, OriginChanges, entry_changes, origin_changes};
use crate::paths::{is_dot_path, is_format_control};
use crate::pretty::pretty;
use wb_base::json::Value;

/// A way a license's terms bear on a use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Term {
    Noncommercial,
    NoDerivatives,
    ShareAlike,
}

impl Term {
    pub fn name(self) -> &'static str {
        match self {
            Term::Noncommercial => "noncommercial",
            Term::NoDerivatives => "no-derivatives",
            Term::ShareAlike => "share-alike",
        }
    }
}

/// An SPDX identifier and the terms it carries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlaggedLicense {
    pub id: String,
    pub terms: Vec<Term>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WarningKind {
    /// No license is declared on a package from elsewhere.
    AllRightsReserved,
    /// A license is declared, or a license file listed, with no text to carry.
    NoLicenseText,
    /// A license file that is not UTF-8, printed as far as it can be read.
    NotText,
    /// The license or a license file differs from what arrived.
    LicenseChanged,
    /// A license file, or one that looks like it, that ships and is not printed.
    NotPrinted,
    /// A link, which is not read: what is behind it is not in the report.
    Skipped,
}

impl WarningKind {
    fn name(self) -> &'static str {
        match self {
            WarningKind::AllRightsReserved => "all-rights-reserved",
            WarningKind::NoLicenseText => "no-license-text",
            WarningKind::NotText => "not-text",
            WarningKind::LicenseChanged => "license-changed",
            WarningKind::NotPrinted => "not-printed",
            WarningKind::Skipped => "skipped-link",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Warning {
    pub kind: WarningKind,
    pub message: String,
}

/// One package of the report.
pub struct PackageNotice {
    pub label: String,
    pub name: String,
    pub version: String,
    pub license: Option<String>,
    pub origin: Vec<OriginEntry>,
    pub changes: Option<OriginChanges>,
    pub terms: Vec<FlaggedLicense>,
    /// Its license files as (path, text), by path.
    pub texts: Vec<(String, String)>,
    pub warnings: Vec<Warning>,
}

/// A package whose manifest cannot be read: it is named, never left out.
pub struct Unread {
    pub label: String,
    pub diagnostics: Vec<PackageDiagnostic>,
    pub texts: Vec<(String, String)>,
}

/// The report's data.
pub struct Notices {
    pub packages: Vec<PackageNotice>,
    pub unread: Vec<Unread>,
}

impl Notices {
    /// Records that the link at `path` in the package `label` was not read.
    pub fn skipped_link(&mut self, label: &str, path: &str) {
        let message = format!(
            "{} is a link, which is not read: what is behind it is not in this report",
            quoted_path(path)
        );
        for p in self.packages.iter_mut().filter(|p| p.label == label) {
            p.warnings.push(Warning {
                kind: WarningKind::Skipped,
                message: message.clone(),
            });
        }
    }

    /// Whether a page carrying these packages must carry the report: one declares a license, holds a license file, has
    /// an origin or a warning (a skipped link among them), or cannot be read.
    pub fn belongs_in_a_page(&self) -> bool {
        !self.unread.is_empty()
            || self
                .packages
                .iter()
                .any(|p| p.license.is_some() || !p.origin.is_empty() || !p.texts.is_empty() || !p.warnings.is_empty())
    }
}

fn terms_of(id: &str) -> Vec<Term> {
    let id = id.to_ascii_lowercase();
    let has = |prefixes: &[&str]| prefixes.iter().any(|p| id.starts_with(p));
    let cc = |kind: &str| {
        ["cc-by-", "cc-by-nc-"].iter().any(|p| {
            id.strip_prefix(p)
                .is_some_and(|r| r == kind || r.starts_with(&format!("{kind}-")))
        })
    };
    let mut terms = Vec::new();
    if id == "cc-by-nc" || has(&["cc-by-nc-", "polyform-noncommercial-"]) {
        terms.push(Term::Noncommercial);
    }
    if cc("nd") {
        terms.push(Term::NoDerivatives);
    }
    let families = [
        "gpl-",
        "agpl-",
        "lgpl-",
        "gfdl-",
        "mpl-",
        "epl-",
        "eupl-",
        "osl-",
        "cddl-",
        "sspl-",
        "odbl-",
        "cern-ohl-s-",
        "cern-ohl-w-",
    ];
    if cc("sa") || has(&families) {
        terms.push(Term::ShareAlike);
    }
    terms
}

/// The identifiers in license expressions whose terms bear on a use, each once, in the order met.
pub fn license_terms<'a>(expressions: impl IntoIterator<Item = &'a str>) -> Vec<FlaggedLicense> {
    let mut out: Vec<FlaggedLicense> = Vec::new();
    for x in expressions {
        for id in x.split([' ', '(', ')']).filter(|t| !t.is_empty()) {
            let terms = terms_of(id);
            if !terms.is_empty() && !out.iter().any(|f| f.id == id) {
                out.push(FlaggedLicense {
                    id: id.to_string(),
                    terms,
                });
            }
        }
    }
    out
}

fn declared(license: Option<&str>) -> &str {
    license.unwrap_or("none declared")
}

fn warnings_of(manifest: &Manifest, files: &Files, changes: Option<&OriginChanges>) -> Vec<Warning> {
    let mut out = Vec::new();
    let mut warn = |kind, message: String| out.push(Warning { kind, message });
    if manifest.license.is_none() && !manifest.origin.is_empty() {
        let was = manifest.origin.iter().rev().find_map(|e| e.license.as_deref());
        warn(
            WarningKind::AllRightsReserved,
            match was {
                Some(was) => format!(
                    "no license is declared, on a package that arrived under {was}: restore the license it arrived with"
                ),
                None => "no license is declared on a package from elsewhere: it is someone else's, all rights reserved; get their permission before passing it on".to_string(),
            },
        );
    }
    let no_text = manifest.license.is_some() && !files.iter().any(|(p, b)| is_license_text(p) && says_something(b));
    if no_text {
        warn(
            WarningKind::NoLicenseText,
            format!("the license is declared but there is no license text, such as {LICENSE_PATH}, to carry with it"),
        );
    }
    for p in manifest.files.keys() {
        // already said above
        let declared_text = no_text && p == LICENSE_PATH;
        if is_license_file(p) && !declared_text && !files.contains_key(p) {
            warn(
                WarningKind::NoLicenseText,
                format!(
                    "{} is listed in the manifest but the package does not hold it",
                    quoted_path(p)
                ),
            );
        }
    }
    for (p, b) in files.iter() {
        let Some(name) = license_name(p) else { continue };
        if !printed(name, b) {
            warn(
                WarningKind::NotPrinted,
                format!(
                    "{} ships with the package but is not printed here: read it",
                    quoted_path(p)
                ),
            );
        } else if std::str::from_utf8(b).is_err() {
            warn(
                WarningKind::NotText,
                format!(
                    "{} is not UTF-8 text: what could not be read shows as U+FFFD",
                    quoted_path(p)
                ),
            );
        }
    }
    if let Some(c) = changes
        && (c.fields.contains(&Field::License) || c.changed.iter().chain(&c.removed).any(|p| is_license_file(p)))
    {
        warn(
            WarningKind::LicenseChanged,
            "the license or its text differs from what arrived: keep the upstream's terms and copyright lines"
                .to_string(),
        );
    }
    out
}

/// Text without the byte order mark an editor may have saved first.
fn unmarked(text: &str) -> &str {
    text.strip_prefix('\u{feff}').unwrap_or(text)
}

fn says_something(bytes: &[u8]) -> bool {
    !unmarked(&String::from_utf8_lossy(bytes)).trim().is_empty()
}

/// Whether a license file's bytes go in the report: a name that says so, and no NUL, which no text holds.
fn printed(name: LicenseName, bytes: &[u8]) -> bool {
    name == LicenseName::Text && !bytes.contains(&0)
}

fn license_texts(files: &Files) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = files
        .iter()
        .filter(|(p, b)| license_name(p).is_some_and(|n| printed(n, b)))
        .map(|(p, b)| (p.clone(), unmarked(&String::from_utf8_lossy(b)).to_string()))
        .collect();
    out.sort_by(|a, b| a.0.encode_utf16().cmp(b.0.encode_utf16()));
    out
}

/// The report's data for packages held as (label, files), by label. "Modified" is derived from the files as they are,
/// not from the manifest's hashes.
pub fn notices_of(packages: &[(String, Files)]) -> Notices {
    let mut ordered: Vec<&(String, Files)> = packages.iter().collect();
    ordered.sort_by(|a, b| a.0.encode_utf16().cmp(b.0.encode_utf16()));
    let mut out = Notices {
        packages: vec![],
        unread: vec![],
    };
    for (label, all) in ordered {
        let files: Files = all
            .iter()
            .filter(|(p, _)| !is_dot_path(p))
            .map(|(p, b)| (p.clone(), b.clone()))
            .collect();
        let read = match files.get(MANIFEST_PATH).map(|b| std::str::from_utf8(b)) {
            Some(Ok(text)) => manifest_from(text, PackageSource::Authored),
            _ => Err(vec![diag(
                "K001",
                format!("the package has no {MANIFEST_PATH} in UTF-8 text"),
                format!("write {MANIFEST_PATH}, or give a package's folder"),
                None,
            )]),
        };
        let texts = license_texts(&files);
        let manifest = match read {
            Ok((m, _)) => m,
            Err(diagnostics) => {
                out.unread.push(Unread {
                    label: label.clone(),
                    diagnostics,
                    texts,
                });
                continue;
            }
        };
        let changes = origin_changes(&manifest, &file_hashes(&files));
        let licenses = std::iter::once(&manifest.license)
            .chain(manifest.origin.iter().map(|e| &e.license))
            .filter_map(|l| l.as_deref());
        out.packages.push(PackageNotice {
            label: label.clone(),
            terms: license_terms(licenses),
            warnings: warnings_of(&manifest, &files, changes.as_ref()),
            changes,
            texts,
            name: manifest.name,
            version: manifest.version,
            license: manifest.license,
            origin: manifest.origin,
        });
    }
    out
}

/// Whether `c` could end, overwrite, hide or reorder a line.
fn is_unseen(c: char) -> bool {
    c != '\t' && (c.is_control() || matches!(c, '\u{2028}' | '\u{2029}') || is_format_control(c))
}

/// `line` with every such character spelled out as `\uXXXX`: file names, labels, sources and license texts are not the
/// kit's.
pub fn visible(line: &str) -> String {
    let mut out = String::new();
    for c in line.chars() {
        if is_unseen(c) {
            let mut units = [0; 2];
            for u in c.encode_utf16(&mut units) {
                out.push_str(&format!("\\u{u:04x}"));
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn quoted(s: &str) -> String {
    format!("\"{}\"", visible(&s.replace('\\', "\\\\").replace('"', "\\\"")))
}

/// A file's path as the report names it: quoted unless it is plain, so no name reads as more of a list.
fn quoted_path(p: &str) -> String {
    if p.chars().all(|c| c.is_ascii_alphanumeric() || "._-/".contains(c)) {
        p.to_string()
    } else {
        quoted(p)
    }
}

/// One origin entry in a line: its source is not the kit's.
pub fn origin_line(e: &OriginEntry) -> String {
    format!(
        "{} {}, license {}, from {}",
        e.name,
        e.version,
        declared(e.license.as_deref()),
        quoted(&e.source)
    )
}

fn field_name(f: &Field) -> &'static str {
    match f {
        Field::Name => "name",
        Field::Version => "version",
        Field::License => "license",
    }
}

/// What differs, in words; empty when nothing does.
fn differences(c: &OriginChanges) -> String {
    let fields: Vec<&str> = c.fields.iter().map(field_name).collect();
    let mut parts = vec![fields.join(", ")];
    for (what, paths) in [("changed", &c.changed), ("added", &c.added), ("removed", &c.removed)] {
        if !paths.is_empty() {
            let names: Vec<String> = paths.iter().map(|p| quoted_path(p)).collect();
            parts.push(format!("{what} {}", names.join(", ")));
        }
    }
    parts.retain(|p| !p.is_empty());
    parts.join("; ")
}

fn modified(c: &OriginChanges) -> String {
    if c.modified() {
        format!("yes ({})", differences(c))
    } else {
        "no".to_string()
    }
}

/// The origin list's lines: each entry, and under a later one what differed from the entry before it.
fn origin_lines(origin: &[OriginEntry]) -> Vec<String> {
    let mut lines = Vec::new();
    for (i, e) in origin.iter().enumerate() {
        lines.push(format!("    {}. {}", i + 1, origin_line(e)));
        if i > 0 {
            let c = entry_changes(&origin[i - 1], e);
            if c.modified() {
                lines.push(format!("       differs from entry {i}: {}", differences(&c)));
            }
        }
    }
    lines
}

fn flagged(f: &FlaggedLicense) -> String {
    let terms: Vec<&str> = f.terms.iter().map(|t| t.name()).collect();
    format!("{} ({})", f.id, terms.join(", "))
}

fn titled(name: &str, version: &str, label: &str) -> String {
    if name == label {
        format!("{name} {version}")
    } else {
        format!("{name} {version} (folder {label})")
    }
}

/// A license's text set in from the margin, so no line of it reads as one of the report's.
fn indented(text: &str, out: &mut Vec<String>) {
    let text = text.replace("\r\n", "\n");
    let mut lines: Vec<&str> = text
        .split(['\r', '\n', '\u{b}', '\u{c}', '\u{85}', '\u{2028}', '\u{2029}'])
        .collect();
    while lines.last() == Some(&"") {
        lines.pop();
    }
    out.extend(lines.iter().map(|l| {
        if l.is_empty() {
            String::new()
        } else {
            format!("    {l}")
        }
    }));
}

/// The report as text, ending in a newline: the same packages make the same bytes.
pub fn format_notices(notices: &Notices) -> String {
    let count = match notices.packages.len() + notices.unread.len() {
        0 => "no packages".to_string(),
        1 => "1 package".to_string(),
        n => format!("{n} packages"),
    };
    let mut lines = vec![
        format!("Notices: {count}"),
        "The kit records what it saw and proves no authorship. It computes no license for the workbench.".to_string(),
        "It names terms only for the license identifiers it recognizes: read the texts.".to_string(),
    ];
    let mut texts: Vec<(String, &(String, String))> = Vec::new();
    for p in &notices.packages {
        let title = titled(&p.name, &p.version, &p.label);
        lines.push(String::new());
        lines.push(title.clone());
        lines.push(format!("  license: {}", declared(p.license.as_deref())));
        match &p.changes {
            Some(c) => {
                lines.push("  origin, oldest first:".to_string());
                lines.extend(origin_lines(&p.origin));
                lines.push(format!("  modified since it last arrived: {}", modified(c)));
            }
            None => lines.push("  origin: none recorded".to_string()),
        }
        if !p.terms.is_empty() {
            let terms: Vec<String> = p.terms.iter().map(flagged).collect();
            lines.push(format!("  terms that bear on the use: {}", terms.join("; ")));
        }
        lines.extend(p.warnings.iter().map(|w| format!("  WARNING: {}", w.message)));
        texts.extend(p.texts.iter().map(|t| (title.clone(), t)));
    }
    for u in &notices.unread {
        lines.push(String::new());
        lines.push(format!(
            "{}: its manifest cannot be read, so its license and origin are not listed here",
            u.label
        ));
        texts.extend(u.texts.iter().map(|t| (u.label.clone(), t)));
    }
    if !texts.is_empty() {
        lines.push(String::new());
        lines.push("License texts".to_string());
    }
    for (title, (path, text)) in texts {
        lines.push(String::new());
        lines.push(format!("{title}, {}:", quoted_path(path)));
        indented(text, &mut lines);
    }
    let mut out: String = lines.iter().map(|l| visible(l) + "\n").collect();
    if out.is_empty() {
        out.push('\n');
    }
    out
}

fn texts_value(texts: &[(String, String)]) -> Value {
    Value::Array(
        texts
            .iter()
            .map(|(p, t)| Value::object([("path", Value::string(p)), ("text", Value::string(t))]))
            .collect(),
    )
}

fn changes_value(c: &OriginChanges) -> Value {
    let strings = |v: &[String]| Value::Array(v.iter().map(Value::string).collect());
    let fields = c.fields.iter().map(|f| Value::string(field_name(f)));
    Value::object([
        ("modified", Value::Bool(c.modified())),
        ("fields", Value::Array(fields.collect())),
        ("changed", strings(&c.changed)),
        ("added", strings(&c.added)),
        ("removed", strings(&c.removed)),
    ])
}

fn package_value(p: &PackageNotice) -> Value {
    let license = |l: &Option<String>| l.as_ref().map_or(Value::Null, Value::string);
    let origin = p.origin.iter().enumerate().map(|(i, e)| {
        let mut entry = vec![
            ("source", Value::string(&e.source)),
            ("name", Value::string(&e.name)),
            ("version", Value::string(&e.version)),
            ("license", license(&e.license)),
        ];
        if i > 0 {
            entry.push(("differed", changes_value(&entry_changes(&p.origin[i - 1], e))));
        }
        Value::object(entry)
    });
    let changes = p.changes.as_ref().map_or(Value::Null, changes_value);
    let terms = p.terms.iter().map(|f| {
        let names = f.terms.iter().map(|t| Value::string(t.name()));
        Value::object([("id", Value::string(&f.id)), ("terms", Value::Array(names.collect()))])
    });
    let warnings = p.warnings.iter().map(|w| {
        Value::object([
            ("kind", Value::string(w.kind.name())),
            ("message", Value::string(&w.message)),
        ])
    });
    Value::object([
        ("label", Value::string(&p.label)),
        ("name", Value::string(&p.name)),
        ("version", Value::string(&p.version)),
        ("license", license(&p.license)),
        ("origin", Value::Array(origin.collect())),
        ("changes", changes),
        ("terms", Value::Array(terms.collect())),
        ("warnings", Value::Array(warnings.collect())),
        ("texts", texts_value(&p.texts)),
    ])
}

/// The report as JSON, ending in a newline: a character [`visible`] would spell out is escaped, so a string reads back
/// as it was.
pub fn notices_json(notices: &Notices) -> String {
    let unread = notices.unread.iter().map(|u| {
        let found = u
            .diagnostics
            .iter()
            .map(|d| Value::string(format!("{} {}", d.code, d.message)));
        Value::object([
            ("label", Value::string(&u.label)),
            ("diagnostics", Value::Array(found.collect())),
            ("texts", texts_value(&u.texts)),
        ])
    });
    let report = Value::object([
        (
            "packages",
            Value::Array(notices.packages.iter().map(package_value).collect()),
        ),
        ("unread", Value::Array(unread.collect())),
    ]);
    pretty(&report)
        .split_terminator('\n')
        .map(|l| visible(l) + "\n")
        .collect()
}
