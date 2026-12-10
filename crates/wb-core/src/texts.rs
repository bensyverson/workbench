//! The open workbench as a set of texts under one history.
//!
//! The Program (the entry) and every file of every package it uses, each with its own [`Model`]
//! (text, spans, findings) and its own window; one is shown at a time. One [`History`] serves all
//! of them: a step names the files it changed and says whether one is package code (a new run is
//! due). The rules of a package file are the retired JS core module's (`the retired JS core module's README.md`, "Package files"),
//! re-cut for a Bench package: roles, the reasons a file is read only, CRLF and a byte order mark
//! kept, a draft equal but for line endings no step, NUL and over-size refused.

use crate::history::{Edit, History, StepInfo};
use crate::model::{Model, Step, diff, from_utf16};
use wb_package::paths::{is_dot_path, is_package_path};
use wb_package::{
    Files, MANIFEST_PATH, Manifest, PackageDiagnostic, PackageSource, check_manifest, check_package_from,
    duplicate_paths,
};

/// A file larger than this is not shown, and an edit may not leave one larger (the retired JS core module's `MAX_SHOWN_BYTES`).
pub const MAX_SHOWN_BYTES: usize = 200_000;
/// Lines with text and spans in a frame until the page says which it is looking at.
pub const DEFAULT_WINDOW: (usize, usize) = (0, 120);
/// The name a session holds before any document is opened.
pub const DEFAULT_NAME: &str = "page.bench";
/// Extensions of the files a package holds as data.
const DATA_EXTENSIONS: [&str; 4] = ["json", "csv", "tsv", "txt"];

/// What a text is to the workbench.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    /// The entry: the workbench file, or a package's example opened alone.
    Program,
    /// A `.bench` file the manifest lists in `modules`.
    Module,
    /// A Program the manifest lists in `examples`: it must check clean.
    Example,
    /// A module the manifest lists in `refusals`: the checker must refuse it.
    Refusal,
    /// A data file (`json`, `csv`, `tsv`, `txt`) the manifest lists.
    Data,
    /// Any other file the manifest lists.
    Other,
    /// `wb-package.json`, last of its package.
    Manifest,
    /// A page of the workbench's book (`book/<file>`): Markdown the Book pane reads. It belongs to no package, and an edit
    /// of it is never package code, so it asks no run.
    Book,
}

/// Why a text cannot be edited.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ReadOnly {
    /// The manifest: edited by the package's tools, never by hand.
    Manifest,
    /// Not UTF-8, or holding a NUL.
    Binary,
    /// Over [`MAX_SHOWN_BYTES`].
    Large,
    /// Listed in the manifest and not given.
    Missing,
    /// No Program is open (packages alone): nothing is built to put an edit on.
    NoProgram,
    /// The package's manifest is refused, so what its files are is not known.
    ManifestRefused,
}

/// A call that could not be applied; nothing moved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// The range is not on character boundaries of the text, or no such text.
    Range,
    /// The text is read only.
    ReadOnly(ReadOnly),
    /// The edit would put a NUL in a package file.
    Nul,
    /// The edit would leave a package file over [`MAX_SHOWN_BYTES`].
    TooLarge,
}

impl Refused {
    /// The reason in words, for the page to say (the Diagnostics row's message).
    pub fn words(self) -> String {
        match self {
            Refused::Range => "the edit's range is not in the text".into(),
            Refused::ReadOnly(why) => format!("the file is read only ({why:?})"),
            Refused::Nul => "the edit would put a NUL in the file".into(),
            Refused::TooLarge => format!("the edit would leave the file over {MAX_SHOWN_BYTES} bytes"),
        }
    }
}

/// An edit that was refused and kept nowhere: the file it was made on, the line where it was
/// refused, and why. [`Texts::refused_edits`] lists one per file, replaced (never stacked) by the
/// file's next edit, so the page's Diagnostics names every refused edit until the person's next
/// edit of that file lands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RefusedEdit {
    /// The text's index in the set (see [`Texts::get`]).
    pub file: usize,
    /// The 1-based line the edit was made at, in that text.
    pub line: u32,
    pub reason: Refused,
}
pub use wb_abi::{Doc, Open, PackageDoc};

/// The Program alone, from UTF-16 units, the way the page hands a text over.
pub fn open_single(name: &str, text: &[u16]) -> Open {
    Open {
        program: Some((name.to_string(), from_utf16(text))),
        packages: Vec::new(),
        book: Vec::new(),
    }
}

/// A document of a page's `wb-docs` list: its text, or the bytes of a file that is not text. `None` when the entry
/// names an encoding other than `base64`, or holds base64 that is not (never a guess at what the file was).
fn doc_bytes(d: &wb_base::Value) -> Option<Vec<u8>> {
    match d.get("encoding") {
        None => Some(d.get("text")?.as_str()?.as_bytes().to_vec()),
        Some(e) if e.as_str() == Some(wb_bundle::BASE64) => wb_base::base64::decode(d.get("data")?.as_str()?),
        Some(_) => None,
    }
}

