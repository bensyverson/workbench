//! The LIR's data: scalar code in structured control over one linear memory. Every node is
//! three-address: an operation's operands are locals or constants, never nested operations, so the
//! only nesting is control (`Block`, `Loop`, `If`), and a walk of it is bounded by
//! [`MAX_NEST`].

use bench_ir::{SrcSpan, TypeId};
use bench_rt::TrapKind;

use crate::layout::Shape;

/// The deepest control nesting a program may have (the verifier's L109). The printer and the
/// verifier recurse per level, so this bounds their host stack; the interpreter does not recurse.
pub const MAX_NEST: usize = 512;

/// The four scalar types. Addresses are `I32` offsets into the one linear memory.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ScalarTy {
    I32,
    I64,
    F32,
    F64,
}

impl ScalarTy {
    pub fn name(self) -> &'static str {
        match self {
            ScalarTy::I32 => "i32",
            ScalarTy::I64 => "i64",
            ScalarTy::F32 => "f32",
            ScalarTy::F64 => "f64",
        }
    }
    pub fn is_int(self) -> bool {
        matches!(self, ScalarTy::I32 | ScalarTy::I64)
    }
}

/// A constant. Floats compare by bits, so a NaN constant equals itself.
#[derive(Clone, Copy, Debug)]
pub enum Const {
    I32(i32),
    I64(i64),
    F32(f32),
    F64(f64),
}

impl PartialEq for Const {
    fn eq(&self, other: &Const) -> bool {
        match (self, other) {
            (Const::I32(a), Const::I32(b)) => a == b,
            (Const::I64(a), Const::I64(b)) => a == b,
            (Const::F32(a), Const::F32(b)) => a.to_bits() == b.to_bits(),
            (Const::F64(a), Const::F64(b)) => a.to_bits() == b.to_bits(),
            _ => false,
        }
    }
}

impl Const {
    pub fn ty(self) -> ScalarTy {
        match self {
            Const::I32(_) => ScalarTy::I32,
            Const::I64(_) => ScalarTy::I64,
            Const::F32(_) => ScalarTy::F32,
            Const::F64(_) => ScalarTy::F64,
        }
    }
}

/// A local of the current function (parameters first), a function, an import, a site, a heap
/// block kind, a block of statements in the function's arena, a label unique in its function.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LocalId(pub u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FuncId(pub u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ImportId(pub u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SiteId(pub u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct HeapId(pub u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BlockId(pub u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Label(pub u32);

/// An operand: a local's value or a constant.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Operand {
    Local(LocalId),
    Const(Const),
}

impl From<LocalId> for Operand {
    fn from(l: LocalId) -> Operand {
        Operand::Local(l)
    }
}

impl From<Const> for Operand {
    fn from(c: Const) -> Operand {
        Operand::Const(c)
    }
}

/// `n:i32` as an operand.
pub fn i32c(n: i32) -> Operand {
    Operand::Const(Const::I32(n))
}

/// A memory access's width and how it reads into a scalar. The 8- and 16-bit forms read into
/// `i32`; a store of one writes the low bits (`S` and `U` store alike).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mem {
    I8S,
    I8U,
    I16S,
    I16U,
    I32,
    I64,
    F32,
    F64,
}

