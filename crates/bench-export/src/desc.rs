//! A state type as a static C table of type descriptors (`c/hash.h`: `bh_desc`), read by the walker in
//! `c/hash.c` and by the JSON codec in `c/json.c`.
//!
//! The table is made from what bench-lir lays out, not from the checked types: each node is a *place*
//! (a type and where its bytes lie, the layout function's `Shape`), so the C walker needs no layout
//! rules of its own. The one thing taken from the checker is the schema header every canonical form
//! opens with (`bench_rt::binary::schema`), embedded as bytes. A pointer's target (a list's item, a
//! map's entry, a box's contents) is one node however often the type is met, which is also what ends a
//! recursive type. Nodes and child lists are shared when equal, so the table stays small.
//!
//! The JSON codec reads a type's *names* from the same table: every node carries its type as the
//! checker shows it (the error path N012 words with), a record its field names, a union its case names
//! and each case its field names, an enum its member names. The checked type is followed from the root
//! through its declaration and its structural parts, so a field of a name kind is shown as the name,
//! not as the `String` it lowers to. What the checker has no name for the IR shows: a name kind or
//! typed name met inside a pointer target's own type shows as its lowered form (a `[Voice]`'s item is
//! shown `String`), which JSON reads the same either way but words a refusal differently.
//!
//! The reader's other knowledge comes from the checked type too: a ranged number's bounds, a list's,
//! set's or map's `max`, a set as its own kind, and the constant default of each record field (the
//! JSON text of the value the host ran it to, [`describe_with`]). The hash reads none of them.

use bench_check::{Checked, DeclInfo, TyId, TyKind};
use bench_ir::{Case, FloatTy, IntTy, Ty, TypeId, TypeTable};
use bench_lir::Shape;
use bench_lir::layout::{MAP_HEADER, box_contents, entry_layout, is_boxed, layout};
use bench_lir::{align_up, lir::Mem};
use std::collections::HashMap;
use std::fmt::Write;

/// A node's kind: the `BH_*` of `c/hash.h`, in the same order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
#[repr(u8)]
pub enum Kind {
    #[default]
    Unit,
    Int,
    Bool,
    Char,
    F64,
    F32,
    Enum,
    Str,
    Bytes,
    Seq,
    /// A record: a sequence with field names (`off` is the base of its `n` names in the names table).
    Record,
    Opt,
    Union,
    Box,
    List,
    Map,
    IntX,
    /// A set: a list to the walker, a collection of distinct members to the JSON reader.
    Set,
}

impl Kind {
    fn c_name(self) -> &'static str {
        match self {
            Kind::Unit => "BH_UNIT",
            Kind::Int => "BH_INT",
            Kind::Bool => "BH_BOOL",
            Kind::Char => "BH_CHAR",
            Kind::F64 => "BH_F64",
            Kind::F32 => "BH_F32",
            Kind::Enum => "BH_ENUM",
            Kind::Str => "BH_STR",
            Kind::Bytes => "BH_BYTES",
            Kind::Seq => "BH_SEQ",
            Kind::Record => "BH_RECORD",
            Kind::Opt => "BH_OPT",
            Kind::Union => "BH_UNION",
            Kind::Box => "BH_BOX",
            Kind::List => "BH_LIST",
            Kind::Map => "BH_MAP",
            Kind::IntX => "BH_INTX",
            Kind::Set => "BH_SET",
        }
    }
}

/// One entry of the table (`bh_node`); what `off`, `a`, `b`, `n` and `w` mean per kind is in `c/hash.h`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Node {
    pub kind: Kind,
    pub w: u8,
    pub n: u16,
    pub off: u32,
    pub a: u32,
    pub b: u32,
    /// A list's, set's or map's `max` plus one (0: none), kept beside the node in `Desc::limits`; not a
    /// column of the C node.
    pub max: u32,
}

/// One union's names: the case names, each case's field names, and each field's checked type.
type UnionNames = (Vec<String>, Vec<Vec<String>>, Vec<Vec<Option<TyId>>>);

/// Why a type has no descriptor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DescError(pub String);

impl std::fmt::Display for DescError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for DescError {}

fn err<T>(what: impl Into<String>) -> Result<T, DescError> {
    Err(DescError(what.into()))
}

/// The error itself, for the `ok_or_else` and `map_err` sites.
fn de(what: impl Into<String>) -> DescError {
    DescError(what.into())
}

/// The table of one type.
#[derive(Clone, Debug)]
pub struct Desc {
    pub nodes: Vec<Node>,
    pub kids: Vec<u32>,
    /// Each node's value size in memory as the layout function gives it, beside `nodes` (what a
    /// reader reserves for the value).
    pub sizes: Vec<u32>,
    /// Each node's type as the checker shows it, an index into `names`, beside `nodes`.
    pub tynames: Vec<u32>,
    /// The names the table carries: type shows, and field, case and enum-member names in the runs
    /// the nodes point at.
    pub names: Vec<String>,
    /// Per node: 0 when the node is not an `out <port> = <path>` field, else 1 + an index into
    /// `paths`.
    pub derived: Vec<u32>,
    /// The derived fields' paths as absolute node indices, each ending in `u32::MAX`; an empty path
    /// (a step that is not a record) reads as nothing, as `walk_path` does.
    pub paths: Vec<u32>,
    /// Per node: a list's, set's or map's `max` plus one, 0 when it has none (or one no count reaches).
    pub limits: Vec<u32>,
    /// The bounds of the ranged numbers: a node of kind int, f64 or f32 names its range as `a` = 1 + an
    /// index here.
    pub ranges: Vec<Range>,
    /// The constant defaults of the record fields JSON may leave out, per record node (`b` = 1 + an
    /// index here): `(field index, the default's JSON text as an index into `names`)` pairs, then
    /// `u32::MAX`.
    pub defaults: Vec<u32>,
    /// `"BNV"`, the format's version and the type's schema.
    pub head: Vec<u8>,
    pub root: u32,
}

