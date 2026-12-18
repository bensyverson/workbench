//! The nodes. A function owns three arenas (expressions, statements, blocks) and every node names
//! its children by index, so a tree is walked with an explicit stack and never by host recursion,
//! and dropping a deeply nested one cannot overflow the stack. A node has one parent; the verifier
//! refuses a shared or cyclic one.

use crate::span::SrcSpan;
use crate::types::{FloatTy, IntTy, TypeId, TypeTable, VecTy};

macro_rules! id {
    ($(#[$m:meta])* $name:ident) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $name(pub u32);
        impl $name {
            pub fn index(self) -> usize {
                self.0 as usize
            }
        }
    };
}

id!(
    /// A function in [`Program::funcs`].
    FuncId
);
id!(
    /// A constant in [`Program::consts`].
    ConstId
);
id!(
    /// A local of one function: its index in [`Function::locals`].
    LocalId
);
id!(
    /// An expression of one function: its index in [`Function::exprs`].
    ExprId
);
id!(
    /// A statement of one function: its index in [`Function::stmts`].
    StmtId
);
id!(
    /// A block of one function: its index in [`Function::blocks`].
    BlockId
);
id!(
    /// A loop's label, unique within a function; `Break` and `Continue` name one.
    Label
);

/// A literal or constant value of any type, as lowering or build time made it.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Bool(bool),
    /// Any integer width; the type says which.
    Int(i64),
    F64(f64),
    /// Already rounded to `f32`.
    F32(f32),
    Char(char),
    Str(String),
    Bytes(Vec<u8>),
    /// The components of a vector of either width, as `f64` (an `f32` one holds rounded values).
    Vec(Vec<f64>),
    List(Vec<Value>),
    Tuple(Vec<Value>),
    /// Entries in insertion order.
    Map(Vec<(Value, Value)>),
    Set(Vec<Value>),
    None,
    Some(Box<Value>),
    /// Fields in declaration order.
    Record(Vec<Value>),
    /// A member's index.
    Enum(u32),
    /// A case's index and its fields.
    Case(u32, Vec<Value>),
    /// A reference to the top-level param `id` (bench-rt's `Val::Param`), of a `Param` record type
    /// ([`crate::RecordKind::Param`]), and the record (a `Value::Record`) it copied when it was
    /// made: an engine reads `value` from the live param, never from the copy.
    Param(bench_rt::ParamId, Box<Value>),
}

/// Unnests with an explicit stack, so a value nested 100,000 deep drops without host recursion.
impl Drop for Value {
    fn drop(&mut self) {
        fn take(v: &mut Value, stack: &mut Vec<Value>) {
            match v {
                Value::List(xs) | Value::Tuple(xs) | Value::Set(xs) | Value::Record(xs) | Value::Case(_, xs) => {
                    stack.append(xs)
                }
                Value::Map(es) => {
                    for (k, x) in es.drain(..) {
                        stack.push(k);
                        stack.push(x);
                    }
                }
                Value::Some(x) | Value::Param(_, x) => stack.push(std::mem::replace(&mut **x, Value::None)),
                _ => {}
            }
        }
        let mut stack = Vec::new();
        take(self, &mut stack);
        while let Some(mut v) = stack.pop() {
            take(&mut v, &mut stack);
        }
    }
}

