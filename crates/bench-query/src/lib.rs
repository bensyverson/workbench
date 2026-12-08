#![doc = include_str!("../README.md")]

mod answer;
mod find;
mod fits;
mod names;
mod parents;
mod show;
mod slot;

use bench_check::{Checked, FileId};
use wb_base::{OffsetMap, Span};

/// Where to look: a byte offset in one checked file, or a declaration by name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place<'a> {
    Offset {
        file: FileId,
        byte: usize,
    },
    /// `<name>` or `<name>.<member>`; `file` limits the search to one file.
    Name {
        file: Option<FileId>,
        name: &'a str,
    },
}

/// What the node found is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NodeKind {
    Literal,
    /// A name used in an expression.
    Name,
    Call,
    /// A builder chain's step, or the name after its `.`.
    Step,
    /// The start of a builder chain, `<B>()`.
    Chain,
    /// `<a>.<b>`.
    Member,
    /// `.<case>` or `.<case>(...)`.
    Case,
    /// Any other expression: an operator, a list, a lambda.
    Expression,
    /// A local's declaration: a `let`, `var`, parameter of a lambda, loop or pattern name.
    Local,
    /// A top-level declaration, by its keyword's meaning.
    Declaration(DeclKind),
    /// A field of a record, a builder or a union case, where it is declared.
    Field,
    /// A function's parameter, where it is declared.
    Param,
    /// An enum's member, where it is declared.
    EnumMember,
}

/// The kind of a top-level declaration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeclKind {
    Fn,
    Record,
    Enum,
    Union,
    Alias,
    Let,
    Name,
    Builder,
    File,
    Language,
    Ui,
    Frame,
}

/// Where a file comes from, which says whether a person can open and change it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Origin {
    /// The entry file or a file it `use`s by path.
    Program,
    /// A package's file (`use <name>` found its folder).
    Package(String),
    /// A kit package built into the checker (`view`, `workbench`, `units`, `shade`): Bench source a reader may open.
    Kit(String),
    /// The core's signatures: no source, no file.
    Core,
}

/// A declaration's place: the file and the span of its name, and what it is called.
#[derive(Clone, Debug, PartialEq)]
pub struct Site {
    pub name: String,
    pub origin: Origin,
    /// The file and span, except for the core's signatures.
    pub at: Option<(FileId, Span)>,
}

/// What a place takes: the parameter, record field or builder step a value fills, as declared.
#[derive(Clone, Debug, PartialEq)]
pub struct Slot {
    /// The record, builder, case or function it belongs to.
    pub owner: String,
    pub name: String,
    /// The declared type as source writes it, a range included.
    pub ty: String,
    /// The default's source text.
    pub default: Option<String>,
    pub site: Site,
}

/// A `///` doc and, when it was read from the owner because the thing itself has none, the owner's name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Doc {
    pub text: String,
    pub of: Option<String>,
}

/// What a list of things that fit is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FitsKind {
    /// An enum's members.
    Members,
    /// A union's cases.
    Cases,
    /// The names of a kind this declaration holds.
    Names,
    /// A record's (or case's) fields not given in this call.
    Fields,
    /// A builder's steps that can still be called in this chain.
    Steps,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fit {
    pub name: String,
    /// The type and what else a writer needs: a default, how often a step may be called.
    pub detail: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fits {
    pub kind: FitsKind,
    /// The type the list is of.
    pub of: String,
    pub items: Vec<Fit>,
}

/// What is at a place.
#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    pub file: FileId,
    /// The node found.
    pub span: Span,
    pub kind: NodeKind,
    /// The type where it stands, as source writes it.
    pub ty: Option<String>,
    /// What the place takes, when it is a value given to a parameter, field or step.
    pub slot: Option<Slot>,
    pub range: Option<(f64, f64)>,
    pub unit: Option<String>,
    pub doc: Option<Doc>,
    /// Where what it names is declared.
    pub declared: Option<Site>,
    /// Inside a builder chain's step: the builder's field the step fills.
    pub step: Option<Slot>,
    /// The rule ids (`[range.into]`) the findings at the place cite, in order, once each.
    pub rules: Vec<String>,
    pub fits: Vec<Fits>,
    /// Indexes into `Checked::diagnostics` of the findings whose range meets the node.
    pub findings: Vec<usize>,
    /// Set when the answer is cut down: the file does not parse, so the checker has no types and the answer is from the
    /// parse alone.
    pub degraded: Option<String>,
}

/// Why there is no answer.
#[derive(Clone, Debug, PartialEq)]
pub enum Miss {
    /// Nothing is there: blank space, a comment, or past the end.
    Nothing,
    /// No declaration has the name; the nearest names, if any.
    NotFound { near: Vec<String> },
    /// Several files declare the name; each declaration.
    Ambiguous(Vec<Site>),
}

/// What is at `place` in the checked program.
pub fn query(c: &Checked, place: Place) -> Result<Answer, Miss> {
    match place {
        Place::Offset { file, byte } => answer::at_offset(c, file, byte),
        Place::Name { file, name } => names::by_name(c, file, name),
    }
}

/// The byte offset of a line and a column, both from 1, the column in UTF-16 units (as findings print it). `None` past
/// the file's end or the line's.
pub fn offset_of(c: &Checked, file: FileId, line: u32, column: u32) -> Option<usize> {
    let text = &c.files.get(file.0 as usize)?.text;
    if line == 0 || column == 0 {
        return None;
    }
    let start = if line == 1 {
        0
    } else {
        text.match_indices('\n').nth(line as usize - 2)?.0 + 1
    };
    let end = text[start..].find('\n').map_or(text.len(), |n| start + n);
    let map = OffsetMap::new(text);
    let byte = map.byte(map.utf16(start)? + column as usize - 1)?;
    (byte <= end).then_some(byte)
}

/// The file of a path as the checker names it (`main.bench`; a package's file by its path in the package).
pub fn file_by_path(c: &Checked, path: &str) -> Option<FileId> {
    (0..c.files.len())
        .map(|i| FileId(i as u32))
        .find(|&f| f != c.core_file && c.file(f).path == path)
}

/// Where a file comes from.
pub fn origin(c: &Checked, file: FileId) -> Origin {
    if file == c.core_file {
        return Origin::Core;
    }
    match c.file(file).pkg.as_deref() {
        Some(p) if bench_check::is_builtin_package(p) => Origin::Kit(p.to_owned()),
        Some(p) => Origin::Package(p.to_owned()),
        None => Origin::Program,
    }
}