/// A ranged number's bounds (the checker's `lo` and `hi` as `f64` bits) and the range as the checker
/// shows it (an index into `names`), for the reader's refusal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Range {
    pub lo: u64,
    pub hi: u64,
    pub show: u32,
}

/// Runs a field's default expression, as the host that holds the built program does; `Err` when it
/// cannot (the field then has no default in the table, and a text that leaves it out is refused).
pub type DefaultFn<'a> =
    dyn FnMut(bench_check::DeclRef, bench_syntax::ast::ExprId) -> Result<bench_rt::Val, String> + 'a;

/// The descriptor of the state type `ir_ty` of `types`, whose checked type is `ck_ty` (the schema).
pub fn describe(ck: &Checked, ck_ty: TyId, types: &TypeTable, ir_ty: TypeId) -> Result<Desc, DescError> {
    describe_with(ck, ck_ty, types, ir_ty, &mut |_, _| {
        Err("no host to run a default".into())
    })
}

/// [`describe`] with the host's way of running a field's default: a record field JSON may leave out
/// carries its default's JSON text in the table when `defaults` runs it, as bench-rt's reader does
/// for the built program, and has none (the C reader refuses a text that leaves it out) when it does
/// not.
pub fn describe_with(
    ck: &Checked,
    ck_ty: TyId,
    types: &TypeTable,
    ir_ty: TypeId,
    defaults: &mut DefaultFn,
) -> Result<Desc, DescError> {
    describe_inner(ck, ck_ty, types, ir_ty, defaults, false)
}

/// The descriptor of a Program's builder record, for the session's reader of `<p>_builder`: the builder's
/// hidden parts (which come after its declared fields and are no field) are left out, and so are the
/// fields the table cannot describe -- a function value the Program was built with, or a record that
/// holds one -- as the header's C record leaves them out; the readers align a record's fields with
/// the table's by name. The head carries no schema when the builder's type has a field the schema
/// cannot hold: the builder's table is read only by the session's readers, never hashed or encoded.
/// Not a state's: the hash and the JSON codec never see a builder.
pub fn describe_builder(ck: &Checked, ck_ty: TyId, types: &TypeTable, ir_ty: TypeId) -> Result<Desc, DescError> {
    describe_inner(
        ck,
        ck_ty,
        types,
        ir_ty,
        &mut |_, _| Err("no host to run a default".into()),
        true,
    )
}

fn describe_inner(
    ck: &Checked,
    ck_ty: TyId,
    types: &TypeTable,
    ir_ty: TypeId,
    defaults: &mut DefaultFn,
    hidden_ok: bool,
) -> Result<Desc, DescError> {
    let mut head = b"BNV".to_vec();
    head.push(bench_rt::binary::VERSION);
    match bench_rt::binary::schema(ck, ck_ty) {
        Ok(s) => head.extend(s),
        // A builder's type can hold a function value, which the schema cannot hold; the builder's
        // table is read only by the session's readers, so it carries no schema then.
        Err(_) if hidden_ok => {}
        Err(e) => return Err(DescError(e)),
    }
    let mut b = Builder {
        ck,
        types,
        d: Desc {
            nodes: Vec::new(),
            kids: Vec::new(),
            sizes: Vec::new(),
            tynames: Vec::new(),
            names: Vec::new(),
            derived: Vec::new(),
            paths: Vec::new(),
            limits: Vec::new(),
            ranges: Vec::new(),
            defaults: Vec::new(),
            head,
            root: 0,
        },
        run_default: defaults,
        default_at: HashMap::new(),
        node_at: HashMap::new(),
        kids_at: HashMap::new(),
        show_at: HashMap::new(),
        targets: HashMap::new(),
        hidden_ok,
        root_ty: ir_ty,
    };
    let l = layout(types, ir_ty).map_err(|e| DescError(format!("the state's type has no layout: {e:?}")))?;
    let (n, show, size) = b.node(ir_ty, &l.shape, Some(ck_ty), Some(l.size))?;
    b.d.root = b.add(n, &show, size);
    Ok(b.d)
}

struct Builder<'a, 'f> {
    ck: &'a Checked,
    types: &'a TypeTable,
    d: Desc,
    run_default: &'a mut DefaultFn<'f>,
    /// A field default's JSON text (an index into `d.names`, or none) by the declaration and the
    /// expression, so a record met twice runs its defaults once.
    default_at: HashMap<(bench_check::DeclRef, bench_syntax::ast::ExprId), Option<u32>>,
    node_at: HashMap<(Node, u32, u32), u32>,
    kids_at: HashMap<Vec<u32>, u32>,
    show_at: HashMap<String, u32>,
    /// A pointer's target by the pointee type and the checked type it was met as: the index of its
    /// item or contents node, or of a map's key and value pair in `kids`. Reserved before the target
    /// is built, so a type that reaches itself finds its own index. Two name kinds lowering to one IR
    /// type are two targets, each shown as its own.
    targets: HashMap<(TypeId, TyId), u32>,
    /// A record's laid-out parts past its declared fields are left out, not refused (a builder's).
    hidden_ok: bool,
    /// The described type itself: a builder leaves out a field the table cannot describe only at
    /// its root record, the one that becomes the C record; a record inside it stands complete or
    /// the field holding it is left out whole, as the header's C record leaves it out.
    root_ty: TypeId,
}