/// A single-file page's documents (`wb bundle`'s `wb-docs` list, JSON): each `{"name", "text"}`, or `{"name",
/// "encoding": "base64", "data"}` for a file that is not text; a package's files also naming their `"package"`. The
/// first document of no package is the Program. `None` when the text is not such a list (an unknown encoding or bad
/// base64 is not one).
pub fn open_from_docs(json: &str) -> Option<Open> {
    let list = wb_base::parse(json).ok()?;
    let mut open = Open::default();
    for d in list.as_array()? {
        let name = d.get("name")?.as_str()?;
        let bytes = doc_bytes(d)?;
        if is_book_doc(d) {
            open.book.push(Doc {
                path: name.to_owned(),
                bytes,
            });
            continue;
        }
        match d.get("package").map(|p| p.as_str()) {
            None => {
                if open.program.is_none() {
                    open.program = Some((name.to_owned(), String::from_utf8(bytes).ok()?));
                }
            }
            Some(label) => {
                let label = label?;
                let doc = Doc {
                    path: name.to_owned(),
                    bytes,
                };
                match open.packages.iter_mut().find(|p| p.label == label) {
                    Some(p) => p.files.push(doc),
                    None => open.packages.push(PackageDoc {
                        label: label.to_owned(),
                        files: vec![doc],
                    }),
                }
            }
        }
    }
    Some(open)
}

fn is_book_doc(d: &wb_base::Value) -> bool {
    d.get("role").and_then(|r| r.as_str()) == Some("book")
}

/// The book a page's documents carry (`wb bundle` writes each file with `"role":"book"`): each as its path
/// (`book/<file>`) and text, in document order. `None` when the text is not a documents list.
pub fn book_from_docs(json: &str) -> Option<Vec<(String, String)>> {
    let list = wb_base::parse(json).ok()?;
    let mut out = Vec::new();
    for d in list.as_array()? {
        if is_book_doc(d) {
            out.push((
                d.get("name")?.as_str()?.to_owned(),
                String::from_utf8(doc_bytes(d)?).ok()?,
            ));
        }
    }
    Some(out)
}

/// One text of the set.
pub struct Text {
    /// The Program's name, or the file's path in its package.
    pub path: String,
    /// The package's label; `None` for the Program.
    pub package: Option<String>,
    /// Which package of the open workbench holds the file (1 for the first), 0 for the Program: two packages may share a label.
    pub pkg: usize,
    pub role: Role,
    pub read_only: Option<ReadOnly>,
    pub model: Model,
    /// The lines a frame carries text and spans for.
    pub win: (usize, usize),
    /// Every line of the file ended in CRLF; the model holds LF and the bytes put CRLF back.
    crlf: bool,
    /// The bytes of a package file the page shows no text of (binary or over the size cap), as delivered: Download writes
    /// them back unchanged. The file is read only, so they never go stale.
    kept: Option<Vec<u8>>,
}

/// What an undo or redo moved.
pub struct Moved {
    /// The step it took back or put in force again.
    pub id: u32,
    /// The step changed package code: a new run is due.
    pub package_code: bool,
    /// Every file the step changed is a page of the book: no check and no run is due.
    pub book_only: bool,
    /// The change to the shown text, in UTF-16 units; `None` when the step changed no shown text
    /// (the shown file then moved to what it changed).
    pub step: Option<Step>,
}

/// A package the page loaded but whose manifest lists a file nobody gave (K004): the package runs, the file shows as
/// [`ReadOnly::Missing`], and the findings name what is missing in the page's Diagnostics.
#[derive(Clone, Debug)]
pub struct PackageWarning {
    /// The package's number in the open workbench (see [`Text::pkg`]).
    pub pkg: usize,
    pub label: String,
    /// The findings (K004), as `wb-package` words them.
    pub diagnostics: Vec<PackageDiagnostic>,
}

/// What [`Texts::agent_write`] did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AgentWrite {
    /// The text was already that: no step.
    Same,
    /// A step of its own, now in force, made on the given text.
    Step(u32, String),
    /// Folded into the request's step, which is now this id (0: nothing is left of it).
    Folded(u32),
}

/// A package the page refused to open as a package: a file it was delivered with no longer matches its manifest's hash,
/// or one path is held twice.
#[derive(Clone, Debug)]
pub struct PackageRefusal {
    /// The package's number in the open workbench (see [`Text::pkg`]).
    pub pkg: usize,
    pub label: String,
    /// The findings (K005, K006, K025), as `wb-package` words them.
    pub diagnostics: Vec<PackageDiagnostic>,
}

/// The codes a delivered package is refused with: a file the manifest did not hash, one that changed since, or one path
/// held twice. K004 (a listed file not given) does not refuse: the page shows such a file as missing
/// ([`ReadOnly::Missing`]) and lists the K004 finding ([`PackageWarning`]) so the person can find it.
const HASH_CODES: [&str; 2] = ["K005", "K006"];

pub struct Texts {
    items: Vec<Text>,
    refused: Vec<PackageRefusal>,
    warned: Vec<PackageWarning>,
    /// One refused edit per file, replaced by that file's next edit ([`Texts::refused_edits`]).
    refused_edits: Vec<RefusedEdit>,
    shown: usize,
    history: History,
    /// What is shown when there is nothing to show (packages alone with no files).
    blank: Model,
}

