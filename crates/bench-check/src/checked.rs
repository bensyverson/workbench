//! The checked tree: what the checker hands the interpreter and the flow pass.
//!
//! The syntax tree is not copied. Each file keeps its `Parsed` and the checker fills side
//! tables beside it, keyed by the syntax tree's own ids (`ExprId`, `PatternId`, `StmtId`): one
//! `ExprInfo { ty, res }` per expression, one `PatInfo` per pattern, one `StmtInfo` per
//! statement that binds names. A reader walks the syntax tree and looks each node up; nothing
//! is re-derived. Ids are per file (each file has its own arena), so a cross-file reference is a
//! [`DeclRef`], never an `ExprId`.

use crate::ty::{Fails, TyId, Types};
use bench_syntax::{Parsed, ast::*};
use wb_base::{Diagnostic, Severity, Span};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FileId(pub u32);

/// A top-level declaration: the file and its position in `parsed.file.decls`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DeclRef {
    pub file: FileId,
    pub index: u32,
}

/// A local variable, numbered within the declaration whose body holds it (see [`BodyInfo`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LocalId(pub u32);

// ---- declarations ----

#[derive(Clone, Debug, PartialEq)]
pub struct ParamSig {
    pub name: String,
    pub ty: TyId,
    pub inout: bool,
    /// The default's expression, in the declaring file; `None` for a core function, where
    /// `has_default` alone says the parameter may be left off.
    pub default: Option<ExprId>,
    pub has_default: bool,
    /// A `new <Name>` parameter: it declares a name at the call (`[step.new-param]`).
    pub declares: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FnSig {
    /// One fresh `Param` type per type parameter, in the order written.
    pub type_params: Vec<TyId>,
    pub params: Vec<ParamSig>,
    /// `Unit` for a function that returns nothing.
    pub ret: TyId,
    pub fails: Fails,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FieldSig {
    pub name: String,
    pub ty: TyId,
    pub default: Option<ExprId>,
    /// A union case's field typed `new <Name>`, `[new <Name>]` or `[<Name>: <T>]`: the call declares
    /// the names it holds (`[case.new-name]`, `[case.name-map]`).
    pub declares: bool,
    /// A state's `out <port> = <path>` field: read from the path, never given when the record is made
    /// (`[port.out-path]`). The path is the field index at each step, from the record that holds it.
    pub derived: Option<Vec<u32>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CaseSig {
    pub name: String,
    pub fields: Vec<FieldSig>,
}

/// What a declaration means once its types are resolved. Parallel to `parsed.file.decls`.
#[derive(Clone, Debug, PartialEq)]
pub enum DeclInfo {
    /// The declaration was refused (a duplicate, a bad type); uses of it are silent.
    Invalid,
    Fn(FnSig),
    Record {
        fields: Vec<FieldSig>,
    },
    Enum {
        members: Vec<String>,
    },
    Union {
        cases: Vec<CaseSig>,
    },
    /// An alias names the same type: its `ty` is the type it stands for.
    Alias {
        ty: TyId,
    },
    Const {
        ty: TyId,
    },
    /// A frame or a unit (`[frame.decl]`, `[frame.unit]`).
    Frame(FrameInfo),
}

/// A `frame` declaration, read: a space of `dims` axes, or (`dims` `None`) a unit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameInfo {
    /// The axes of a space (1, 2 or 3); `None` for a unit, which has none of its own.
    pub dims: Option<u8>,
    /// `unit in <G>(scale: <n>)`: the unit it is measured in, and `<n>`.
    pub base: Option<(DeclRef, f64)>,
    /// `frame <F>: <dims> in <unit>`: the one unit all of a space's axes are measured in. Such a frame
    /// fits its view's box uniformly (VIEWS.md `[land.units]`).
    pub unit: Option<DeclRef>,
}

/// What a tag makes of a number (`[frame.tag]`): converts by the scale's magnitude, by scale and
/// offset, or by scale alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TagKind {
    Quantity,
    /// `point1` to `point3`: the axes.
    Point(u8),
    /// `vec2` or `vec3`: the axes.
    Vector(u8),
}

/// `<T> @ <F>` or `<T> @ <F>/s`, as the checker read it. The type itself is erased
/// (`[frame.erased]`); a port reads the tag from `CheckedFile::tags`, keyed by the type's node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameTag {
    pub kind: TagKind,
    /// `/s`: a rate per second.
    pub rate: bool,
    pub frame: DeclRef,
}

