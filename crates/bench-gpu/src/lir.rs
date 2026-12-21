//! The GPU LIR: structured, typed expression trees over `f32`, `i32`, `u32`, `bool`, `vec2f` to
//! `vec4f`, and the structs and fixed arrays built from them (a record, a tuple, an optional, a
//! union and a bounded list are each a struct; an enum is an `i32`). No memory, no heap, no traps
//! and no `f64`. Every node keeps its Bench span.
//!
//! The meaning of each node is Bench's, not GLSL's (a shift count is masked to the width, `pow`
//! of a negative base is Bench's `pow`, a float operation rounds to `f32`). A backend that spells a
//! node differently owns the difference: the GLSL emitter's preludes do it for the places GLSL
//! leaves undefined. Nothing in this file is a GLSL idiom, so a WGSL emitter can read it.

use bench_ir::{ConstId, SrcSpan};

/// The format of a texture: the wire's format ids (wb-abi's `gpu_texture_format`). A `Picture`
/// capture is RGBA8 and a list moved past R008 is RGBA32UI; RGBA32F is reserved and not lowered to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TexFormat {
    Rgba8,
    Rgba32F,
    Rgba32UI,
}

impl TexFormat {
    /// The Bench name of the format (`rgba8`), for messages.
    pub fn name(self) -> &'static str {
        match self {
            TexFormat::Rgba8 => "rgba8",
            TexFormat::Rgba32F => "rgba32f",
            TexFormat::Rgba32UI => "rgba32ui",
        }
    }
}

/// A value's type.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GType {
    F32,
    I32,
    U32,
    Bool,
    /// A vector of 2 to 4 `f32`.
    Vec(u8),
    /// An entry of [`Module::structs`].
    Struct(StructId),
    /// An entry of [`Module::arrays`]. Only a struct's field has one: a list's items.
    Array(ArrayId),
    /// A texture, which only a uniform holds: a `Picture` capture becomes one, read through
    /// [`ExprKind::TexelFetch`] and [`ExprKind::TextureSize`]. A function's `Picture` parameter
    /// is one too (with the two `int`s of its size beside it), for a helper like `shade.sample`.
    Texture(TexFormat),
}

/// An index into [`Module::structs`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct StructId(pub u32);

/// An index into [`Module::arrays`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ArrayId(pub u32);

impl GType {
    /// The Bench name (`f32`, `vec3f`); an aggregate is named by [`Module::show`], which knows its definition.
    pub fn show(self) -> String {
        match self {
            GType::F32 => "f32".into(),
            GType::I32 => "i32".into(),
            GType::U32 => "u32".into(),
            GType::Bool => "bool".into(),
            GType::Vec(n) => format!("vec{n}f"),
            GType::Struct(s) => format!("struct#{}", s.0),
            GType::Array(a) => format!("array#{}", a.0),
            GType::Texture(f) => format!("texture({})", f.name()),
        }
    }
    /// A struct or an array.
    pub fn is_aggregate(self) -> bool {
        matches!(self, GType::Struct(_) | GType::Array(_))
    }
    /// A texture.
    pub fn is_texture(self) -> bool {
        matches!(self, GType::Texture(_))
    }
    pub fn is_int(self) -> bool {
        matches!(self, GType::I32 | GType::U32)
    }
    pub fn is_vec(self) -> bool {
        matches!(self, GType::Vec(_))
    }
}