impl Default for Texts {
    fn default() -> Texts {
        Texts::open(Open {
            program: Some((DEFAULT_NAME.into(), String::new())),
            ..Open::default()
        })
    }
}

fn utf16_order(a: &str, b: &str) -> std::cmp::Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

fn is_bench(path: &str) -> bool {
    path.ends_with(".bench")
}

/// A file's bytes as text when they are UTF-8 without a NUL, and why not otherwise.
fn decode(bytes: &[u8]) -> Result<&str, ReadOnly> {
    match std::str::from_utf8(bytes) {
        Ok(t) if !t.contains('\0') => {
            if bytes.len() > MAX_SHOWN_BYTES {
                Err(ReadOnly::Large)
            } else {
                Ok(t)
            }
        }
        _ => Err(ReadOnly::Binary),
    }
}

fn every_line_is_crlf(t: &str) -> bool {
    t.contains('\n')
        && t.match_indices('\n')
            .all(|(i, _)| i > 0 && t.as_bytes()[i - 1] == b'\r')
}

fn lf(t: &str) -> String {
    t.replace("\r\n", "\n")
}

/// The one change that turns `model` into `draft` (LF only): the model's bytes `0..1` become the
/// draft's bytes `2..3`. A model that holds a CRLF (a file whose lines do not all end in one, or a
/// CR typed before an LF) is compared with each CRLF as one LF, so a box that hands back LF text
/// neither changes the file nor strips the CRs before the edit.
fn diff_in_model(model: &str, draft: &str, caret: usize, package: bool) -> (usize, usize, usize, usize) {
    if !package || !model.contains("\r\n") {
        let (s, e, n) = diff(model, draft, caret);
        return (s, e, s, n);
    }
    let (s, e, n) = diff(&lf(model), draft, caret);
    let bytes = model.as_bytes();
    let back = |p: usize| {
        let mut at = 0;
        for (i, b) in bytes.iter().enumerate() {
            if at == p {
                return i;
            }
            if !(*b == b'\r' && bytes.get(i + 1) == Some(&b'\n')) {
                at += 1;
            }
        }
        bytes.len()
    };
    (back(s), back(e), s, n)
}

impl Text {
    fn program(name: String, text: String) -> Text {
        let mut model = Model::default();
        model.set_text(text);
        Text {
            path: name,
            package: None,
            pkg: 0,
            role: Role::Program,
            read_only: None,
            model,
            win: DEFAULT_WINDOW,
            crlf: false,
            kept: None,
        }
    }

    /// A package file. `bytes` is `None` for a file the manifest lists and nobody gave. `locked`
    /// is the package's own reason (a refused manifest, no Program), which outranks the file's.
    fn file(label: &str, path: &str, role: Role, bytes: Option<&[u8]>, locked: Option<ReadOnly>) -> Text {
        let (text, why) = match bytes {
            None => (None, Some(ReadOnly::Missing)),
            Some(b) => match decode(b) {
                Ok(t) => (Some(t), None),
                Err(why) => (None, Some(why)),
            },
        };
        let (text, crlf) = match text {
            Some(t) if every_line_is_crlf(t) => (lf(t), true),
            Some(t) => (t.to_string(), false),
            None => (String::new(), false),
        };
        let read_only = if role == Role::Manifest {
            Some(ReadOnly::Manifest)
        } else {
            locked.or(why)
        };
        let mut model = Model {
            plain: !is_bench(path),
            ..Model::default()
        };
        model.set_text(text);
        Text {
            path: path.into(),
            package: Some(label.into()),
            pkg: 0,
            role,
            read_only,
            model,
            win: DEFAULT_WINDOW,
            crlf,
            kept: bytes
                .filter(|_| matches!(why, Some(ReadOnly::Binary | ReadOnly::Large)))
                .map(<[u8]>::to_vec),
        }
    }

    /// A page of the book: plain text, editable like a package file, in no package.
    fn book(doc: &Doc) -> Text {
        let (text, why) = match decode(&doc.bytes) {
            Ok(t) => (t.to_owned(), None),
            Err(why) => (String::new(), Some(why)),
        };
        let crlf = every_line_is_crlf(&text);
        let mut model = Model {
            plain: true,
            ..Model::default()
        };
        model.set_text(if crlf { lf(&text) } else { text });
        Text {
            path: doc.path.clone(),
            package: None,
            pkg: 0,
            role: Role::Book,
            read_only: why,
            model,
            win: DEFAULT_WINDOW,
            crlf,
            kept: None,
        }
    }

    /// The file's bytes: what a download holds.
    pub fn bytes(&self) -> Vec<u8> {
        if let Some(kept) = &self.kept {
            return kept.clone();
        }
        if self.crlf {
            self.model.text.replace('\n', "\r\n").into_bytes()
        } else {
            self.model.text.clone().into_bytes()
        }
    }

