//! A state type as a static C table of type descriptors (`c/hash.h`: `bh_desc`), read by the walker in
//! `c/hash.c` and, in the next leaf, by the JSON codec.
//!
//! The table is made from what bench-lir lays out, not from the checked types: each node is a *place*
//! (a type and where its bytes lie, the layout function's `Shape`), so the C walker needs no layout
//! rules of its own. The one thing taken from the checker is the schema header every canonical form
//! opens with (`bench_rt::binary::schema`), embedded as bytes. A pointer's target (a list's item, a
//! map's entry, a box's contents) is one node however often the type is met, which is also what ends a
//! recursive type. Nodes and child lists are shared when equal, so the table stays small.

use bench_check::{Checked, TyId};
use bench_ir::{Case, FloatTy, Ty, TypeId, TypeTable};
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
    Opt,
    Union,
    Box,
    List,
    Map,
    IntX,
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
            Kind::Opt => "BH_OPT",
            Kind::Union => "BH_UNION",
            Kind::Box => "BH_BOX",
            Kind::List => "BH_LIST",
            Kind::Map => "BH_MAP",
            Kind::IntX => "BH_INTX",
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
}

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

/// The table of one type.
#[derive(Clone, Debug)]
pub struct Desc {
    pub nodes: Vec<Node>,
    pub kids: Vec<u32>,
    /// `"BNV"`, the format's version and the type's schema.
    pub head: Vec<u8>,
    pub root: u32,
}

/// The descriptor of the state type `ir_ty` of `types`, whose checked type is `ck_ty` (the schema).
pub fn describe(ck: &Checked, ck_ty: TyId, types: &TypeTable, ir_ty: TypeId) -> Result<Desc, DescError> {
    let mut head = b"BNV".to_vec();
    head.push(bench_rt::binary::VERSION);
    head.extend(bench_rt::binary::schema(ck, ck_ty).map_err(DescError)?);
    let mut b = Builder {
        types,
        d: Desc {
            nodes: Vec::new(),
            kids: Vec::new(),
            head,
            root: 0,
        },
        node_at: HashMap::new(),
        kids_at: HashMap::new(),
        targets: HashMap::new(),
    };
    let l = layout(types, ir_ty).map_err(|e| DescError(format!("the state's type has no layout: {e:?}")))?;
    let root = b.node(ir_ty, &l.shape)?;
    b.d.root = b.push(root);
    Ok(b.d)
}

struct Builder<'a> {
    types: &'a TypeTable,
    d: Desc,
    node_at: HashMap<Node, u32>,
    kids_at: HashMap<Vec<u32>, u32>,
    /// A pointer's target by the pointee type: the index of its item or contents node, or of a map's
    /// key and value pair in `kids`. Reserved before the target is built, so a type that reaches
    /// itself finds its own index.
    targets: HashMap<TypeId, u32>,
}

