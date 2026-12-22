//! The book beside an entry file, checked: `wb check`, `wb bench check` and `wb bundle` read `book/` next to the file and
//! resolve its links against the checked, built workbench. The resolver is `wb-book`'s; this file feeds it the
//! workbench's names (`Names`) and answers its questions about writes and edits (`Probe`).

use crate::Host;
use bench_check::{Checked, FileId, SourceProvider};
use bench_eval::{Budget, Program};
use bench_syntax::ast::{Decl, ExprKind};
use std::cell::RefCell;
use wb_base::{Literal, Severity, Value as Json};
use wb_book::names::{ControlName, KIT_PANES, Names, ProbeError, ProbeKind, ValueTy};
use wb_book::{Book, Finding, Probe, Value};

/// The folder of the book, beside the entry.
pub fn book_dir(entry: &str) -> String {
    match entry.rsplit_once('/') {
        Some((dir, _)) => format!("{dir}/{}", wb_book::FOLDER),
        None => wb_book::FOLDER.to_owned(),
    }
}

/// The files of a book folder: the ones read, and the names of the pages left out because they are not UTF-8.
pub struct BookFiles {
    /// (`book/<path>`, text), sorted.
    pub files: Vec<(String, String)>,
    /// `book/<path>` of each `.md` or `.json` file that is not UTF-8 text.
    pub unreadable: Vec<String>,
}

impl BookFiles {
    /// One warning (M018) per file left out, so a page is never dropped without a word.
    pub fn findings(&self) -> Vec<Finding> {
        self.unreadable
            .iter()
            .map(|path| Finding {
                code: wb_book::codes::M018,
                severity: Severity::Warning,
                path: path.clone(),
                line: 0,
                message: "the file is not UTF-8 text, so it is left out of the book".to_owned(),
                fix: "save it as UTF-8".to_owned(),
            })
            .collect()
    }
}

/// The book's files from `dir`; `None` when there is no such folder.
pub fn read_book(host: &dyn Host, dir: &str) -> Option<BookFiles> {
    let found = host.read_folder(dir).ok()?;
    let mut files = Vec::new();
    let mut unreadable = Vec::new();
    for (path, bytes) in found.iter() {
        if !(path.ends_with(".md") || path.ends_with(".json")) {
            continue;
        }
        let name = format!("{}/{path}", wb_book::FOLDER);
        match String::from_utf8(bytes.clone()) {
            Ok(text) => files.push((name, text)),
            Err(_) => unreadable.push(name),
        }
    }
    files.sort();
    unreadable.sort();
    Some(BookFiles { files, unreadable })
}

/// A book's findings as rows and counts, for a command to print.
pub(crate) struct Report {
    pub rows: String,
    pub errors: usize,
    pub warnings: usize,
    pub json: Vec<Json>,
}

impl Report {
    fn of(findings: &[Finding]) -> Report {
        let mut r = Report {
            rows: String::new(),
            errors: 0,
            warnings: 0,
            json: Vec::new(),
        };
        for f in findings {
            let at = if f.line == 0 {
                f.path.clone()
            } else {
                format!("{}:{}:1", f.path, f.line)
            };
            r.rows
                .push_str(&format!("{at} {} {}\n  tip: {}\n", f.code, f.message, f.fix));
            if f.severity == Severity::Error {
                r.errors += 1
            } else {
                r.warnings += 1
            }
            r.json.push(Json::object([
                ("code", Json::string(f.code)),
                (
                    "severity",
                    Json::string(if f.severity == Severity::Error {
                        "error"
                    } else {
                        "warning"
                    }),
                ),
                ("file", Json::string(f.path.clone())),
                ("line", Json::Number(f.line as f64)),
                ("message", Json::string(f.message.clone())),
                ("fix", Json::string(f.fix.clone())),
            ]));
        }
        r
    }
}

