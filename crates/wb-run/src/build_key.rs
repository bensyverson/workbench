//! Content keys and revisions for a Bench Program's build (the retired JS build module's `partKey` and `nextRevision`).
//!
//! A build reads what a host hands the checker: the entry text, files, packages, data files and
//! globs, each answered through a `SourceProvider`. `RecordingSources` wraps the provider and notes
//! every answer, a miss included, so the key hashes exactly what the build read (the record is the
//! dependency list). No I/O; the key is plain text, equal natively and in wasm.

use bench_check::{PackageNote, SourceProvider};
use bench_rt::Budget;
use bench_syntax::{
    ast::Decl,
    lexer::{Kind, lex},
    parse,
};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use wb_base::{Value, canonical, sha256_hex, sha256_sri};

/// The key's format. A change to what the build reads or how it is hashed bumps it, so no key from
/// before is equal to one after. The crate's version is part of the key beside it.
pub const KEY_FORMAT: &str = "wb-build-key/1";

/// The kit version a key is made under: `KEY_FORMAT` and this crate's version. The retired JS build module keys on
/// the JS kit's `KIT_VERSION`; the Rust core has no other version number.
pub fn kit_version() -> String {
    format!("{KEY_FORMAT}+{}", env!("CARGO_PKG_VERSION"))
}

/// A build's content key: the sha256 of the canonical text of everything the build read. Equal keys
/// are equal builds. Two spellings of one digest: `sha256-<base64>` (the retired JS package module's, and the retired JS build module's)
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
                        ("severity", Value::string(n.severity.as_str())),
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
        // the entry is the text an edit changes: kept out of the memo, which holds the files it reads
        for (id, hash) in decl_hashes(spec.entry_text) {
            decls.insert(format!("{entry}#{id}"), hash);
        }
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
    for (id, hash) in crate::text_memo::decls(text, decl_hashes).iter() {
        out.insert(format!("{label}#{id}"), hash.clone());
    }
}

/// Each declaration of `text`, by its name (with `~<n>` for the nth of a name declared again), and
/// the hash of its text.
fn decl_hashes(text: &str) -> Vec<(String, String)> {
    let parsed = parse(text);
    let decls = &parsed.file.decls;
    let starts: Vec<usize> = decls
        .iter()
        .map(|d: &Decl| d.head().span.start.min(text.len()))
        .collect();
    let mut seen: BTreeMap<&str, usize> = BTreeMap::new();
    let mut out = Vec::with_capacity(decls.len());
    for (i, d) in decls.iter().enumerate() {
        let end = starts.get(i + 1).copied().unwrap_or(text.len()).max(starts[i]);
        let slice = trim_leading_comments(&text[starts[i]..end]);
        let name = d.head().name.as_str();
        let n = seen.entry(name).or_insert(0);
        *n += 1;
        let id = if *n == 1 {
            name.to_string()
        } else {
            format!("{name}~{n}")
        };
        out.push((id, sha256_sri(slice.as_bytes())));
    }
    out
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
/// unchanged, the next when it changed (the retired JS build module's `nextRevision`).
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

/// The package a read label belongs to: `package <n>`, `package-file <n> :: <path>`, `package-paths <n>`,
/// `package-notes <n>`, `data <n> :: <path>` and `glob <n> :: <pattern>`. `None` for the entry's own files.
fn label_package(label: &str) -> Option<&str> {
    let (kind, rest) = label.split_once(' ')?;
    if !matches!(
        kind,
        "package" | "package-file" | "package-paths" | "package-notes" | "data" | "glob"
    ) {
        return None;
    }
    let name = rest.split_once(" :: ").map_or(rest, |(n, _)| n);
    (!name.is_empty()).then_some(name)
}

/// The packages `text` `use`s (a `use` of a file is not one).
fn package_uses(text: &str) -> Vec<String> {
    parse(text)
        .file
        .uses
        .iter()
        .filter(|u| !u.is_file)
        .map(|u| u.path.clone())
        .collect()
}

/// The packages `seeds` reach: themselves and, transitively, what their files `use`.
fn reached(reads: &Reads, seeds: BTreeSet<String>) -> BTreeSet<String> {
    let mut deps = seeds;
    loop {
        let mut more = Vec::new();
        for (label, text) in &reads.texts {
            if label_package(label).is_some_and(|p| deps.contains(p)) {
                more.extend(crate::text_memo::uses(text, package_uses).iter().cloned());
            }
        }
        let before = deps.len();
        deps.extend(more);
        if deps.len() == before {
            return deps;
        }
    }
}

/// The identifiers of `text`, by the lexer: comments and string text are no names, and the
/// expressions inside a string's `{...}` are read too.
fn words(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    collect_words(text, 0, text.len(), &mut out);
    out
}

fn collect_words<'a>(src: &'a str, start: usize, end: usize, out: &mut Vec<&'a str>) {
    for t in lex(src, start, end).tokens {
        match t.kind {
            Kind::Ident => out.push(t.text),
            Kind::Str => {
                for p in t.parts.iter().flat_map(|p| p.iter()).filter(|p| p.is_expr) {
                    collect_words(src, p.start, p.end, out);
                }
            }
            _ => {}
        }
    }
}