#[derive(Clone, Debug)]
pub struct Constant {
    pub name: String,
    pub ty: TypeId,
    /// The value lowering computed, or `None` when computing the program's constants traps (the
    /// initializers in `Program::inits` run and trap the same way, and no engine reads a
    /// constant before they have set it).
    pub value: Option<Value>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParamMode {
    Value,
    Inout,
}

#[derive(Clone, Copy, Debug)]
pub struct Param {
    pub local: LocalId,
    pub mode: ParamMode,
}

#[derive(Clone, Debug)]
pub struct Local {
    pub name: String,
    pub ty: TypeId,
    /// Where it was declared.
    pub span: SrcSpan,
}

/// One monomorphic function.
#[derive(Clone, Debug)]
pub struct Function {
    /// The source name, its type arguments and, for a specialization, the lambda it was made for.
    pub name: String,
    pub params: Vec<Param>,
    pub result: TypeId,
    /// The failure type, if the function fails.
    pub fails: Option<TypeId>,
    pub locals: Vec<Local>,
    /// Whether entering it charges a step and a depth level (true for the author's functions and
    /// lifted lambdas; false for core-library bodies and the helpers lowering makes).
    pub counted: bool,
    /// A core body or a closure union's `apply`: it has no source of its own, so a trap inside it, and
    /// the charge of each call it makes, are reported at the call that entered it, and a push in it
    /// charges no cells (the body ends in the charge of the primitive it stands for).
    pub core: bool,
    pub exprs: Vec<Expr>,
    pub stmts: Vec<Stmt>,
    pub blocks: Vec<Vec<StmtId>>,
    pub body: BlockId,
}

impl Function {
    pub fn expr(&self, id: ExprId) -> Option<&Expr> {
        self.exprs.get(id.index())
    }
    pub fn stmt(&self, id: StmtId) -> Option<&Stmt> {
        self.stmts.get(id.index())
    }
    pub fn block(&self, id: BlockId) -> Option<&Vec<StmtId>> {
        self.blocks.get(id.index())
    }
    pub fn local(&self, id: LocalId) -> Option<&Local> {
        self.locals.get(id.index())
    }
}

/// The whole program: the type table, constants, functions, entry points and the file table the
/// spans refer to. It lives only in memory and has no serialized form.
#[derive(Clone, Debug, Default)]
pub struct Program {
    pub types: TypeTable,
    pub consts: Vec<Constant>,
    pub funcs: Vec<Function>,
    /// Source name to function.
    pub entries: Vec<(String, FuncId)>,
    /// Per entry (same order): the file the host's call is charged at, as `0..0` of it (0 for a
    /// function of the entry file; a hook's is its `language` block's file). An entry beyond the
    /// list is file 0.
    pub entry_files: Vec<u32>,
    /// Per entry (same order): the declaration a host's call enters, a hook's or a function's, for
    /// a finding or a trap that has no place of its own. An entry beyond the list has none.
    pub entry_spans: Vec<SrcSpan>,
    /// Per entry (same order), per parameter: an uncounted function with no parameters that
    /// computes the parameter's default, or `None`. A host may leave off the trailing arguments
    /// that have one; the engine runs these in order, before the entry call is charged.
    pub entry_defaults: Vec<Vec<Option<FuncId>>>,
    /// How each constant is computed, in the order bench-eval computes them: an engine runs these
    /// first under the run's budget (a constant that traps stops the program), then resets its
    /// counts. `consts` keeps the values lowering computed, for a backend that does not run them.
    pub inits: Vec<(ConstId, FuncId)>,
    /// For a program lowered for a Program (`lower_program`): its name and its builder constant,
    /// the `p` each of its hooks is called with (`Interp::program_value`).
    pub program: Option<(String, ConstId)>,
    /// Every top-level param of the checked program, in `const_order`: the live values an engine
    /// keeps (`Engine::set_param`) and reads a param through. A read of the constant gives a
    /// reference to the param (`Val::Param`), and `value` on a reference reads the live value.
    pub params: Vec<ParamDecl>,
    /// File names, indexed by `FileId`.
    pub files: Vec<String>,
    /// Per file (same order): the kit's built-in package it belongs to (`shade`), or `None` for a
    /// file of the user's program or of a package the user holds. A lowering that recognizes a kit
    /// function by declaration (`shade.texel`) reads this, never a name.
    pub kit_package: Vec<Option<String>>,
}

/// A top-level param: its id (bench-rt's `ParamId`, the `let`'s place in `const_order`) and the
/// constant that holds it (its type is a [`crate::RecordKind::Param`] record, its value the
/// param's build-time value, a plain `Value::Record`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParamDecl {
    pub id: bench_rt::ParamId,
    pub konst: ConstId,
}

impl Program {
    /// The param `id`'s place in [`Program::params`].
    pub fn param_slot(&self, id: bench_rt::ParamId) -> Option<usize> {
        self.params.iter().position(|p| p.id == id)
    }
}

// ---- places ----