impl Mem {
    /// The scalar a load gives and a store takes.
    pub fn ty(self) -> ScalarTy {
        match self {
            Mem::I64 => ScalarTy::I64,
            Mem::F32 => ScalarTy::F32,
            Mem::F64 => ScalarTy::F64,
            _ => ScalarTy::I32,
        }
    }
    pub fn bytes(self) -> u32 {
        match self {
            Mem::I8S | Mem::I8U => 1,
            Mem::I16S | Mem::I16U => 2,
            Mem::I32 | Mem::F32 => 4,
            Mem::I64 | Mem::F64 => 8,
        }
    }
    /// What a load of this width gives from its `bytes()` little-endian bytes: the bits a
    /// register holds (a signed narrow load sign-extends to 32 bits). Fixed-size copies, so a
    /// load is not a call to `memcpy` with a length.
    pub fn decode(self, b: &[u8]) -> u64 {
        match (self, b) {
            (Mem::I8U, [x]) => u64::from(*x),
            (Mem::I8S, [x]) => *x as i8 as i32 as u32 as u64,
            (Mem::I16U, [x, y]) => u64::from(u16::from_le_bytes([*x, *y])),
            (Mem::I16S, [x, y]) => i16::from_le_bytes([*x, *y]) as i32 as u32 as u64,
            (Mem::I32 | Mem::F32, [a, b, c, d]) => u64::from(u32::from_le_bytes([*a, *b, *c, *d])),
            (Mem::I64 | Mem::F64, [a, b, c, d, e, f, g, h]) => u64::from_le_bytes([*a, *b, *c, *d, *e, *f, *g, *h]),
            _ => 0,
        }
    }
    /// Writes the low `bytes()` bytes of `bits` to `dst`, which is that long.
    pub fn encode(self, bits: u64, dst: &mut [u8]) {
        match (self.bytes(), dst) {
            (1, [x]) => *x = bits as u8,
            (2, [x, y]) => [*x, *y] = (bits as u16).to_le_bytes(),
            (4, [a, b, c, d]) => [*a, *b, *c, *d] = (bits as u32).to_le_bytes(),
            (8, [a, b, c, d, e, f, g, h]) => [*a, *b, *c, *d, *e, *f, *g, *h] = bits.to_le_bytes(),
            _ => {}
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Mem::I8S => "i8s",
            Mem::I8U => "i8u",
            Mem::I16S => "i16s",
            Mem::I16U => "i16u",
            Mem::I32 => "i32",
            Mem::I64 => "i64",
            Mem::F32 => "f32",
            Mem::F64 => "f64",
        }
    }
}

/// One-operand operations. Integer ones (`Eqz` gives `i32`) take `I32` or `I64`; the rest take a
/// float and give the same type (`Nearest` rounds half to even, as wasm does).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum UnKind {
    Eqz,
    Clz,
    Ctz,
    Popcnt,
    Neg,
    Abs,
    Sqrt,
    Floor,
    Ceil,
    Trunc,
    Nearest,
}

/// Two-operand operations, each at one type. Integer division and remainder by zero, and
/// `DivS` of the lowest value by -1, are the lowering's to rule out first (`TrapIf`); the
/// interpreter reports one that happens as an internal error. Comparisons give `i32`.
/// `Min`/`Max` are wasm's (a NaN wins, -0 is below +0). Shifts and rotations take the count
/// modulo the width.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BinKind {
    Add,
    Sub,
    Mul,
    DivS,
    DivU,
    RemS,
    RemU,
    And,
    Or,
    Xor,
    Shl,
    ShrS,
    ShrU,
    Rotl,
    Rotr,
    Eq,
    Ne,
    LtS,
    LtU,
    GtS,
    GtU,
    LeS,
    LeU,
    GeS,
    GeU,
    /// Float division.
    Div,
    Min,
    Max,
    Copysign,
    /// Float comparisons (false on a NaN).
    Lt,
    Gt,
    Le,
    Ge,
}

impl BinKind {
    /// True for the kinds an integer type takes; false for the float-only ones. `Add`, `Sub`,
    /// `Mul`, `Eq` and `Ne` take both.
    pub fn takes(self, ty: ScalarTy) -> bool {
        use BinKind::*;
        let both = matches!(self, Add | Sub | Mul | Eq | Ne);
        let float_only = matches!(self, Div | Min | Max | Copysign | Lt | Gt | Le | Ge);
        both || (ty.is_int() != float_only)
    }
    pub fn is_compare(self) -> bool {
        use BinKind::*;
        matches!(
            self,
            Eq | Ne | LtS | LtU | GtS | GtU | LeS | LeU | GeS | GeU | Lt | Gt | Le | Ge
        )
    }
}