/// The packages a part's builder chain takes names from, through the entry's own text. A part is the
/// entry's declaration named `program`; its chain is that declaration and, transitively, every
/// declaration of the entry or of an entry-local file whose name it mentions. Each name a reached
/// declaration mentions that a `use` of its file imports from a package puts the package in the set.
/// A whole-package `use` (no names) is taken whenever a declaration of its file is reached. `None`
/// when no declaration is named `program`: the caller then keys on every read.
fn chain_packages(reads: &Reads, entry_text: &str, program: &str) -> Option<BTreeSet<String>> {
    chain(reads, entry_text, &[program], &[]).map(|c| c.packages)
}

/// What a part's builder chain reaches: the declaration names of the entry and its entry-local files, and the
/// packages it takes names from (`chain_packages`).
struct Chain {
    names: BTreeSet<String>,
    packages: BTreeSet<String>,
}

/// The chain from `roots` (the part's `let` first): each declaration named, and transitively each one a reached
/// declaration's text mentions by name, save the names in `stop`, which are not followed. `None` when no declaration
/// is named `roots[0]`.
fn chain(reads: &Reads, entry_text: &str, roots: &[&str], stop: &[&str]) -> Option<Chain> {
    let mut files: Vec<&str> = vec![entry_text];
    for (label, text) in &reads.texts {
        if label.starts_with("file ") {
            files.push(text.as_str());
        }
    }
    // declaration name to (file index, declaration text); a name declared twice keeps every one
    let mut decls: BTreeMap<String, Vec<(usize, &str)>> = BTreeMap::new();
    // per file: the package each imported name (alias, else name) comes from, and the whole-package uses
    let mut imports: Vec<BTreeMap<String, String>> = Vec::new();
    let mut whole: Vec<Vec<String>> = Vec::new();
    for (i, text) in files.iter().enumerate() {
        let parsed = parse(text);
        let mut named = BTreeMap::new();
        let mut all = Vec::new();
        for u in parsed.file.uses.iter().filter(|u| !u.is_file) {
            match &u.names {
                Some(names) => {
                    for n in names {
                        named.insert(n.alias.clone().unwrap_or_else(|| n.name.clone()), u.path.clone());
                    }
                }
                None => all.push(u.path.clone()),
            }
        }
        imports.push(named);
        whole.push(all);
        let ds = &parsed.file.decls;
        let starts: Vec<usize> = ds.iter().map(|d| d.head().span.start.min(text.len())).collect();
        for (k, d) in ds.iter().enumerate() {
            let end = starts.get(k + 1).copied().unwrap_or(text.len()).max(starts[k]);
            let slice = trim_leading_comments(&text[starts[k]..end]);
            decls.entry(d.head().name.clone()).or_default().push((i, slice));
        }
    }
    decls.get(*roots.first()?)?;
    let mut seen: BTreeSet<&str> = roots.iter().copied().filter(|r| decls.contains_key(*r)).collect();
    let mut todo: Vec<&str> = seen.iter().copied().collect();
    let mut out = BTreeSet::new();
    let mut whole_taken = BTreeSet::new();
    while let Some(name) = todo.pop() {
        for &(file, slice) in decls.get(name).into_iter().flatten() {
            if whole_taken.insert(file) {
                out.extend(whole[file].iter().cloned());
            }
            for w in words(slice) {
                if let Some(p) = imports[file].get(w) {
                    out.insert(p.clone());
                }
                if decls.contains_key(w) && !stop.contains(&w) && seen.insert(w) {
                    todo.push(w);
                }
            }
        }
    }
    Some(Chain {
        names: seen.into_iter().map(str::to_string).collect(),
        packages: out,
    })
}

/// A declaration that does nothing unless named: a part's build reads it only when its chain reaches it. Every other
/// kind is kept in every part's key (A079 refuses a `language`, `ui`, `file`, `name`, `builder` or `frame` in a
/// workbench file, so this list is what a workbench file can hold; a kind added later is kept until it is listed).
fn inert_unless_named(d: &Decl) -> bool {
    matches!(
        d,
        Decl::Fn(_)
            | Decl::Record { .. }
            | Decl::Enum { .. }
            | Decl::Union { .. }
            | Decl::Alias { .. }
            | Decl::Const { .. }
    )
}

