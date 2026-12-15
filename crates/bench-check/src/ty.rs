//! Interned types. Equal types have equal `TyId`s, so the checker compares ids; records, enums
//! and unions are nominal (their identity is the declaration), and a type may contain itself
//! because a nominal type is only a `DeclRef`, never a copy of its fields.

use crate::DeclRef;
use wb_base::OrderedMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TyId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IntTy {
    Int,
    U8,
    U16,
    I16,
    U32,
    I64,
    U64,
}

impl IntTy {
    pub fn name(self) -> &'static str {
        match self {
            IntTy::Int => "int",
            IntTy::U8 => "u8",
            IntTy::U16 => "u16",
            IntTy::I16 => "i16",
            IntTy::U32 => "u32",
            IntTy::I64 => "i64",
            IntTy::U64 => "u64",
        }
    }
    /// The smallest value, exact (`u64`'s largest does not fit an `i64`, so the bounds are `i128`).
    pub fn min(self) -> i128 {
        match self {
            IntTy::Int => i32::MIN as i128,
            IntTy::I16 => i16::MIN as i128,
            IntTy::I64 => i64::MIN as i128,
            _ => 0,
        }
    }
    pub fn max(self) -> i128 {
        match self {
            IntTy::Int => i32::MAX as i128,
            IntTy::U8 => u8::MAX as i128,
            IntTy::U16 => u16::MAX as i128,
            IntTy::I16 => i16::MAX as i128,
            IntTy::U32 => u32::MAX as i128,
            IntTy::I64 => i64::MAX as i128,
            IntTy::U64 => u64::MAX as i128,
        }
    }
    /// The width in bits.
    pub fn bits(self) -> u32 {
        match self {
            IntTy::U8 => 8,
            IntTy::U16 | IntTy::I16 => 16,
            IntTy::Int | IntTy::U32 => 32,
            IntTy::I64 | IntTy::U64 => 64,
        }
    }
    /// Whether a value of this type can be wider than an `f64` holds exactly (`[num.convert]`).
    pub fn past_f64(self) -> bool {
        self.bits() > 53
    }
    pub fn signed(self) -> bool {
        matches!(self, IntTy::Int | IntTy::I16 | IntTy::I64)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FloatTy {
    F64,
    F32,
}

/// How a function (or function type) fails. `Message` is the plain `fails`: a `String`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Fails {
    No,
    Message,
    Of(TyId),
}