/// What a `Set` computes into its local.
#[derive(Clone, Debug, PartialEq)]
pub enum Op {
    Move(Operand),
    Un(UnKind, ScalarTy, Operand),
    Bin(BinKind, ScalarTy, Operand, Operand),
    /// Between scalar types: `i64` to `i32` wraps; `i32` to `i64` extends (`signed`); a float to an
    /// integer truncates toward zero and saturates (wasm's `trunc_sat`; NaN gives 0), so it never
    /// traps (the lowering checks Bench's `conversion` trap first); an integer to a float rounds to
    /// nearest; `f64` to `f32` and back as IEEE.
    Convert {
        from: ScalarTy,
        to: ScalarTy,
        signed: bool,
        a: Operand,
    },
    /// The same bits as the other type of one width (`i32` and `f32`, `i64` and `f64`).
    Reinterpret {
        from: ScalarTy,
        a: Operand,
    },
    /// `a` when `cond` (an `i32`) is not zero, else `b`.
    Select {
        cond: Operand,
        a: Operand,
        b: Operand,
    },
    /// Reads `mem` at `addr + offset`.
    Load {
        mem: Mem,
        addr: Operand,
        offset: u32,
    },
    /// The run block's address (an imported global in wasm).
    RunBlock,
}

/// A call's target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Callee {
    Func(FuncId),
    Import(ImportId),
}

/// A statement. The ones that can trap (`Tick`, `Enter`, `Charge`, `Reserve`, `Settle`, `TrapIf`,
/// a call of a status function) stand only in a status function: on a trap they record the kind and
/// site in the run block and return status 2 from the function at once (see the README's status
/// protocol).
#[derive(Clone, Debug, PartialEq)]
pub enum Stmt {
    Set {
        dst: LocalId,
        op: Op,
    },
    Store {
        mem: Mem,
        addr: Operand,
        offset: u32,
        value: Operand,
    },
    /// Copies `len` bytes from `src` to `dst`; the ranges may overlap.
    Copy {
        dst: Operand,
        src: Operand,
        len: Operand,
    },
    /// Writes the low byte of `byte` over `len` bytes at `dst`.
    Fill {
        dst: Operand,
        byte: Operand,
        len: Operand,
    },
    /// `dsts` take the callee's results; a status callee's status comes first. A status callee that
    /// trapped makes this function return status 2 at once, so `dsts[0]` sees only 0 or 1.
    Call {
        dsts: Vec<LocalId>,
        callee: Callee,
        args: Vec<Operand>,
    },
    /// `Br(label)` leaves the block.
    Block {
        label: Label,
        body: BlockId,
    },
    /// `Br(label)` starts the next pass; falling off the end leaves the loop.
    Loop {
        label: Label,
        body: BlockId,
    },
    If {
        cond: Operand,
        then: BlockId,
        els: Option<BlockId>,
    },
    Br(Label),
    BrIf {
        cond: Operand,
        label: Label,
    },
    /// Branches to `labels[index]`, or `default` when `index` (unsigned) is past the end.
    BrTable {
        index: Operand,
        labels: Vec<Label>,
        default: Label,
    },
    /// Returns the function's results (status 0 for a status function, which is not written).
    Return(Vec<Operand>),
    /// Returns status 1 with the failure's values in the result slots.
    Fail(Vec<Operand>),
    /// One step charged (`[decide.budgets]`); traps `steps`.
    Tick(SiteId),
    /// The depth raised and the peak kept; traps `depth` past the limit.
    Enter(SiteId),
    /// The depth lowered.
    Leave,
    /// `n` (an `i32`, read unsigned) cells charged; held instead while a `Hold` is open.
    Charge {
        n: Operand,
        site: SiteId,
    },
    /// Traps `cells` if `n` more cells would pass the budget, counting nothing.
    Reserve {
        n: Operand,
        site: SiteId,
    },
    /// Opens a hold: charges count into the run block's held count until `Settle`.
    Hold,
    /// Closes the hold and charges what it counted.
    Settle(SiteId),
    /// Traps `kind` at `site` when `cond` (an `i32`) is not zero.
    TrapIf {
        cond: Operand,
        kind: TrapKind,
        site: SiteId,
    },
    /// A new counted block of `size` bytes (count 1) from the region: the prelude's `rt_alloc`.
    Alloc {
        dst: LocalId,
        size: Operand,
    },
    /// One more count on the block at `value` (0 and immortal blocks are left alone).
    Dup(Operand),
    /// One less count on the block at `value`, of kind `heap`; at zero its heap fields are
    /// dropped and it is freed, iteratively.
    Drop {
        value: Operand,
        heap: HeapId,
    },
    /// `dst` is `value` if its count is 1, else a copy (count 1, heap fields dup'd) and one count
    /// less on `value`.
    Unique {
        dst: LocalId,
        value: Operand,
        heap: HeapId,
    },
    /// The Bench operation an allocation from here on serves: a `memory` trap (the allocator's chunk
    /// request refused) is reported at `site`. Stores `site + 1` in the run block's `ALLOC_SITE`.
    Site(SiteId),
    /// Ends the run at once, from any function: the run block's trap record says why (a record of
    /// kind 0 is an internal error). The prelude's allocator halts when a chunk request is refused.
    Halt,
}