/// How a builder field is called in a chain (`[builder.decl]`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepForm {
    /// `<f>: <T>`, `<T>?` or `<T> = <default>`: at most once (exactly once when required).
    Once,
    /// `<f>: [<T>]`: any number of times, one item per call.
    List,
    /// `<f>: [<Name>]`: each call names one declared name.
    Names,
    /// `<f>: [new <Name>]`: each call declares one name.
    New,
    /// `<f>: [<Name>: <T>]`: each call declares a name and gives its item.
    Map,
    /// `<f>: (<P>) -> <R>`: once, with a lambda.
    Lambda,
    /// `<f>: [<Union>]`: each case of the union is a step (`[builder.union-list]`).
    UnionList,
}

/// One step of a builder: a field and how it is called.
#[derive(Clone, Debug, PartialEq)]
pub struct StepSig {
    pub name: String,
    pub form: StepForm,
    /// What one call's item is: the field's `<T>`, a lambda's function type, or a map's value.
    pub item: Option<TyId>,
    /// The kind of name a `Names`, `New` or `Map` step takes or declares.
    pub kind: Option<TyId>,
    /// The type each name this step declares carries, when the field fixes it (`[typed.declaring-field]`).
    pub named_ty: Option<TyId>,
    /// A `Once` or `Lambda` step with no `?` and no default must be called.
    pub required: bool,
    pub min: Option<u64>,
    pub max: Option<u64>,
}

// ---- locals ----

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocalKind {
    Param,
    InoutParam,
    Let,
    Var,
    /// A `for` loop's name: a `let`.
    ForName,
    LambdaParam,
    /// A name a `match` pattern binds.
    PatternBinder,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LocalInfo {
    pub name: String,
    pub ty: TyId,
    pub kind: LocalKind,
    /// Whether the name may be assigned (`var`, an `inout` parameter).
    pub mutable: bool,
    /// A `let` declared with no value (`let x: T`): it is assigned later, and the flow pass
    /// checks it is assigned exactly once on every path (`[settle.definite]`).
    pub late_init: bool,
    pub span: Span,
}

/// The locals of one declaration: its parameters, `let`s and `var`s, loop names, lambda
/// parameters and pattern binders, numbered in the order they are declared. Lambdas share the
/// body of the declaration that holds them; a parameter default or a constant's value has a
/// body of its own inside the same declaration's.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BodyInfo {
    pub locals: Vec<LocalInfo>,
}