/// The entry text a composed part's build keys on: the entry less the declarations it does not read (of the kinds
/// that do nothing unless named, `inert_unless_named`), each cut with the comment lines before it, and with no blank
/// line between declarations (a kept declaration's own text is whole), so adding or deleting a declaration no part
/// reads leaves the key as it was. A part reads what its chain reaches
/// from its `let` and every top-level param (every part's language reads the params). Every top-level `let` is
/// evaluated as any part builds, so a `let` no part's chain reaches (the workbench's own, one nothing reads) is kept in
/// every part's key, with what it reaches short of another part's `let`, which that part keys on: an edit of it builds
/// every part again, and a `let` that traps is refused. `parts` is every part's `let`. `None` (key on the whole entry)
/// when the text does not check (`params` none), when no parts are given, when the build is not scoped to a package
/// any read names (as `scope_of`), or when the entry declares no `program`.
pub(crate) fn entry_of(
    reads: &Reads,
    scope: Option<&str>,
    entry_text: &str,
    (program, parts): (&str, &[String]),
    params: Option<&BTreeSet<String>>,
) -> Option<String> {
    let params = params?;
    if parts.is_empty() {
        return None;
    }
    scope.filter(|p| reads.fingerprints.keys().any(|l| label_package(l) == Some(p)))?;
    let params: Vec<&str> = params.iter().map(String::as_str).collect();
    let own_roots: Vec<&str> = std::iter::once(program).chain(params.iter().copied()).collect();
    let mut reached = chain(reads, entry_text, &own_roots, &[])?.names;
    let parsed = parse(entry_text);
    let decls = &parsed.file.decls;
    // what some part reads: a `let` outside it is read by none, yet evaluated by every build
    let all_roots: Vec<&str> = parts.iter().map(String::as_str).chain(params.iter().copied()).collect();
    let read_by_some = chain(reads, entry_text, &all_roots, &[])
        .map(|c| c.names)
        .unwrap_or_default();
    let unread_lets: Vec<&str> = decls
        .iter()
        .filter(|d| matches!(d, Decl::Const { .. }) && !read_by_some.contains(d.head().name.as_str()))
        .map(|d| d.head().name.as_str())
        .collect();
    if !unread_lets.is_empty() {
        let others: Vec<&str> = parts.iter().map(String::as_str).filter(|p| *p != program).collect();
        if let Some(c) = chain(reads, entry_text, &unread_lets, &others) {
            reached.extend(c.names);
        }
    }
    let starts: Vec<usize> = decls
        .iter()
        .map(|d: &Decl| d.head().span.start.min(entry_text.len()))
        .collect();
    // where each declaration's own text ends: its leading comments and the blank lines before them are the gap
    let ends: Vec<usize> = (0..decls.len())
        .map(|i| {
            let next = starts.get(i + 1).copied().unwrap_or(entry_text.len()).max(starts[i]);
            starts[i] + trim_leading_comments(&entry_text[starts[i]..next]).len()
        })
        .collect();
    // The header and the `use`s, then each kept declaration with the comment lines before it; the blank lines between
    // declarations are left out, so a cut declaration leaves no trace. A kept declaration's own text is whole.
    let header_end = starts
        .first()
        .map_or(entry_text.len(), |&s0| trim_leading_comments(&entry_text[..s0]).len());
    let comments = |gap: &str, out: &mut String| {
        out.push('\n');
        for line in gap.split_inclusive('\n').filter(|l| !l.trim().is_empty()) {
            out.push_str(line);
        }
    };
    let mut out = String::with_capacity(entry_text.len());
    out.push_str(&entry_text[..header_end]);
    let mut prev_end = header_end;
    for (i, d) in decls.iter().enumerate() {
        let read = !inert_unless_named(d) || reached.contains(d.head().name.as_str());
        if read {
            comments(&entry_text[prev_end.min(starts[i])..starts[i]], &mut out);
            out.push_str(&entry_text[starts[i]..ends[i]]);
        }
        prev_end = ends[i];
    }
    comments(&entry_text[prev_end.min(entry_text.len())..], &mut out);
    Some(out)
}

/// `text` without its `ui` blocks: a build's Programs never read them, so an edit of a view or a
/// Control is not an edit of the build (the page's views are made from the files themselves).
fn without_ui(text: &str) -> String {
    let parsed = parse(text);
    let decls = &parsed.file.decls;
    let starts: Vec<usize> = decls
        .iter()
        .map(|d: &Decl| d.head().span.start.min(text.len()))
        .collect();
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    for (i, d) in decls.iter().enumerate() {
        if !matches!(d, Decl::Ui { .. }) {
            continue;
        }
        let end = starts.get(i + 1).copied().unwrap_or(text.len()).max(starts[i]);
        let end = starts[i] + trim_leading_comments(&text[starts[i]..end]).len();
        out.push_str(&text[at..starts[i].max(at)]);
        at = end.max(at);
    }
    out.push_str(&text[at..]);
    out
}