/// One function. `locals[..params]` are the parameters; every local starts at zero.
#[derive(Clone, Debug, PartialEq)]
pub struct Func {
    pub name: String,
    pub params: u32,
    pub locals: Vec<ScalarTy>,
    pub results: Vec<ScalarTy>,
    /// Returns an `i32` status before its results: 0 ok, 1 failed, 2 trapped.
    pub status: bool,
    pub blocks: Vec<Vec<Stmt>>,
    pub body: BlockId,
}

impl Func {
    pub fn param_tys(&self) -> &[ScalarTy] {
        self.locals.get(..self.params as usize).unwrap_or(&[])
    }
    pub fn block(&self, b: BlockId) -> Option<&Vec<Stmt>> {
        self.blocks.get(b.0 as usize)
    }
}

/// A function the host provides (bench-math's, the runtime's core services, the primitive
/// bridge). With `status`, the import returns an `i32` status before its results and a call of it
/// passes a trap up as a call of a status function does (the bridge, [`RT_PRIM`]); the rest have
/// none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Import {
    pub module: String,
    pub name: String,
    pub params: Vec<ScalarTy>,
    pub results: Vec<ScalarTy>,
    pub status: bool,
}

/// The primitive bridge's import: `env.rt_prim(prim, site, args, result) -> status`
/// ([`crate::bridge`]).
pub const RT_PRIM: &str = "rt_prim";

/// One entry of the primitive table: a bench-rt primitive the lowering does not lower natively,
/// which compiled code runs through [`RT_PRIM`] by the entry's place in [`Program::prims`]. The
/// arguments sit in the call's args area at their offsets, the result at 0 of its result area,
/// each laid out by the layout function.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrimEntry {
    /// bench-rt's name (the IR's `PrimOp`).
    pub name: String,
    /// Each argument's type and offset in the args area.
    pub args: Vec<(TypeId, u32)>,
    pub result: TypeId,
}

/// Where a trap can happen: the kinds it can raise, the span bench-eval reports, and the
/// function's display name (`Trap::function`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Site {
    pub kinds: Vec<TrapKind>,
    pub at: SrcSpan,
    pub function: String,
}

