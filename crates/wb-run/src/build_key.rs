//! Content keys and revisions for a Bench Program's build (kit/build's `partKey` and `nextRevision`).
//!
//! A build reads what a host hands the checker: the entry text, files, packages, data files and
//! globs, each answered through a `SourceProvider`. `RecordingSources` wraps the provider and notes
//! every answer, a miss included, so the key hashes exactly what the build read (the record is the
//! dependency list). No I/O; the key is plain text, equal natively and in wasm.

use bench_check::{PackageNote, SourceProvider};
use bench_rt::Budget;
use bench_syntax::{ast::Decl, parse};
use std::cell::RefCell;
use std::collections::BTreeMap;
use wb_base::{Value, canonical, sha256_hex, sha256_sri};

/// The key's format. A change to what the build reads or how it is hashed bumps it, so no key from
/// before is equal to one after. The crate's version is part of the key beside it.
pub const KEY_FORMAT: &str = "wb-build-key/1";

/// The kit version a key is made under: `KEY_FORMAT` and this crate's version. kit/build keys on
/// the JS kit's `KIT_VERSION`; the Rust core has no other version number.
pub fn kit_version() -> String {
    format!("{KEY_FORMAT}+{}", env!("CARGO_PKG_VERSION"))
}

/// A build's content key: the sha256 of the canonical text of everything the build read. Equal keys
/// are equal builds. Two spellings of one digest: `sha256-<base64>` (kit/package's, and kit/build's)
/// and 64 hex digits (a name for a file or a cache of compiled modules).
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BuildKey {
    sri: String,
    hex: String,
}

impl BuildKey {
    fn of(text: &str) -> BuildKey {
        BuildKey {
            sri: sha256_sri(text.as_bytes()),
            hex: sha256_hex(text.as_bytes()),
        }
    }
    /// The key as `sha256-<base64>`.
    pub fn as_str(&self) -> &str {
        &self.sri
    }
    /// The same digest as 64 lowercase hex digits.
    pub fn hex(&self) -> &str {
        &self.hex
    }
    /// A short form for text: `sha256-` and six characters, then an ellipsis.
    pub fn short(&self) -> String {
        format!("{}…", &self.sri[..13])
    }
}

impl std::fmt::Display for BuildKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.sri)
    }
}

/// What a recording provider saw: label to fingerprint, and the text of each `.bench` file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reads {
    /// `file <path>`, `package <name>`, `package-file <name> :: <path>`, `package-paths <name>`,
    /// `package-notes <name>`, `data <package> :: <path>`, `glob <package> :: <pattern>`, each with the
    /// hash of the answer, or `absent` when the host had none.
    pub fingerprints: BTreeMap<String, String>,
    /// The text of each `.bench` file read, by the same label.
    pub texts: BTreeMap<String, String>,
}

/// A `SourceProvider` that answers from another and records each answer.
pub struct RecordingSources<'a> {
    inner: &'a dyn SourceProvider,
    reads: RefCell<Reads>,
}

const ABSENT: &str = "absent";