/// One step into a value. An index or key is a local, never an expression: lowering evaluates
/// each into a local first, so `[decide.assign-order]`'s order is visible in the IR.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// A record field, by declaration index.
    Field(u32),
    /// A tuple item.
    Item(u32),
    /// A vector component.
    Comp(u32),
    /// A list (or `Bytes`) index held in a local of an integer type.
    Index(LocalId),
    /// A map entry, its key held in a local. A place carries no default: lowering tests the key
    /// with `KeyMissing` and stores the default first, so the entry is present, except as the last
    /// step of a plain store (`m[k] = v`), which adds it.
    Entry(LocalId),
    /// Into the payload of an optional that flow proved present (as `ExprKind::Unwrap` does for
    /// a value); an engine treats `none` here as a kit bug.
    Unwrap,
}

/// A local and a path through it, and the span of the place as written, where a trap of its walk
/// is reported (an index out of range, a cell for a map key it adds), as bench-eval reports it.
/// `None` reports such a trap at the node that runs the place (a hand-built program's).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub local: LocalId,
    pub path: Vec<Step>,
    pub span: Option<SrcSpan>,
}

impl Place {
    pub fn local(local: LocalId) -> Place {
        Place {
            local,
            path: Vec::new(),
            span: None,
        }
    }
    /// The place, reporting its traps at `span`.
    pub fn at(mut self, span: SrcSpan) -> Place {
        self.span = Some(span);
        self
    }
    pub fn with(mut self, step: Step) -> Place {
        self.path.push(step);
        self
    }
    /// Every local the place names: its root, each index and each key.
    pub fn locals(&self) -> Vec<LocalId> {
        let mut out = vec![self.local];
        for s in &self.path {
            match s {
                Step::Index(l) => out.push(*l),
                Step::Entry(l) => out.push(*l),
                _ => {}
            }
        }
        out
    }
}

/// A call argument: a value, or for an `inout` parameter, a place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Arg {
    Value(ExprId),
    Place(Place),
}

// ---- expressions ----

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IntOp {
    // Trapping.
    Add,
    Sub,
    Mul,
    Neg,
    Div,
    Rem,
    Pow,
    Abs,
    // Wrapping.
    AddW,
    SubW,
    MulW,
    // Saturating.
    AddS,
    SubS,
    // Bits.
    And,
    Or,
    Xor,
    Not,
    Shl,
    Shr,
}

impl IntOp {
    pub fn is_unary(self) -> bool {
        matches!(self, IntOp::Neg | IntOp::Abs | IntOp::Not)
    }
    pub fn is_shift(self) -> bool {
        matches!(self, IntOp::Shl | IntOp::Shr)
    }
    pub fn name(self) -> &'static str {
        match self {
            IntOp::Add => "add",
            IntOp::Sub => "sub",
            IntOp::Mul => "mul",
            IntOp::Neg => "neg",
            IntOp::Div => "div",
            IntOp::Rem => "rem",
            IntOp::Pow => "pow",
            IntOp::Abs => "abs",
            IntOp::AddW => "addw",
            IntOp::SubW => "subw",
            IntOp::MulW => "mulw",
            IntOp::AddS => "adds",
            IntOp::SubS => "subs",
            IntOp::And => "and",
            IntOp::Or => "or",
            IntOp::Xor => "xor",
            IntOp::Not => "not",
            IntOp::Shl => "shl",
            IntOp::Shr => "shr",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FloatOp {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Neg,
}

impl FloatOp {
    pub fn is_unary(self) -> bool {
        matches!(self, FloatOp::Neg)
    }
    pub fn name(self) -> &'static str {
        match self {
            FloatOp::Add => "add",
            FloatOp::Sub => "sub",
            FloatOp::Mul => "mul",
            FloatOp::Div => "div",
            FloatOp::Rem => "rem",
            FloatOp::Neg => "neg",
        }
    }
}

/// Vector operations, in the order `[vec.order]` writes them. Arguments:
/// `Add Sub Mul Div` (vector, vector), `Neg` (vector), `ScaleMul ScaleDiv` (vector, scalar),
/// `Dot` (vector, vector) giving a scalar, `Length` (vector) giving a scalar, `Normalize`
/// (vector), `Mix` (vector, vector, scalar), `Cross` (vec3, vec3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VecOp {
    Add,
    Sub,
    Mul,
    Div,
    Neg,
    ScaleMul,
    ScaleDiv,
    Dot,
    Length,
    Normalize,
    Mix,
    Cross,
}