/// A counted block kind, made by [`crate::heap_table`]: what the prelude needs to size, copy and
/// drop a block of it. `ty` is the bench-ir type whose values point at it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Heap {
    pub ty: TypeId,
    pub kind: HeapKind,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HeapKind {
    /// `[count][len][cap]`, then `cap` items of `stride` bytes from `items_at` (`Bytes` too, with
    /// `u8` items).
    List { items_at: u32, stride: u32, item: Shape },
    /// `[count][byte length][code point count]`, then the UTF-8 bytes from 12.
    Str,
    /// `[count]`, then the value from `at`, `size` bytes.
    Box { at: u32, size: u32, value: Shape },
    /// A map or set: `[count][len][cap][index]`, then `cap` entries of `stride` bytes from
    /// `items_at`, in insertion order. A map's entry is the tuple `(key, value)`, a set's the key
    /// alone. `index` is 0 or a raw block owned by this one (`layout::MAP_INDEX_AT`).
    Map { items_at: u32, stride: u32, entry: Shape },
}

/// The prelude's functions, which the named heap operations expand to; set by
/// [`crate::add_prelude`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Runtime {
    pub chunk: ImportId,
    pub alloc: FuncId,
    pub free: FuncId,
    pub dup: FuncId,
    pub drop: FuncId,
    /// `rt_grow(list, need, items_at, stride) -> list`: a unique list's capacity raised to at
    /// least `need` (items moved, never dup'd).
    pub grow: FuncId,
    /// `rt_walk_push(p, q, h, z)`: a pending entry for a comparison or hash loop, skipped when `z`
    /// is set and `p == q` (a value equals itself under SameValueZero).
    pub walk_push: FuncId,
    /// `rt_alloc_raw(size) -> p` and `rt_free_raw(p, size)`: a block that is not a value (no count,
    /// not counted live): a map's index.
    pub alloc_raw: FuncId,
    pub free_raw: FuncId,
    /// One per heap kind, in `Program::heaps` order: `rt_unique_<h>(p) -> p`.
    pub unique: Vec<FuncId>,
}

/// A whole program.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Program {
    pub funcs: Vec<Func>,
    pub imports: Vec<Import>,
    pub sites: Vec<Site>,
    pub heaps: Vec<Heap>,
    pub runtime: Option<Runtime>,
    /// Immortal constant blocks (count 0), byte for byte at [`crate::region::DATA_BASE`]; pointers
    /// inside are absolute addresses in that image. A backend places it at that address before
    /// running (a wasm data segment); the lowering's constants point into it.
    pub data: Vec<u8>,
    /// The param table (`[param.id]`): per param of the IR program (`bench_ir::Program::params`,
    /// in that order), the address of its live value in the image, which the host writes before a
    /// call (`codec::Codec::write_params`). A lowered read of a param, and `value` on a reference to
    /// one, loads it there; a reference's slot holds one more than its param's place here.
    pub params: Vec<ParamSlot>,
    /// Where each param reference in the image keeps its copy of the param's build-time value
    /// (the copy's `value` field), which the host writes before a call with the table, so two
    /// programs that differ only in a param's build-time value can share a module
    /// (`crate::rebase`).
    pub param_copies: Vec<ParamCopy>,
    /// Whether a param reference's copy was written into the code as constants (a flat constant
    /// that holds one): the code then holds the build-time value, so a module of it serves only
    /// those values.
    pub param_immediates: bool,
    /// The absolute address the lowering placed `data` at (`lower_at`).
    pub data_base: u32,
    /// The primitive table: what the bridge's `prim` operand numbers.
    pub prims: Vec<PrimEntry>,
}

/// A param reference's copy of its param's build-time value in the image: the param's place in
/// [`Program::params`], the copy's absolute address and its memory form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParamCopy {
    pub param: u32,
    pub at: u32,
    pub mem: Mem,
}

/// One param's place in the table: whose value it is, its `Param` record type, where its value
/// sits (an absolute address in the image), how it is stored there (the `value` field's memory
/// form) and the bits of its build-time value, which the image starts with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParamSlot {
    pub id: bench_rt::ParamId,
    pub ty: bench_ir::TypeId,
    pub at: u32,
    pub mem: Mem,
    pub build: u64,
}