impl Fails {
    pub fn can_fail(self) -> bool {
        self != Fails::No
    }
    /// The type a `fail(...)` argument or a `.failed` binder has.
    pub fn payload(self, string: TyId) -> Option<TyId> {
        match self {
            Fails::No => None,
            Fails::Message => Some(string),
            Fails::Of(t) => Some(t),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum TyKind {
    /// The type of an expression that already has a diagnostic; compatible with everything.
    Error,
    /// The type of `fail(...)`: fits wherever a value of any type is expected.
    Never,
    /// What a function that returns nothing returns, written `()`.
    Unit,
    Int(IntTy),
    Float(FloatTy),
    Bool,
    String,
    Char,
    Bytes,
    /// `vec2`, `vec3`, `vec4`: the size.
    Vec(u8),
    /// `vec2f`, `vec3f`, `vec4f`: the size; the components are `f32`.
    VecF(u8),
    List {
        elem: TyId,
        max: Option<u64>,
    },
    /// Key, value, and the most entries it may hold (`[decide.capacity]`).
    Map(TyId, TyId, Option<u64>),
    Set(TyId),
    Tuple(Vec<TyId>),
    Optional(TyId),
    Func {
        params: Vec<TyId>,
        ret: TyId,
        fails: Fails,
        /// `gpu (<P>) -> <R>`: the slot must lower to the GPU (`[decide.gpu]`). A `gpu` function
        /// goes where a plain one is wanted, and a plain one into a `gpu` place is checked there
        /// (`Checked::gpu_sites`); the two are interned apart so a place keeps what it declared.
        gpu: bool,
    },
    Record(DeclRef),
    /// `Value<T>`: the one generic record, the kit `view` package's (`[gen.functions-only]`), with its
    /// type argument. Its fields are the declaration's with the type parameter replaced.
    RecordOf(DeclRef, TyId),
    Enum(DeclRef),
    Union(DeclRef),
    /// A type parameter of a generic function, unique across the program.
    Param(u32),
    /// A kind of name a module declares with `name <Name>` (`[name.kind]`): nominal, like a record.
    NameKind(DeclRef),
    /// `<Name><T>`: a name of a kind that carries a type (`[typed.kind]`), a name of the kind too.
    TypedName(DeclRef, TyId),
    /// `<Name>.Value`: the value a read by an untyped name gives (`[typed.value]`).
    NameValue(DeclRef),
    /// The per-entry `<T>` of `[<Name><T>: <V>]` (`[typed.per-entry]`): the type of the entry's own
    /// key, fixed where the map is read. A type that holds it is complete as written.
    Entry(DeclRef),
    /// `f64 in <lo>...<hi>` or `int in <lo>...<hi>` (`[range.type]`): the bounds as `f64` bits, so
    /// the kind stays hashable. Only declarations, locals and function types hold one: an
    /// expression's type is its base (`[settle.range-arithmetic]`), and the checker keeps the
    /// range of the few that still have one beside it.
    Range {
        base: TyId,
        lo: u64,
        hi: u64,
    },
    /// The kit's workbench handle types (`[wb.handles]`): opaque, made only by the checker from a
    /// Program value, never constructed, compared or printed.
    Handle(Handle),
    /// `Path<T>`: a key path from a builder value to a place that reads as `T` (`[path.target]`),
    /// `T` ranged when the place is. At run time its address, a string.
    Path(TyId),
    /// `Control<R>`: a declared Control, `R` its Event input's record type (`[ui.names]`,
    /// `[gesture.send]`). At run time its name, a string.
    Control(TyId),
}

/// Which handle a `TyKind::Handle` is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Handle {
    /// A Program value in a place that takes a part (`.part(<part>)`).
    Part,
    /// `<part>.in.<port>`: an input of a part.
    In,
    /// `<part>.out.<port>`: an output of a part.
    Out,
    /// `<part>.frame.<frame>`: a frame or unit of a part.
    Frame,
    /// `<part>.view.<view>`: a view or panel of a part's `ui` block (`[wb.views]`).
    PartView,
    /// A view or panel of the `ui` block it is written in, named bare in the block's `page` (`[ui.page]`).
    Pane,
    /// `page.out.<control>`: a Control the page plays (`[wb.page-controls]`).
    PageOut,
    /// A field of a port's record: `Field<T>` carries the field's type, `Field` alone any field.
    Field(Option<TyId>),
    /// A constant of any type, erased (what `.set` stores); made only by giving a value to a place
    /// of this type.
    Value,
}

pub const ERROR: TyId = TyId(0);
pub const NEVER: TyId = TyId(1);
pub const UNIT: TyId = TyId(2);
pub const INT: TyId = TyId(3);
pub const U8: TyId = TyId(4);
pub const U16: TyId = TyId(5);
pub const I16: TyId = TyId(6);
pub const U32: TyId = TyId(7);
pub const F64: TyId = TyId(8);
pub const F32: TyId = TyId(9);
pub const BOOL: TyId = TyId(10);
pub const STRING: TyId = TyId(11);
pub const CHAR: TyId = TyId(12);
pub const BYTES: TyId = TyId(13);
pub const VEC2: TyId = TyId(14);
pub const VEC3: TyId = TyId(15);
pub const VEC4: TyId = TyId(16);
pub const VEC2F: TyId = TyId(17);
pub const VEC3F: TyId = TyId(18);
pub const VEC4F: TyId = TyId(19);
pub const I64: TyId = TyId(20);
pub const U64: TyId = TyId(21);

/// The interner. Ids index `kinds`.
pub struct Types {
    kinds: Vec<TyKind>,
    index: OrderedMap<TyKind, TyId>,
    names: OrderedMap<DeclRef, String>,
    param_names: Vec<String>,
}

impl Default for Types {
    fn default() -> Self {
        Types::new()
    }
}

impl Types {
    pub fn new() -> Types {
        let mut t = Types {
            kinds: Vec::new(),
            index: OrderedMap::new(),
            names: OrderedMap::new(),
            param_names: Vec::new(),
        };
        for k in [
            TyKind::Error,
            TyKind::Never,
            TyKind::Unit,
            TyKind::Int(IntTy::Int),
            TyKind::Int(IntTy::U8),
            TyKind::Int(IntTy::U16),
            TyKind::Int(IntTy::I16),
            TyKind::Int(IntTy::U32),
            TyKind::Float(FloatTy::F64),
            TyKind::Float(FloatTy::F32),
            TyKind::Bool,
            TyKind::String,
            TyKind::Char,
            TyKind::Bytes,
            TyKind::Vec(2),
            TyKind::Vec(3),
            TyKind::Vec(4),
            TyKind::VecF(2),
            TyKind::VecF(3),
            TyKind::VecF(4),
            TyKind::Int(IntTy::I64),
            TyKind::Int(IntTy::U64),
        ] {
            t.intern(k);
        }
        t
    }

    /// The id of an already interned kind.
    pub fn find(&self, kind: &TyKind) -> Option<TyId> {
        self.index.get(kind).copied()
    }

    pub fn intern(&mut self, kind: TyKind) -> TyId {
        if let Some(&id) = self.index.get(&kind) {
            return id;
        }
        let id = TyId(self.kinds.len() as u32);
        self.kinds.push(kind.clone());
        self.index.insert(kind, id);
        id
    }

    #[inline]
    pub fn kind(&self, id: TyId) -> &TyKind {
        self.kinds.get(id.0 as usize).unwrap_or(&TyKind::Error)
    }

    /// `T?`, or `None` when `inner` is already optional (an optional never nests).
    pub fn optional(&mut self, inner: TyId) -> Option<TyId> {
        if matches!(self.kind(inner), TyKind::Optional(_)) {
            return None;
        }
        Some(self.intern(TyKind::Optional(inner)))
    }
    pub fn list(&mut self, elem: TyId) -> TyId {
        self.intern(TyKind::List { elem, max: None })
    }
    pub fn map(&mut self, k: TyId, v: TyId) -> TyId {
        self.map_max(k, v, None)
    }
    pub fn map_max(&mut self, k: TyId, v: TyId, max: Option<u64>) -> TyId {
        self.intern(TyKind::Map(k, v, max))
    }
    pub fn set(&mut self, t: TyId) -> TyId {
        self.intern(TyKind::Set(t))
    }
    pub fn tuple(&mut self, items: Vec<TyId>) -> TyId {
        self.intern(TyKind::Tuple(items))
    }
    pub fn func(&mut self, params: Vec<TyId>, ret: TyId, fails: Fails) -> TyId {
        self.func_gpu(params, ret, fails, false)
    }
    pub fn func_gpu(&mut self, params: Vec<TyId>, ret: TyId, fails: Fails, gpu: bool) -> TyId {
        self.intern(TyKind::Func {
            params,
            ret,
            fails,
            gpu,
        })
    }
    /// Whether `t` is a `gpu (<P>) -> <R>` function type.
    pub fn is_gpu_func(&self, t: TyId) -> bool {
        matches!(self.kind(t), TyKind::Func { gpu: true, .. })
    }
    pub fn fresh_param(&mut self, name: &str) -> TyId {
        let n = self.param_names.len() as u32;
        self.param_names.push(name.to_string());
        self.intern(TyKind::Param(n))
    }
    pub fn name_nominal(&mut self, decl: DeclRef, name: &str) {
        self.names.insert(decl, name.to_string());
    }

    /// `<base> in <lo>...<hi>`.
    pub fn range(&mut self, base: TyId, lo: f64, hi: f64) -> TyId {
        self.intern(TyKind::Range {
            base,
            lo: lo.to_bits(),
            hi: hi.to_bits(),
        })
    }

    /// The base and bounds of a ranged type.
    pub fn range_of(&self, t: TyId) -> Option<(TyId, f64, f64)> {
        match self.kind(t) {
            TyKind::Range { base, lo, hi } => Some((*base, f64::from_bits(*lo), f64::from_bits(*hi))),
            _ => None,
        }
    }

    /// The type a ranged type stands for as a value: its base (`[range.subtype]`); any other type
    /// is itself.
    pub fn decay(&self, t: TyId) -> TyId {
        match self.kind(t) {
            TyKind::Range { base, .. } => *base,
            _ => t,
        }
    }

    pub fn is_error(&self, t: TyId) -> bool {
        t == ERROR
    }
    pub fn int_ty(&self, t: TyId) -> Option<IntTy> {
        match self.kind(t) {
            TyKind::Int(i) => Some(*i),
            _ => None,
        }
    }
    pub fn float_ty(&self, t: TyId) -> Option<FloatTy> {
        match self.kind(t) {
            TyKind::Float(f) => Some(*f),
            _ => None,
        }
    }
    pub fn is_numeric(&self, t: TyId) -> bool {
        matches!(self.kind(t), TyKind::Int(_) | TyKind::Float(_))
    }
    pub fn is_float(&self, t: TyId) -> bool {
        matches!(self.kind(t), TyKind::Float(_))
    }
    pub fn is_int(&self, t: TyId) -> bool {
        matches!(self.kind(t), TyKind::Int(_))
    }
    #[inline]
    pub fn optional_inner(&self, t: TyId) -> Option<TyId> {
        match self.kind(t) {
            TyKind::Optional(i) => Some(*i),
            _ => None,
        }
    }
    /// Whether any type parameter occurs inside `t`.
    pub fn has_param(&self, t: TyId) -> bool {
        self.any_param(t, &|_| true)
    }

    /// Whether a type parameter that `which` accepts occurs inside `t`.
    pub fn any_param(&self, t: TyId, which: &dyn Fn(TyId) -> bool) -> bool {
        match self.kind(t) {
            TyKind::Param(_) => which(t),
            TyKind::TypedName(_, x) => self.any_param(*x, which),
            TyKind::Handle(Handle::Field(Some(x))) | TyKind::Path(x) | TyKind::Control(x) | TyKind::RecordOf(_, x) => {
                self.any_param(*x, which)
            }
            TyKind::List { elem, .. } | TyKind::Set(elem) | TyKind::Optional(elem) => self.any_param(*elem, which),
            TyKind::Map(k, v, _) => self.any_param(*k, which) || self.any_param(*v, which),
            TyKind::Tuple(items) => items.iter().any(|i| self.any_param(*i, which)),
            TyKind::Func { params, ret, fails, .. } => {
                params.iter().any(|p| self.any_param(*p, which))
                    || self.any_param(*ret, which)
                    || matches!(fails, Fails::Of(f) if self.any_param(*f, which))
            }
            _ => false,
        }
    }

    /// `t` with every type parameter replaced by `with`: a field type of a generic record, whose one
    /// parameter is the only one its fields may hold, read at a type argument.
    pub fn replace_params(&mut self, t: TyId, with: TyId) -> TyId {
        let k = self.kind(t).clone();
        match k {
            TyKind::Param(_) => with,
            TyKind::List { elem, max } => {
                let e = self.replace_params(elem, with);
                self.intern(TyKind::List { elem: e, max })
            }
            TyKind::Set(e) => {
                let e = self.replace_params(e, with);
                self.set(e)
            }
            TyKind::Optional(e) => {
                let e = self.replace_params(e, with);
                self.optional(e).unwrap_or(e)
            }
            TyKind::Map(a, b, max) => {
                let (a, b) = (self.replace_params(a, with), self.replace_params(b, with));
                self.map_max(a, b, max)
            }
            TyKind::Tuple(items) => {
                let items = items.iter().map(|i| self.replace_params(*i, with)).collect();
                self.tuple(items)
            }
            TyKind::Path(x) => {
                let x = self.replace_params(x, with);
                self.intern(TyKind::Path(x))
            }
            TyKind::Func {
                params,
                ret,
                fails,
                gpu,
            } => {
                let params = params.iter().map(|p| self.replace_params(*p, with)).collect();
                let ret = self.replace_params(ret, with);
                self.func_gpu(params, ret, fails, gpu)
            }
            _ => t,
        }
    }

    /// `t` with the per-entry `<T>` of kind `d` replaced by `with`.
    pub fn subst_entry(&mut self, t: TyId, d: DeclRef, with: TyId) -> TyId {
        let k = self.kind(t).clone();
        match k {
            TyKind::Entry(e) if e == d => with,
            TyKind::List { elem, max } => {
                let e = self.subst_entry(elem, d, with);
                self.intern(TyKind::List { elem: e, max })
            }
            TyKind::Set(e) => {
                let e = self.subst_entry(e, d, with);
                self.set(e)
            }
            TyKind::Optional(e) => {
                let e = self.subst_entry(e, d, with);
                self.intern(TyKind::Optional(e))
            }
            TyKind::Map(a, b, max) => {
                let (a, b) = (self.subst_entry(a, d, with), self.subst_entry(b, d, with));
                self.map_max(a, b, max)
            }
            TyKind::Tuple(items) => {
                let items = items.iter().map(|i| self.subst_entry(*i, d, with)).collect();
                self.tuple(items)
            }
            TyKind::Func {
                params,
                ret,
                fails,
                gpu,
            } => {
                // A parameter that holds the per-entry `<T>` (a `Bag`) is complete as written:
                // its `<T>` is its own entries', never this read's (`[typed.per-entry]`).
                let ret = self.subst_entry(ret, d, with);
                self.func_gpu(params, ret, fails, gpu)
            }
            _ => t,
        }
    }

    /// The kind whose `<Name><p>` appears in `t`, for a function's own type parameter `p`.
    pub fn typed_name_of(&self, t: TyId, p: TyId) -> Option<DeclRef> {
        match self.kind(t) {
            TyKind::TypedName(d, x) if *x == p => Some(*d),
            TyKind::List { elem, .. } | TyKind::Set(elem) | TyKind::Optional(elem) => self.typed_name_of(*elem, p),
            TyKind::Map(a, b, _) => self.typed_name_of(*a, p).or_else(|| self.typed_name_of(*b, p)),
            TyKind::Tuple(items) => items.iter().find_map(|i| self.typed_name_of(*i, p)),
            _ => None,
        }
    }

    /// Whether `t` holds the per-entry `<T>` of kind `d`.
    pub fn has_entry(&self, t: TyId, d: DeclRef) -> bool {
        match self.kind(t) {
            TyKind::Entry(e) => *e == d,
            TyKind::List { elem, .. } | TyKind::Set(elem) | TyKind::Optional(elem) => self.has_entry(*elem, d),
            TyKind::Map(a, b, _) => self.has_entry(*a, d) || self.has_entry(*b, d),
            TyKind::Tuple(items) => items.iter().any(|i| self.has_entry(*i, d)),
            TyKind::Func { params, ret, .. } => params.iter().any(|p| self.has_entry(*p, d)) || self.has_entry(*ret, d),
            _ => false,
        }
    }

    /// The type as source writes it.
    pub fn show(&self, t: TyId) -> String {
        match self.kind(t) {
            TyKind::Error => "<error>".into(),
            TyKind::Never => "<never>".into(),
            TyKind::Unit => "()".into(),
            TyKind::Int(i) => i.name().into(),
            TyKind::Float(FloatTy::F64) => "f64".into(),
            TyKind::Float(FloatTy::F32) => "f32".into(),
            TyKind::Bool => "bool".into(),
            TyKind::String => "String".into(),
            TyKind::Char => "Char".into(),
            TyKind::Bytes => "Bytes".into(),
            TyKind::Vec(n) => format!("vec{n}"),
            TyKind::VecF(n) => format!("vec{n}f"),
            TyKind::List { elem, max: None } => format!("[{}]", self.show(*elem)),
            TyKind::List { elem, max: Some(m) } => format!("[{} max {m}]", self.show(*elem)),
            TyKind::Map(k, v, None) => format!("[{}: {}]", self.show(*k), self.show(*v)),
            TyKind::Map(k, v, Some(m)) => format!("[{}: {} max {m}]", self.show(*k), self.show(*v)),
            TyKind::Set(e) => format!("Set<{}>", self.show(*e)),
            TyKind::Tuple(items) => {
                let parts: Vec<String> = items.iter().map(|i| self.show(*i)).collect();
                format!("({})", parts.join(", "))
            }
            // `(int) -> int?` returns an optional; an optional function keeps its parentheses.
            TyKind::Optional(i) if matches!(self.kind(*i), TyKind::Func { .. }) => format!("({})?", self.show(*i)),
            TyKind::Optional(i) => format!("{}?", self.show(*i)),
            TyKind::Func {
                params,
                ret,
                fails,
                gpu,
            } => {
                let parts: Vec<String> = params.iter().map(|i| self.show(*i)).collect();
                let tail = match fails {
                    Fails::No => String::new(),
                    Fails::Message => " fails".into(),
                    Fails::Of(e) => format!(" fails {}", self.show(*e)),
                };
                format!(
                    "{}({}) -> {}{tail}",
                    if *gpu { "gpu " } else { "" },
                    parts.join(", "),
                    self.show(*ret)
                )
            }
            TyKind::Record(d) | TyKind::Enum(d) | TyKind::Union(d) | TyKind::NameKind(d) => {
                self.names.get(d).cloned().unwrap_or_else(|| "<type>".into())
            }
            TyKind::Param(n) => self.param_names.get(*n as usize).cloned().unwrap_or_else(|| "T".into()),
            TyKind::TypedName(d, x) => format!(
                "{}<{}>",
                self.names.get(d).cloned().unwrap_or_else(|| "<type>".into()),
                match self.kind(*x) {
                    TyKind::Entry(_) => "T".to_string(),
                    _ => self.show(*x),
                }
            ),
            TyKind::NameValue(d) => format!(
                "{}.Value",
                self.names.get(d).cloned().unwrap_or_else(|| "<type>".into())
            ),
            TyKind::Entry(_) => "T".into(),
            TyKind::Path(x) => format!("Path<{}>", self.show(*x)),
            TyKind::Control(x) => format!("Control<{}>", self.show(*x)),
            TyKind::RecordOf(d, x) => format!(
                "{}<{}>",
                self.names.get(d).cloned().unwrap_or_else(|| "<type>".into()),
                self.show(*x)
            ),
            TyKind::Handle(h) => match h {
                Handle::Part => "Part".into(),
                Handle::In => "In".into(),
                Handle::Out => "Out".into(),
                Handle::Frame => "Frame".into(),
                Handle::PartView => "PartView".into(),
                Handle::Pane => "Pane".into(),
                Handle::PageOut => "PageOut".into(),
                Handle::Value => "Value".into(),
                Handle::Field(None) => "Field".into(),
                Handle::Field(Some(x)) => format!("Field<{}>", self.show(*x)),
            },
            TyKind::Range { base, lo, hi } => {
                let whole = self.is_int(*base);
                let n = |bits: u64| {
                    let v = f64::from_bits(bits);
                    if whole || v.fract() == 0.0 {
                        format!("{}", v as i64)
                    } else {
                        format!("{v}")
                    }
                };
                format!("{} in {}...{}", self.show(*base), n(*lo), n(*hi))
            }
        }
    }
}
