//! The manifest, `wb-package.json`: data a host reads before it runs any of the package's code.

use crate::check::PackageSource;
use crate::codes::{PackageDiagnostic, diag};
use crate::hash::FileHashes;
use crate::license::{LICENSE_PATH, is_license_expression, is_license_text};
use crate::paths::{file_and_folder, is_dot_path, is_module_path, is_package_path};
use wb_base::{OrderedMap, Value, parse};

pub const MANIFEST_PATH: &str = "wb-package.json";

/// Names no package may take, besides a reserved word (`bench_syntax::lexer::is_reserved`): the built-in page's, which
/// the workbench and the hosts tell its part and its wires by.
const RESERVED_NAMES: &[&str] = &["page"];
const KEYS: &[&str] = &[
    "name",
    "version",
    "description",
    "license",
    "modules",
    "examples",
    "refusals",
    "targets",
    "files",
    "origin",
];
const ORIGIN_KEYS: &[&str] = &["source", "name", "version", "license", "files"];

/// A module the checker must refuse, and the diagnostic code it must refuse it with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    pub module: String,
    pub code: String,
}

/// What a package was when it arrived from elsewhere. The kit's tools write these; a package made
/// here has none.
#[derive(Clone, Debug, PartialEq)]
pub struct OriginEntry {
    pub source: String,
    pub name: String,
    pub version: String,
    pub license: Option<String>,
    pub files: FileHashes,
}

/// A manifest that passed every rule.
#[derive(Clone, Debug, PartialEq)]
pub struct Manifest {
    pub name: String,
    pub version: String,
    pub description: Option<String>,
    pub license: Option<String>,
    /// The package's `.bench` files, exact paths: what `use <package>` finds.
    pub modules: Vec<String>,
    /// Programs that must check clean: the package's regression suite.
    pub examples: Vec<String>,
    pub refusals: Vec<Refusal>,
    /// The kit's target profiles the package promises to run on (`wb check` holds its Programs to each). Only the
    /// spelling is checked here; whether the kit has a profile of the name is the checker's, which knows the profiles.
    pub targets: Vec<String>,
    pub files: FileHashes,
    pub origin: Vec<OriginEntry>,
}

fn is_name(s: &str) -> bool {
    let mut chars = s.chars();
    matches!(chars.next(), Some('a'..='z')) && chars.all(|c| matches!(c, 'a'..='z' | '0'..='9'))
}

/// A profile name: lowercase letters, digits and hyphens, starting with a letter.
fn is_profile_name(s: &str) -> bool {
    let mut chars = s.chars();
    matches!(chars.next(), Some('a'..='z')) && chars.all(|c| matches!(c, 'a'..='z' | '0'..='9' | '-'))
}

fn is_numeric_id(s: &str) -> bool {
    s == "0" || (!s.is_empty() && !s.starts_with('0') && s.bytes().all(|b| b.is_ascii_digit()))
}

fn is_dotted_ids(s: &str) -> bool {
    s.split('.')
        .all(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'))
}

/// Semantic versioning 2.0.0's grammar.
fn is_semver(s: &str) -> bool {
    let (rest, build) = match s.split_once('+') {
        Some((r, b)) => (r, Some(b)),
        None => (s, None),
    };
    if build.is_some_and(|b| !is_dotted_ids(b)) {
        return false;
    }
    let (core, pre) = match rest.split_once('-') {
        Some((c, p)) => (c, Some(p)),
        None => (rest, None),
    };
    if pre.is_some_and(|p| !is_dotted_ids(p)) {
        return false;
    }
    let parts: Vec<&str> = core.split('.').collect();
    parts.len() == 3 && parts.iter().all(|p| is_numeric_id(p))
}

/// `sha256-` and 43 base64 characters and `=`: a SHA-256 digest in the Subresource Integrity spelling.
fn is_hash(s: &str) -> bool {
    s.strip_prefix("sha256-")
        .and_then(|h| h.strip_suffix('='))
        .is_some_and(|h| h.len() == 43 && h.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'/'))
}

/// A refusal's code: the registry's shape, capital letters then three or more digits, or a language's own problem code,
/// the name of its `check` problem's case (MODULES.md `[check.code]`): an identifier starting with a lowercase letter.
fn is_diagnostic_code(s: &str) -> bool {
    let letters = s.bytes().take_while(u8::is_ascii_uppercase).count();
    let digits = &s[letters..];
    let registry = letters > 0 && digits.len() >= 3 && digits.bytes().all(|b| b.is_ascii_digit());
    let problem = s.bytes().next().is_some_and(|b| b.is_ascii_lowercase() || b == b'_')
        && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
    registry || problem
}