/// Checks the book beside `entry` against the checked workbench `ck`. `workbench` is whether the entry is a workbench
/// file: only then is a missing Quick Start a finding (a book-less Program is not a workbench with a book to write).
/// `None` when there is nothing to report because the host lists no folders.
pub(crate) fn check(
    entry: &str,
    ck: &Checked,
    host: &dyn Host,
    workbench: bool,
    book_dir_override: Option<&str>,
) -> Option<Report> {
    let dir = book_dir_override.map_or_else(|| book_dir(entry), str::to_owned);
    let files = read_book(host, &dir);
    if files.is_none() && !(workbench && host.lists_folders()) {
        return None;
    }
    let (files, skipped) = match files {
        Some(f) => {
            let skipped = f.findings();
            (f.files, skipped)
        }
        None => (Vec::new(), Vec::new()),
    };
    let book = Book::new(&files);
    let built = match Program::build(ck, Budget::default()) {
        Ok(b) => b,
        Err(_) => {
            let mut findings = vec![Finding {
                code: wb_book::codes::M017,
                severity: Severity::Warning,
                path: format!("{}/{}.md", wb_book::FOLDER, wb_book::QUICK_START),
                line: 0,
                message: "the book was not checked: the workbench does not build".to_owned(),
                fix: "fix the workbench first (`wb play` shows why it does not build)".to_owned(),
            }];
            findings.extend(skipped);
            return Some(Report::of(&findings));
        }
    };
    let world = World::new(entry, ck, host, built.program);
    let mut findings = wb_book::check_book(&book, &world.names(), &world);
    findings.extend(skipped);
    if book_dir_override.is_none() {
        // a second Bench file beside a `book/` fails on every name the book takes from the first
        let file = entry.rsplit('/').next().unwrap_or(entry);
        for f in findings.iter_mut().filter(|f| f.code == wb_book::codes::M002) {
            f.fix
                .push_str(&format!(" (the `book/` is checked against `{file}`, the file given)"));
        }
    }
    Some(Report::of(&findings))
}

/// `doc` (a checker's JSON document, one line) with the book's findings added as `"book"`.
pub(crate) fn with_book_json(doc: String, book: Option<&Report>) -> String {
    let Some(book) = book else { return doc };
    let Ok(Json::Object(mut o)) = wb_base::parse(&doc) else {
        return doc;
    };
    o.insert("book".to_owned(), Json::Array(book.json.clone()));
    wb_base::canonical(&Json::Object(o)) + "\n"
}

/// Builds `entry`'s workbench (`ck` is its check) and hands `f` the resolver's world, or `None` when it does not build.
pub fn with_book_world<R>(entry: &str, ck: &Checked, host: &dyn Host, f: impl FnOnce(&World<'_>) -> R) -> Option<R> {
    let built = Program::build(ck, Budget::default()).ok()?;
    let world = World::new(entry, ck, host, built.program);
    Some(f(&world))
}

/// The names of the entry's file and, in a package, `<package>/<path>`.
fn file_names(ck: &Checked) -> Vec<(String, FileId)> {
    let mut out = Vec::new();
    for (i, f) in ck.files.iter().enumerate() {
        let id = FileId(i as u32);
        if id == ck.core_file {
            continue;
        }
        if i == 0 {
            out.push((f.path.rsplit('/').next().unwrap_or(&f.path).to_owned(), id));
        } else if f.package {
            let pkg = f.pkg.clone().unwrap_or_default();
            let rest = f.path.strip_prefix(&format!("{pkg}/")).unwrap_or(&f.path);
            out.push((format!("{pkg}/{rest}"), id));
        }
    }
    out
}

/// The workbench as the book's resolver asks about it: its names (`Names`), and what a write would make (`Probe`). `wb run`
/// feeds the same resolver the page's current texts, so a script line and a book link are refused by one set of rules.
pub struct World<'a> {
    entry: String,
    ck: &'a Checked,
    host: &'a dyn Host,
    program: RefCell<Program<'a>>,
    files: Vec<(String, FileId)>,
}