    /// What the run worker reads of the file: a module as the model holds it (line ends as LF, so a finding's range is
    /// the editor's); any other file as the file is (a `file <c>: Bytes` constant reads a CSV's CRLFs, a ROM's every byte).
    fn run_bytes(&self) -> Vec<u8> {
        if is_bench(&self.path) {
            match &self.kept {
                Some(kept) => kept.clone(),
                None => self.model.text.clone().into_bytes(),
            }
        } else {
            self.bytes()
        }
    }

    /// A file of the set that is not the Program: its text is held as a file's (line endings kept, no NUL, size bounded).
    fn is_package_file(&self) -> bool {
        self.role != Role::Program
    }

    /// An edit of this file is package code (a new run is due): a package's files are, the Program (the run takes its text in
    /// place) and a page of the book (no run reads it) are not.
    fn is_code(&self) -> bool {
        self.is_package_file() && self.role != Role::Book
    }
}

/// The role of a path the manifest lists, and its place among those of the same role.
pub(crate) fn role_of(m: &Manifest, path: &str) -> (Role, usize) {
    if let Some(i) = m.modules.iter().position(|p| p == path) {
        return (Role::Module, i);
    }
    if let Some(i) = m.examples.iter().position(|p| p == path) {
        return (Role::Example, i);
    }
    if let Some(i) = m.refusals.iter().position(|r| r.module == path) {
        return (Role::Refusal, i);
    }
    let data = path
        .rsplit_once('.')
        .is_some_and(|(_, ext)| DATA_EXTENSIONS.contains(&ext));
    (if data { Role::Data } else { Role::Other }, 0)
}

fn rank(r: Role) -> u8 {
    match r {
        Role::Program => 0,
        Role::Module => 1,
        Role::Example => 2,
        Role::Refusal => 3,
        Role::Data => 4,
        Role::Other => 5,
        Role::Manifest => 6,
        Role::Book => 7,
    }
}

/// What a delivered package's hashes say against its files: the errors that refuse it, and the findings that do not (K004,
/// a listed file nobody gave, which lists in the page's Diagnostics while the package still loads). A package the person
/// edits in the page is not checked again (the page rewrites the hashes where it hands the package on, see [`Texts::package_files`]).
fn hash_findings(given: &[&Doc]) -> (Vec<PackageDiagnostic>, Vec<PackageDiagnostic>) {
    let files: Files = given.iter().map(|d| (d.path.clone(), d.bytes.clone())).collect();
    let checked = check_package_from(&files, PackageSource::Delivered);
    // A manifest that is there and fails its own check (K001, K002, ...) refuses the package whole: with no hashes read, none
    // of its files can be trusted. No manifest at all is loose files, an author's work in progress.
    if checked.manifest.is_none() && files.contains_key(MANIFEST_PATH) {
        return (checked.diagnostics, Vec::new());
    }
    let (mut refusal, mut warning) = (Vec::new(), Vec::new());
    for d in checked.diagnostics {
        if HASH_CODES.contains(&d.code) {
            refusal.push(d);
        } else if d.code == "K004" {
            warning.push(d);
        }
    }
    (refusal, warning)
}

fn package_texts(p: &PackageDoc, has_program: bool) -> (Vec<Text>, Vec<PackageDiagnostic>, Vec<PackageDiagnostic>) {
    let given: Vec<&Doc> = p.files.iter().filter(|d| !is_dot_path(&d.path)).collect();
    let find = |path: &str| given.iter().find(|d| d.path == path).map(|d| d.bytes.as_slice());
    // One path held twice refuses the package, one finding naming the path: no copy is picked. The map the hash check
    // builds would silently keep the last copy while the page runs the first (`find`), so the list is checked before it.
    let dupes = duplicate_paths(given.iter().map(|d| d.path.as_str()));
    let (hash_refusal, warning) = hash_findings(&given);
    let refusal = [dupes, hash_refusal].concat();
    let manifest = find(MANIFEST_PATH)
        .and_then(|b| std::str::from_utf8(b).ok())
        .and_then(|t| check_manifest(t).ok())
        .filter(|_| refusal.is_empty());
    let no_program = (!has_program).then_some(ReadOnly::NoProgram);
    let mut rows: Vec<(u8, usize, String, Role)> = Vec::new();
    let locked = match &manifest {
        Some(m) => {
            for path in m.files.keys() {
                let (role, at) = role_of(m, path);
                rows.push((rank(role), at, path.clone(), role));
            }
            no_program
        }
        None => {
            // What a package could hold is listed, so the fault can be found; none of it is editable.
            for d in &given {
                if d.path != MANIFEST_PATH && is_package_path(&d.path) {
                    rows.push((rank(Role::Other), 0, d.path.clone(), Role::Other));
                }
            }
            Some(ReadOnly::ManifestRefused)
        }
    };
    if find(MANIFEST_PATH).is_some() {
        rows.push((rank(Role::Manifest), 0, MANIFEST_PATH.into(), Role::Manifest));
    }
    rows.sort_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)).then_with(|| utf16_order(&a.2, &b.2)));
    let texts = rows
        .into_iter()
        .map(|(_, _, path, role)| Text::file(&p.label, &path, role, find(&path), locked))
        .collect();
    (texts, refusal, warning)
}