impl<'a> RecordingSources<'a> {
    pub fn new(inner: &'a dyn SourceProvider) -> RecordingSources<'a> {
        RecordingSources {
            inner,
            reads: RefCell::new(Reads::default()),
        }
    }
    /// Everything read so far.
    pub fn reads(&self) -> Reads {
        self.reads.borrow().clone()
    }
    fn note(&self, label: String, fingerprint: String) {
        self.reads.borrow_mut().fingerprints.insert(label, fingerprint);
    }
    fn note_text(&self, label: String, text: Option<&String>) {
        let mut r = self.reads.borrow_mut();
        match text {
            Some(t) => {
                r.fingerprints.insert(label.clone(), sha256_sri(t.as_bytes()));
                r.texts.insert(label, t.clone());
            }
            None => {
                r.texts.remove(&label);
                r.fingerprints.insert(label, ABSENT.to_string());
            }
        }
    }
}

fn pkg_label(kind: &str, package: Option<&str>, path: &str) -> String {
    format!("{kind} {} :: {path}", package.unwrap_or(""))
}

/// The hash of a list of texts, as canonical JSON, so `["a b"]` and `["a", "b"]` differ.
fn list_hash(items: &[String]) -> String {
    let v = Value::Array(items.iter().map(Value::string).collect());
    sha256_sri(canonical(&v).as_bytes())
}

impl SourceProvider for RecordingSources<'_> {
    fn file(&self, path: &str) -> Option<String> {
        let got = self.inner.file(path);
        self.note_text(format!("file {path}"), got.as_ref());
        got
    }
    fn package(&self, name: &str) -> Option<String> {
        let got = self.inner.package(name);
        self.note_text(format!("package {name}"), got.as_ref());
        got
    }
    fn package_paths(&self, name: &str) -> Option<Vec<String>> {
        let got = self.inner.package_paths(name);
        let fp = got.as_deref().map_or(ABSENT.to_string(), list_hash);
        self.note(format!("package-paths {name}"), fp);
        got
    }
    fn package_file(&self, name: &str, path: &str) -> Option<String> {
        let got = self.inner.package_file(name, path);
        self.note_text(format!("package-file {name} :: {path}"), got.as_ref());
        got
    }
    fn data_file(&self, package: Option<&str>, path: &str) -> Option<&[u8]> {
        let got = self.inner.data_file(package, path);
        let fp = got.map_or(ABSENT.to_string(), sha256_sri);
        self.note(pkg_label("data", package, path), fp);
        got
    }
    fn data_glob(&self, package: Option<&str>, pattern: &str) -> Option<Vec<String>> {
        let got = self.inner.data_glob(package, pattern);
        // the checker sorts a glob's matches, so the listing's order is no input; a manifest's order is
        let fp = got.as_deref().map_or(ABSENT.to_string(), |l| {
            let mut sorted = l.to_vec();
            sorted.sort();
            list_hash(&sorted)
        });
        self.note(pkg_label("glob", package, pattern), fp);
        got
    }
    fn package_notes(&self, name: &str) -> Vec<PackageNote> {
        let got = self.inner.package_notes(name);
        let v = Value::Array(
            got.iter()
                .map(|n| {
                    Value::object([
                        ("code", Value::string(&n.code)),
                        ("message", Value::string(&n.message)),
                        ("tip", Value::string(&n.tip)),
                    ])
                })
                .collect(),
        );
        self.note(format!("package-notes {name}"), sha256_sri(canonical(&v).as_bytes()));
        got
    }
}

/// What a build is made from, beside the files the checker read.
#[derive(Clone, Debug)]
pub struct BuildSpec<'a> {
    /// The Program the build is for.
    pub program: &'a str,
    /// The entry file's path and text, as `check` was given them.
    pub entry_path: &'a str,
    pub entry_text: &'a str,
    /// The budget `Program::build` ran under: a trap at build time depends on it.
    pub budget: Budget,
    /// Each package's content key (wb-package's `content_key`) by the name `use` writes, for the packages
    /// the host holds as packages: it covers what the checker does not read (the manifest, licenses).
    pub packages: BTreeMap<String, String>,
    /// The kit version (`kit_version()`); a parameter so a test can play an upgrade.
    pub kit: &'a str,
}

impl<'a> BuildSpec<'a> {
    pub fn new(program: &'a str, entry_path: &'a str, entry_text: &'a str) -> BuildSpec<'a> {
        BuildSpec {
            program,
            entry_path,
            entry_text,
            budget: Budget::default(),
            packages: BTreeMap::new(),
            kit: "",
        }
    }
}

/// One build as the key sees it: its key, and what the key was made from, kept so two builds can say
/// what differs (`BuildEvent`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Build {
    pub key: BuildKey,
    pub kit: String,
    pub program: String,
    pub budget: Budget,
    pub packages: BTreeMap<String, String>,
    /// `entry <path>` plus every label `Reads` has, with the hash of what was read.
    pub inputs: BTreeMap<String, String>,
    /// `<source label>#<declaration>` to the hash of the declaration's text, for every `.bench` file read.
    pub decls: BTreeMap<String, String>,
}