/// Whether `s` can be recorded as a source: one line that says something.
pub fn is_source(s: &str) -> bool {
    !s.trim().is_empty()
        && !s
            .chars()
            .any(|c| c <= '\u{1f}' || c == '\u{7f}' || c == '\u{2028}' || c == '\u{2029}')
}

struct Check {
    ds: Vec<PackageDiagnostic>,
}

impl Check {
    fn bad(&mut self, message: String, fix: &str) {
        self.ds.push(diag("K002", message, fix, Some(MANIFEST_PATH)));
    }

    /// A path field: a normalized relative path to a module (`.bench`), no glob.
    fn path<'a>(&mut self, v: Option<&'a Value>, at: &str) -> Option<&'a str> {
        let Some(Value::String(p)) = v else {
            self.bad(
                format!("{at} must be a path string"),
                &format!("write {at} as a path such as \"lib/noise.bench\""),
            );
            return None;
        };
        if p.contains(['*', '?']) {
            self.bad(
                format!("{at} is \"{p}\": a glob; a manifest lists exact paths"),
                "list each file by its exact path",
            );
        } else if !is_package_path(p) {
            self.bad(
                format!("{at} is \"{p}\", not a normalized relative path (no leading \"/\", \".\", \"..\", empty part, backslash or format control)"),
                "write it relative to the package folder, with \"/\", such as \"lib/noise.bench\"",
            );
        } else if !is_module_path(p) {
            self.bad(
                format!("{at} is \"{p}\", which does not end in \".bench\"; a module is a .bench file"),
                "name a file whose name ends in \".bench\" (lowercase), such as \"lib/noise.bench\"",
            );
        } else {
            return Some(p);
        }
        None
    }

    /// An array of module paths; the good ones are returned and `named`.
    fn paths(&mut self, v: &Value, key: &str, named: &mut Vec<String>) -> Vec<String> {
        let Value::Array(items) = v else {
            self.bad(
                format!("\"{key}\" must be an array of file paths"),
                &format!("write \"{key}\": [\"{key}/a.bench\"]"),
            );
            return vec![];
        };
        let mut out = Vec::new();
        for (i, item) in items.iter().enumerate() {
            if let Some(p) = self.path(Some(item), &format!("\"{key}[{i}]\"")) {
                named.push(p.to_string());
                out.push(p.to_string());
            }
        }
        out
    }

    fn targets(&mut self, v: &Value) -> Vec<String> {
        let fix =
            "write \"targets\": [\"full\"]: the names of the kit's target profiles (`wb check --help` lists them)";
        let Value::Array(items) = v else {
            self.bad("\"targets\" must be an array of profile names".into(), fix);
            return vec![];
        };
        let mut out: Vec<String> = Vec::new();
        for (i, item) in items.iter().enumerate() {
            match item {
                Value::String(n) if is_profile_name(n) => {
                    if out.contains(n) {
                        self.bad(format!("\"targets\" names \"{n}\" twice"), "name each profile once");
                    } else {
                        out.push(n.clone());
                    }
                }
                other => {
                    let got = match other {
                        Value::String(n) => format!(" (got \"{n}\")"),
                        _ => String::new(),
                    };
                    self.bad(
                        format!("\"targets[{i}]\" must be a profile name: lowercase letters, digits and hyphens, starting with a letter{got}"),
                        fix,
                    );
                }
            }
        }
        out
    }

    fn refusals(&mut self, v: &Value, examples: &[String], named: &mut Vec<String>) -> Vec<Refusal> {
        let Value::Array(items) = v else {
            self.bad(
                "\"refusals\" must be an array of { module, code }".into(),
                "write \"refusals\": [{ \"module\": \"refusals/r01.bench\", \"code\": \"L004\" }]",
            );
            return vec![];
        };
        let mut out = Vec::new();
        for (i, r) in items.iter().enumerate() {
            let at = format!("\"refusals[{i}]\"");
            let Value::Object(o) = r else {
                self.bad(
                    format!("{at} must be {{ module, code }}"),
                    "write { \"module\": \"refusals/r01.bench\", \"code\": \"L004\" }",
                );
                continue;
            };
            for k in o.keys() {
                if k != "module" && k != "code" {
                    self.bad(
                        format!("{at} has an unknown key \"{k}\""),
                        "refusals takes module and code",
                    );
                }
            }
            let module = self.path(o.get("module"), &format!("{at}.module")).map(str::to_string);
            if let Some(m) = &module {
                named.push(m.clone());
                if examples.contains(m) {
                    self.bad(
                        format!("{at}.module \"{m}\" is also in \"examples\"; an example must check clean and a refusal must be refused"),
                        "list the file in one of the two",
                    );
                }
            }
            let code = match o.get("code") {
                Some(Value::String(c)) if is_diagnostic_code(c) => Some(c.clone()),
                other => {
                    let got = match other {
                        Some(Value::String(c)) => format!(" (got \"{c}\")"),
                        _ => String::new(),
                    };
                    self.bad(
                        format!("{at}.code must be a diagnostic code: capital letters and three or more digits, or a problem's case name{got}"),
                        "write \"code\": \"L004\", the code the checker refuses the module with, or the name of the `check` problem's case",
                    );
                    None
                }
            };
            if let (Some(module), Some(code)) = (module, code) {
                out.push(Refusal { module, code });
            }
        }
        out
    }

    /// A map of path to hash; `at` names it in a message. `listed` says what a path may be.
    fn hashes(&mut self, v: &Value, at: &str, fix: &str) -> Option<FileHashes> {
        let Value::Object(m) = v else {
            self.bad(format!("{at} must be an object of path to \"sha256-<base64>\""), fix);
            return None;
        };
        let mut out = OrderedMap::new();
        for (p, h) in m.iter() {
            if !is_package_path(p) {
                self.bad(
                    format!("{at} lists \"{p}\", not a normalized relative path"),
                    "list each file by its path relative to the package folder",
                );
            } else if is_dot_path(p) {
                self.bad(
                    format!(
                        "{at} lists \"{p}\", a dotfile: a path with a part starting with \".\" is not part of a package"
                    ),
                    "remove it from the list",
                );
            }
            match h {
                Value::String(s) if is_hash(s) => {
                    out.insert(p.clone(), s.clone());
                }
                other => {
                    let shown = match other {
                        Value::String(s) => format!("{s:?}"),
                        _ => "a non-string".into(),
                    };
                    self.bad(
                        format!("{at} gives \"{p}\" the hash {shown}, not \"sha256-<base64>\""),
                        fix,
                    );
                }
            }
        }
        if let Some((file, inside)) = file_and_folder(out.keys().map(String::as_str)) {
            self.bad(
                format!("{at} lists \"{file}\" as a file and \"{inside}\" inside it: no folder can hold both"),
                "rename one of them",
            );
        }
        Some(out)
    }

    fn origin(&mut self, v: &Value) -> Vec<OriginEntry> {
        let written = "the kit's tools write \"origin\"";
        let Value::Array(items) = v else {
            self.bad(
                format!(
                    "\"origin\" must be a non-empty array of {{ {} }}",
                    ORIGIN_KEYS.join(", ")
                ),
                &format!("{written}; a package created here has none, so remove \"origin\""),
            );
            return vec![];
        };
        if items.is_empty() {
            self.bad(
                format!(
                    "\"origin\" must be a non-empty array of {{ {} }}",
                    ORIGIN_KEYS.join(", ")
                ),
                &format!("{written}; a package created here has none, so remove \"origin\""),
            );
            return vec![];
        }
        let fix = format!("{written}; restore the entry as it was written, or remove it");
        let mut out = Vec::new();
        for (i, e) in items.iter().enumerate() {
            let at = format!("origin[{i}]");
            let Value::Object(o) = e else {
                self.bad(
                    format!("\"{at}\" must be an object of {}", ORIGIN_KEYS.join(", ")),
                    &fix,
                );
                continue;
            };
            let before = self.ds.len();
            for k in o.keys() {
                if !ORIGIN_KEYS.contains(&k.as_str()) {
                    self.bad(
                        format!(
                            "\"{at}\" has an unknown key \"{k}\"; an entry takes {}",
                            ORIGIN_KEYS.join(", ")
                        ),
                        &fix,
                    );
                }
            }
            let source = match o.get("source") {
                Some(Value::String(s)) if is_source(s) => s.clone(),
                _ => {
                    self.bad(
                        format!("\"{at}.source\" must be one line saying where the package was taken from"),
                        &fix,
                    );
                    String::new()
                }
            };
            let name = match o.get("name") {
                Some(Value::String(s)) if is_name(s) => s.clone(),
                _ => {
                    self.bad(
                        format!(
                            "\"{at}.name\" must be a package name: lowercase letters and digits, starting with a letter"
                        ),
                        &fix,
                    );
                    String::new()
                }
            };
            let version = match o.get("version") {
                Some(Value::String(s)) if is_semver(s) => s.clone(),
                _ => {
                    self.bad(format!("\"{at}.version\" must be a semantic version"), &fix);
                    String::new()
                }
            };
            let license = match o.get("license") {
                Some(Value::Null) => None,
                Some(Value::String(s)) if is_license_expression(s) => Some(s.clone()),
                _ => {
                    self.bad(format!("\"{at}.license\" must be an SPDX license expression, or null for a package that declared none"), &fix);
                    None
                }
            };
            let files = match o.get("files") {
                Some(Value::Object(m)) => {
                    let mut files = OrderedMap::new();
                    for (p, h) in m.iter() {
                        if !is_package_path(p) || is_dot_path(p) {
                            self.bad(
                                format!("\"{at}.files\" lists \"{p}\", not a path of a package's file"),
                                &fix,
                            );
                        }
                        match h {
                            Value::String(s) if is_hash(s) => {
                                files.insert(p.clone(), s.clone());
                            }
                            _ => self.bad(
                                format!("\"{at}.files\" gives \"{p}\" a hash that is not \"sha256-<base64>\""),
                                &fix,
                            ),
                        }
                    }
                    files
                }
                _ => {
                    self.bad(
                        format!("\"{at}.files\" must be an object of path to \"sha256-<base64>\""),
                        &fix,
                    );
                    OrderedMap::new()
                }
            };
            if self.ds.len() == before {
                out.push(OriginEntry {
                    source,
                    name,
                    version,
                    license,
                    files,
                });
            }
        }
        out
    }
}