impl Texts {
    /// A set from what is given: the Program first, then each package's files, the manifest last.
    pub fn open(open: Open) -> Texts {
        let mut t = Texts {
            items: Vec::new(),
            refused: Vec::new(),
            warned: Vec::new(),
            refused_edits: Vec::new(),
            shown: 0,
            history: History::default(),
            blank: Model::default(),
        };
        t.fill(open);
        t
    }

    fn fill(&mut self, open: Open) {
        let has_program = open.program.is_some();
        self.items.clear();
        self.refused.clear();
        self.warned.clear();
        self.refused_edits.clear();
        if let Some((name, text)) = open.program {
            self.items.push(Text::program(name, text));
        }
        for (k, p) in open.packages.iter().enumerate() {
            let at = self.items.len();
            let (texts, findings, missing) = package_texts(p, has_program);
            self.items.extend(texts);
            for t in &mut self.items[at..] {
                t.pkg = k + 1;
            }
            if !findings.is_empty() {
                self.refused.push(PackageRefusal {
                    pkg: k + 1,
                    label: p.label.clone(),
                    diagnostics: findings,
                });
            }
            // a refused package did not load: "loaded but incomplete" would say what is not so
            if !missing.is_empty() && !self.refused_pkg(k + 1) {
                self.warned.push(PackageWarning {
                    pkg: k + 1,
                    label: p.label.clone(),
                    diagnostics: missing,
                });
            }
        }
        self.items.extend(open.book.iter().map(Text::book));
        self.shown = 0;
    }

    /// Opens another workbench in place of this one. The history goes with the old texts (a step
    /// recorded against them would edit the new ones at offsets that mean nothing there); step ids
    /// are not reused.
    pub fn replace(&mut self, open: Open) {
        self.fill(open);
        self.history.clear();
    }

    /// The files of package number `pkg` (see [`Text::pkg`]) as path and bytes, in picker order, as the package stands now:
    /// its edits, and (unless it was refused) a manifest whose hashes match them, so the package passes the delivered check
    /// wherever it is opened next. A file the page shows no text of (binary, over the size cap) is carried as it was
    /// delivered; one listed and never given is not carried, but the manifest keeps its listing of it (its `files` entry
    /// and hash as delivered, and the names in `modules`, `examples` and `refusals`), so the package reopens as the
    /// delivered one did, with the same K004 warning, not refused (leaf KEZvUr).
    pub fn package_files(&self, pkg: usize) -> Vec<(String, Vec<u8>)> {
        let mut files: Vec<(String, Vec<u8>)> = self
            .items
            .iter()
            .filter(|t| t.pkg == pkg && t.package.is_some())
            .filter(|t| self.refused_pkg(pkg) || !matches!(t.read_only, Some(ReadOnly::Missing)))
            .map(|t| (t.path.clone(), t.bytes()))
            .collect();
        if self.refused_pkg(pkg) {
            return files;
        }
        let held: Files = files.iter().cloned().collect();
        if let Some((_, bytes)) = files.iter_mut().find(|(p, _)| p == MANIFEST_PATH)
            && let Some(text) = std::str::from_utf8(bytes)
                .ok()
                .and_then(|t| wb_commands::hashed_manifest_all_missing_kept(t, &held))
        {
            *bytes = text.into_bytes();
        }
        files
    }

    /// The packages the page refused to open as packages, with why: what the Diagnostics list.
    pub fn refusals(&self) -> &[PackageRefusal] {
        &self.refused
    }

    /// The packages the page loaded but that hold a file the manifest lists and nobody gave (K004): the findings are
    /// listed with the refusals, and the package still runs.
    pub fn warnings(&self) -> &[PackageWarning] {
        &self.warned
    }

    fn refused_pkg(&self, pkg: usize) -> bool {
        self.refused.iter().any(|r| r.pkg == pkg)
    }

    /// The refused edits still listed, one per file: what the page's Diagnostics names until each
    /// file's next edit lands or is refused again.
    pub fn refused_edits(&self) -> &[RefusedEdit] {
        &self.refused_edits
    }

    /// The 1-based line byte `at` of text `i` falls on.
    fn line_at(&self, i: usize, at: usize) -> u32 {
        self.items
            .get(i)
            .and_then(|t| t.model.map.position(at.min(t.model.text.len())))
            .map_or(1, |p| p.line)
    }

    /// Builds the file's [`RefusedEdit`](Texts::refused_edits) at byte `at` and lists it (replacing
    /// the file's last one, never stacking), answering it for the caller to return.
    fn note_refusal(&mut self, i: usize, at: usize, why: Refused) -> RefusedEdit {
        let r = RefusedEdit {
            file: i,
            line: self.line_at(i, at),
            reason: why,
        };
        match self.refused_edits.iter().position(|x| x.file == i) {
            Some(at) => self.refused_edits[at] = r.clone(),
            None => self.refused_edits.push(r.clone()),
        }
        r
    }