impl<'a> World<'a> {
    pub(crate) fn new(entry: &str, ck: &'a Checked, host: &'a dyn Host, program: Program<'a>) -> World<'a> {
        World {
            entry: entry.to_owned(),
            ck,
            host,
            program: RefCell::new(program),
            files: file_names(ck),
        }
    }

    fn entry_decls(&self) -> &[Decl] {
        &self.ck.file(FileId(0)).parsed.file.decls
    }

    /// Every name a link can address, spelled as the page spells it.
    pub fn names(&self) -> Names {
        let ck = self.ck;
        let decls = self.entry_decls();
        let lets: Vec<(&str, bool)> = decls
            .iter()
            .filter_map(|d| match d {
                Decl::Const { head, .. } => Some((head.name.as_str(), head.public)),
                _ => None,
            })
            .collect();
        let mut program = self.program.borrow_mut();
        // The parts and the clock are the composed workbenches' own, not a search of the text: a comment, a string or
        // another spelling of the call must not change them. The book describes the file's workbenches as one, so a
        // name is a part of any of them and the clock is there if any workbench has one.
        let mut part_names: Vec<String> = Vec::new();
        let mut clocks: Vec<bool> = Vec::new();
        for name in wb_workbench::workbenches(ck, &program) {
            if let Some(rec) = wb_workbench::compose(ck, &mut program, &name).record {
                part_names.extend(rec.parts.into_iter().map(|p| p.name));
                clocks.push(rec.clock != "none");
            }
        }
        let has_clock = clocks.is_empty() || clocks.contains(&true);
        let parts: Vec<String> = lets
            .iter()
            .filter(|(n, _)| part_names.iter().any(|p| p == n))
            .map(|(n, _)| (*n).to_owned())
            .collect();
        let ast = &ck.file(FileId(0)).parsed.ast;
        let is_param = |value: bench_syntax::ast::ExprId| match &ast[value].kind {
            ExprKind::Call { callee, .. } => matches!(&ast[*callee].kind, ExprKind::Ident(n) if n == "param"),
            _ => false,
        };
        let params = decls
            .iter()
            .filter_map(|d| match d {
                Decl::Const { head, value, .. } if is_param(*value) => Some(head.name.clone()),
                _ => None,
            })
            .collect();
        let scoped = !parts.is_empty();
        let items = program.ui_items();
        // A name belongs to the parts whose language's `ui` block declares it; the part's language is the checker's own
        // reading of its `let`, not its spelling (`use <package> { <Builder> as <Alias> }`). A part whose language cannot
        // be read takes every name.
        let part_roots: Vec<(String, Option<bench_check::DeclRef>)> =
            parts.iter().map(|p| (p.clone(), program.root_of(p))).collect();
        let spell_in = |name: &str, block: bench_check::DeclRef| -> Vec<String> {
            if !scoped {
                return vec![name.to_owned()];
            }
            let root = ck.uis.iter().find(|u| u.decl == block).map(|u| u.root);
            part_roots
                .iter()
                .filter(|(_, r)| match (r, &root) {
                    (Some(r), Some(root)) => r == root,
                    _ => true,
                })
                .map(|(p, _)| format!("{p}.{name}"))
                .collect()
        };
        // each language's Controls are its own: two packages may each declare a Control of one name
        let mut roots: Vec<bench_check::DeclRef> = Vec::new();
        for u in &ck.uis {
            if !roots.contains(&u.root) {
                roots.push(u.root);
            }
        }
        let control_block = |root: bench_check::DeclRef, name: &str| {
            items
                .iter()
                .find(|i| i.root == root && i.entry.name == name && i.entry.kind == bench_check::UiEntryKind::Control)
                .map(|i| i.block)
        };
        let mut controls = Vec::new();
        for root in roots {
            for c in wb_ui::render_check::program_controls(ck, &mut program, root).unwrap_or_default() {
                let (buttons, triggers) = match &c.kind {
                    wb_ui::controls::Kind::Buttons { buttons, .. } => (buttons.clone(), 0),
                    wb_ui::controls::Kind::Triggers { count, .. } => (Vec::new(), *count),
                    _ => (Vec::new(), 0),
                };
                let value = match c.schema.fields.iter().find(|f| f.name == "value").map(|f| &f.ty) {
                    Some(wb_ui::controls::FieldTy::F64 { lo, hi }) => ValueTy::Number { lo: *lo, hi: *hi },
                    Some(wb_ui::controls::FieldTy::Int { lo, hi }) => ValueTy::Int { lo: *lo, hi: *hi },
                    Some(wb_ui::controls::FieldTy::Bool) => ValueTy::Bool,
                    Some(wb_ui::controls::FieldTy::Str) => ValueTy::Text,
                    Some(wb_ui::controls::FieldTy::Member(m)) => ValueTy::Member(m.clone()),
                    _ => ValueTy::Any,
                };
                let names = match control_block(root, &c.name) {
                    Some(b) => spell_in(&c.name, b),
                    None => vec![c.name.clone()],
                };
                for name in names {
                    controls.push(ControlName {
                        name,
                        kind: c.kind.name().to_owned(),
                        buttons: buttons.clone(),
                        triggers,
                        value: value.clone(),
                    });
                }
            }
        }
        let of_kind = |kinds: &[bench_check::UiEntryKind]| -> Vec<String> {
            let mut v: Vec<String> = items
                .iter()
                .filter(|i| kinds.contains(&i.entry.kind))
                .flat_map(|i| spell_in(&i.entry.name, i.block))
                .collect();
            v.dedup();
            v
        };
        let mut panes: Vec<String> = KIT_PANES.iter().map(|s| (*s).to_owned()).collect();
        panes.extend(of_kind(&[
            bench_check::UiEntryKind::View,
            bench_check::UiEntryKind::Panel,
        ]));
        Names {
            programs: lets.iter().filter(|(_, p)| *p).map(|(n, _)| (*n).to_owned()).collect(),
            examples: self.examples(),
            params,
            roots: lets.iter().map(|(n, _)| (*n).to_owned()).collect(),
            controls,
            actions: of_kind(&[bench_check::UiEntryKind::Action]),
            panes,
            files: self.files.iter().map(|(n, _)| n.clone()).collect(),
            has_clock,
        }
    }

    /// The file stems of the examples of every package the entry uses, from each package's manifest.
    fn examples(&self) -> Vec<String> {
        let mut seen: Vec<String> = Vec::new();
        let mut out = Vec::new();
        for f in self.ck.files.iter().filter(|f| f.package) {
            let Some(pkg) = f.pkg.clone().filter(|p| !seen.contains(p)) else {
                continue;
            };
            seen.push(pkg.clone());
            let Some(dir) = self.host.package_dir(&pkg) else {
                continue;
            };
            let Ok(manifest) = self.host.read_entry(&format!("{dir}/{}", wb_package::MANIFEST_PATH)) else {
                continue;
            };
            let Ok(m) = wb_package::check_manifest(&manifest) else {
                continue;
            };
            for e in &m.examples {
                let stem = e.rsplit('/').next().unwrap_or(e).trim_end_matches(".bench");
                if !out.iter().any(|x| x == stem) {
                    out.push(stem.to_owned());
                }
            }
        }
        out
    }

    fn id_of(&self, name: &str) -> Option<FileId> {
        self.files.iter().find(|(n, _)| n == name).map(|(_, id)| *id)
    }

    /// The checker's first error of `entry` with `file` (a name of `self.files`) holding `text`.
    fn check_with(&self, file: &str, text: &str) -> Result<(), String> {
        let id = self.id_of(file).ok_or_else(|| format!("no file {file}"))?;
        let c = if id == FileId(0) {
            bench_check::check(&self.entry, text, self.host)
        } else {
            let f = self.ck.file(id);
            let overlay = Overlay {
                host: self.host,
                pkg: f.pkg.clone().unwrap_or_default(),
                path: f.path.clone(),
                text: text.to_owned(),
            };
            bench_check::check(&self.entry, &self.ck.file(FileId(0)).text, &overlay)
        };
        first_error(&c)
    }

    /// The text a param's slider release would leave in its file (`(file name, whole new text)`), once it checks.
    pub fn param_text(&self, name: &str, value: &Value) -> Result<(String, String), ProbeError> {
        let ck = self.ck;
        self.write(value, |p, lit| {
            p.write_param_let(name, lit, &|id| Some(ck.file(id).text.clone()))
        })
    }

    /// The text a builder literal at `address` (`<root>.<key path>`) would leave in its file, once it checks.
    pub fn path_text(&self, address: &str, value: &Value) -> Result<(String, String), ProbeError> {
        let ck = self.ck;
        self.write(value, |p, lit| {
            p.write_back(address, lit, &|id| Some(ck.file(id).text.clone()))
        })
    }

    /// A write's text edit, as a slider release or a Control with `to:` makes it, then the edited entry checks: the file's
    /// name and its new text.
    fn write(
        &self,
        value: &Value,
        mut put: impl FnMut(&mut Program<'a>, Literal) -> Result<bench_eval::Written, bench_eval::WriteRefusal>,
    ) -> Result<(String, String), ProbeError> {
        let literals: Vec<Literal> = match value {
            Value::Number(n) => {
                let mut v = vec![Literal::F64(*n)];
                if n.fract() == 0.0 && n.abs() < 9e15 {
                    v.push(Literal::Int(*n as i64));
                }
                v
            }
            Value::Bool(b) => vec![Literal::Bool(*b)],
            Value::Member(m) => vec![Literal::Member(m.clone())],
            Value::Text(t) => vec![Literal::Str(t.clone())],
        };
        let mut last = None;
        for lit in literals {
            let mut program = self.program.borrow_mut();
            match put(&mut program, lit) {
                Ok(w) => {
                    let f = self.ck.file(w.file);
                    let mut text = f.text.clone();
                    text.replace_range(w.edit.range.start..w.edit.range.end, &w.edit.text);
                    let name = self
                        .files
                        .iter()
                        .find(|(_, id)| *id == w.file)
                        .map(|(n, _)| n.clone())
                        .unwrap_or_default();
                    return match self.check_with(&name, &text) {
                        Ok(()) => Ok((name, text)),
                        Err(e) => Err(ProbeError::new(
                            ProbeKind::Check,
                            format!("after the write the workbench does not check: {e}"),
                        )),
                    };
                }
                Err(r) => last = Some(r),
            }
        }
        let r = last.expect("one literal was tried");
        let kind = match r {
            bench_eval::WriteRefusal::NoPlace
            | bench_eval::WriteRefusal::Computed
            | bench_eval::WriteRefusal::Several => ProbeKind::Name,
            _ => ProbeKind::Value,
        };
        Err(ProbeError::new(kind, format!("{} ({})", r.meaning(), r.code())))
    }
}

fn first_error(c: &Checked) -> Result<(), String> {
    match c.diagnostics.iter().find(|d| d.diagnostic.severity == Severity::Error) {
        Some(d) => Err(format!("{} {}", d.diagnostic.code, d.diagnostic.message)),
        None => Ok(()),
    }
}

impl Probe for World<'_> {
    fn file_text(&self, path: &str) -> Option<String> {
        Some(self.ck.file(self.id_of(path)?).text.clone())
    }

    fn declaration_count(&self, file: &str, name: &str) -> usize {
        let Some(id) = self.id_of(file) else { return 0 };
        let decls = self
            .ck
            .file(id)
            .parsed
            .file
            .decls
            .iter()
            .filter(|d| d.head().name == name)
            .count();
        let entries = self
            .ck
            .uis
            .iter()
            .filter(|u| u.decl.file == id)
            .flat_map(|u| &u.entries)
            .filter(|e| e.name == name)
            .count();
        decls + entries
    }

    fn set_param(&self, name: &str, value: &Value) -> Result<(), ProbeError> {
        self.param_text(name, value).map(|_| ())
    }

    fn set_path(&self, address: &str, value: &Value) -> Result<(), ProbeError> {
        self.path_text(address, value).map(|_| ())
    }

    fn check_edit(&self, file: &str, text: &str) -> Result<(), String> {
        self.check_with(file, text)
    }

    fn check_source(&self, text: &str) -> Result<(), String> {
        first_error(&bench_check::check_source(text))
    }
}

/// The host with one package file's text replaced: the check of an edit to a package.
struct Overlay<'a> {
    host: &'a dyn Host,
    pkg: String,
    path: String,
    text: String,
}