impl Build {
    /// The build of `spec` that read `reads` (from a `RecordingSources` the check ran through).
    pub fn new(spec: &BuildSpec, reads: &Reads) -> Build {
        let kit = if spec.kit.is_empty() {
            kit_version()
        } else {
            spec.kit.to_string()
        };
        let entry = format!("entry {}", spec.entry_path);
        let mut inputs = reads.fingerprints.clone();
        inputs.insert(entry.clone(), sha256_sri(spec.entry_text.as_bytes()));
        let mut decls = BTreeMap::new();
        add_decls(&mut decls, &entry, spec.entry_text);
        for (label, text) in &reads.texts {
            add_decls(&mut decls, label, text);
        }
        let key = make_key(&kit, spec, &inputs);
        Build {
            key,
            kit,
            program: spec.program.to_string(),
            budget: spec.budget,
            packages: spec.packages.clone(),
            inputs,
            decls,
        }
    }
}

fn budget_value(b: &Budget) -> Value {
    // text, not numbers: a u64 past 2^53 must not round
    Value::object([
        ("steps", Value::string(b.steps.to_string())),
        ("depth", Value::string(b.depth.to_string())),
        ("cells", Value::string(b.cells.to_string())),
    ])
}

fn strings(m: &BTreeMap<String, String>) -> Value {
    Value::object(m.iter().map(|(k, v)| (k.clone(), Value::string(v))))
}

fn key_text(kit: &str, spec: &BuildSpec, inputs: &BTreeMap<String, String>) -> String {
    canonical(&Value::object([
        ("kit", Value::string(kit)),
        ("program", Value::string(spec.program)),
        ("budget", budget_value(&spec.budget)),
        ("packages", strings(&spec.packages)),
        ("inputs", strings(inputs)),
    ]))
}

fn make_key(kit: &str, spec: &BuildSpec, inputs: &BTreeMap<String, String>) -> BuildKey {
    BuildKey::of(&key_text(kit, spec, inputs))
}

/// A declaration's text runs from its head to the next declaration's head, less the comment lines
/// and blank lines just before that head (they belong to it).
fn add_decls(out: &mut BTreeMap<String, String>, label: &str, text: &str) {
    let parsed = parse(text);
    let decls = &parsed.file.decls;
    let starts: Vec<usize> = decls
        .iter()
        .map(|d: &Decl| d.head().span.start.min(text.len()))
        .collect();
    let mut seen: BTreeMap<&str, usize> = BTreeMap::new();
    for (i, d) in decls.iter().enumerate() {
        let end = starts.get(i + 1).copied().unwrap_or(text.len()).max(starts[i]);
        let slice = trim_leading_comments(&text[starts[i]..end]);
        let name = d.head().name.as_str();
        let n = seen.entry(name).or_insert(0);
        *n += 1;
        let id = if *n == 1 {
            format!("{label}#{name}")
        } else {
            format!("{label}#{name}~{n}")
        };
        out.insert(id, sha256_sri(slice.as_bytes()));
    }
}

/// The slice without the lines at its end that are blank or comments: they lead the next declaration.
fn trim_leading_comments(slice: &str) -> &str {
    let mut end = slice.len();
    for line in slice.split_inclusive('\n').rev() {
        let t = line.trim();
        if t.is_empty() || t.starts_with("//") {
            end -= line.len();
        } else {
            break;
        }
    }
    &slice[..end]
}

/// A part's revision in one run: the key it was built with and its number.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Revision {
    pub key: BuildKey,
    pub number: u32,
}

/// The revision a build gets: 1 for a first build in a run, the same number when the key is
/// unchanged, the next when it changed (kit/build's `nextRevision`).
pub fn next_revision(previous: Option<&Revision>, key: &BuildKey) -> Revision {
    let number = match previous {
        None => 1,
        Some(p) if &p.key == key => p.number,
        Some(p) => p.number + 1,
    };
    Revision {
        key: key.clone(),
        number,
    }
}