    /// Forgets the refused edit of text `i`: its edit landed, an undo or redo of it moved (which
    /// is an edit that lands, leaf BnMqi4), or a commit listed the file itself
    /// (`Session::commit`, session 78: the drop note says it, so the per-file finding would list it twice).
    pub fn forget_refusal(&mut self, i: usize) {
        self.refused_edits.retain(|r| r.file != i);
    }

    /// Forgets the refused-edit rows of every file the step `a` touched: an undo or redo of a file
    /// is an edit of that file that landed (leaf BnMqi4).
    fn forget_step_refusals(&mut self, a: &crate::history::Applied) {
        for part in std::iter::once(a).chain(a.more.iter()) {
            self.forget_refusal(part.file);
        }
    }

    /// The workbench as held now (the Program's text, the packages' files with their edits and their hashes rewritten, the
    /// book), as [`Open`] to open it on another page: the headless one the agent's `run` drives, or the saved page.
    pub fn open_doc(&self) -> Open {
        let mut packages: Vec<PackageDoc> = Vec::new();
        let mut seen: Vec<usize> = Vec::new();
        for t in self.items.iter().filter(|t| t.role != Role::Program) {
            let Some(label) = t.package.clone() else { continue };
            if seen.contains(&t.pkg) {
                continue;
            }
            seen.push(t.pkg);
            packages.push(PackageDoc {
                label,
                files: self
                    .package_files(t.pkg)
                    .into_iter()
                    .map(|(path, bytes)| Doc { path, bytes })
                    .collect(),
            });
        }
        Open {
            program: self.entry().map(|e| (e.path.clone(), e.model.text.clone())),
            packages,
            book: self.book_docs(),
        }
    }