impl Builder<'_> {
    /// A finished node, shared with an equal one.
    fn push(&mut self, n: Node) -> u32 {
        if let Some(i) = self.node_at.get(&n) {
            return *i;
        }
        let i = self.d.nodes.len() as u32;
        self.d.nodes.push(n);
        self.node_at.insert(n, i);
        i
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

    fn seq(&mut self, parts: &[(TypeId, &Shape)]) -> Result<Node, DescError> {
        let mut ids = Vec::new();
        for (t, s) in parts {
            let n = self.node(*t, s)?;
            ids.push(self.push(n));
        }
        let n = u16::try_from(ids.len()).or_else(|_| err("a record of more than 65,535 fields"))?;
        let a = self.list(&ids);
        Ok(Node {
            kind: Kind::Seq,
            n,
            a,
            ..Node::default()
        })
    }

    /// The node for a value of `ty` laid out as `shape`.
    fn node(&mut self, ty: TypeId, shape: &Shape) -> Result<Node, DescError> {
        let t = self
            .types
            .get(ty)
            .ok_or_else(|| DescError(format!("no type #{}", ty.0)))?;
        match (t, shape) {
            (
                _,
                Shape::Pointer {
                    offset, ty: pointee, ..
                },
            ) => self.pointer(*pointee, *offset),
            (Ty::Int(_), Shape::Scalar { offset, mem, .. }) => Ok(scalar(Kind::Int, *offset, *mem)),
            (Ty::Bool, Shape::Scalar { offset, mem, .. }) => Ok(scalar(Kind::Bool, *offset, *mem)),
            (Ty::Char, Shape::Scalar { offset, mem, .. }) => Ok(scalar(Kind::Char, *offset, *mem)),
            (Ty::Enum { .. }, Shape::Scalar { offset, mem, .. }) => Ok(scalar(Kind::Enum, *offset, *mem)),
            (Ty::Float(f), Shape::Scalar { offset, mem, .. }) => {
                let kind = if *f == FloatTy::F32 { Kind::F32 } else { Kind::F64 };
                Ok(scalar(kind, *offset, *mem))
            }
            (Ty::Unit, _) => Ok(Node::default()),
            (Ty::Vec(v), Shape::Fields(parts)) => {
                let kind = if v.of == FloatTy::F32 { Kind::F32 } else { Kind::F64 };
                let mut ids = Vec::new();
                for p in parts.iter().take(v.n as usize) {
                    let Shape::Scalar { offset, mem, .. } = p else {
                        return err("a vector part that is not a scalar");
                    };
                    ids.push(self.push(scalar(kind, *offset, *mem)));
                }
                let a = self.list(&ids);
                Ok(Node {
                    kind: Kind::Seq,
                    n: u16::from(v.n),
                    a,
                    ..Node::default()
                })
            }
            (Ty::Tuple(items), Shape::Fields(parts)) => {
                let pairs: Vec<(TypeId, &Shape)> = items.iter().copied().zip(parts).collect();
                self.seq(&pairs)
            }
            (Ty::Record { fields, .. }, Shape::Fields(parts)) => {
                // a held Param's reference slot comes after the fields and is not one
                let pairs: Vec<(TypeId, &Shape)> = fields.iter().map(|f| f.ty).zip(parts).collect();
                self.seq(&pairs)
            }
            (Ty::Opt(inner), Shape::Opt { offset, inner: s, .. }) => {
                let n = self.node(*inner, s)?;
                let a = self.push(n);
                Ok(Node {
                    kind: Kind::Opt,
                    off: *offset,
                    a,
                    ..Node::default()
                })
            }
            (
                Ty::Union { cases, .. },
                Shape::Union {
                    offset,
                    mem,
                    cases: shapes,
                    ..
                },
            ) => self.union(cases, shapes, *offset, *mem, t.is_name_value()),
            (Ty::Closures { .. }, _) => err("a closure union has no canonical form"),
            _ => err(format!("a value of type #{} does not match its layout", ty.0)),
        }
    }

    /// `dynamic`: a name's value (`<Name>.Value`), whose integer case is written as 8 bytes whatever
    /// the integer's width, extended by its sign.
    fn union(
        &mut self,
        cases: &[Case],
        shapes: &[Vec<Shape>],
        off: u32,
        mem: Mem,
        dynamic: bool,
    ) -> Result<Node, DescError> {
        let ncases = u32::try_from(cases.len()).or_else(|_| err("too many cases"))?;
        // the table of case lists, then each list as [count, children...]
        let table = self.d.kids.len() as u32;
        self.d.kids.extend(std::iter::repeat_n(0, cases.len()));
        for (i, (c, shape)) in cases.iter().zip(shapes).enumerate() {
            let mut ids = Vec::new();
            for (f, s) in c.fields.iter().zip(shape) {
                let mut n = self.node(f.ty, s)?;
                if let (true, 0, Kind::Int, Some(Ty::Int(it))) = (dynamic, i, n.kind, self.types.get(f.ty)) {
                    n.kind = Kind::IntX;
                    n.n = u16::from(it.signed());
                }
                ids.push(self.push(n));
            }
            let at = self.d.kids.len() as u32;
            self.d.kids.push(ids.len() as u32);
            self.d.kids.extend(ids);
            self.d.kids[table as usize + i] = at;
        }
        Ok(Node {
            kind: Kind::Union,
            w: mem.bytes() as u8,
            off,
            a: table,
            b: ncases,
            ..Node::default()
        })
    }

    /// The node for a pointer at `off` to a block of type `pointee`.
    fn pointer(&mut self, pointee: TypeId, off: u32) -> Result<Node, DescError> {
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
            Ty::List { elem, .. } => {
                let l = layout(self.types, *elem).map_err(|e| DescError(format!("{e:?}")))?;
                let item = self.target(pointee, |b| {
                    let n = b.node(*elem, &l.shape)?;
                    Ok(Target::Node(n))
                })?;
                Ok(at(Kind::List, item, align_up(12, l.align) as u16, l.size))
            }
            Ty::Set { elem } => {
                let l = entry_layout(self.types, *elem, None).map_err(|e| DescError(format!("{e:?}")))?;
                let item = self.target(pointee, |b| {
                    let n = b.node(*elem, &l.shape)?;
                    Ok(Target::Node(n))
                })?;
                Ok(at(Kind::List, item, align_up(MAP_HEADER, l.align) as u16, l.size))
            }
            Ty::Map { key, val, .. } => {
                let l = entry_layout(self.types, *key, Some(*val)).map_err(|e| DescError(format!("{e:?}")))?;
                let Shape::Fields(parts) = &l.shape else {
                    return err("a map entry that is not a pair");
                };
                let [ks, vs] = parts.as_slice() else {
                    return err("a map entry that is not a pair");
                };
                let pair = self.target(pointee, |b| {
                    let (k, v) = (b.node(*key, ks)?, b.node(*val, vs)?);
                    Ok(Target::Pair(k, v))
                })?;
                Ok(at(Kind::Map, pair, align_up(MAP_HEADER, l.align) as u16, l.size))
            }
            Ty::Record { .. } | Ty::Union { .. } if is_boxed(self.types, pointee) => {
                let l = box_contents(self.types, pointee).map_err(|e| DescError(format!("{e:?}")))?;
                let contents = self.target(pointee, |b| {
                    let n = b.node(pointee, &l.shape)?;
                    Ok(Target::Node(n))
                })?;
                Ok(at(Kind::Box, contents, 0, align_up(4, l.align)))
            }
            _ => err(format!("a pointer to type #{}, which is not a block", pointee.0)),
        }
    }

    /// The index of `pointee`'s target, built by `make` the first time. The slot is taken first and
    /// not shared, so building the target may meet `pointee` again.
    fn target(
        &mut self,
        pointee: TypeId,
        make: impl FnOnce(&mut Self) -> Result<Target, DescError>,
    ) -> Result<u32, DescError> {
        if let Some(i) = self.targets.get(&pointee) {
            return Ok(*i);
        }
        let is_map = matches!(self.types.get(pointee), Some(Ty::Map { .. }));
        // a map's target is a pair in `kids`, any other a node: reserve the one `make` will fill
        let reserved = if is_map { self.d.kids.len() } else { self.d.nodes.len() } as u32;
        if is_map {
            self.d.kids.extend([0, 0]);
        } else {
            self.d.nodes.push(Node::default());
        }
        self.targets.insert(pointee, reserved);
        match make(self)? {
            Target::Node(n) => self.d.nodes[reserved as usize] = n,
            Target::Pair(k, v) => {
                let (k, v) = (self.push(k), self.push(v));
                self.d.kids[reserved as usize] = k;
                self.d.kids[reserved as usize + 1] = v;
            }
        }
        Ok(reserved)
    }
}

enum Target {
    Node(Node),
    Pair(Node, Node),
}

fn scalar(kind: Kind, off: u32, mem: Mem) -> Node {
    Node {
        kind,
        w: mem.bytes() as u8,
        off,
        ..Node::default()
    }
}

impl Desc {
    /// Bytes the table takes in a C build: the node and child arrays and the header.
    pub fn bytes(&self) -> usize {
        self.nodes.len() * 16 + self.kids.len() * 4 + self.head.len()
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
        let _ = writeln!(s, "static const uint8_t {name}_head[] = {{");
        for row in self.head.chunks(16) {
            let row: Vec<String> = row.iter().map(|k| format!("0x{k:02x}")).collect();
            let _ = writeln!(s, "  {},", row.join(", "));
        }
        let _ = writeln!(s, "}};");
        let _ = writeln!(
            s,
            "static const bh_desc {name}_desc = {{{name}_nodes, {name}_kids, {name}_head, {}u, {}u}};",
            self.head.len(),
            self.root
        );
        s
    }
}