impl VecOp {
    pub fn arity(self) -> usize {
        match self {
            VecOp::Neg | VecOp::Length | VecOp::Normalize => 1,
            VecOp::Mix => 3,
            _ => 2,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            VecOp::Add => "add",
            VecOp::Sub => "sub",
            VecOp::Mul => "mul",
            VecOp::Div => "div",
            VecOp::Neg => "neg",
            VecOp::ScaleMul => "scale-mul",
            VecOp::ScaleDiv => "scale-div",
            VecOp::Dot => "dot",
            VecOp::Length => "length",
            VecOp::Normalize => "normalize",
            VecOp::Mix => "mix",
            VecOp::Cross => "cross",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CmpOp {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

impl CmpOp {
    pub fn name(self) -> &'static str {
        match self {
            CmpOp::Eq => "eq",
            CmpOp::Ne => "ne",
            CmpOp::Lt => "lt",
            CmpOp::Le => "le",
            CmpOp::Gt => "gt",
            CmpOp::Ge => "ge",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConvKind {
    /// Exact: an integer to a wider integer, or an integer of at most 53 bits to `f64`.
    Widen,
    /// Traps `conversion` when not whole or out of range: a number to an integer; or when a
    /// 64-bit integer has no `f64` of its own.
    Checked,
    /// `f64` to `f32`.
    Round,
    /// `f32` to `f64`.
    ExactFloat,
}

impl ConvKind {
    pub fn name(self) -> &'static str {
        match self {
            ConvKind::Widen => "widen",
            ConvKind::Checked => "checked",
            ConvKind::Round => "round",
            ConvKind::ExactFloat => "exact-float",
        }
    }
}

/// A core primitive by name. The typed signature, trap list and cell charge of each are in one
/// table in bench-rt that both interpreters call; the verifier checks a call against it through
/// [`crate::PrimSigs`] when given one.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct PrimOp(pub String);

impl PrimOp {
    pub fn new(name: &str) -> PrimOp {
        PrimOp(name.to_string())
    }
}

#[derive(Clone, Debug)]
pub struct Expr {
    /// Every expression has an exact type.
    pub ty: TypeId,
    pub span: SrcSpan,
    pub kind: ExprKind,
}

#[derive(Clone, Debug)]
pub enum ExprKind {
    /// A literal of any type; its value must match the expression's type.
    Lit(Value),
    Const(ConstId),
    Local(LocalId),
    Read(Place),
    /// True when the map `place` names holds no `key`, or the path to it cannot be followed (an
    /// index out of range; an entry on the way takes its own default, as in a place); it never
    /// traps. This is the test behind a map's lazy `default:` (`[decide.map-default-lazy]`): the
    /// default is a key expression, run before the path is bounds-checked, and run only if the
    /// key is missing. A bool.
    KeyMissing {
        place: Place,
        key: LocalId,
    },
    Int {
        op: IntOp,
        ity: IntTy,
        a: ExprId,
        b: Option<ExprId>,
    },
    Float {
        op: FloatOp,
        fty: FloatTy,
        a: ExprId,
        b: Option<ExprId>,
    },
    Vector {
        op: VecOp,
        vty: VecTy,
        args: Vec<ExprId>,
    },
    /// One ordered type (an integer, float, `Char` or string); `Lt Le Gt Ge` only.
    Cmp {
        op: CmpOp,
        a: ExprId,
        b: ExprId,
    },
    /// Deep `==` on any one type, IEEE inside.
    Eq(ExprId, ExprId),
    Ne(ExprId, ExprId),
    /// Lazy.
    And(ExprId, ExprId),
    Or(ExprId, ExprId),
    Not(ExprId),
    Select {
        cond: ExprId,
        a: ExprId,
        b: ExprId,
    },
    /// From the operand's type to the expression's.
    Convert {
        kind: ConvKind,
        a: ExprId,
    },
    Wrap(ExprId),
    /// `<x>.clamped()` (`[range.into]`): the operand held to `lo ..= hi`; a `nan` is `lo` (`[settle.clamped]`). The
    /// expression has the operand's type, an integer or float one; a float's bounds are exact in it.
    Clamp {
        a: ExprId,
        lo: f64,
        hi: f64,
    },
    /// `<Alias>(<x>)`, an alias of a ranged type (`[decide.range-conversion]`, the trapping
    /// alternative to `.clamped()`): traps `conversion` when the operand is out of `lo ..= hi`
    /// (`nan` included), and for an integer type when it is not whole. The expression has the
    /// range's base type; the operand is any number.
    RangeConvert {
        a: ExprId,
        lo: f64,
        hi: f64,
    },
    /// The expression's type is the optional.
    None,
    IsNone(ExprId),
    /// Opened by flow's proof: an engine treats `none` here as a kit bug.
    Unwrap(ExprId),
    /// A record; fields in declaration order.
    Make {
        fields: Vec<ExprId>,
    },
    /// A union (or closure union) case.
    MakeCase {
        case: u32,
        fields: Vec<ExprId>,
    },
    /// An enum member by index.
    Member(u32),
    MakeTuple(Vec<ExprId>),
    MakeVec(Vec<ExprId>),
    MakeList(Vec<ExprId>),
    MakeMap(Vec<(ExprId, ExprId)>),
    MakeSet(Vec<ExprId>),
    Field(ExprId, u32),
    Item(ExprId, u32),
    Comp(ExprId, u32),
    /// A list, `Bytes` or vector element; traps `index`.
    Index(ExprId, ExprId),
    IsCase(ExprId, u32),
    /// A list into a wider max; free at run time.
    Retype(ExprId),
    /// A call that cannot fail.
    Call {
        func: FuncId,
        args: Vec<Arg>,
    },
    Prim {
        op: PrimOp,
        args: Vec<ExprId>,
    },
}

impl ExprKind {
    /// The expressions this one evaluates, in order (a place's locals are not expressions).
    pub fn children(&self) -> Vec<ExprId> {
        use ExprKind::*;
        match self {
            Lit(_) | Const(_) | Local(_) | Read(_) | KeyMissing { .. } | None | Member(_) => Vec::new(),
            Int { a, b, .. } | Float { a, b, .. } => std::iter::once(*a).chain(*b).collect(),
            Vector { args, .. } => args.clone(),
            Cmp { a, b, .. } => vec![*a, *b],
            Eq(a, b) | Ne(a, b) | And(a, b) | Or(a, b) | Index(a, b) => vec![*a, *b],
            Not(a) | Wrap(a) | Clamp { a, .. } | RangeConvert { a, .. } | IsNone(a) | Unwrap(a) | Retype(a) => vec![*a],
            Convert { a, .. } => vec![*a],
            Select { cond, a, b } => vec![*cond, *a, *b],
            Make { fields } | MakeCase { fields, .. } => fields.clone(),
            MakeTuple(xs) | MakeVec(xs) | MakeList(xs) | MakeSet(xs) => xs.clone(),
            MakeMap(entries) => entries.iter().flat_map(|(k, v)| [*k, *v]).collect(),
            Field(a, _) | Item(a, _) | Comp(a, _) | IsCase(a, _) => vec![*a],
            Call { args, .. } => args
                .iter()
                .filter_map(|a| match a {
                    Arg::Value(e) => Some(*e),
                    Arg::Place(_) => Option::None,
                })
                .collect(),
            Prim { args, .. } => args.clone(),
        }
    }
}

// ---- statements ----

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangeOp {
    /// `push(<elem>, …)` on a list: one item or more.
    Push,
    /// `removeFirst()` on a list; `dst` takes the item.
    RemoveFirst,
    /// `removeLast()` on a list; `dst` takes the item.
    RemoveLast,
    /// `truncate(<n>)` on a list.
    Truncate,
    /// `swapAt(<i>, <j>)` on a list.
    SwapAt,
    /// `insert(<i>, <elem>)` on a list, or `insert(<elem>)` on a set.
    Insert,
    /// `remove(<i>)` on a list, `remove(<elem>)` on a set, `remove(<key>)` on a map.
    Remove,
    /// `next()` on the kit's `Rng` (`[decide.rng]`): the draw goes to `dst` and the `Rng`'s state
    /// moves on in its place.
    Next,
}

impl ChangeOp {
    pub fn name(self) -> &'static str {
        match self {
            ChangeOp::Push => "push",
            ChangeOp::RemoveFirst => "removeFirst",
            ChangeOp::RemoveLast => "removeLast",
            ChangeOp::Truncate => "truncate",
            ChangeOp::SwapAt => "swapAt",
            ChangeOp::Insert => "insert",
            ChangeOp::Remove => "remove",
            ChangeOp::Next => "next",
        }
    }
}

/// What a switch arm matches.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pat {
    /// A union or enum case by index.
    Tag(u32),
    Int(i64),
    Char(char),
    Str(String),
}

#[derive(Clone, Debug)]
pub struct Arm {
    pub pat: Pat,
    /// A union arm's locals, one per field of the case, in order: a case's fields are read
    /// nowhere else.
    pub binds: Vec<LocalId>,
    pub body: BlockId,
}

#[derive(Clone, Debug)]
pub struct Stmt {
    pub span: SrcSpan,
    pub kind: StmtKind,
}

#[derive(Clone, Debug)]
pub enum StmtKind {
    /// Binds a local for the rest of its block.
    Let(LocalId, ExprId),
    Set(Place, ExprId),
    /// Binds a local that has no value yet, for the rest of its block. Every path must `Set` the
    /// whole local before anything reads it (the verifier's V205): lowering uses it for the
    /// result of an `if` or `match` whose arms need statements, a type that may have no
    /// placeholder value to bind instead.
    Declare(LocalId),
    /// A changing core operation; arguments are evaluated before the place changes.
    Change {
        place: Place,
        op: ChangeOp,
        args: Vec<ExprId>,
        dst: Option<LocalId>,
    },
    /// A call whose value is dropped.
    Eval(ExprId),
    If {
        cond: ExprId,
        then: BlockId,
        els: BlockId,
    },
    Switch {
        on: ExprId,
        arms: Vec<Arm>,
        default: Option<BlockId>,
    },
    /// Every loop carries a label so `Break` and `Continue` name their target. Each pass charges a
    /// step in a counted function; the source of a `ForEach` is evaluated once.
    ForRange {
        label: Label,
        counter: LocalId,
        start: ExprId,
        end: ExprId,
        body: BlockId,
    },
    ForEach {
        label: Label,
        binding: LocalId,
        source: ExprId,
        body: BlockId,
    },
    /// Each pass runs `test` (statements; usually empty, and the place a `try` in the source's
    /// condition lands), then evaluates `cond` in the test block's scope. A false `cond` leaves the
    /// loop with no charge; a true one charges a step in a counted function, then runs `body`
    /// (where the test's locals are still in scope). `Continue` goes back to `test`.
    While {
        label: Label,
        test: BlockId,
        cond: ExprId,
        body: BlockId,
    },
    Loop {
        label: Label,
        body: BlockId,
    },
    Break(Label),
    Continue(Label),
    Return(Option<ExprId>),
    /// Ends the function in its failure.
    Fail(ExprId),
    /// The only place a failing call stands. `ok` takes the value (none for a unit result) and is
    /// in scope in `on_ok`, and after the statement too when `on_fail` ends the function or loop
    /// pass (`try <call>` is exactly that); `err` is in scope in `on_fail`.
    TryCall {
        call: ExprId,
        ok: Option<LocalId>,
        on_ok: BlockId,
        err: LocalId,
        on_fail: BlockId,
    },
}

impl StmtKind {
    /// True for a statement after which control never reaches the next one.
    pub fn diverges(&self) -> bool {
        matches!(
            self,
            StmtKind::Return(_) | StmtKind::Fail(_) | StmtKind::Break(_) | StmtKind::Continue(_)
        )
    }
}