impl<'a> Builder<'a, '_> {
    /// A finished node with its type's show and size, shared with an equal one.
    fn add(&mut self, n: Node, show: &str, size: u32) -> u32 {
        let s = self.show(show);
        let key = (n, s, size);
        if let Some(i) = self.node_at.get(&key) {
            return *i;
        }
        let i = self.d.nodes.len() as u32;
        self.d.nodes.push(n);
        self.d.sizes.push(size);
        self.d.tynames.push(s);
        self.d.derived.push(0);
        self.d.limits.push(n.max);
        self.node_at.insert(key, i);
        i
    }

    /// A node kept beside its equals: a derived field's own node, which the table marks (and the
    /// writer computes) while an equal node of another record is an ordinary field.
    fn add_raw(&mut self, n: Node, show: &str, size: u32) -> u32 {
        let s = self.show(show);
        let i = self.d.nodes.len() as u32;
        self.d.nodes.push(n);
        self.d.sizes.push(size);
        self.d.tynames.push(s);
        self.d.derived.push(0);
        self.d.limits.push(n.max);
        i
    }

    /// A type show in the names table, shared with an equal one.
    fn show(&mut self, s: &str) -> u32 {
        if let Some(i) = self.show_at.get(s) {
            return *i;
        }
        let i = self.d.names.len() as u32;
        self.d.names.push(s.to_string());
        self.show_at.insert(s.to_string(), i);
        i
    }

    /// A run of names (a record's fields, a union's cases, an enum's members) appended as they stand:
    /// the nodes point at a base and a count, so a run is contiguous even when a name repeats.
    fn names_base(&mut self, names: &[String]) -> Result<u32, DescError> {
        let base = self.d.names.len();
        if base + names.len() > u16::MAX as usize {
            return err("a type with more names than the table's runs reach");
        }
        for name in names {
            self.d.names.push(name.clone());
        }
        Ok(base as u32)
    }

    /// A list of child indices in `kids`, shared with an equal one.
    fn list(&mut self, items: &[u32]) -> u32 {
        if let Some(i) = self.kids_at.get(items) {
            return *i;
        }
        let i = self.d.kids.len() as u32;
        self.d.kids.extend_from_slice(items);
        self.kids_at.insert(items.to_vec(), i);
        i
    }

    /// The size of a type's value in memory, as the layout function gives it.
    fn size_of(&self, ty: TypeId) -> Result<u32, DescError> {
        Ok(layout(self.types, ty).map_err(|e| DescError(format!("{e:?}")))?.size)
    }

    /// The field signatures of a record declaration, in declaration order.
    fn record_fields(&self, decl: bench_check::DeclRef) -> Result<&'a [bench_check::FieldSig], DescError> {
        match self.ck.decl(decl) {
            Some(DeclInfo::Record { fields }) => Ok(fields),
            _ => err("a record declaration has no fields to read"),
        }
    }

    /// The node for a value of `ty` laid out as `shape`, with its type's show and its size in memory
    /// (`size`, or the layout's when `None`; a box's contents carry the contents' size, not the
    /// pointer's). `ck` is the checked type it was lowered from: its show is the node's type name,
    /// and its kind gives each child's checked type. Not added to the table; `add` does that.
    fn node(
        &mut self,
        ty: TypeId,
        shape: &Shape,
        ck: Option<TyId>,
        size: Option<u32>,
    ) -> Result<(Node, String, u32), DescError> {
        // a ranged number is its base type with bounds: the base is the node's type, as bench-rt's
        // reader reads the base first and checks the range after
        let (ck, range) = match ck {
            Some(c) => match self.ck.types.kind(c) {
                TyKind::Range { base, lo, hi } => (Some(*base), Some((c, *lo, *hi))),
                _ => (Some(c), None),
            },
            None => (None, None),
        };
        let t = self
            .types
            .get(ty)
            .ok_or_else(|| DescError(format!("no type #{}", ty.0)))?;
        let show = match ck {
            Some(c) => self.ck.types.show(c),
            None => ir_show(self.types, t),
        };
        let size = match size {
            Some(s) => s,
            None => self.size_of(ty)?,
        };
        let n = match (t, shape) {
            (
                _,
                Shape::Pointer {
                    offset, ty: pointee, ..
                },
            ) => self.pointer(*pointee, *offset, ck)?,
            (Ty::Int(i), Shape::Scalar { offset, mem, .. }) => Node {
                // `n` is the signed flag the JSON reader ranges a number by; the hash ignores it.
                n: u16::from(i.signed()),
                a: self.range_at(range),
                ..scalar(Kind::Int, *offset, *mem)
            },
            (Ty::Bool, Shape::Scalar { offset, mem, .. }) => scalar(Kind::Bool, *offset, *mem),
            (Ty::Char, Shape::Scalar { offset, mem, .. }) => scalar(Kind::Char, *offset, *mem),
            (Ty::Enum { members, .. }, Shape::Scalar { offset, mem, .. }) => Node {
                // `n` the members' count, `b` the base of their names (the hash reads `w` at `off`)
                n: u16::try_from(members.len()).map_err(|_| de("too many enum members"))?,
                b: self.names_base(members)?,
                ..scalar(Kind::Enum, *offset, *mem)
            },
            (Ty::Float(f), Shape::Scalar { offset, mem, .. }) => {
                let kind = if *f == FloatTy::F32 { Kind::F32 } else { Kind::F64 };
                Node {
                    a: self.range_at(range),
                    ..scalar(kind, *offset, *mem)
                }
            }
            (Ty::Unit, _) => Node::default(),
            (Ty::Vec(v), Shape::Fields(parts)) => {
                let kind = if v.of == FloatTy::F32 { Kind::F32 } else { Kind::F64 };
                let part_show = if v.of == FloatTy::F32 { "f32" } else { "f64" };
                let mut ids = Vec::new();
                for p in parts.iter().take(v.n as usize) {
                    let Shape::Scalar { offset, mem, .. } = p else {
                        return err("a vector part that is not a scalar");
                    };
                    ids.push(self.add(scalar(kind, *offset, *mem), part_show, mem.bytes()));
                }
                Node {
                    kind: Kind::Seq,
                    n: u16::from(v.n),
                    a: self.list(&ids),
                    ..Node::default()
                }
            }
            (Ty::Tuple(items), Shape::Fields(parts)) => {
                let pairs: Vec<(TypeId, &Shape)> = items.iter().copied().zip(parts).collect();
                let cks: Vec<Option<TyId>> = match ck {
                    Some(c) => match self.ck.types.kind(c) {
                        TyKind::Tuple(ts) if ts.len() == pairs.len() => ts.iter().copied().map(Some).collect(),
                        _ => vec![None; pairs.len()],
                    },
                    None => vec![None; pairs.len()],
                };
                self.seq(&pairs, &cks)?
            }
            (Ty::Record { fields, decl, .. }, Shape::Fields(parts)) => {
                // a held Param's reference slot comes after the fields and is not one; so are a
                // builder's hidden parts, which JSON makes no Program to fill
                let sigs = self.record_fields(*decl)?;
                let mut names: Vec<String> = Vec::new();
                let mut ids = Vec::new();
                let mut derived_at: Vec<(u32, Vec<u32>)> = Vec::new();
                let mut with_default: Vec<(u32, u32)> = Vec::new();
                for (at, (f, p)) in fields.iter().zip(parts).enumerate() {
                    let Some(sig) = sigs.get(at) else {
                        if self.hidden_ok {
                            break;
                        }
                        return err("a record with more laid-out parts than declared fields");
                    };
                    // At the builder's root record, a field the table cannot describe is left out,
                    // as the header's C record leaves out the fields with no C form; the readers
                    // align a record's fields with the table's by name. Inside the record, a field
                    // that fails takes the whole field holding it down.
                    let (n, show, size) = match self.node(f.ty, p, Some(sig.ty), None) {
                        Ok(built) => built,
                        Err(_) if self.hidden_ok && ty == self.root_ty => continue,
                        Err(e) => return Err(e),
                    };
                    let id = match &sig.derived {
                        Some(_) => self.add_raw(n, &show, size),
                        None => self.add(n, &show, size),
                    };
                    if let Some(path) = &sig.derived {
                        derived_at.push((id, path.clone()));
                    } else if let Some(text) = self.default_text(*decl, sig) {
                        with_default.push((ids.len() as u32, text));
                    }
                    ids.push(id);
                    names.push(sig.name.clone());
                }
                self.derived_paths(&ids, &derived_at)?;
                // a held Param's reference slot (what the param table is found from): the record
                // node's `w`, which no record uses otherwise
                let ref_at = match (self.types.is_param_record(ty), parts.last()) {
                    (true, Some(Shape::Scalar { offset, .. })) => u8::try_from(*offset).ok().filter(|o| *o > 0),
                    _ => None,
                };
                Node {
                    kind: Kind::Record,
                    w: ref_at.unwrap_or(0),
                    n: u16::try_from(ids.len()).map_err(|_| de("a record of more than 65,535 fields"))?,
                    off: self.names_base(&names)?,
                    a: self.list(&ids),
                    b: self.defaults_of(&with_default),
                    ..Node::default()
                }
            }
            (Ty::Opt(inner), Shape::Opt { offset, inner: s, .. }) => {
                let ck_in = match ck {
                    Some(c) => match self.ck.types.kind(c) {
                        TyKind::Optional(i) => Some(*i),
                        _ => None,
                    },
                    None => None,
                };
                let (n, show, size) = self.node(*inner, s, ck_in, None)?;
                Node {
                    kind: Kind::Opt,
                    off: *offset,
                    a: self.add(n, &show, size),
                    ..Node::default()
                }
            }
            (
                Ty::Union { cases, decl, .. },
                Shape::Union {
                    offset,
                    mem,
                    cases: shapes,
                    ..
                },
            ) => self.union(cases, *decl, shapes, *offset, *mem, t.is_name_value(), ck, size)?,
            (Ty::Closures { .. }, _) => return err("a closure union has no canonical form"),
            _ => return err(format!("a value of type #{} does not match its layout", ty.0)),
        };
        Ok((n, show, size))
    }

    /// The index (plus one) of a range's bounds in `ranges`, shared with an equal one; 0 for none.
    fn range_at(&mut self, range: Option<(TyId, u64, u64)>) -> u32 {
        let Some((ty, lo, hi)) = range else {
            return 0;
        };
        let show = self.ck.types.show(ty);
        let show = self.show(&show);
        let r = Range { lo, hi, show };
        match self.d.ranges.iter().position(|x| *x == r) {
            Some(i) => i as u32 + 1,
            None => {
                self.d.ranges.push(r);
                self.d.ranges.len() as u32
            }
        }
    }

    /// A field default's JSON text as an index into `names`, run through the host once per default;
    /// `None` for a field with no default, and `Some(u32::MAX)` for one the host cannot run or whose
    /// value has no JSON form (a name): the table says the field has one, so the reader can say so.
    fn default_text(&mut self, decl: bench_check::DeclRef, sig: &bench_check::FieldSig) -> Option<u32> {
        let e = sig.default?;
        if let Some(t) = self.default_at.get(&(decl, e)) {
            return *t;
        }
        let text = (self.run_default)(decl, e)
            .and_then(|v| bench_rt::json::val_to_json(self.ck, sig.ty, &v))
            .ok()
            .map(|j| wb_base::json::canonical(&j));
        let at = Some(match text {
            Some(t) => {
                let i = self.d.names.len() as u32;
                self.d.names.push(t);
                i
            }
            None => u32::MAX,
        });
        self.default_at.insert((decl, e), at);
        at
    }

    /// A record's defaults as its `b`: 1 + the start of its `(field, text)` pairs in `defaults`, 0 when
    /// no field has one the host could run.
    fn defaults_of(&mut self, found: &[(u32, u32)]) -> u32 {
        if found.is_empty() {
            return 0;
        }
        let at = self.d.defaults.len() as u32;
        for (field, text) in found {
            self.d.defaults.push(*field);
            self.d.defaults.push(*text);
        }
        self.d.defaults.push(u32::MAX);
        at + 1
    }

    /// Each derived field's path of field indexes resolved to node indices in `paths`, after the
    /// record's children are known. A step that is not a record (or is out of range) leaves the path
    /// empty, which reads as nothing, as `walk_path` returns `Val::None`.
    fn derived_paths(&mut self, ids: &[u32], derived_at: &[(u32, Vec<u32>)]) -> Result<(), DescError> {
        for (id, path) in derived_at {
            let base = self.d.paths.len();
            let mut steps: Vec<u32> = Vec::new();
            let mut kids: &[u32] = ids;
            let mut bad = false;
            for (j, step) in path.iter().enumerate() {
                match kids.get(*step as usize) {
                    Some(&child) => {
                        steps.push(child);
                        if j + 1 < path.len() {
                            let cn = &self.d.nodes[child as usize];
                            if cn.kind != Kind::Record {
                                bad = true;
                                break;
                            }
                            let end = (cn.a + u32::from(cn.n)) as usize;
                            kids = &self.d.kids[cn.a as usize..end.min(self.d.kids.len())];
                        }
                    }
                    None => {
                        bad = true;
                        break;
                    }
                }
            }
            if !bad {
                self.d.paths.extend_from_slice(&steps);
            }
            self.d.paths.push(u32::MAX);
            self.d.derived[*id as usize] = base as u32 + 1;
        }
        Ok(())
    }

    fn seq(&mut self, parts: &[(TypeId, &Shape)], cks: &[Option<TyId>]) -> Result<Node, DescError> {
        let mut ids = Vec::new();
        for ((t, s), ck) in parts.iter().zip(cks) {
            let (n, show, size) = self.node(*t, s, *ck, None)?;
            ids.push(self.add(n, &show, size));
        }
        Ok(Node {
            kind: Kind::Seq,
            n: u16::try_from(ids.len()).or_else(|_| err("a sequence of more than 65,535 parts"))?,
            a: self.list(&ids),
            ..Node::default()
        })
    }

    /// A union: each case's fields as one record node, and the case list as `[1, the record node]`
    /// (the hash walks a case's children however they are listed; the JSON writes a case as its name
    /// and the record's fields, and a case with no fields as its name alone). `size` is the union's,
    /// which stands in for a case record's own size, never reserved on its own.
    #[allow(clippy::too_many_arguments)]
    fn union(
        &mut self,
        cases: &[Case],
        decl: bench_check::DeclRef,
        shapes: &[Vec<Shape>],
        off: u32,
        mem: Mem,
        dynamic: bool,
        ck: Option<TyId>,
        size: u32,
    ) -> Result<Node, DescError> {
        let ncases = cases.len();
        // Case and field names, and each field's checked type: the declaration's for a declared union,
        // the IR's for a name's value (whose declaration is the name kind's, which the checker holds
        // no cases for). The IR and the declaration list the cases in the same order.
        let (case_names, field_names, field_cks): UnionNames;
        match self.ck.decl(decl) {
            Some(DeclInfo::Union { cases: sigs }) if sigs.len() == ncases => {
                case_names = sigs.iter().map(|c| c.name.clone()).collect();
                field_names = sigs
                    .iter()
                    .map(|c| c.fields.iter().map(|f| f.name.clone()).collect())
                    .collect();
                field_cks = sigs
                    .iter()
                    .map(|c| c.fields.iter().map(|f| Some(f.ty)).collect())
                    .collect();
            }
            _ if dynamic => {
                case_names = cases.iter().map(|c| c.name.clone()).collect();
                field_names = cases
                    .iter()
                    .map(|c| c.fields.iter().map(|f| f.name.clone()).collect())
                    .collect();
                field_cks = cases.iter().map(|c| vec![None; c.fields.len()]).collect();
            }
            _ => return err("a union declaration has no cases to read"),
        }
        let case_defaults: Vec<Vec<Option<u32>>> = match self.ck.decl(decl) {
            Some(DeclInfo::Union { cases: sigs }) if sigs.len() == ncases => sigs
                .iter()
                .map(|c| c.fields.iter().map(|f| self.default_text(decl, f)).collect())
                .collect(),
            _ => cases.iter().map(|c| vec![None; c.fields.len()]).collect(),
        };
        let names_base = self.names_base(&case_names)?;
        let union_show = match ck {
            Some(c) => self.ck.types.show(c),
            None => ir_show(
                self.types,
                &Ty::Union {
                    decl,
                    name: String::new(),
                    cases: cases.to_vec(),
                },
            ),
        };
        // the table of case lists, then each list as [count, the case's record node]
        let table = self.d.kids.len() as u32;
        self.d.kids.extend(std::iter::repeat_n(0, ncases));
        for (i, (c, shape)) in cases.iter().zip(shapes).enumerate() {
            let mut ids = Vec::new();
            let mut fields: Vec<String> = Vec::new();
            let mut with_default: Vec<(u32, u32)> = Vec::new();
            for (j, (f, s)) in c.fields.iter().zip(shape).enumerate() {
                if let Some(text) = case_defaults[i].get(j).copied().flatten() {
                    with_default.push((j as u32, text));
                }
                let ck_f = field_cks[i].get(j).copied().flatten();
                let (mut n, show, fsize) = self.node(f.ty, s, ck_f, None)?;
                // a name's value's integer case: bench-rt writes it as 8 bytes whatever the width
                if dynamic && i == 0 && n.kind == Kind::Int {
                    n.kind = Kind::IntX;
                    n.n = u16::from(self.int_of(f.ty).map(|i| i.signed()).unwrap_or(true));
                }
                ids.push(self.add(n, &show, fsize));
                fields.push(field_names[i][j].clone());
            }
            let rec = Node {
                kind: Kind::Record,
                n: u16::try_from(ids.len()).map_err(|_| de("a case of more than 65,535 fields"))?,
                off: self.names_base(&fields)?,
                a: self.list(&ids),
                b: self.defaults_of(&with_default),
                ..Node::default()
            };
            let rec_at = self.add(rec, &union_show, size);
            let at = self.d.kids.len() as u32;
            self.d.kids.push(1);
            self.d.kids.push(rec_at);
            self.d.kids[table as usize + i] = at;
        }
        Ok(Node {
            kind: Kind::Union,
            w: mem.bytes() as u8,
            n: names_base as u16,
            off,
            a: table,
            b: ncases as u32,
            max: 0,
        })
    }

    fn int_of(&self, ty: TypeId) -> Option<IntTy> {
        match self.types.get(ty) {
            Some(Ty::Int(i)) => Some(*i),
            _ => None,
        }
    }

    /// The node for a pointer at `off` to a block of type `pointee`, met as the checked `ck`.
    fn pointer(&mut self, pointee: TypeId, off: u32, ck: Option<TyId>) -> Result<Node, DescError> {
        let t = self
            .types
            .get(pointee)
            .ok_or_else(|| DescError("a pointer to no type".into()))?;
        let at = |kind, a, n, b| Node {
            kind,
            off,
            a,
            n,
            b,
            ..Node::default()
        };
        match t {
            Ty::Str => Ok(at(Kind::Str, 0, 0, 0)),
            Ty::Bytes => Ok(at(Kind::Bytes, 0, 0, 0)),
            Ty::List { elem, max: list_max } => {
                let l = layout(self.types, *elem).map_err(|e| DescError(format!("{e:?}")))?;
                let elem_ck = match ck {
                    Some(c) => match self.ck.types.kind(c) {
                        TyKind::List { elem, .. } => Some(*elem),
                        _ => None,
                    },
                    None => None,
                };
                let item = self.target((pointee, ck.unwrap_or(TyId(u32::MAX))), |b| {
                    let n = b.node(*elem, &l.shape, elem_ck, Some(l.size))?;
                    Ok(Target::Built(n))
                })?;
                let max = match ck.map(|c| self.ck.types.kind(c)) {
                    Some(TyKind::List { max, .. }) => *max,
                    _ => list_max.map(u64::from),
                };
                Ok(Node {
                    max: limit(max),
                    ..at(Kind::List, item, align_up(12, l.align) as u16, l.size)
                })
            }
            Ty::Set { elem } => {
                let l = entry_layout(self.types, *elem, None).map_err(|e| DescError(format!("{e:?}")))?;
                let elem_ck = match ck {
                    Some(c) => match self.ck.types.kind(c) {
                        TyKind::Set(e) => Some(*e),
                        _ => None,
                    },
                    None => None,
                };
                let item = self.target((pointee, ck.unwrap_or(TyId(u32::MAX))), |b| {
                    let n = b.node(*elem, &l.shape, elem_ck, Some(l.size))?;
                    Ok(Target::Built(n))
                })?;
                Ok(at(Kind::Set, item, align_up(MAP_HEADER, l.align) as u16, l.size))
            }
            Ty::Map { key, val, max: map_max } => {
                let l = entry_layout(self.types, *key, Some(*val)).map_err(|e| DescError(format!("{e:?}")))?;
                let Shape::Fields(parts) = &l.shape else {
                    return err("a map entry that is not a pair");
                };
                let [ks, vs] = parts.as_slice() else {
                    return err("a map entry that is not a pair");
                };
                let (key_ck, val_ck) = match ck {
                    Some(c) => match self.ck.types.kind(c) {
                        TyKind::Map(k, v, _) => (Some(*k), Some(*v)),
                        _ => (None, None),
                    },
                    None => (None, None),
                };
                let pair = self.target((pointee, ck.unwrap_or(TyId(u32::MAX))), |b| {
                    let k = b.node(*key, ks, key_ck, None)?;
                    let v = b.node(*val, vs, val_ck, None)?;
                    Ok(Target::Pair((k, v)))
                })?;
                let max = match ck.map(|c| self.ck.types.kind(c)) {
                    Some(TyKind::Map(_, _, max)) => *max,
                    _ => map_max.map(u64::from),
                };
                Ok(Node {
                    max: limit(max),
                    ..at(Kind::Map, pair, align_up(MAP_HEADER, l.align) as u16, l.size)
                })
            }
            Ty::Record { .. } | Ty::Union { .. } if is_boxed(self.types, pointee) => {
                let l = box_contents(self.types, pointee).map_err(|e| DescError(format!("{e:?}")))?;
                let contents = self.target((pointee, ck.unwrap_or(TyId(u32::MAX))), |b| {
                    let n = b.node(pointee, &l.shape, ck, Some(l.size))?;
                    Ok(Target::Built(n))
                })?;
                Ok(at(Kind::Box, contents, 0, align_up(4, l.align)))
            }
            _ => err(format!("a pointer to type #{}, which is not a block", pointee.0)),
        }
    }

    /// The index of `key`'s target, built by `make` the first time. The slot is taken first and not
    /// shared, so building the target may meet `key` again.
    fn target(
        &mut self,
        key: (TypeId, TyId),
        make: impl FnOnce(&mut Self) -> Result<Target, DescError>,
    ) -> Result<u32, DescError> {
        if let Some(i) = self.targets.get(&key) {
            return Ok(*i);
        }
        let is_map = matches!(self.types.get(key.0), Some(Ty::Map { .. }));
        // a map's target is a pair in `kids`, any other a node: reserve the one `make` will fill
        let reserved = if is_map { self.d.kids.len() } else { self.d.nodes.len() } as u32;
        if is_map {
            self.d.kids.extend([0, 0]);
        } else {
            self.d.nodes.push(Node::default());
            self.d.sizes.push(0);
            self.d.tynames.push(0);
            self.d.derived.push(0);
            self.d.limits.push(0);
        }
        self.targets.insert(key, reserved);
        match make(self)? {
            Target::Built((n, show, size)) => {
                self.d.nodes[reserved as usize] = n;
                self.d.limits[reserved as usize] = n.max;
                self.d.sizes[reserved as usize] = size;
                self.d.tynames[reserved as usize] = self.show(&show);
            }
            Target::Pair(((k, ks, ksize), (v, vs, vsize))) => {
                let ki = self.add(k, &ks, ksize);
                let vi = self.add(v, &vs, vsize);
                self.d.kids[reserved as usize] = ki;
                self.d.kids[reserved as usize + 1] = vi;
            }
        }
        Ok(reserved)
    }
}