/// What a build of one composed part keys on: all of the entry's own files, and the reads of the
/// packages it depends on, with the `ui` blocks of the package files taken out, and the content keys
/// of those packages. It depends on its own package and what that `use`s, and on every package whose
/// imported names the part's builder chain mentions (`chain_packages`), with what those `use`. An edit
/// of any other package is not an edit of the part. A scope that no read names, or a `program` the
/// entry does not declare, keys on everything.
pub(crate) fn scope_of(
    reads: Reads,
    packages: &BTreeMap<String, String>,
    scope: Option<&str>,
    entry_text: &str,
    program: &str,
) -> (Reads, BTreeMap<String, String>) {
    let Some(package) = scope.filter(|p| reads.fingerprints.keys().any(|l| label_package(l) == Some(p))) else {
        return (reads, packages.clone());
    };
    let Some(mut seeds) = chain_packages(&reads, entry_text, program) else {
        return (reads, packages.clone());
    };
    seeds.insert(package.to_string());
    let deps = reached(&reads, seeds);
    let mut out = Reads::default();
    for (label, fp) in reads.fingerprints {
        match label_package(&label) {
            Some(p) if !deps.contains(p) => {}
            Some(_) => match reads.texts.get(&label) {
                Some(text) => {
                    let bare = crate::text_memo::bare(text, |t| {
                        let bare = without_ui(t);
                        let hash = sha256_sri(bare.as_bytes());
                        (bare, hash)
                    });
                    out.fingerprints.insert(label.clone(), bare.1.clone());
                    out.texts.insert(label, bare.0.clone());
                }
                None => {
                    out.fingerprints.insert(label, fp);
                }
            },
            None => {
                if let Some(text) = reads.texts.get(&label) {
                    out.texts.insert(label.clone(), text.clone());
                }
                out.fingerprints.insert(label, fp);
            }
        }
    }
    let packages = packages
        .iter()
        .filter(|(n, _)| deps.contains(n.as_str()))
        .map(|(n, k)| (n.clone(), k.clone()))
        .collect();
    (out, packages)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PKG: &str = "bench 1\npub fn a() -> int { return 1 }\n\nui V {\n  fn v() -> int { return 2 }\n}\n\npub fn b() -> int { return 3 }\n";
    const OTHER: &str = "bench 1\npub fn c() -> int { return 4 }\n";

    fn reads_of(texts: &[(&str, &str)]) -> Reads {
        let mut r = Reads::default();
        for (label, text) in texts {
            r.fingerprints.insert(label.to_string(), sha256_sri(text.as_bytes()));
            r.texts.insert(label.to_string(), text.to_string());
        }
        r
    }

    /// The separator is the first ` :: `, and a package's name has none, so a path that holds one reads as its package.
    #[test]
    fn a_path_holding_the_separator_still_belongs_to_its_package() {
        assert_eq!(label_package("package-file p :: a :: b.bench"), Some("p"));
        assert_eq!(label_package("data p :: dir/x :: y.json"), Some("p"));
        assert_eq!(label_package("glob p :: a :: *.bench"), Some("p"));
    }

    #[test]
    fn a_file_seen_before_is_not_parsed_again_and_keys_alike() {
        let label = "package-file p :: a.bench";
        let reads = reads_of(&[(label, PKG)]);
        let packages = BTreeMap::from([("p".to_string(), "k".to_string())]);
        let entry = "bench 1\nuse p { a }\nlet x = a()\n";
        let spec = BuildSpec::new("x", "main.bench", entry);
        let (scoped, _) = scope_of(reads.clone(), &packages, Some("p"), entry, "x");
        assert!(!scoped.texts[label].contains("ui V"), "the ui block is out of the key");
        let first = Build::new(&spec, &scoped);
        let made = crate::text_memo::made();
        let (again, _) = scope_of(reads.clone(), &packages, Some("p"), entry, "x");
        let second = Build::new(&spec, &again);
        assert_eq!(crate::text_memo::made(), made, "nothing seen before was made again");
        assert_eq!(scoped, again);
        assert_eq!(first, second);
        // another text is made, and keys apart
        let (other, _) = scope_of(reads_of(&[(label, OTHER)]), &packages, Some("p"), entry, "x");
        assert_ne!(Build::new(&spec, &other).key, first.key);
        let now = crate::text_memo::made();
        assert!(
            now.0 > made.0 && now.1 > made.1 && now.2 > made.2,
            "{now:?} after {made:?}"
        );
    }
}
