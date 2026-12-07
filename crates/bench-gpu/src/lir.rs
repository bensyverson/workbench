//! The GPU LIR: structured, typed expression trees over `f32`, `i32`, `u32`, `bool` and `vec2f` to
//! `vec4f`. No memory, no heap, no traps and no `f64`. Every node keeps its Bench span.
//!
//! The meaning of each node is Bench's, not GLSL's (a shift count is masked to the width, `pow`
//! of a negative base is Bench's `pow`, a float operation rounds to `f32`). A backend that spells a
//! node differently owns the difference: the GLSL emitter's preludes do it for the places GLSL
//! leaves undefined. Nothing in this file is a GLSL idiom, so a WGSL emitter can read it.

use bench_ir::{ConstId, SrcSpan};

/// A value's type.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GType {
    F32,
    I32,
    U32,
    Bool,
    /// A vector of 2 to 4 `f32`.
    Vec(u8),
}

impl GType {
    /// The Bench name (`f32`, `vec3f`).
    pub fn show(self) -> String {
        match self {
            GType::F32 => "f32".into(),
            GType::I32 => "i32".into(),
            GType::U32 => "u32".into(),
            GType::Bool => "bool".into(),
            GType::Vec(n) => format!("vec{n}f"),
        }
    }
    pub fn is_int(self) -> bool {
        matches!(self, GType::I32 | GType::U32)
    }
    pub fn is_vec(self) -> bool {
        matches!(self, GType::Vec(_))
    }
    /// Words a value of the type takes in the uniform table (one 32-bit word per scalar).
    pub fn words(self) -> u32 {
        match self {
            GType::Vec(n) => n as u32,
            _ => 1,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct VarId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct UniformId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnOp {
    /// `f32` or a vector; exact.
    Neg,
    Not,
    /// Bitwise not of an `i32` or `u32`.
    BitNot,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinOp {
    /// `f32` and vectors (a vector with an `f32` on the right too): each result rounds to `f32`.
    Add,
    Sub,
    Mul,
    Div,
    /// `i32` and `u32`, wrapping modulo 2^32.
    AddW,
    SubW,
    MulW,
    /// `i32` and `u32`, truncating: the divisor is a nonzero literal, and a signed dividend is known to be 0 or more
    /// (the proof pass shows it), so GLSL's undefined rounding of a negative operand is never reached.
    DivI,
    RemI,
    /// Bool, lazy on the right.
    And,
    Or,
    Lt,
    Le,
    Gt,
    Ge,
    Eq,
    Ne,
    BitAnd,
    BitOr,
    BitXor,
    /// The left operand is an `i32` or `u32`, the count an `i32`, masked to 31 (`[decide.shift]`).
    /// `Shr` of an `i32` is arithmetic, of a `u32` logical.
    Shl,
    Shr,
}

/// A core function by what it means in Bench. The argument and result types are in
/// [`Builtin::signature`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Builtin {
    Abs,
    Floor,
    Ceil,
    Trunc,
    Sqrt,
    Exp,
    Log,
    Sin,
    Cos,
    Tan,
    Sign,
    RoundHalfUp,
    RoundHalfAway,
    RoundHalfEven,
    Atan2,
    Pow,
    /// Two or three arguments.
    Hypot,
    /// `f32`, `i32` or `u32`; `nan` if either side is `nan`, `-0` below `0` (`[num.minmax]`).
    Min,
    Max,
    /// `a + (b - a) * t`, each operation rounded, on `f32` or a vector with an `f32` `t`.
    Mix,
    Dot,
    Length,
    /// `v / length(v)`.
    Normalize,
    Cross,
}

impl Builtin {
    /// The Bench core function's name.
    pub fn name(self) -> &'static str {
        match self {
            Builtin::Abs => "abs",
            Builtin::Floor => "floor",
            Builtin::Ceil => "ceil",
            Builtin::Trunc => "trunc",
            Builtin::Sqrt => "sqrt",
            Builtin::Exp => "exp",
            Builtin::Log => "log",
            Builtin::Sin => "sin",
            Builtin::Cos => "cos",
            Builtin::Tan => "tan",
            Builtin::Sign => "sign",
            Builtin::RoundHalfUp => "roundHalfUp",
            Builtin::RoundHalfAway => "roundHalfAway",
            Builtin::RoundHalfEven => "roundHalfEven",
            Builtin::Atan2 => "atan2",
            Builtin::Pow => "pow",
            Builtin::Hypot => "hypot",
            Builtin::Min => "min",
            Builtin::Max => "max",
            Builtin::Mix => "mix",
            Builtin::Dot => "dot",
            Builtin::Length => "length",
            Builtin::Normalize => "normalize",
            Builtin::Cross => "cross",
        }
    }

    pub fn from_name(name: &str) -> Option<Builtin> {
        ALL_BUILTINS.iter().copied().find(|b| b.name() == name)
    }

    /// The result type for these argument types, or `None` when the function takes none like them.
    pub fn signature(self, args: &[GType]) -> Option<GType> {
        use GType::*;
        let scalar_f = |n: usize| args.len() == n && args.iter().all(|t| *t == F32);
        match self {
            Builtin::Abs
            | Builtin::Floor
            | Builtin::Ceil
            | Builtin::Trunc
            | Builtin::Sqrt
            | Builtin::Exp
            | Builtin::Log
            | Builtin::Sin
            | Builtin::Cos
            | Builtin::Tan
            | Builtin::Sign
            | Builtin::RoundHalfUp
            | Builtin::RoundHalfAway
            | Builtin::RoundHalfEven => scalar_f(1).then_some(F32),
            Builtin::Atan2 | Builtin::Pow => scalar_f(2).then_some(F32),
            Builtin::Hypot => (scalar_f(2) || scalar_f(3)).then_some(F32),
            Builtin::Min | Builtin::Max => match args {
                [a, b] if a == b && (a.is_int() || *a == F32) => Some(*a),
                _ => None,
            },
            Builtin::Mix => match args {
                [F32, F32, F32] => Some(F32),
                [Vec(n), Vec(m), F32] if n == m => Some(Vec(*n)),
                _ => None,
            },
            Builtin::Dot => match args {
                [Vec(n), Vec(m)] if n == m => Some(F32),
                _ => None,
            },
            Builtin::Length => match args {
                [Vec(_)] => Some(F32),
                _ => None,
            },
            Builtin::Normalize => match args {
                [Vec(n)] => Some(Vec(*n)),
                _ => None,
            },
            Builtin::Cross => match args {
                [Vec(3), Vec(3)] => Some(Vec(3)),
                _ => None,
            },
        }
    }
}

pub const ALL_BUILTINS: [Builtin; 24] = [
    Builtin::Abs,
    Builtin::Floor,
    Builtin::Ceil,
    Builtin::Trunc,
    Builtin::Sqrt,
    Builtin::Exp,
    Builtin::Log,
    Builtin::Sin,
    Builtin::Cos,
    Builtin::Tan,
    Builtin::Sign,
    Builtin::RoundHalfUp,
    Builtin::RoundHalfAway,
    Builtin::RoundHalfEven,
    Builtin::Atan2,
    Builtin::Pow,
    Builtin::Hypot,
    Builtin::Min,
    Builtin::Max,
    Builtin::Mix,
    Builtin::Dot,
    Builtin::Length,
    Builtin::Normalize,
    Builtin::Cross,
];

#[derive(Clone, Debug, PartialEq)]
pub struct Expr {
    pub ty: GType,
    pub span: SrcSpan,
    pub kind: ExprKind,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ExprKind {
    F32(f32),
    I32(i32),
    U32(u32),
    Bool(bool),
    /// A parameter or local of the function.
    Var(VarId),
    Uniform(UniformId),
    Unary(UnOp, Box<Expr>),
    Binary(BinOp, Box<Expr>, Box<Expr>),
    /// Lazy: only the chosen side runs.
    Select(Box<Expr>, Box<Expr>, Box<Expr>),
    /// An `i32` or `u32` to `f32`, rounded to nearest even. The type is the node's.
    Convert(Box<Expr>),
    /// An `f32`, `i32` or `u32` to the node's `i32` or `u32`: the operand is whole and inside the type (the proof pass shows it), so
    /// the conversion is exact.
    ToInt(Box<Expr>),
    Call(Builtin, Vec<Expr>),
    /// A call of `Module::funcs[index]`, which is listed before the caller.
    Helper(usize, Vec<Expr>),
    /// A vector of its scalar components.
    Vector(Vec<Expr>),
    /// One component (`0..n`) of a vector.
    Swizzle(Box<Expr>, u8),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stmt {
    pub span: SrcSpan,
    pub kind: StmtKind,
}

#[derive(Clone, Debug, PartialEq)]
pub enum StmtKind {
    /// Binds the variable for the rest of its block; with no value, it is set before it is read.
    Let(VarId, Option<Expr>),
    /// A whole variable, or one component of a vector one.
    Set {
        var: VarId,
        comp: Option<u8>,
        value: Expr,
    },
    If {
        cond: Expr,
        then: Vec<Stmt>,
        els: Vec<Stmt>,
    },
    /// `for var in start ..< end`: `start`, then `end`, are evaluated once; `var` is an `i32` or
    /// `u32` bound for the body, and a body cannot change it.
    For {
        var: VarId,
        start: Expr,
        end: Expr,
        body: Vec<Stmt>,
    },
    /// Leave the innermost loop.
    Break,
    Continue,
    Return(Expr),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Var {
    /// A legal identifier (see [`crate::names`]).
    pub name: String,
    pub ty: GType,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Func {
    /// The legal identifier the backend calls it by.
    pub name: String,
    /// The Bench name it came from.
    pub source: String,
    pub span: SrcSpan,
    /// Parameters first (`params` of them), then locals.
    pub vars: Vec<Var>,
    pub params: usize,
    pub ret: GType,
    pub body: Vec<Stmt>,
}

/// Where a uniform's value comes from, for the host that fills the words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UniformSource {
    /// The `index`th leading (captured) parameter of the entry function.
    Capture(usize),
    /// The `value` of a top-level param. An `f64` one is narrowed to `f32` at upload (the one `f64`
    /// a `gpu` function may hold, written `f32(<p>.value)`); an `int` one is an `i32`.
    Param(ConstId),
}

/// One row of the uniform table.
#[derive(Clone, Debug, PartialEq)]
pub struct Uniform {
    /// The backend's name (`u_<leaf>`).
    pub name: String,
    /// The Bench name: the capture's or the param's.
    pub leaf: String,
    pub ty: GType,
    /// Elements; 1 until a list can be captured.
    pub count: u32,
    /// Where its words start in the flat word array the host uploads (32-bit words: `f32` bits,
    /// `i32` and `u32` bits, a bool as 0 or 1).
    pub offset: u32,
    pub source: UniformSource,
}

/// A verified shader: helpers callee first, the entry function last.
#[derive(Clone, Debug, PartialEq)]
pub struct Module {
    pub uniforms: Vec<Uniform>,
    pub funcs: Vec<Func>,
}

impl Module {
    /// The entry function: a pixel input (one `vec2f`) in, a `vec4f` or `vec3f` color out.
    pub fn entry(&self) -> Option<&Func> {
        self.funcs.last()
    }
    /// The words one upload carries.
    pub fn words(&self) -> u32 {
        self.uniforms.iter().map(|u| u.ty.words() * u.count).sum()
    }
}