impl Program {
    pub fn func(&self, f: FuncId) -> Option<&Func> {
        self.funcs.get(f.0 as usize)
    }
    pub fn find_func(&self, name: &str) -> Option<FuncId> {
        self.funcs.iter().position(|f| f.name == name).map(|i| FuncId(i as u32))
    }
    pub fn add_func(&mut self, f: Func) -> FuncId {
        self.funcs.push(f);
        FuncId(self.funcs.len() as u32 - 1)
    }
    pub fn add_site(&mut self, s: Site) -> SiteId {
        self.sites.push(s);
        SiteId(self.sites.len() as u32 - 1)
    }
    pub fn add_import(&mut self, i: Import) -> ImportId {
        self.imports.push(i);
        ImportId(self.imports.len() as u32 - 1)
    }
}

/// Builds one function: a cursor into its block arena, so nested control reads as nested Rust.
/// Checks nothing, so a test can build a program that breaks a rule.
pub struct FuncBuilder {
    f: Func,
    cur: BlockId,
    labels: u32,
}

impl FuncBuilder {
    pub fn new(name: &str, params: &[ScalarTy], results: &[ScalarTy], status: bool) -> Self {
        FuncBuilder {
            f: Func {
                name: name.to_string(),
                params: params.len() as u32,
                locals: params.to_vec(),
                results: results.to_vec(),
                status,
                blocks: vec![Vec::new()],
                body: BlockId(0),
            },
            cur: BlockId(0),
            labels: 0,
        }
    }
    /// The `i`th parameter.
    pub fn param(&self, i: u32) -> LocalId {
        LocalId(i)
    }
    pub fn local(&mut self, ty: ScalarTy) -> LocalId {
        self.f.locals.push(ty);
        LocalId(self.f.locals.len() as u32 - 1)
    }
    pub fn emit(&mut self, s: Stmt) {
        if let Some(b) = self.f.blocks.get_mut(self.cur.0 as usize) {
            b.push(s);
        }
    }
    pub fn set(&mut self, dst: LocalId, op: Op) {
        self.emit(Stmt::Set { dst, op });
    }
    /// A new local holding `op`.
    pub fn let_(&mut self, ty: ScalarTy, op: Op) -> LocalId {
        let l = self.local(ty);
        self.set(l, op);
        l
    }
    pub fn label(&mut self) -> Label {
        self.labels += 1;
        Label(self.labels - 1)
    }
    /// Fills a new block by `fill` and returns it, leaving the cursor where it was.
    pub fn sub(&mut self, fill: impl FnOnce(&mut Self)) -> BlockId {
        self.f.blocks.push(Vec::new());
        let b = BlockId(self.f.blocks.len() as u32 - 1);
        let back = self.cur;
        self.cur = b;
        fill(self);
        self.cur = back;
        b
    }
    pub fn block(&mut self, fill: impl FnOnce(&mut Self, Label)) {
        let label = self.label();
        let body = self.sub(|b| fill(b, label));
        self.emit(Stmt::Block { label, body });
    }
    pub fn loop_(&mut self, fill: impl FnOnce(&mut Self, Label)) {
        let label = self.label();
        let body = self.sub(|b| fill(b, label));
        self.emit(Stmt::Loop { label, body });
    }
    pub fn if_(&mut self, cond: impl Into<Operand>, then: impl FnOnce(&mut Self)) {
        let then = self.sub(then);
        self.emit(Stmt::If {
            cond: cond.into(),
            then,
            els: None,
        });
    }
    pub fn if_else(&mut self, cond: impl Into<Operand>, then: impl FnOnce(&mut Self), els: impl FnOnce(&mut Self)) {
        let then = self.sub(then);
        let els = self.sub(els);
        self.emit(Stmt::If {
            cond: cond.into(),
            then,
            els: Some(els),
        });
    }
    pub fn finish(self) -> Func {
        self.f
    }
}