/// The K026 finding for `package`'s manifest promising a profile the kit has none of; `known` are the kit's profile names.
pub fn unknown_target(package: &str, name: &str, known: &[&str]) -> PackageDiagnostic {
    diag(
        "K026",
        format!("package `{package}` promises the target \"{name}\", and the kit has no profile of that name"),
        format!("name one of the kit's profiles in \"targets\": {}", known.join(", ")),
        Some(MANIFEST_PATH),
    )
}

/// Reads and checks a manifest's text. A leading byte order mark is ignored.
pub fn check_manifest(text: &str) -> Result<Manifest, Vec<PackageDiagnostic>> {
    manifest_from(text, PackageSource::Delivered).map(|(m, _)| m)
}

/// [`check_manifest`] for a manifest of a stated [`PackageSource`]: an author's own manifest that names a file its `files`
/// does not list (K004: a module, example, refusal or the license text) is read anyway, the finding a warning beside it.
pub fn manifest_from(
    text: &str,
    source: PackageSource,
) -> Result<(Manifest, Vec<PackageDiagnostic>), Vec<PackageDiagnostic>> {
    let mut warned = Vec::new();
    let k001 = |message: String| {
        vec![diag(
            "K001",
            message,
            format!("write {MANIFEST_PATH} as a JSON object: {{ \"name\", \"version\", \"modules\", \"files\" }}"),
            Some(MANIFEST_PATH),
        )]
    };
    let value = parse(text.strip_prefix('\u{feff}').unwrap_or(text))
        .map_err(|e| k001(format!("{MANIFEST_PATH} is not JSON ({})", e.message)))?;
    let Value::Object(m) = value else {
        return Err(k001(format!("{MANIFEST_PATH} is not a JSON object")));
    };
    let mut c = Check { ds: vec![] };
    for k in m.keys() {
        if !KEYS.contains(&k.as_str()) {
            let hint = if k == "dependencies" {
                "; a package depends on nothing but the kit and its own files"
            } else {
                ""
            };
            c.bad(
                format!("{MANIFEST_PATH} has an unknown key \"{k}\"{hint}"),
                &format!("remove \"{k}\"; the keys are {}", KEYS.join(", ")),
            );
        }
    }
    let got = |v: Option<&Value>| match v {
        Some(Value::String(s)) => format!(" (got \"{s}\")"),
        _ => String::new(),
    };
    let name = match m.get("name") {
        Some(Value::String(s)) if is_name(s) => {
            if RESERVED_NAMES.contains(&s.as_str()) {
                c.bad(
                    format!("\"name\" is \"{s}\", which no package may take"),
                    &format!("rename the package: '{s}' is the built-in page's name"),
                );
            }
            if bench_syntax::lexer::is_reserved(s) {
                c.bad(
                    format!("\"name\" is \"{s}\", a reserved word"),
                    &format!("rename the package: `use {s}` could not be written, because '{s}' is a keyword"),
                );
            }
            s.clone()
        }
        other => {
            c.bad(
                format!(
                    "\"name\" must be lowercase letters and digits, starting with a letter{}",
                    got(other)
                ),
                "write \"name\": \"tiles\"; it is the name `use` finds the package by",
            );
            String::new()
        }
    };
    let version = match m.get("version") {
        Some(Value::String(s)) if is_semver(s) => s.clone(),
        other => {
            c.bad(
                format!("\"version\" must be a semantic version such as \"0.4.0\"{}", got(other)),
                "write \"version\": \"0.1.0\"",
            );
            String::new()
        }
    };
    let description = match m.get("description") {
        None => None,
        Some(Value::String(s)) => Some(s.clone()),
        Some(_) => {
            c.bad(
                "\"description\" must be a string".into(),
                "write a sentence, or remove it",
            );
            None
        }
    };
    let license = match m.get("license") {
        None => None,
        Some(Value::String(s)) if is_license_expression(s) => Some(s.clone()),
        other => {
            let shown = match other {
                Some(Value::String(s)) => format!(" (got {s:?})"),
                _ => String::new(),
            };
            c.bad(
                format!("\"license\" must be an SPDX license expression{shown}: identifiers (no spaces inside one), joined with AND, OR or WITH in capitals, and parentheses"),
                "write \"license\" as the SPDX identifier of the license your LICENSE file holds, \"LicenseRef-<name>\" for terms of your own, or an expression such as \"<id> OR <id>\"; remove it to reserve all rights",
            );
            None
        }
    };
    let mut named = Vec::new();
    let modules = match m.get("modules") {
        None => {
            c.bad(
                "\"modules\" is missing: a package is the .bench files it lists".into(),
                "write \"modules\": [\"<name>.bench\"]",
            );
            vec![]
        }
        Some(v) => {
            let list = c.paths(v, "modules", &mut named);
            if matches!(v, Value::Array(a) if a.is_empty()) {
                c.bad(
                    "\"modules\" must be a non-empty array of file paths: a package is the .bench files it lists"
                        .into(),
                    "write \"modules\": [\"<name>.bench\"]",
                );
            }
            list
        }
    };
    let examples = m
        .get("examples")
        .map(|v| c.paths(v, "examples", &mut named))
        .unwrap_or_default();
    let refusals = m
        .get("refusals")
        .map(|v| c.refusals(v, &examples, &mut named))
        .unwrap_or_default();
    let targets = m.get("targets").map(|v| c.targets(v)).unwrap_or_default();
    let origin = m.get("origin").map(|v| c.origin(v)).unwrap_or_default();
    let files = match m.get("files") {
        None => {
            c.bad(
                "\"files\" must be an object of path to \"sha256-<base64>\"".into(),
                "list every file but the manifest with its hash",
            );
            None
        }
        Some(v) => c.hashes(v, "\"files\"", "list every file but the manifest with its hash"),
    };
    if let Some(files) = &files {
        if license.is_some() && !files.keys().any(|p| is_license_text(p)) {
            let d = source.hash_finding(
                "K004",
                format!("\"license\" is declared but \"files\" lists no license text at the package root or in LICENSES/, such as {LICENSE_PATH} or LICENSES/<id>.txt"),
                &format!("put the text in a file named {LICENSE_PATH} at the package root (or one per license, such as {LICENSE_PATH}-<id> or LICENSES/<id>.txt) and list it; or remove \"license\""),
                MANIFEST_PATH,
            );
            if source == PackageSource::Delivered {
                c.ds.push(d);
            } else {
                warned.push(d);
            }
        }
        if c.ds.is_empty() {
            let mut seen = std::collections::HashSet::new();
            for p in &named {
                if seen.insert(p.as_str()) && !files.contains_key(p.as_str()) {
                    let d = source.hash_finding(
                        "K004",
                        format!("{p} is named in the manifest but is not in \"files\""),
                        "list the file with its hash after adding it, or remove the name",
                        MANIFEST_PATH,
                    );
                    if source == PackageSource::Delivered {
                        c.ds.push(d);
                    } else {
                        warned.push(d);
                    }
                }
            }
        }
    }
    match (c.ds.is_empty(), files) {
        (true, Some(files)) => Ok((
            Manifest {
                name,
                version,
                description,
                license,
                modules,
                examples,
                refusals,
                targets,
                files,
                origin,
            },
            warned,
        )),
        _ => Err(c.ds),
    }
}