impl SourceProvider for Overlay<'_> {
    fn file(&self, path: &str) -> Option<String> {
        self.host.file(path)
    }
    fn package(&self, name: &str) -> Option<String> {
        self.host.package(name)
    }
    fn package_paths(&self, name: &str) -> Option<Vec<String>> {
        self.host.package_paths(name)
    }
    fn package_file(&self, name: &str, path: &str) -> Option<String> {
        if name == self.pkg && (path == self.path || self.path.ends_with(&format!("/{path}"))) {
            return Some(self.text.clone());
        }
        self.host.package_file(name, path)
    }
    fn data_file(&self, package: Option<&str>, path: &str) -> Option<&[u8]> {
        self.host.data_file(package, path)
    }
    fn data_glob(&self, package: Option<&str>, pattern: &str) -> Option<Vec<String>> {
        self.host.data_glob(package, pattern)
    }
    fn package_notes(&self, name: &str) -> Vec<bench_check::PackageNote> {
        self.host.package_notes(name)
    }
}

/// A name as a link value: the characters `encodeURIComponent` leaves alone, except `(` and `)`, which are percent-encoded
/// too because an unencoded parenthesis ends the Markdown link; every other byte is percent-encoded.
fn enc(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) && !b"()".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn num(x: f64) -> String {
    wb_base::canonical(&Json::Number(x))
}