/// What a pointer's target builds: a node, or a map entry's key and value.
enum Target {
    Built((Node, String, u32)),
    Pair(((Node, String, u32), (Node, String, u32))),
}

/// A `max` as the table's limit: plus one, 0 for none (or one no count of the C reader's reaches).
fn limit(max: Option<u64>) -> u32 {
    match max {
        Some(m) if m < u64::from(u32::MAX) => m as u32 + 1,
        _ => 0,
    }
}

fn scalar(kind: Kind, off: u32, mem: Mem) -> Node {
    Node {
        kind,
        w: mem.bytes() as u8,
        off,
        ..Node::default()
    }
}

/// A type as the checker shows it, for a node met without a checked type beside it. The IR's own
/// spellings differ from the checker's (`i32` for `int`), so this follows the checker's.
fn ir_show(types: &TypeTable, t: &Ty) -> String {
    let child = |id: TypeId| -> String {
        types
            .get(id)
            .map(|t| ir_show(types, t))
            .unwrap_or_else(|| format!("#{}", id.0))
    };
    match t {
        Ty::Int(i) => {
            if *i == IntTy::I32 {
                "int".into()
            } else {
                i.name().into()
            }
        }
        Ty::Float(FloatTy::F64) => "f64".into(),
        Ty::Float(FloatTy::F32) => "f32".into(),
        Ty::Bool => "bool".into(),
        Ty::Str => "String".into(),
        Ty::Char => "Char".into(),
        Ty::Bytes => "Bytes".into(),
        Ty::Vec(v) => format!("vec{}{}", v.n, if v.of == FloatTy::F32 { "f" } else { "" }),
        Ty::List { elem, max: None } => format!("[{}]", child(*elem)),
        Ty::List { elem, max: Some(m) } => format!("[{} max {m}]", child(*elem)),
        Ty::Map { key, val, max: None } => format!("[{}: {}]", child(*key), child(*val)),
        Ty::Map { key, val, max: Some(m) } => format!("[{}: {} max {m}]", child(*key), child(*val)),
        Ty::Set { elem } => format!("Set<{}>", child(*elem)),
        Ty::Tuple(items) => format!("({})", items.iter().map(|i| child(*i)).collect::<Vec<_>>().join(", ")),
        Ty::Opt(inner) => format!("{}?", child(*inner)),
        Ty::Record { name, .. } | Ty::Enum { name, .. } | Ty::Union { name, .. } => name.clone(),
        Ty::Closures { .. } => "closures".into(),
        Ty::Unit => "()".into(),
    }
}