/// What a struct stands for in Bench, which a host needs to fill a uniform of it from a value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StructKind {
    /// A record: its fields in declaration order.
    Record,
    /// A tuple: its items in order.
    Tuple,
    /// An optional: `some` (a bool), then the payload (the payload's zero when none).
    Optional,
    /// A union or closure union: the `tag` (an `i32`), then every case's fields in order. `cases[k]` lists, for
    /// case `k`, the index into [`StructDef::fields`] of each of its fields.
    Union { cases: Vec<Vec<usize>> },
    /// A bounded list: its `count` (an `i32`), then its `items` (an array of the max). Items past the count are zeros.
    List,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StructDef {
    /// The legal identifier the backend declares it by.
    pub name: String,
    /// The Bench type it came from (`Surface`, `[Surface max 16]`), for messages.
    pub source: String,
    pub kind: StructKind,
    pub fields: Vec<StructField>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StructField {
    /// A legal identifier, unique within its struct.
    pub name: String,
    pub ty: GType,
}

/// A fixed array: `len` elements of `elem`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArrayDef {
    pub elem: GType,
    pub len: u32,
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
    Asin,
    Acos,
    Cbrt,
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
            Builtin::Asin => "asin",
            Builtin::Acos => "acos",
            Builtin::Cbrt => "cbrt",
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
            | Builtin::Asin
            | Builtin::Acos
            | Builtin::Cbrt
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

pub const ALL_BUILTINS: [Builtin; 27] = [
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
    Builtin::Asin,
    Builtin::Acos,
    Builtin::Cbrt,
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
    /// The field `index` of a struct.
    Field(Box<Expr>, u32),
    /// Element `index` of an array. The lowering shows the index is inside the array (a loop bounded by the list's
    /// count); the GPU cannot trap, so nothing here checks it.
    Index(Box<Expr>, Box<Expr>),
    /// A struct from its fields, in order.
    MakeStruct(Vec<Expr>),
    /// An array from all of its elements.
    MakeArray(Vec<Expr>),
    /// The zero of any type: `0`, `0.0`, `false`, a vector, struct or array of zeros.
    Zero,
    /// One 32-bit word of a data texture (an `RGBA32UI` one), a `u32`: `DataWord(texture, index)`, where
    /// the `i32` index counts words, four to a texel, texel `k` at `(k mod 2048, k div 2048)`. A word
    /// outside the texture reads zero, as the zero-filled items past a list's count do.
    DataWord(Box<Expr>, Box<Expr>),
    /// The bits of a `u32` read as the node's own type, `f32` or `i32`: exact for every word, `-1`'s
    /// NaN pattern included. The operand is a `u32`.
    Bits(Box<Expr>),
    /// One texel of a texture: `TexelFetch(texture, ivec2)`, giving `vec4f`. The meaning is
    /// Bench's `texel` body's: the coordinates are held to the edge (the lowering writes the
    /// holding and an empty picture's zero), the picture's top row first, each byte over 255.
    TexelFetch(Box<Expr>, Box<Expr>),
    /// A texture's size in texels, `(width, height)`, as an `ivec2`. The LIR has no int vector, so
    /// the node's type is `Vec(2)` and nothing consumes it yet.
    TextureSize(Box<Expr>),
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
    /// A whole variable; or an element of a list's items (`index`, a store `xs[i] = v` or `xs[i].f = v`:
    /// the variable is a list and the index is shown in range, the count unchanged); or a field of a struct
    /// one (`fields`, the struct field indices from the variable inward, or from the item after an index);
    /// or one component (`comp`) of a vector variable or vector field.
    Set {
        var: VarId,
        index: Option<Box<Expr>>,
        fields: Vec<u32>,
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

/// One `Picture` capture: the capture's parameter index and the three uniforms it became -- the
/// texture and the two `int`s beside it (its width, then its height).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PictureCapture {
    pub capture: usize,
    pub tex: UniformId,
    pub width: UniformId,
    pub height: UniformId,
}

/// One list capture held in a data texture: its texture uniform, the `int` count uniform made
/// beside it, and the shape the host needs to fill the texels. The texels hold the items' words
/// one item after another, item `i` from word `i * words_per_item`, four words to a texel,
/// zero-padded to whole rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DataCapture {
    pub capture: usize,
    pub tex: UniformId,
    pub count: UniformId,
    /// The list's struct: `{ count, items }`.
    pub list: StructId,
    /// The list's `max`.
    pub items: u32,
    /// The words one item takes in the kit's word layout ([`Module::words_of`]).
    pub words_per_item: u32,
}

/// The most texels a side of a data texture may hold: the ES 3.0 floor of `MAX_TEXTURE_SIZE`.
pub const DATA_TEXTURE_SIDE: u32 = 2048;

impl DataCapture {
    /// The texture's `(width, height)` in texels, or `None` when the list's words do not fit a
    /// square of [`DATA_TEXTURE_SIDE`]. A row is the full width once the texels pass one row.
    pub fn texture_size(&self) -> Option<(u32, u32)> {
        let texels = (u64::from(self.items) * u64::from(self.words_per_item))
            .div_ceil(4)
            .max(1);
        let side = u64::from(DATA_TEXTURE_SIDE);
        let width = texels.min(side);
        let height = texels.div_ceil(side);
        (height <= side).then_some((width as u32, height as u32))
    }

    /// The `(width, height)` of the texture a draw of `count` items carries: the width of
    /// [`Self::texture_size`] (the shader's addressing assumes it past one row), and as many rows as
    /// the items fill, rounded up to a power of two so that a list that grows takes few sizes (each
    /// is a table of its own, so a program of its own), and never more than the max's. A word past
    /// the texture reads as zero, as the items past the count are.
    pub fn texture_size_for(&self, count: u32) -> Option<(u32, u32)> {
        let (width, full) = self.texture_size()?;
        let texels = (u64::from(count.min(self.items)) * u64::from(self.words_per_item)).div_ceil(4);
        let rows = texels.div_ceil(u64::from(width)).max(1) as u32;
        Some((width, rows.next_power_of_two().min(full)))
    }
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
    /// For a data texture, the struct of the list its words are the items of (the list's count is
    /// the `i32` uniform beside it); otherwise `None`.
    pub list: Option<StructId>,
    /// Where its words start in the flat word array the host uploads (32-bit words: `f32` bits,
    /// `i32` and `u32` bits, a bool as 0 or 1).
    pub offset: u32,
    pub source: UniformSource,
}

/// A verified shader: helpers callee first, the entry function last.
#[derive(Clone, Debug, PartialEq)]
pub struct Module {
    pub uniforms: Vec<Uniform>,
    /// Every struct the shader uses, a struct listed after the structs its fields hold.
    pub structs: Vec<StructDef>,
    pub arrays: Vec<ArrayDef>,
    pub funcs: Vec<Func>,
}

/// One scalar or vector of a uniform, which the host sets by its own name.
#[derive(Clone, Debug, PartialEq)]
pub struct Leaf {
    /// The GLSL name: `u_scene`, `u_scene.count`, `u_scene.items[3].c`.
    pub name: String,
    /// `f32`, `i32`, `u32`, `bool` or a vector.
    pub ty: GType,
    /// Where its words start in the flat array the host uploads.
    pub offset: u32,
}

impl Module {
    /// The entry function: a pixel input (one `vec2f`) in, a `vec4f` or `vec3f` color out.
    pub fn entry(&self) -> Option<&Func> {
        self.funcs.last()
    }
    /// The words one upload carries: a texture's bytes ride the draws after them, so a texture
    /// carries none.
    pub fn words(&self) -> u32 {
        self.uniforms.iter().map(|u| self.words_of(u.ty) * u.count).sum()
    }

    /// The module's list captures held in data textures, in uniform order.
    pub fn data_captures(&self) -> Vec<DataCapture> {
        let mut out = Vec::new();
        for (i, u) in self.uniforms.iter().enumerate() {
            let (UniformSource::Capture(capture), Some(list)) = (u.source, u.list) else {
                continue;
            };
            let Some(StructDef { fields, .. }) = self.structs.get(list.0 as usize) else {
                continue;
            };
            let Some(GType::Array(a)) = fields.get(1).map(|f| f.ty) else {
                continue;
            };
            let Some(d) = self.arrays.get(a.0 as usize) else {
                continue;
            };
            out.push(DataCapture {
                capture,
                tex: UniformId(i as u32),
                count: UniformId((i + 1) as u32),
                list,
                items: d.len,
                words_per_item: self.words_of(d.elem),
            });
        }
        out
    }

    /// The module's `Picture` captures, in uniform order: a picture capture is its texture
    /// uniform and the two `int` uniforms beside it, which the lowering makes together.
    pub fn picture_captures(&self) -> Vec<PictureCapture> {
        let mut out = Vec::new();
        for (i, u) in self.uniforms.iter().enumerate() {
            let UniformSource::Capture(capture) = u.source else {
                continue;
            };
            if !matches!(u.ty, GType::Texture(_)) || u.list.is_some() {
                continue;
            }
            let (Some(w), Some(h)) = (self.uniforms.get(i + 1), self.uniforms.get(i + 2)) else {
                continue;
            };
            if !matches!(w.ty, GType::I32)
                || !matches!(h.ty, GType::I32)
                || w.source != u.source
                || h.source != u.source
            {
                continue;
            }
            out.push(PictureCapture {
                capture,
                tex: UniformId(i as u32),
                width: UniformId((i + 1) as u32),
                height: UniformId((i + 2) as u32),
            });
        }
        out
    }

    /// The 32-bit words a value of `ty` takes in the uniform words: one per scalar, an array's elements one after another,
    /// a struct's fields in order, an array in a struct in full (items past a list's count are zeros).
    pub fn words_of(&self, ty: GType) -> u32 {
        match ty {
            GType::Vec(n) => n as u32,
            GType::Texture(_) => 0,
            GType::Struct(s) => self
                .structs
                .get(s.0 as usize)
                .map_or(0, |d| d.fields.iter().map(|f| self.words_of(f.ty)).sum()),
            GType::Array(a) => self
                .arrays
                .get(a.0 as usize)
                .map_or(0, |d| d.len * self.words_of(d.elem)),
            _ => 1,
        }
    }

    /// The `vec4` rows a value of `ty` takes on its own, by the std140 rules (see [`Module::uniform_rows`]).
    pub fn rows_of(&self, ty: GType) -> u64 {
        self.std140(ty).1.div_ceil(16)
    }

    /// The rows the uniform table takes against the fragment limit, laid out as std140 does (OpenGL ES 3.0 spec
    /// 2.12.6.4, rules 1 to 5 and 9): a scalar is 4 bytes, a `vec2` 8 aligned to 8, a `vec3` 12 aligned to 16 and a
    /// `vec4` 16; a struct or array starts on a row, and a struct's size and an array's element stride round up to a
    /// whole row. Small values share a row in declaration order. ES 3.00 revision 6 promises no packing for uniforms
    /// (its section 4.3.5 leaves the storage limit to the implementation), and both WebGL engines the kit tests count
    /// one row per `float` element and do not let two float arrays share rows (the design's measurement, 2026-12-18:
    /// `project/2026-12-18-gpu-textures-and-accumulation-design.md` section 2), so a count here is the engines' true
    /// count, not only a safe side. A `Texture` uniform costs none: its bytes ride the draws. The host's
    /// `wb_resolution` and `wb_frame` are not in the table: `lower` reserves their rows.
    pub fn uniform_rows(&self) -> u64 {
        let mut end = 0u64;
        for u in &self.uniforms {
            // a texture row costs none of the uniform rows: its bytes ride the draws after them
            if matches!(u.ty, GType::Texture(_)) {
                continue;
            }
            let (align, size) = self.std140(u.ty);
            let (align, size) = if u.count > 1 {
                (16, u64::from(u.count) * size.div_ceil(16) * 16)
            } else {
                (align, size)
            };
            end = end.div_ceil(align) * align + size;
        }
        end.div_ceil(16)
    }

    /// `(alignment, size)` in bytes by std140.
    fn std140(&self, ty: GType) -> (u64, u64) {
        match ty {
            GType::Vec(2) => (8, 8),
            GType::Vec(3) => (16, 12),
            GType::Vec(_) => (16, 16),
            GType::Struct(s) => {
                let mut end = 0u64;
                for f in self.structs.get(s.0 as usize).map_or(&[][..], |d| &d.fields[..]) {
                    let (a, z) = self.std140(f.ty);
                    end = end.div_ceil(a) * a + z;
                }
                (16, end.div_ceil(16) * 16)
            }
            GType::Array(a) => self.arrays.get(a.0 as usize).map_or((16, 0), |d| {
                (16, u64::from(d.len) * self.std140(d.elem).1.div_ceil(16) * 16)
            }),
            _ => (4, 4),
        }
    }

    /// The Bench name of a type (`f32`, `Surface`, `[Surface max 16]`).
    pub fn show(&self, ty: GType) -> String {
        match ty {
            GType::Struct(s) => self
                .structs
                .get(s.0 as usize)
                .map_or_else(|| ty.show(), |d| d.source.clone()),
            GType::Array(a) => match self.arrays.get(a.0 as usize) {
                Some(d) => format!("[{}; {}]", self.show(d.elem), d.len),
                None => ty.show(),
            },
            _ => ty.show(),
        }
    }

    /// The scalars and vectors of `u`, each with the name the host sets it by and its word offset, in the order of
    /// the words: a struct's fields in order, an array's elements in order.
    pub fn leaves(&self, u: &Uniform) -> Vec<Leaf> {
        let mut out = Vec::new();
        // a texture has no words: it is a texture row of the table, not a uniform row
        if matches!(u.ty, GType::Texture(_)) {
            return out;
        }
        let mut at = u.offset;
        for i in 0..u.count {
            let name = if u.count == 1 {
                u.name.clone()
            } else {
                format!("{}[{i}]", u.name)
            };
            self.walk(&name, u.ty, &mut at, &mut out);
        }
        out
    }

    fn walk(&self, name: &str, ty: GType, at: &mut u32, out: &mut Vec<Leaf>) {
        match ty {
            GType::Struct(s) => {
                if let Some(d) = self.structs.get(s.0 as usize) {
                    for f in &d.fields {
                        self.walk(&format!("{name}.{}", f.name), f.ty, at, out);
                    }
                }
            }
            GType::Array(a) => {
                if let Some(d) = self.arrays.get(a.0 as usize) {
                    for i in 0..d.len {
                        self.walk(&format!("{name}[{i}]"), d.elem, at, out);
                    }
                }
            }
            _ => {
                out.push(Leaf {
                    name: name.to_string(),
                    ty,
                    offset: *at,
                });
                *at += self.words_of(ty);
            }
        }
    }
}