// ---- expressions ----

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prop {
    Count,
    First,
    Last,
    Keys,
    Values,
    Items,
    Chars,
    Units,
    Utf8,
    Code,
    IsSpace,
    IsDigit,
    IsNan,
    IsFinite,
    /// `<p>.name` of a builder value: the name of the Program's `let` (`[value.name]`).
    Name,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IndexKind {
    List,
    Bytes,
    Map,
    /// A read of a builder's map by a name it declares (`[name.read]`): the value, never `none`.
    MapKnown,
    Vec,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MakeKind {
    Record(DeclRef),
    Case(DeclRef, u32),
}

/// A record or union case made with labels. `fields` pairs a field's index with the expression
/// given, in the order written; the fields left out take their default (or `none`).
#[derive(Clone, Debug, PartialEq)]
pub struct Make {
    pub kind: MakeKind,
    pub fields: Vec<(u32, ExprId)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StringFrom {
    Chars,
    Utf8,
    Units,
    /// `String(<name>)`: a name is its identifier's text (`[name.text]`).
    Name,
}

#[derive(Clone, Debug, PartialEq)]
pub enum CallTarget {
    Fn(DeclRef),
    /// A function of the core file; overloads are separate declarations of one name.
    Core(DeclRef),
    /// The callee evaluates to a function value (a parameter, a local, a lambda).
    Value,
    /// `<r>.with(<field>: <v>, ...)` on a record or vector; `args[0]` is the receiver.
    With(Vec<(u32, ExprId)>),
    /// `int(x)`, `u8(x)`, `f64(x)`, `f32(x)`: the type converted to.
    Convert(TyId),
    /// `Char(<n>)`, giving `Char?`.
    CharOf,
    StringFrom(StringFrom),
    BytesOf,
    /// `Bytes(count: <n>)`: `n` zero bytes.
    BytesCount,
    SetOf,
    /// `List(<n>, <f>)`.
    ListOf,
    /// `vec2(...)`, `vec3(...)`, `vec4(...)`: the size.
    Vector(u8),
    /// `vec2f(...)`, `vec3f(...)`, `vec4f(...)` from `f32` components: the size.
    VectorF(u8),
    /// `vec2f(<v>)` ... of an `f64` vector: the size. Each component rounds once to `f32`.
    VecToF32(u8),
    /// `vec2(<v>)` ... of an `f32` vector: the size. Exact.
    VecToF64(u8),
    /// `unwrap(<a>, ..., <f>)` with an optional `else:`.
    Unwrap,
    /// `<x>.clamped()`: the value held to `lo ..= hi` (`int` for a whole-number range); `nan` is `lo`.
    Clamp {
        int: bool,
        lo: f64,
        hi: f64,
    },
    /// `site(<path>)` (`[check.site]`): `args[0]` is the path, a chain of fields and indexes down
    /// from a builder value.
    Site,
    /// `reads(<f>, <Name>)` (`[check.reads]`): `args[0]` is the function; the kind's declaration.
    Reads(DeclRef),
    /// `<Alias>(<x>)` of an alias of a ranged type: the value, or the trap `conversion` when it is
    /// outside `lo ..= hi` (`nan` included). `int` marks an integer range (the value must be whole);
    /// `f32` an `f32 in` range, whose result rounds to `f32` (`[range.type]`).
    RangeConvert {
        int: bool,
        f32: bool,
        lo: f64,
        hi: f64,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct CallArg {
    pub expr: ExprId,
    pub inout: bool,
}

/// A resolved call. `args` is positional, in the order of the parameters: for a call on a value
/// (`<a>.<f>(<b>)`) the receiver is `args[0]`. A parameter past the end takes its default.
#[derive(Clone, Debug, PartialEq)]
pub struct CallInfo {
    pub target: CallTarget,
    pub args: Vec<CallArg>,
    pub ufcs: bool,
    /// The types the callee's type parameters were inferred as, in the order written.
    pub type_args: Vec<TyId>,
    /// What a failure of this call carries; `Fails::No` when it cannot fail. The flow pass
    /// decides whether the call is marked.
    pub fails: Fails,
}

/// A function value that flows into a `gpu` place: the expression (a lambda literal, a function's
/// name, or another expression the check cannot follow) and the declaration it stands in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GpuSite {
    pub decl: DeclRef,
    pub expr: ExprId,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LambdaInfo {
    pub params: Vec<LocalId>,
    pub ret: TyId,
    pub fails: Fails,
    /// The locals of the enclosing bodies it reads, in order of first use (copied at creation).
    pub captures: Vec<LocalId>,
}

/// What kind of subject a `match` has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MatchKind {
    Union,
    Enum,
    Int,
    Char,
    String,
    /// A failing call: arms are `.ok` and `.failed`.
    Failing,
}

/// What a name or a member resolved to.
#[derive(Clone, Debug, PartialEq)]
pub enum Res {
    /// Nothing to resolve: a literal, an operator, a tuple, a list ...
    None,
    Local(LocalId),
    Const(DeclRef),
    /// A top-level function used by name as a value.
    Func(DeclRef),
    /// A core function used by name as a value; the overload is fixed by the place. The core
    /// is the last file (`Checked::core_file`); its constants (`pi`, `inf`, `nan`) are `Const`.
    CoreFn(DeclRef),
    /// A file or package qualifier (`<pkg>` in `<pkg>.<name>`): not a value, its `ty` is `Error`.
    Qualifier(FileId),
    /// A type name or constructor that is called; `ty` is the type it makes.
    Ctor,
    /// The callee of a call on a value or of a qualified call; `ty` is the function's type.
    Callee,
    /// A record's field, by its index.
    Field(u32),
    TupleItem(u32),
    Property(Prop),
    /// `.x .y .z .w` as 0 to 3.
    VecComponent(u8),
    EnumMember {
        decl: DeclRef,
        index: u32,
    },
    Make(Make),
    Call(Box<CallInfo>),
    Lambda(Box<LambdaInfo>),
    Index(IndexKind),
    Match(MatchKind),
    /// A bare name written for a union of names (`[arg.name-union]`): `ty` is the union, and the case
    /// is the one whose kind the name is.
    NameCase {
        case: u32,
    },
    /// A bare identifier in a place typed `<Name>`: a name of that kind (`[name.place]`); `ty` is
    /// the kind. At run time a name is its identifier's text. A data kind's name written in the
    /// module's own code (`<Name>.<id>`, `.<id>`) resolves to this too (`[dataname.in-module]`).
    Name,
    /// The start of a builder chain, `<B>()` (`[settle.builder-start]`): an empty builder value.
    Chain(DeclRef),
    /// One step of a chain that fills a builder field (`[builder.decl]`): the field's index in the
    /// builder, and the case's index when the field is a union list (`[builder.union-list]`).
    /// The call's arguments are the item, as `StepSig::form` says. A step function's call is a
    /// `Call` instead.
    Step(StepRes),
    /// `<n>.entry` of a data name: the record in the file the name came from (`[dataname.entry]`).
    NameEntry,
    /// `<Name>(<text>)` of a name kind: the name that text spells, or `none` (`[dataname.from-text]`);
    /// `ty` is `<Name>?`.
    NameFromText,
    /// A handle: a part (`path` empty), `<part>.in.<port>`, `.out.<port>`, `.frame.<frame>` or a
    /// port's field (`[wb.handles]`). `ty` is `Part`, `In`, `Out`, `Frame` or `Field<T>`.
    Handle(Box<HandleInfo>),
    /// The front of a handle path (`<part>.in`): no value of its own.
    HandlePrefix,
    /// An expression written in a `Path<T>` place: a key path from a builder value, not a read
    /// (`[path.target]`). `ty` is the `Path<T>`; the sub-expressions keep their own information.
    Path,
    /// A `ui` block's Control named as a value; at run time its name (`[ui.names]`).
    Control(DeclRef),
    /// A bare handle or slider written where a union takes it: the case that holds it
    /// (`[wb.bare-handles]`). `ty` is the union; `inner` is what the expression itself resolved to.
    HandleCase {
        case: u32,
        union: DeclRef,
        inner: Box<Res>,
    },
}

/// Whether `e` reads a Program name: a bare identifier that resolved to [`Res::Name`] (`[name.place]`).
/// Such a name is declared once in its Program and never assigned (`[name.once]`), so a map read it
/// keys is as unchanging as one a local or a constant keys, and a test opens it like those
/// (`[absent.narrowing-places]`). Both the type pass (`cx.rs` `narrow_key`) and the flow pass
/// (`flow/place.rs` `key_of`) gate on this, so it lives here. The syntax check matters: `Res::Name`
/// also stands on a data kind's `<Name>.<id>` and `.<id>` (`[dataname.in-module]`), which are no
/// Program's names and change no more than the constants they read.
pub(crate) fn is_program_name(res: Option<&Res>, kind: &ExprKind) -> bool {
    matches!(kind, ExprKind::Ident(_)) && matches!(res, Some(Res::Name))
}

/// What a handle is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandleKind {
    /// The part itself.
    Part,
    /// `<part>.in.<port>`, `.in.<case>` or `.in.<port>.<name>`.
    In,
    /// `<part>.out.<port>`.
    Out,
    /// `<part>.frame.<frame>`: `port` holds the frame's name.
    Frame,
    /// `<part>.view.<view>`: `port` holds the view's (or panel's) name.
    View,
    /// `page.out.<control>`: the page's Control, in `port`; `part` is not a part (it names the file's first declaration).
    PageOut,
    /// `<part>.in.<port>.<field>` (`input`) or `<part>.out.<port>.<field>`.
    Field { input: bool },
}

/// A handle, resolved: the part (a top-level `let`), what it names in the part's language and, for a
/// port per declared name, the declared name. `port` is the port's name, the union case's, or the
/// frame's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HandleInfo {
    pub part: DeclRef,
    pub kind: HandleKind,
    pub port: String,
    /// The declared name of a port per declared name (`<part>.in.<port>.<name>`).
    pub name: Option<String>,
    /// The record field of a field handle.
    pub field: Option<String>,
}

/// Where a builder step puts its item: see `Res::Step`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StepRes {
    pub field: u32,
    pub case: Option<u32>,
}

/// The type of one expression and what it resolved to. `ty` is the type the expression has
/// where it stands: after a literal took its place's type, and `T?` for a local declared `T?`
/// even where it is used as a `T` (those uses are in [`CheckedFile::narrow_uses`]).
#[derive(Clone, Debug, PartialEq)]
pub struct ExprInfo {
    pub ty: TyId,
    pub res: Res,
    /// This link of a `?.` chain gives `none` when the part before it did; `ty` is optional.
    pub short: bool,
}

// ---- patterns and statements ----

#[derive(Clone, Debug, PartialEq)]
pub enum PatInfo {
    Wildcard,
    Case {
        decl: DeclRef,
        index: u32,
        /// Each field bound: the field's index and the local it binds.
        binders: Vec<(u32, LocalId)>,
    },
    EnumMember {
        decl: DeclRef,
        index: u32,
    },
    /// An `Int`, `Char` or `String` literal.
    Literal,
    /// `.ok` or `.failed` on a failing call, with its binder if there is one.
    Ok(Option<LocalId>),
    Failed(Option<LocalId>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ForSource {
    Range,
    List,
    Bytes,
    Map,
}

#[derive(Clone, Debug, PartialEq)]
pub enum StmtInfo {
    /// A `let` or `var`: the locals its pattern declares, in order.
    Let(Vec<LocalId>),
    For {
        locals: Vec<LocalId>,
        source: ForSource,
    },
    Match(MatchKind),
}

// ---- the whole result ----

/// One checked file.
pub struct CheckedFile {
    /// The path the caller named it by (a package: its name).
    pub path: String,
    /// Loaded as a package: the user cannot edit it, so no warning is reported for it.
    pub package: bool,
    /// The package the file belongs to (its own name for a package's first file, the package of the
    /// importer for its other files); `None` for the entry program's files.
    pub pkg: Option<String>,
    /// The text that was checked: what a write-back compares the file's current text with, and
    /// what the spans of `parsed` and of a built Program's sites index.
    pub text: String,
    pub parsed: Parsed,
    /// Parallel to `parsed.file.decls`.
    pub decls: Vec<DeclInfo>,
    /// Parallel to `decls`: the locals of each function, constant and default.
    pub bodies: Vec<BodyInfo>,
    /// Indexed by `ExprId::index()`; `None` for a node the checker never reached (a node a
    /// failed parse abandoned, or code inside a refused declaration).
    pub exprs: Vec<Option<ExprInfo>>,
    pub patterns: Vec<Option<PatInfo>>,
    pub stmts: Vec<Option<StmtInfo>>,
    /// Expressions typed `T?` that are used as a `T`: a name, a field path or a map read the
    /// flow pass must prove narrowed at that point (`[absent.narrowing]`).
    pub narrow_uses: Vec<ExprId>,
    /// Each function value that flows into a `gpu (<P>) -> <R>` place from a plain function type
    /// (`[decide.gpu]`), in the order the checker met them: the value is checked from the IR's
    /// needs after lowering (`bench_ir::gpu_slots`), which the checker cannot call.
    pub gpu_sites: Vec<GpuSite>,
    /// Each tagged type written in the file (`<T> @ <F>`), by the type's syntax node: the tag its
    /// erased type lost (`[frame.erased]`, `[frame.ports]`).
    pub tags: Vec<(bench_syntax::ast::TypeId, FrameTag)>,
    /// Each type name written in the file that stands for an alias, by the type's syntax node: the alias the name
    /// means where it is written (its own file's, or the one the file imports), which two packages may each declare
    /// under one name.
    pub aliases: Vec<(bench_syntax::ast::TypeId, DeclRef)>,
}

impl CheckedFile {
    /// The alias a type name's node stands for, when the node is one.
    pub fn alias(&self, t: bench_syntax::ast::TypeId) -> Option<DeclRef> {
        self.aliases.iter().find(|(n, _)| *n == t).map(|(_, d)| *d)
    }

    /// The tag of a tagged type's node, when the node is one.
    pub fn tag(&self, t: bench_syntax::ast::TypeId) -> Option<FrameTag> {
        self.tags.iter().find(|(n, _)| *n == t).map(|(_, g)| *g)
    }
    #[inline]
    pub fn expr(&self, id: ExprId) -> Option<&ExprInfo> {
        self.exprs.get(id.index()).and_then(|e| e.as_ref())
    }
    pub fn ty(&self, id: ExprId) -> Option<TyId> {
        self.expr(id).map(|e| e.ty)
    }
    #[inline]
    pub fn pattern(&self, id: PatternId) -> Option<&PatInfo> {
        self.patterns.get(id.index()).and_then(|p| p.as_ref())
    }
    #[inline]
    pub fn stmt(&self, id: StmtId) -> Option<&StmtInfo> {
        self.stmts.get(id.index()).and_then(|s| s.as_ref())
    }
}

/// A finding and the file it is in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileDiagnostic {
    pub file: FileId,
    pub diagnostic: Diagnostic,
}

/// The result of checking a program.
pub struct Checked {
    /// Index is the `FileId`; file 0 is the entry file.
    pub files: Vec<CheckedFile>,
    pub types: Types,
    /// The file of the core library: the last one, holding the built-in signatures.
    pub core_file: FileId,
    /// Constants of every file in an order that computes each after the constants it needs
    /// (through the functions it calls); empty when there is a cycle.
    pub const_order: Vec<DeclRef>,
    /// Each constant's and `file` declaration's own needs, through the functions it calls: the edges
    /// `const_order` is sorted by.
    pub const_needs: wb_base::OrderedMap<DeclRef, Vec<DeclRef>>,
    /// Sorted by file, then start offset. Includes the parser's findings for each file.
    pub diagnostics: Vec<FileDiagnostic>,
    /// Each builder's steps, one per field in field order (`[builder.decl]`).
    pub builders: wb_base::OrderedMap<DeclRef, Vec<StepSig>>,
    /// Each `language` block: its root builder and its hooks (`[lang.hooks]`).
    pub languages: Vec<LanguageInfo>,
    /// Each `ui` block: its views, panels, frame extents, Controls and previews (`[ui.block]`).
    pub uis: Vec<UiInfo>,
    /// The decoded JSON of each `file` declaration whose data file the host held and that decoded into
    /// its type (`[settle.data-checked]`): the build turns it into the constant's value. A file the host
    /// did not hold has no entry.
    pub data_files: wb_base::OrderedMap<DeclRef, wb_base::Value>,
    /// The raw bytes of each `file <c>: Bytes = "<path>"` declaration whose data file the host held
    /// (`[file.bytes]`).
    pub data_bytes: wb_base::OrderedMap<DeclRef, Vec<u8>>,
    /// The names each `name ... from` kind lists, when its file was read, in file order.
    pub data_names: wb_base::OrderedMap<DeclRef, Vec<String>>,
    /// The files each glob `file` declaration matched, by path, when the host could list them.
    pub data_globs: wb_base::OrderedMap<DeclRef, Vec<String>>,
    /// What each glob `file` declaration's matches hold, keyed by file name without the extension, in
    /// path order: the decoded JSON of a `.json` glob, `Value::String` text otherwise. A glob has an
    /// entry only when the host listed it and served every match (an empty list is an empty map).
    pub data_glob_files: wb_base::OrderedMap<DeclRef, wb_base::OrderedMap<String, wb_base::Value>>,
    /// The `file` constant each `name <Name> from <file>...` kind reads (its path is in the kind's
    /// declaration): what `<n>.entry` looks the name up in (`[dataname.entry]`).
    pub data_sources: wb_base::OrderedMap<DeclRef, DeclRef>,
    /// The frames and units each `language` block's part can name, by the block's declaration
    /// (`Checked::part_frames`).
    pub(crate) language_frames: wb_base::OrderedMap<DeclRef, Vec<String>>,
}

/// A `ui` block, for the build and the run: its entries live in the block's declaration and share
/// its local numbering (`bodies[decl.index]`), as a `language`'s hooks do.
#[derive(Clone, Debug, PartialEq)]
pub struct UiInfo {
    pub decl: DeclRef,
    pub root: DeclRef,
    /// The `language` block of the same root builder.
    pub language: DeclRef,
    pub entries: Vec<UiEntryInfo>,
}

/// What an entry of a `ui` block is (`[ui.view]`, `[ui.panel]`, `[ui.frame]`, `[control.decl]`,
/// `[ui.preview]`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiEntryKind {
    View,
    Panel,
    Frame,
    Control,
    /// `page = <cell>` (`[ui.page]`): no function; its cell is the entry's expression.
    Page,
    Preview,
    /// `action <name>(st, p) -> Gives` or `(st, p, w: inout <Work>) -> Step` (`[action.decl]`).
    Action,
}

/// One entry of a `ui` block: its name, its place in the block's `entries`, and for a function its
/// signature and the local slot of its first parameter.
#[derive(Clone, Debug, PartialEq)]
pub struct UiEntryInfo {
    pub name: String,
    pub kind: UiEntryKind,
    pub index: u32,
    pub sig: Option<FnSig>,
    pub first_local: u32,
    /// The frame a view draws in (`-> Node @ <F>`).
    pub frame: Option<String>,
    /// For a `frame <F>(st, p) -> Extent` entry: the unit its declaration `frame <F>: <dims> in <unit>`
    /// names; the view fits uniformly in its box when there is one (VIEWS.md `[land.units]`).
    pub unit: Option<DeclRef>,
    /// A Control's type, `Control<R>`: `R` its Event input's record, or `Value<T>` for a `to:`.
    pub control: Option<TyId>,
    /// The type of a Control's `to:` target, as the path reads (`[control.to]`): the `T` of its
    /// `Value<T>`; such a Control plays no Event input.
    pub target: Option<TyId>,
}

/// A `language` block, for the build and the run: the hooks live in the block's declaration, and
/// share its local numbering (`bodies[decl.index]`).
#[derive(Clone, Debug, PartialEq)]
pub struct LanguageInfo {
    pub decl: DeclRef,
    pub root: DeclRef,
    pub hooks: Vec<HookInfo>,
}

/// One hook of a `language` block: its name, its place in the block's `hooks`, its signature and
/// the local slot of its first parameter (the rest follow it).
#[derive(Clone, Debug, PartialEq)]
pub struct HookInfo {
    pub name: String,
    /// The hook's declaration, in its `language` block's file.
    pub span: Span,
    pub index: u32,
    pub sig: FnSig,
    pub first_local: u32,
}

impl Checked {
    /// The frames and units a part of the `language` block `language` can name, by the spelling
    /// `<part>.frame.<frame>` takes: the frames its package declares and those its files import,
    /// by name or (a qualified `use`) every exported frame of the used file (`[frame.decl]`,
    /// `[frame.unit]`). The checker's one list: a handle path is checked against it, and a host
    /// that prints a part's frames reads it here rather than re-deriving it. Empty for a
    /// declaration that is no `language` block.
    pub fn part_frames(&self, language: DeclRef) -> &[String] {
        self.language_frames.get(&language).map_or(&[], Vec::as_slice)
    }
    /// No errors: the program may be run. Warnings (advice) do not count.
    pub fn ok(&self) -> bool {
        self.diagnostics
            .iter()
            .all(|d| d.diagnostic.severity != Severity::Error)
    }
    /// The findings that are warnings, in order.
    pub fn warnings(&self) -> impl Iterator<Item = &FileDiagnostic> {
        self.diagnostics
            .iter()
            .filter(|d| d.diagnostic.severity == Severity::Warning)
    }
    #[inline]
    pub fn file(&self, id: FileId) -> &CheckedFile {
        &self.files[id.0 as usize]
    }
    #[inline]
    pub fn decl(&self, d: DeclRef) -> Option<&DeclInfo> {
        self.files.get(d.file.0 as usize)?.decls.get(d.index as usize)
    }
    /// A declaration's name as written, for a message (a `DeclInfo` carries no name).
    pub fn decl_name(&self, d: DeclRef) -> Option<&str> {
        Some(
            self.files
                .get(d.file.0 as usize)?
                .parsed
                .file
                .decls
                .get(d.index as usize)?
                .head()
                .name
                .as_str(),
        )
    }
    /// The codes of every diagnostic, in order.
    pub fn codes(&self) -> Vec<&str> {
        self.diagnostics.iter().map(|d| d.diagnostic.code.as_str()).collect()
    }
}