impl Desc {
    /// Bytes the table takes in a C build: the node, child, size, type-name and name arrays and the
    /// header (the names' text counted once, each a C string literal).
    pub fn bytes(&self) -> usize {
        self.nodes.len() * 16
            + self.kids.len() * 4
            + self.sizes.len() * 4
            + self.tynames.len() * 4
            + self.derived.len() * 4
            + self.paths.len() * 4
            + self.limits.len() * 4
            + self.ranges.len() * 24
            + self.defaults.len() * 4
            + self.head.len()
            + self.names.len() * 8
            + self.names.iter().map(|n| n.len() + 1).sum::<usize>()
    }

    /// C text for the table: `static const` arrays and `const bh_desc <name>_desc` (`c/hash.h`).
    pub fn to_c(&self, name: &str) -> String {
        let mut s = String::new();
        let _ = writeln!(s, "static const bh_node {name}_nodes[] = {{");
        for n in &self.nodes {
            let _ = writeln!(
                s,
                "  {{{}, {}, {}, {}u, {}u, {}u}},",
                n.kind.c_name(),
                n.w,
                n.n,
                n.off,
                n.a,
                n.b
            );
        }
        let _ = writeln!(s, "}};");
        let _ = writeln!(s, "static const uint32_t {name}_kids[] = {{");
        // a C array has at least one element
        let kids: &[u32] = if self.kids.is_empty() { &[0] } else { &self.kids };
        for row in kids.chunks(12) {
            let row: Vec<String> = row.iter().map(|k| format!("{k}u")).collect();
            let _ = writeln!(s, "  {},", row.join(", "));
        }
        let _ = writeln!(s, "}};");
        let _ = writeln!(s, "static const uint32_t {name}_sizes[] = {{");
        let sizes: &[u32] = if self.sizes.is_empty() { &[0] } else { &self.sizes };
        for row in sizes.chunks(12) {
            let row: Vec<String> = row.iter().map(|k| format!("{k}u")).collect();
            let _ = writeln!(s, "  {},", row.join(", "));
        }
        let _ = writeln!(s, "}};");
        let _ = writeln!(s, "static const uint32_t {name}_tynames[] = {{");
        let tynames: &[u32] = if self.tynames.is_empty() { &[0] } else { &self.tynames };
        for row in tynames.chunks(12) {
            let row: Vec<String> = row.iter().map(|k| format!("{k}u")).collect();
            let _ = writeln!(s, "  {},", row.join(", "));
        }
        let _ = writeln!(s, "}};");
        let _ = writeln!(s, "static const char *const {name}_names[] = {{");
        // a C array has at least one element
        static EMPTY: &str = "";
        let names: Vec<&str> = if self.names.is_empty() {
            vec![EMPTY]
        } else {
            self.names.iter().map(String::as_str).collect()
        };
        for row in names.chunks(6) {
            let row: Vec<String> = row.iter().map(|k| c_string(k)).collect();
            let _ = writeln!(s, "  {},", row.join(", "));
        }
        let _ = writeln!(s, "}};");
        let _ = writeln!(s, "static const uint32_t {name}_derived[] = {{");
        let derived: &[u32] = if self.derived.is_empty() { &[0] } else { &self.derived };
        for row in derived.chunks(12) {
            let row: Vec<String> = row.iter().map(|k| format!("{k}u")).collect();
            let _ = writeln!(s, "  {},", row.join(", "));
        }
        let _ = writeln!(s, "}};");
        let _ = writeln!(s, "static const uint32_t {name}_paths[] = {{");
        let paths: &[u32] = if self.paths.is_empty() { &[0] } else { &self.paths };
        for row in paths.chunks(12) {
            let row: Vec<String> = row.iter().map(|k| format!("{k}u")).collect();
            let _ = writeln!(s, "  {},", row.join(", "));
        }
        let _ = writeln!(s, "}};");
        let _ = writeln!(s, "static const uint32_t {name}_limits[] = {{");
        let limits: &[u32] = if self.limits.is_empty() { &[0] } else { &self.limits };
        for row in limits.chunks(12) {
            let row: Vec<String> = row.iter().map(|k| format!("{k}u")).collect();
            let _ = writeln!(s, "  {},", row.join(", "));
        }
        let _ = writeln!(s, "}};");
        let _ = writeln!(s, "static const bh_range {name}_ranges[] = {{");
        if self.ranges.is_empty() {
            let _ = writeln!(s, "  {{0u, 0u, 0u}},");
        }
        for r in &self.ranges {
            let _ = writeln!(s, "  {{{}ull, {}ull, {}u}},", r.lo, r.hi, r.show);
        }
        let _ = writeln!(s, "}};");
        let _ = writeln!(s, "static const uint32_t {name}_defaults[] = {{");
        let defaults: &[u32] = if self.defaults.is_empty() { &[0] } else { &self.defaults };
        for row in defaults.chunks(12) {
            let row: Vec<String> = row.iter().map(|k| format!("{k}u")).collect();
            let _ = writeln!(s, "  {},", row.join(", "));
        }
        let _ = writeln!(s, "}};");
        let _ = writeln!(s, "static const uint8_t {name}_head[] = {{");
        for row in self.head.chunks(16) {
            let row: Vec<String> = row.iter().map(|k| format!("0x{k:02x}")).collect();
            let _ = writeln!(s, "  {},", row.join(", "));
        }
        let _ = writeln!(s, "}};");
        let _ = writeln!(
            s,
            "static const bh_desc {name}_desc = {{{name}_nodes, {name}_kids, {name}_head, {}u, {}u, {name}_sizes, {name}_tynames, {name}_names, {name}_derived, {name}_paths, {name}_limits, {name}_ranges, {name}_defaults}};",
            self.head.len(),
            self.root
        );
        s
    }
}

/// A name as a C string literal: quotes and backslashes escaped, control characters octal, the rest
/// as it stands (a name is an identifier or a type as source writes it).
pub(crate) fn c_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\{:03o}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
