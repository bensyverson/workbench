//! The syntax tree: typed nodes in an arena. The retired JS parser module's tree shape (`tree.d.ts`) was its model.
//!
//! A node refers to its children by id (`ExprId`, `TypeId`, ...); the [`Ast`] owns every node
//! in a `Vec` per kind, and `ast[id]` reads one. Every node carries a [`Span`] of UTF-8 byte
//! offsets. Small leaf records that no one points at (arguments, parameters, fields) live
//! inline in their parent. A parenthesized expression is a `Paren` node, so a later pass can
//! see the parentheses.

use std::ops::Index;
use wb_base::Span;

macro_rules! ids {
    ($($(#[$m:meta])* $name:ident),* $(,)?) => {$(
        $(#[$m])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $name(u32);
        impl $name {
            /// The position in the arena's vector.
            #[inline]
            pub fn index(self) -> usize {
                self.0 as usize
            }
            /// The id at a position of the arena's vector, for a reader that walks every node.
            pub fn from_index(i: usize) -> Self {
                Self(i as u32)
            }
        }
    )*};
}

ids! {
    /// A node in [`Ast::types`].
    TypeId,
    /// A node in [`Ast::exprs`].
    ExprId,
    /// A node in [`Ast::patterns`].
    PatternId,
    /// A node in [`Ast::stmts`].
    StmtId,
    /// A node in [`Ast::blocks`].
    BlockId,
}

// ---- types ----

#[derive(Clone, Debug, PartialEq)]
pub struct Type {
    pub span: Span,
    pub kind: TypeKind,
}

/// One `<case> max <m>` of a union event input's type.
#[derive(Clone, Debug, PartialEq)]
pub struct CaseLimit {
    pub name: String,
    pub span: Span,
    /// An `Int` or an `Ident`, as every limit.
    pub max: ExprId,
}

#[derive(Clone, Debug, PartialEq)]
pub enum TypeKind {
    /// `name` or `qualifier.name`; a qualifier of several parts is dotted (`a.b`).
    Named {
        name: String,
        qualifier: Option<String>,
    },
    Optional(TypeId),
    /// `[T]`, `[T max N]`, and in a builder field `[T min N]` or `[T last N]`; each limit is an
    /// `Int` or an `Ident`.
    List {
        elem: TypeId,
        max: Option<ExprId>,
        min: Option<ExprId>,
        last: Option<ExprId>,
        /// `[<Union> max <n>, <case> max <m>, ...]`: a case's own limit, in the order written
        /// (`[port.case-max]`). The parser takes any list; where one may stand is the checker's.
        cases: Vec<CaseLimit>,
    },
    /// `f64 in lo...hi` or `int in lo...hi` (`[range.type]`); the bounds are expressions the
    /// checker holds to `[settle.range-bounds]`.
    Ranged {
        base: TypeId,
        lo: ExprId,
        hi: ExprId,
    },
    /// `new Name`: a field or parameter that declares a name (`[case.new-name]`).
    New(TypeId),
    /// `Name<T, U>`: a kind of name carrying a type, or `Param<f64>`.
    Generic {
        name: String,
        qualifier: Option<String>,
        args: Vec<TypeId>,
    },
    /// `[K: V]`, with the limits of a builder field's map (`[K: V max N]`).
    Map {
        key: TypeId,
        value: TypeId,
        max: Option<ExprId>,
        min: Option<ExprId>,
        last: Option<ExprId>,
    },
    Set(TypeId),
    /// `<T> @ <F>` or `<T> @ <F>/s`: a number type tagged with a frame (`[frame.tag]`); the checker
    /// erases the tag inside module code (`[frame.erased]`) and keeps it for ports.
    Tagged {
        base: TypeId,
        frame: String,
        qualifier: Option<String>,
        /// The span of the frame's name.
        frame_span: Span,
        /// `/s` after the frame: a rate per second.
        per_second: bool,
    },
    /// `a.b.c`, written after `out <port> =` in the state: a path through its record fields, whose type is
    /// the type it ends at (`[port.out-path]`).
    Path(Vec<String>),
    Tuple(Vec<TypeId>),
    Func {
        params: Vec<TypeId>,
        ret: Option<TypeId>,
        fails: bool,
        fail_type: Option<TypeId>,
        /// `gpu (<P>) -> <R>`: the slot must lower to the GPU (`[decide.gpu]`).
        gpu: bool,
    },
}

// ---- expressions ----

#[derive(Clone, Debug, PartialEq)]
pub struct Expr {
    pub span: Span,
    pub kind: ExprKind,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ExprKind {
    /// `raw` is the source text, with a folded leading `-`.
    Int {
        value: f64,
        raw: String,
    },
    Float {
        value: f64,
        raw: String,
    },
    String(Vec<StringPart>),
    /// `None` when the literal was malformed (a diagnostic says why).
    Char(Option<char>),
    Bool(bool),
    None,
    Ident(String),
    /// `.case` (`args` is `None`) or `.case(label: v, ...)`.
    Dot {
        name: String,
        args: Option<Vec<Arg>>,
    },
    /// `.(field: v, ...)`.
    AnonRecord(Vec<Arg>),
    List(Vec<ExprId>),
    Map(Vec<(ExprId, ExprId)>),
    /// `[T]()`, `[K: V]()`, `Set<T>()`; the type is a list, map or set type.
    Collection(TypeId),
    Tuple(Vec<ExprId>),
    Paren(ExprId),
    Lambda {
        params: Vec<LambdaParam>,
        ret: Option<TypeId>,
        body: Body,
    },
    Unary {
        op: UnaryOp,
        operand: ExprId,
    },
    Try(ExprId),
    Binary {
        op: BinaryOp,
        left: ExprId,
        right: ExprId,
    },
    Is {
        operand: ExprId,
        pattern: PatternId,
    },
    Member {
        object: ExprId,
        name: String,
        optional: bool,
    },
    Call {
        callee: ExprId,
        args: Vec<Arg>,
    },
    /// `m[k]` or `m[k, default: v]`.
    Index {
        object: ExprId,
        index: ExprId,
        default: Option<ExprId>,
    },
    Fail(ExprId),
    IfExpr {
        cond: ExprId,
        then: ExprId,
        otherwise: ExprId,
    },
    MatchExpr {
        subject: ExprId,
        arms: Vec<MatchArm>,
    },
    /// `a ..< b`, only as a `for`'s source.
    Range {
        start: ExprId,
        end: ExprId,
    },
    /// `lo...hi`, only as the value of `param`'s `in:` label (`[param.make]`).
    Bounds {
        lo: ExprId,
        hi: ExprId,
    },
}

/// One piece of a string literal.
#[derive(Clone, Debug, PartialEq)]
pub enum StringPart {
    Text {
        span: Span,
        value: String,
    },
    /// `{expr}` or `{expr:format}`; the span includes both braces.
    Interp {
        span: Span,
        expr: ExprId,
        format: Option<String>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Arg {
    pub span: Span,
    pub label: Option<String>,
    pub inout: bool,
    pub value: ExprId,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LambdaParam {
    pub span: Span,
    pub name: String,
    pub param_type: Option<TypeId>,
}

/// A lambda's or a match arm's body: one expression or a block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Body {
    Expr(ExprId),
    Block(BlockId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnaryOp {
    Neg,
    Not,
    BitNot,
}

impl UnaryOp {
    pub fn as_str(self) -> &'static str {
        match self {
            UnaryOp::Neg => "-",
            UnaryOp::Not => "!",
            UnaryOp::BitNot => "~",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinaryOp {
    Or,
    And,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    Coalesce,
    Add,
    Sub,
    AddWrap,
    SubWrap,
    AddSat,
    SubSat,
    BitOr,
    BitXor,
    Mul,
    Div,
    Rem,
    MulWrap,
    BitAnd,
    Shl,
    Shr,
    Pow,
}

const BINARY_OPS: [(BinaryOp, &str); 25] = [
    (BinaryOp::Or, "||"),
    (BinaryOp::And, "&&"),
    (BinaryOp::Eq, "=="),
    (BinaryOp::Ne, "!="),
    (BinaryOp::Lt, "<"),
    (BinaryOp::Le, "<="),
    (BinaryOp::Gt, ">"),
    (BinaryOp::Ge, ">="),
    (BinaryOp::Coalesce, "??"),
    (BinaryOp::Add, "+"),
    (BinaryOp::Sub, "-"),
    (BinaryOp::AddWrap, "+%"),
    (BinaryOp::SubWrap, "-%"),
    (BinaryOp::AddSat, "+|"),
    (BinaryOp::SubSat, "-|"),
    (BinaryOp::BitOr, "|"),
    (BinaryOp::BitXor, "^"),
    (BinaryOp::Mul, "*"),
    (BinaryOp::Div, "/"),
    (BinaryOp::Rem, "%"),
    (BinaryOp::MulWrap, "*%"),
    (BinaryOp::BitAnd, "&"),
    (BinaryOp::Shl, "<<"),
    (BinaryOp::Shr, ">>"),
    (BinaryOp::Pow, "**"),
];

impl BinaryOp {
    pub fn as_str(self) -> &'static str {
        BINARY_OPS.iter().find(|(o, _)| *o == self).map_or("", |(_, s)| s)
    }

    pub fn from_text(text: &str) -> Option<BinaryOp> {
        BINARY_OPS.iter().find(|(_, s)| *s == text).map(|(o, _)| *o)
    }

    /// `+ - * / % & | ^ << >>` and the wrapping and saturating forms; not `**`.
    pub fn is_arithmetic(self) -> bool {
        !matches!(
            self,
            BinaryOp::Or
                | BinaryOp::And
                | BinaryOp::Eq
                | BinaryOp::Ne
                | BinaryOp::Lt
                | BinaryOp::Le
                | BinaryOp::Gt
                | BinaryOp::Ge
                | BinaryOp::Coalesce
                | BinaryOp::Pow
        )
    }

    pub fn is_comparison(self) -> bool {
        matches!(
            self,
            BinaryOp::Eq | BinaryOp::Ne | BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge
        )
    }
}

// ---- patterns ----

#[derive(Clone, Debug, PartialEq)]
pub struct Pattern {
    pub span: Span,
    pub kind: PatternKind,
}

#[derive(Clone, Debug, PartialEq)]
pub enum PatternKind {
    /// `.case`, `.case(a, b: c)`, `Enum.member`; `binders` is `None` without parentheses.
    Case {
        qualifier: Option<String>,
        name: String,
        binders: Option<Vec<Binder>>,
    },
    /// An `Int`, `Char` or `String` expression node.
    Literal(ExprId),
    Wildcard,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Binder {
    pub span: Span,
    pub field: String,
    pub local: String,
}

// ---- statements ----

#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub span: Span,
    pub stmts: Vec<StmtId>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stmt {
    pub span: Span,
    pub kind: StmtKind,
}

#[derive(Clone, Debug, PartialEq)]
pub enum StmtKind {
    Let {
        mutable: bool,
        pattern: BindingPattern,
        decl_type: Option<TypeId>,
        value: Option<ExprId>,
    },
    Assign {
        op: AssignOp,
        target: ExprId,
        value: ExprId,
    },
    If {
        cond: ExprId,
        then: BlockId,
        otherwise: Option<Else>,
    },
    Match {
        subject: ExprId,
        arms: Vec<MatchArm>,
    },
    For {
        binding: BindingPattern,
        iter: ExprId,
        body: BlockId,
    },
    While {
        cond: ExprId,
        body: BlockId,
    },
    Break,
    Continue,
    Return(Option<ExprId>),
    Expr(ExprId),
}

/// What follows an `else`: a block, or a chained `if` statement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Else {
    Block(BlockId),
    If(StmtId),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Binding {
    pub span: Span,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum BindingPattern {
    Name(Binding),
    Tuple { span: Span, items: Vec<Binding> },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AssignOp {
    Set,
    Add,
    Sub,
    Mul,
    Div,
    Rem,
}

impl AssignOp {
    pub fn as_str(self) -> &'static str {
        match self {
            AssignOp::Set => "=",
            AssignOp::Add => "+=",
            AssignOp::Sub => "-=",
            AssignOp::Mul => "*=",
            AssignOp::Div => "/=",
            AssignOp::Rem => "%=",
        }
    }

    pub fn from_text(text: &str) -> Option<AssignOp> {
        [
            AssignOp::Set,
            AssignOp::Add,
            AssignOp::Sub,
            AssignOp::Mul,
            AssignOp::Div,
            AssignOp::Rem,
        ]
        .into_iter()
        .find(|o| o.as_str() == text)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct MatchArm {
    pub span: Span,
    pub patterns: Vec<PatternId>,
    pub body: Body,
}

// ---- declarations ----

#[derive(Clone, Debug, PartialEq)]
pub struct UseName {
    pub span: Span,
    pub name: String,
    pub alias: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Use {
    pub span: Span,
    pub path: String,
    /// The path ends in `.bench`: a file is quoted, a package is named bare (`[lines.imports]`).
    pub is_file: bool,
    /// The package was written bare, `use view`; false for a file and for the quoted package the
    /// checker refuses with a fix.
    pub bare: bool,
    /// The package name or quoted path, quotes included: what the quoted-package fix replaces.
    pub path_span: Span,
    pub names: Option<Vec<UseName>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Param {
    pub span: Span,
    pub name: String,
    pub param_type: TypeId,
    pub inout: bool,
    pub default: Option<ExprId>,
    /// The `///` lines above the parameter: a port's description (`[port.doc]`).
    pub doc: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    pub span: Span,
    /// Empty for the unnamed field of a one-field union case (`keep((Bag) -> bool)`).
    pub name: String,
    pub field_type: TypeId,
    pub default: Option<ExprId>,
    /// `out <port>: <T>`: a state field that is a value output (`[port.out]`).
    pub out: bool,
    /// `persist <field>: <T>`: a state field kept between visits (HOST.md `[host.persist]`).
    pub persist: bool,
    /// `keep <field>: <T>`: a state field that survives an edit that runs `init` again (HOST.md `[host.keep]`).
    pub keep: bool,
    /// The `///` lines above the field: a port's description (`[port.doc]`).
    pub doc: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EnumMember {
    pub span: Span,
    pub name: String,
    /// The `///` lines above the member: a port's description (`[port.doc]`).
    pub doc: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct UnionCase {
    pub span: Span,
    pub name: String,
    pub fields: Vec<Field>,
    /// The `///` lines above the case: a port's description (`[port.doc]`).
    pub doc: Option<String>,
}

/// What every declaration has in front of its keyword.
#[derive(Clone, Debug, PartialEq)]
pub struct Head {
    pub span: Span,
    pub name: String,
    /// `pub` or `export`: visible to the other files of the package.
    pub public: bool,
    /// `export`: also visible to whoever `use`s the package (`[pkg.export]`); implies `public`.
    pub export: bool,
    /// The `///` lines directly before the declaration, joined with newlines.
    pub doc: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Decl {
    Fn(FnDecl),
    Record {
        head: Head,
        /// `record <Name><T>`: only the kit's `view` package may declare one (`[gen.functions-only]`).
        type_params: Vec<String>,
        fields: Vec<Field>,
    },
    Enum {
        head: Head,
        members: Vec<EnumMember>,
    },
    Union {
        head: Head,
        cases: Vec<UnionCase>,
    },
    Alias {
        head: Head,
        alias_of: TypeId,
    },
    Const {
        head: Head,
        decl_type: Option<TypeId>,
        value: ExprId,
    },
    /// `name <Name>`, `name <Name><T in ...>`, `name <Name> from <file>.<path>` (`[name.kind]`).
    Name {
        head: Head,
        kind: NameDecl,
    },
    /// `builder <B> { fields }` (`[builder.decl]`).
    Builder {
        head: Head,
        fields: Vec<Field>,
    },
    /// `file <C>: <T> = "<path>"` (`[file.text]`).
    File {
        head: Head,
        decl_type: TypeId,
        path: String,
    },
    /// `language <B> { fn ... }`; the head's name is the root builder (`[lang.root]`).
    Language {
        head: Head,
        hooks: Vec<FnDecl>,
    },
    /// `ui <B> { <entries> }`; the head's name is the root builder (`[ui.block]`).
    Ui {
        head: Head,
        entries: Vec<UiEntry>,
    },
    /// `frame <F>: <dims> [in <unit>]` or `frame <F>: unit [in <G>(scale: <n>)]` (`[frame.decl]`, `[frame.unit]`).
    Frame {
        head: Head,
        kind: FrameDecl,
    },
}

/// The words a `ui` block's entries start with (`fn` is a keyword).
pub const UI_ENTRY_WORDS: [&str; 6] = ["fn", "frame", "control", "preview", "action", "page"];

/// One entry of a `ui` block (`[ui.block]`). Its functions are checked as the `language` block's
/// hooks are: they share the block's locals.
#[derive(Clone, Debug, PartialEq)]
pub enum UiEntry {
    /// `fn <view>(st, p, v) -> Node [@ <F>] { … }`, or a panel returning `Box` (`[ui.view]`, `[ui.panel]`).
    Fn(FnDecl),
    /// `frame <F>(st, p) -> Extent { … }`: the head's name is the frame's (`[ui.frame]`).
    Frame(FnDecl),
    /// `action <name>(st, p) -> Gives { … }` or `action <name>(st, p, w: inout <Work>) -> Step { … }`: a button that makes a file or edits (`[action.decl]`).
    Action(FnDecl),
    /// `preview <sample>() -> (<State>, <B>) { … }`: `f` has no parameters (`[ui.preview]`). `old_args` is
    /// what the parentheses held: empty in the form that is allowed; the checker refuses the retired
    /// `(<width>, <height>)` form with a tip, so the parser keeps the arguments to point at.
    Preview { f: FnDecl, old_args: Vec<ExprId> },
    /// `control <input> = <expression>`: a kind written `.<kind>(<key>: <value>, …)` (`[control.decl]`).
    Control { head: Head, value: ExprId },
    /// `page = <expression>`: the cell a Program run alone lays its views out in (`[ui.page]`); the head's name is `page`.
    Page { head: Head, value: ExprId },
    /// A word the block has no entry for: the checker refuses it with the nearest entry word.
    Unknown { word: String, span: Span },
}

/// What follows `frame <F>:`.
#[derive(Clone, Debug, PartialEq)]
pub enum FrameDecl {
    /// `<dims>`: a space of that many axes (the checker holds it to 1, 2 or 3), with `in <unit>` when
    /// all its axes share one unit (`[frame.decl]`).
    Space {
        dims: f64,
        dims_span: Span,
        unit: Option<FrameUnit>,
    },
    /// `unit`, with `in <G>(scale: <n>)` for a unit measured against another of its module.
    Unit { of: Option<UnitOf> },
}

/// `in <unit>` after a space's axes: the unit all of them are measured in.
#[derive(Clone, Debug, PartialEq)]
pub struct FrameUnit {
    pub name: String,
    pub qualifier: Option<String>,
    pub span: Span,
}

/// `in <G>(scale: <n>)`: one of this unit is `scale` of `<base>`.
#[derive(Clone, Debug, PartialEq)]
pub struct UnitOf {
    pub base: String,
    pub base_span: Span,
    pub scale: ExprId,
}

/// What follows `name <Name>`.
#[derive(Clone, Debug, PartialEq)]
pub struct NameDecl {
    /// The `T` of `<Name><T in ...>`.
    pub binder: Option<String>,
    /// The listed types of `<T in ...>`.
    pub listed: Vec<TypeId>,
    pub shared: bool,
    pub from: Option<DataSource>,
}

/// `from <constant>.<path>`: where a data name kind reads its names (`[dataname.kind]`).
#[derive(Clone, Debug, PartialEq)]
pub struct DataSource {
    pub span: Span,
    pub constant: String,
    pub path: Vec<PathStep>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PathStep {
    Field(String),
    /// `[]`: into every item of a list.
    Each,
}

impl Decl {
    #[inline]
    pub fn head(&self) -> &Head {
        match self {
            Decl::Fn(f) => &f.head,
            Decl::Record { head, .. }
            | Decl::Enum { head, .. }
            | Decl::Union { head, .. }
            | Decl::Alias { head, .. }
            | Decl::Const { head, .. }
            | Decl::Name { head, .. }
            | Decl::Builder { head, .. }
            | Decl::File { head, .. }
            | Decl::Language { head, .. }
            | Decl::Ui { head, .. }
            | Decl::Frame { head, .. } => head,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct FnDecl {
    pub head: Head,
    pub type_params: Vec<String>,
    pub params: Vec<Param>,
    pub ret: Option<TypeId>,
    /// `Some(None)` is a bare `fails`; `Some(Some(t))` is `fails t`.
    pub fails: Option<Option<TypeId>>,
    pub body: BlockId,
}

#[derive(Clone, Debug, PartialEq)]
pub struct File {
    pub span: Span,
    pub edition: Option<f64>,
    pub uses: Vec<Use>,
    pub decls: Vec<Decl>,
}

// ---- the arena ----

/// Every node of one parse. Nodes a failed parse abandoned stay in the vectors, unreachable
/// from the root.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ast {
    pub types: Vec<Type>,
    pub exprs: Vec<Expr>,
    pub patterns: Vec<Pattern>,
    pub stmts: Vec<Stmt>,
    pub blocks: Vec<Block>,
}

macro_rules! arena {
    ($($add:ident, $id:ident, $node:ident, $field:ident);* $(;)?) => {
        impl Ast {$(
            pub(crate) fn $add(&mut self, node: $node) -> $id {
                self.$field.push(node);
                $id((self.$field.len() - 1) as u32)
            }
        )*}
        $(impl Index<$id> for Ast {
            type Output = $node;
            #[inline]
            fn index(&self, id: $id) -> &$node {
                &self.$field[id.index()]
            }
        })*
    };
}

arena! {
    add_type, TypeId, Type, types;
    add_expr, ExprId, Expr, exprs;
    add_pattern, PatternId, Pattern, patterns;
    add_stmt, StmtId, Stmt, stmts;
    add_block, BlockId, Block, blocks;
}
