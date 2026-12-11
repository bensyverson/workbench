//! The package codes and the diagnostic they come in.

use wb_base::{Code, Severity};

const fn error(code: &'static str, title: &'static str) -> Code {
    Code {
        code,
        severity: Severity::Error,
        title,
    }
}

const fn warning(code: &'static str, title: &'static str) -> Code {
    Code {
        code,
        severity: Severity::Warning,
        title,
    }
}

/// Every code this crate gives; the README's Codes table is this list. K003 and K008 to K022 of
/// The retired JS package module belong to the JS DSL (imports, entry exports, examples run, UI modules) and are not
/// carried; their numbers are not reused here.
pub const CODES: &[Code] = &[
    error(
        "K001",
        "No wb-package.json, or one that is not UTF-8 text, JSON with no repeated key, or a JSON object",
    ),
    error(
        "K002",
        "A manifest field that is missing, unknown or the wrong shape: a glob, a path that is not a normalized relative path or names a dotfile, a module that does not end in .bench, a path with a format control or a file and a folder of one name, a bad name (page, the built-in page's, among them), version, license expression, hash, refusal code or origin entry, a module that is both an example and a refusal",
    ),
    error(
        "K004",
        "A file the manifest names (in files, modules, examples or refusals) that files does not list, or a declared license with no LICENSE in files; or a file in files that the package does not hold",
    ),
    error("K005", "A file in the package that the manifest's files does not list"),
    error(
        "K006",
        "A file whose hash is not the one the manifest lists: it changed after the package was hashed",
    ),
    error("K007", "A .bench module that is not UTF-8 text"),
    error(
        "K025",
        "A package holds one path twice: its file list names the same path more than once, and no copy is picked",
    ),
    error(
        "K026",
        "A manifest's targets names a profile the kit has none of (found by `wb check`, which knows the profiles)",
    ),
    warning(
        "K023",
        "A .bench file the package holds that no list of the manifest (modules, examples, refusals) names: the package is the files it lists",
    ),
    warning(
        "K027",
        "A bundled page over the 16 MiB a published artifact holds: `wb bundle` writes it, but a publish refuses it",
    ),
    warning(
        "K024",
        "A file in the package folder that is not UTF-8 text and that the manifest does not list: it is no part of the package (one the manifest lists is the package's own)",
    ),
    error(
        "K010",
        "A bundle that is not { \"format\": \"wb-bundle\", \"files\": { path: text | { \"base64\": bytes } } }",
    ),
];

/// One refusal: what is wrong and what to write instead. `file` is the package path it is about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackageDiagnostic {
    pub code: &'static str,
    pub severity: Severity,
    pub message: String,
    pub fix: String,
    pub file: Option<String>,
}

pub(crate) fn warn(
    code: &'static str,
    message: impl Into<String>,
    fix: impl Into<String>,
    file: Option<&str>,
) -> PackageDiagnostic {
    PackageDiagnostic {
        severity: Severity::Warning,
        ..diag(code, message, fix, file)
    }
}

pub(crate) fn diag(
    code: &'static str,
    message: impl Into<String>,
    fix: impl Into<String>,
    file: Option<&str>,
) -> PackageDiagnostic {
    PackageDiagnostic {
        code,
        severity: Severity::Error,
        message: message.into(),
        fix: fix.into(),
        file: file.map(str::to_string),
    }
}