/// The addressable names of the workbench as ready links, one `link <wb: link>  <note>` row each: what `wb show` prints
/// so an author copies a link and writes the prose around it. A `<placeholder>` is the author's to fill.
pub(crate) fn link_rows(entry: &str, ck: &Checked, host: &dyn Host) -> String {
    let Ok(built) = Program::build(ck, Budget::default()) else {
        return String::new();
    };
    let world = World::new(entry, ck, host, built.program);
    let n = world.names();
    let mut s =
        String::from("links  (a book page links them as [<what the reader does>](<link>); see reference/BOOK.md)\n");
    let mut row = |link: String, note: String| {
        s.push_str(&format!("link {link}"));
        if !note.is_empty() {
            s.push_str(&format!("  {note}"));
        }
        s.push('\n');
    };
    for p in &n.programs {
        row(format!("wb:open?name={}", enc(p)), "Program".to_owned());
    }
    for e in &n.examples {
        row(format!("wb:open?name={}", enc(e)), "example".to_owned());
    }
    let entry_file = ck.file(FileId(0));
    let program = world.program.borrow_mut();
    for d in &entry_file.parsed.file.decls {
        let Decl::Const { head, value, .. } = d else { continue };
        if !n.params.contains(&head.name) {
            continue;
        }
        let range = program.param_call_bounds(FileId(0), *value);
        // the param's own first argument, when it is a number literal
        let first = match &entry_file.parsed.ast[*value].kind {
            ExprKind::Call { args, .. } => args.first().map(|a| entry_file.parsed.ast[a.value].span),
            _ => None,
        };
        let at = first
            .and_then(|sp| entry_file.text.get(sp.start..sp.end))
            .and_then(wb_book::names::parse_number)
            .or_else(|| range.map(|r| r.0));
        let note = range.map_or(String::new(), |(lo, hi)| format!("range {}...{}", num(lo), num(hi)));
        row(
            format!(
                "wb:set?param={}&value={}",
                enc(&head.name),
                at.map_or("<number>".to_owned(), num)
            ),
            note,
        );
    }
    drop(program);
    for c in &n.controls {
        let name = enc(&c.name);
        match c.kind.as_str() {
            "buttons" => c
                .buttons
                .iter()
                .for_each(|b| row(format!("wb:control?name={name}&press={}", enc(b)), "button".to_owned())),
            "triggers" => row(
                format!("wb:control?name={name}&index=0&hold=0.5"),
                format!("triggers, index 0 to {}", c.triggers.saturating_sub(1)),
            ),
            "record" => {}
            _ => match &c.value {
                ValueTy::Number { lo, hi } | ValueTy::Int { lo, hi } => row(
                    format!("wb:control?name={name}&value={}", num(*lo)),
                    format!("{}, range {}...{}", c.kind, num(*lo), num(*hi)),
                ),
                ValueTy::Bool => row(format!("wb:control?name={name}&value=true"), c.kind.clone()),
                ValueTy::Member(ms) => ms
                    .iter()
                    .for_each(|m| row(format!("wb:control?name={name}&value=.{m}"), c.kind.clone())),
                ValueTy::Text => row(
                    format!("wb:control?name={name}&value=<text>"),
                    "text (the raw text)".to_owned(),
                ),
                ValueTy::Any => row(format!("wb:control?name={name}&value=<value>"), c.kind.clone()),
            },
        }
    }
    for a in &n.actions {
        row(format!("wb:action?name={}", enc(a)), String::new());
    }
    for p in &n.panes {
        row(format!("wb:show?pane={}", enc(p)), String::new());
    }
    for p in &n.programs {
        row(
            format!(
                "wb:reveal?file={}&name={}",
                enc(n.files.first().map_or("", String::as_str)),
                enc(p)
            ),
            String::new(),
        );
    }
    row(
        "wb:edit?file=<file>&find=<text>&with=<text>".to_owned(),
        format!("files: {}", n.files.join(", ")),
    );
    if n.has_clock {
        row("wb:seek?t=0".to_owned(), String::new());
        row("wb:pause".to_owned(), String::new());
        row("wb:resume".to_owned(), String::new());
    }
    s
}