    /// The book's pages as held now, each a path (`book/<file>`) and its bytes, in picker order.
    pub fn book_docs(&self) -> Vec<Doc> {
        self.items
            .iter()
            .filter(|t| t.role == Role::Book)
            .map(|t| Doc {
                path: t.path.clone(),
                bytes: t.bytes(),
            })
            .collect()
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn get(&self, i: usize) -> Option<&Text> {
        self.items.get(i)
    }

    /// The index of the text shown.
    pub fn shown(&self) -> usize {
        self.shown
    }

    /// Whether the text shown is a page of the book: its edits ask no check and no run.
    pub fn shown_is_book(&self) -> bool {
        self.items.get(self.shown).is_some_and(|t| t.role == Role::Book)
    }

    /// The path of the text shown, when there is one.
    pub fn shown_path(&self) -> Option<&str> {
        self.items.get(self.shown).map(|t| t.path.as_str())
    }

    /// Every file of every package, each named `<package label>/<path in the package>`: the run worker loads the
    /// modules and data for `use <label>` ([`crate::sources::sources_of`] drops the manifest, the examples and the
    /// refusals by their [`Role`]) and plans the package's Presets and Tests from the whole set.
    pub fn run_files(&self) -> Vec<wb_abi::RunFile> {
        self.items
            .iter()
            .filter(|t| t.role != Role::Program && !self.refused_pkg(t.pkg))
            .filter_map(|t| {
                Some(wb_abi::RunFile {
                    pkg: t.pkg as u32,
                    path: format!("{}/{}", t.package.as_deref()?, t.path),
                    bytes: t.run_bytes(),
                })
            })
            .collect()
    }

    /// The Program, when one is open.
    pub fn entry(&self) -> Option<&Text> {
        self.items.first().filter(|t| t.role == Role::Program)
    }

    /// The shown text's model.
    pub fn model(&self) -> &Model {
        self.items.get(self.shown).map_or(&self.blank, |t| &t.model)
    }

    fn model_mut(&mut self) -> &mut Model {
        match self.items.get_mut(self.shown) {
            Some(t) => &mut t.model,
            None => &mut self.blank,
        }
    }

    /// Ends the open typing group: the next edit starts a step of its own.
    pub fn close_history(&mut self) {
        self.history.close();
    }

    pub fn history(&self) -> &History {
        &self.history
    }

    /// The id of the step in force, 0 before any.
    pub fn step_id(&self) -> u32 {
        self.history.current()
    }

    /// The step in force: its id, the files it changed and whether one is package code.
    pub fn step(&self) -> Option<StepInfo> {
        self.history.top()
    }

    /// Shows text `i`. Another file ends the typing run of the one left. False when there is no such text.
    pub fn show(&mut self, i: usize) -> bool {
        if i >= self.items.len() {
            return false;
        }
        if i != self.shown {
            self.history.close();
            // The page's end of a composition goes to the shown text; one left behind would stay open.
            if let Some(t) = self.items.get_mut(self.shown) {
                t.model.composing = false;
            }
            self.shown = i;
        }
        true
    }

    /// The shown text's window: the lines a frame carries text and spans for.
    pub fn window(&self) -> (usize, usize) {
        self.items.get(self.shown).map_or(DEFAULT_WINDOW, |t| t.win)
    }

    pub fn set_window(&mut self, lo: usize, hi: usize) {
        if let Some(t) = self.items.get_mut(self.shown) {
            t.win = (lo, hi);
        }
    }

    /// The bytes of text `i`: what a download of that file holds.
    pub fn bytes(&self, i: usize) -> Vec<u8> {
        self.items.get(i).map(Text::bytes).unwrap_or_default()
    }

    /// Whether the edit `s..e` -> `with` of text `i` may be made. Read only first, then NUL,
    /// then the size: a refusal moves nothing.
    fn check(&self, i: usize, s: usize, e: usize, with: &str) -> Result<(), Refused> {
        let t = self.items.get(i).ok_or(Refused::Range)?;
        if let Some(why) = t.read_only {
            return Err(Refused::ReadOnly(why));
        }
        if !t.is_package_file() {
            return Ok(());
        }
        if with.contains('\0') {
            return Err(Refused::Nul);
        }
        let on_disk = |s: &str| s.len() + if t.crlf { s.matches('\n').count() } else { 0 };
        let now = on_disk(&t.model.text);
        let after = now - on_disk(&t.model.text[s..e]) + on_disk(with);
        if after > MAX_SHOWN_BYTES {
            return Err(Refused::TooLarge);
        }
        Ok(())
    }

    /// An edit of text `i` by bytes, checked and recorded. `with` is already in the model's line endings.
    /// A refusal is listed as the file's [`RefusedEdit`](Texts::refused_edits); an edit that lands
    /// clears the file's.
    fn edit_at(&mut self, i: usize, s: usize, e: usize, with: &str, now: f64) -> Result<(), Refused> {
        if let Err(why) = self.check(i, s, e, with) {
            return Err(self.note_refusal(i, s, why).reason);
        }
        let package = self.items[i].is_code();
        let m = &mut self.items[i].model;
        let r16 = (m.map.utf16(s).unwrap_or(0), m.map.utf16(e).unwrap_or(0));
        let removed = m.text[s..e].to_string();
        self.history.record_in(i, package, s, &removed, with, now, m.composing);
        m.splice(s, e, with, now, r16);
        self.forget_refusal(i);
        Ok(())
    }

    /// An edit of the shown text in UTF-16 units.
    pub fn edit(&mut self, start16: usize, end16: usize, with: &str, now: f64) -> Result<(), Refused> {
        let i = self.shown;
        let found = self.items.get(i).and_then(|t| t.model.locate(start16, end16));
        let Some((s, e)) = found else {
            let at = self
                .items
                .get(i)
                .map_or(0, |t| t.model.map.byte(start16).unwrap_or(t.model.text.len()));
            return Err(self.note_refusal(i, at, Refused::Range).reason);
        };
        let with = if self.items[i].is_package_file() {
            lf(with)
        } else {
            with.to_string()
        };
        self.edit_at(i, s, e, &with, now)
    }

    /// The shown text's whole new text, from a box that cannot say what changed: the one range it
    /// differs by is the edit, and equal text (but for line endings in a package file) is no step.
    pub fn replace_text(&mut self, text: String, caret16: usize, now: f64) -> Result<(), Refused> {
        let i = self.shown;
        let t = self.items.get(i).ok_or(Refused::Range)?;
        let text = if t.is_package_file() { lf(&text) } else { text };
        let caret = t.model.byte_in(&text, caret16);
        let (s, e, from, to) = diff_in_model(&t.model.text, &text, caret, t.is_package_file());
        if s == e && from == to {
            return Ok(());
        }
        self.edit_at(i, s, e, &text[from..to], now)
    }

    /// The index of the package file a run job names `path` (`<package label>/<path in the package>`, as
    /// [`run_files`](Self::run_files) writes it): the first package of that label that holds it. `None` for a path no
    /// job carries.
    pub fn run_file_index(&self, path: &str) -> Option<usize> {
        let (label, rest) = path.split_once('/')?;
        self.items.iter().position(|t| {
            matches!(t.role, Role::Module | Role::Data | Role::Other)
                && t.package.as_deref() == Some(label)
                && t.path == rest
        })
    }

    /// Edits of several texts (or one) as one step of their own, all or none: each is a text, a range in its UTF-16
    /// units and the replacement, each text once. Typing before and after never merges into it (a workbench's release
    /// that wrote the Program and a package file). Nothing moves when one is refused, and the refusal answers the
    /// [`RefusedEdit`](Self::refused_edits) it lists: which file, where and why (leaf w7nnOO), so the caller need not
    /// search the list for what changed.
    pub fn edit_files_alone(&mut self, edits: &[(usize, usize, usize, String)], now: f64) -> Result<(), RefusedEdit> {
        let mut plan: Vec<(usize, usize, usize, String)> = Vec::new();
        for (i, start16, end16, with) in edits {
            let found = self.items.get(*i).and_then(|t| t.model.locate(*start16, *end16));
            let at = self
                .items
                .get(*i)
                .map_or(0, |t| t.model.map.byte(*start16).unwrap_or(t.model.text.len()));
            let Some((s, e)) = found else {
                if plan.iter().any(|p| p.0 == *i) {
                    return Err(RefusedEdit {
                        file: *i,
                        line: self.line_at(*i, at),
                        reason: Refused::Range,
                    });
                }
                return Err(self.note_refusal(*i, at, Refused::Range));
            };
            if plan.iter().any(|p| p.0 == *i) {
                return Err(RefusedEdit {
                    file: *i,
                    line: self.line_at(*i, at),
                    reason: Refused::Range,
                });
            }
            let with = if self.items[*i].is_package_file() {
                lf(with)
            } else {
                with.clone()
            };
            if let Err(why) = self.check(*i, s, e, &with) {
                return Err(self.note_refusal(*i, s, why));
            }
            plan.push((*i, s, e, with));
        }
        let mut done = Vec::new();
        let mut package = false;
        for (i, s, e, with) in plan {
            package |= self.items[i].is_code();
            let m = &mut self.items[i].model;
            let r16 = (m.map.utf16(s).unwrap_or(0), m.map.utf16(e).unwrap_or(0));
            done.push(Edit {
                file: i,
                start: s,
                removed: m.text[s..e].to_string(),
                inserted: with.clone(),
            });
            m.splice(s, e, &with, now, r16);
            self.forget_refusal(i);
        }
        self.history.record_step(done, package);
        Ok(())
    }

    /// One write of an agent's request: the Program's text becomes `text`. A write that follows the request's own step,
    /// still in force, folds into it (`fold`: that step's id and the text it was made on), so a request is one undo
    /// step; any other is a step of its own.
    pub fn agent_write(&mut self, text: &str, fold: Option<(u32, &str)>, now: f64) -> Result<AgentWrite, Refused> {
        let cur = self.items.first().ok_or(Refused::Range)?.model.text.clone();
        if cur == text {
            return Ok(AgentWrite::Same);
        }
        let (s, e, from, to) = diff_in_model(&cur, text, 0, false);
        let single = self.history.top().is_some_and(|t| t.files == [0]);
        let Some((_, base)) = fold.filter(|(top, _)| single && self.history.current() == *top) else {
            self.history.close();
            self.edit_at(0, s, e, &text[from..to], now)?;
            self.history.close();
            return Ok(AgentWrite::Step(self.history.current(), cur));
        };
        self.check(0, s, e, &text[from..to])
            .map_err(|why| self.note_refusal(0, s, why).reason)?;
        let m = &mut self.items[0].model;
        let r16 = (m.map.utf16(s).unwrap_or(0), m.map.utf16(e).unwrap_or(0));
        m.splice(s, e, &text[from..to], now, r16);
        self.forget_refusal(0);
        let (ns, ne, nf, nt) = diff_in_model(base, text, 0, false);
        Ok(AgentWrite::Folded(
            self.history.amend_top(0, ns, &base[ns..ne], &text[nf..nt]).unwrap_or(0),
        ))
    }

    /// Any text has spans that describe an older text (a deferred reparse is waiting).
    pub fn stale(&self) -> bool {
        self.items.iter().any(|t| t.model.stale) || self.blank.stale
    }

    /// Time passed: reparses every text a deferred edit left stale, once typing has paused.
    pub fn tick(&mut self, now: f64) -> bool {
        let mut any = false;
        for t in &mut self.items {
            any |= t.model.tick(now);
        }
        any
    }

    pub fn begin_composition(&mut self) {
        self.history.close();
        self.model_mut().begin_composition();
    }

    pub fn end_composition(&mut self, now: f64) {
        self.history.close();
        self.model_mut().end_composition(now);
    }

    pub fn undo(&mut self, now: f64) -> Option<Moved> {
        let a = self.history.undo()?;
        let moved = self.replay(&a, now);
        self.forget_step_refusals(&a);
        Some(moved)
    }

    pub fn redo(&mut self, now: f64) -> Option<Moved> {
        let a = self.history.redo()?;
        let moved = self.replay(&a, now);
        self.forget_step_refusals(&a);
        Some(moved)
    }

    /// Moves the history to the step `id` names (0: before any), putting each text as that moment had it; one `Moved` for
    /// each step passed, in order. `None`, with nothing moved, when the history holds no such step. It makes no step:
    /// the timeline moved the texts, nobody edited them.
    pub fn at_step(&mut self, id: u32, now: f64) -> Option<Vec<Moved>> {
        let moves = self.history.move_to(id)?;
        Some(moves.iter().map(|a| self.replay(a, now)).collect())
    }

    /// Puts what the history did into every text it touched. The shown text stays when the step
    /// changed it (the editor applies the change); otherwise the file the step changed is shown.
    fn replay(&mut self, a: &crate::history::Applied, now: f64) -> Moved {
        let mut shown_step = None;
        for part in std::iter::once(a).chain(a.more.iter()) {
            let step = self.items[part.file].model.replay(part, now);
            if part.file == self.shown {
                shown_step = Some(step);
            }
        }
        if shown_step.is_none() {
            self.shown = a.file;
        }
        Moved {
            id: a.id,
            package_code: a.package_code,
            book_only: std::iter::once(a)
                .chain(a.more.iter())
                .all(|p| self.items[p.file].role == Role::Book),
            step: shown_step,
        }
    }
}
