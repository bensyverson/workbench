//! The typed ports of the C run: the gives and sets the header declares, written into the run's memory by
//! layout, and the event outputs read back (design decisions 4 and 5; `c/session.c` holds the queues, the
//! held values and what a step does with them, the same for every Program).
//!
//! [`plan`] reads each port's place from bench-lir's layout (the step's args and result areas, the list
//! block's items, a union's tag) and its type's table from the descriptor (`desc.rs`). [`inputs`] then
//! writes, for each port that holds something, the walker of the blocks one record holds, and for each
//! give and set a function that checks its arguments (a range, an enum member, finite numbers, a scalar
//! value, UTF-8 text, a name against the Program's declared names: a refusal changes nothing), writes
//! them into a queue slot or the held value by the table's offsets and copies its text into counted
//! blocks of the run. [`outputs`] reads an event output's list with the readers.

use super::readers::{Readers, Which};
use super::{HookPlan, SessionError, walk_c};
use crate::desc::{Desc, Kind, describe};
use crate::header::{Gen, Proto, Scope};
use bench_check::{Checked, DeclRef, TyId, TyKind};
use bench_eval::Program as EvalProgram;
use bench_ir::{Program as IrProgram, Ty, TypeId};
use bench_lir::codec::{Codec, CodecMem};
use bench_lir::layout::layout;
use bench_lir::lir::{Mem, Program as LirProgram};
use bench_lir::{Shape, align_up};
use std::collections::{BTreeSet, HashMap};
use std::fmt::Write;
use wb_run::{Language, PortEffect, PortKind};

type Res<T> = Result<T, SessionError>;

/// The queue of an event input holds this many records (a `last` input one more than it keeps); a give past
/// it is `WB_REFUSED` and nothing changes. The glue defines `BS_QUEUE_CAP` as this before `c/session.c`.
pub const QUEUE_CAP: u32 = crate::header::EVENT_QUEUE_CAP;

const NO_LIMIT: u32 = u32::MAX;

fn err<T>(what: impl Into<String>) -> Res<T> {
    Err(SessionError::new(what))
}

/// What a port that holds something is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PKind {
    Event,
    Last,
    Value,
    Out,
}

/// One port that holds something in the run, with its places.
pub struct PortPlan {
    /// Its index among the step's ports.
    pub port: usize,
    pub kind: PKind,
    /// Whether the header declares functions for it (a request output has none).
    pub api: bool,
    /// The port's type: the record or union of an event port, the type of a value input.
    pub ck_item: TyId,
    pub stride: u32,
    pub slot: u32,
    pub arg: u32,
    pub items_at: u32,
    pub res: u32,
    pub limit: u32,
    pub case_max: Vec<u32>,
    pub tag_at: u32,
    pub tag_w: u32,
    pub list_heap: u32,
    pub dflt: Option<Vec<u8>>,
    pub shape: Shape,
}

/// The ports of a Program, and the table of each one's item (in `plans` order).
pub struct Planned {
    pub plans: Vec<PortPlan>,
    pub descs: Vec<Desc>,
}

/// A scratch memory the codec writes a value's default into: no blocks, so a default holding text or a list
/// is refused.
struct Scratch(Vec<u8>);

impl CodecMem for Scratch {
    fn load(&self, mem: Mem, addr: u32) -> Option<u64> {
        let n = mem.bytes() as usize;
        let b = self.0.get(addr as usize..addr as usize + n)?;
        let mut v = [0u8; 8];
        v[..n].copy_from_slice(b);
        Some(u64::from_le_bytes(v))
    }
    fn store(&mut self, mem: Mem, addr: u32, bits: u64) -> Option<()> {
        let n = mem.bytes() as usize;
        self.0
            .get_mut(addr as usize..addr as usize + n)?
            .copy_from_slice(&bits.to_le_bytes()[..n]);
        Some(())
    }
    fn alloc(&mut self, _size: u32) -> Option<u32> {
        None
    }
    fn read_bytes(&self, addr: u32, len: u32) -> Option<Vec<u8>> {
        self.0
            .get(addr as usize..(addr as usize).checked_add(len as usize)?)
            .map(<[u8]>::to_vec)
    }
    fn write_bytes(&mut self, addr: u32, bytes: &[u8]) -> Option<()> {
        self.0
            .get_mut(addr as usize..(addr as usize).checked_add(bytes.len())?)?
            .copy_from_slice(bytes);
        Some(())
    }
}

/// Reads each port's places. A port `lang` has that the C run does not serve is refused by name.
pub fn plan(
    ck: &Checked,
    eval: &mut EvalProgram<'_>,
    lang: &Language,
    ir: &IrProgram,
    lir: &LirProgram,
    step: &HookPlan,
) -> Res<Planned> {
    let mut plans = Vec::new();
    let mut descs = Vec::new();
    for (i, port) in lang.ports.iter().enumerate() {
        let kind = match &port.kind {
            PortKind::Time | PortKind::Rng | PortKind::Wall { .. } => continue,
            PortKind::EventIn { .. } => PKind::Event,
            PortKind::EventLast { .. } => PKind::Last,
            PortKind::Value { .. } => PKind::Value,
            PortKind::EventOut { .. } => PKind::Out,
            PortKind::ValueEach { .. } | PortKind::EventEach { .. } => {
                return err(format!(
                    "the port `{}` is one input for each declared name, which the C run does not give yet",
                    port.name
                ));
            }
            PortKind::Audio { .. } => return err(format!("the port `{}` is audio, which has no C form", port.name)),
        };
        let (ty, arg_off) = *step
            .abi
            .params
            .get(2 + i)
            .ok_or_else(|| SessionError::new("a port the step's entry has no parameter for"))?;
        let lay = |t: TypeId| layout(&ir.types, t).map_err(|e| SessionError::new(format!("{e:?}")));
        let (ir_item, items_at, ptr) = match kind {
            PKind::Value => (ty, 0, 0),
            _ => {
                let Some(Ty::List { elem, .. }) = ir.types.get(ty) else {
                    return err(format!("the port `{}` is not a list", port.name));
                };
                let Shape::Pointer { offset, .. } = lay(ty)?.shape else {
                    return err("a list that is no pointer");
                };
                (*elem, align_up(12, lay(*elem)?.align), offset)
            }
        };
        let l = lay(ir_item)?;
        let res = match kind {
            PKind::Out => {
                let (_, _, r) = step
                    .abi
                    .inouts
                    .iter()
                    .find(|(pi, ..)| *pi == 2 + i)
                    .ok_or_else(|| SessionError::new("an event output that is not an inout of the step"))?;
                r + ptr
            }
            _ => 0,
        };
        let list_heap = if kind == PKind::Value {
            0
        } else {
            lir.heaps
                .iter()
                .position(|h| h.ty == ty)
                .ok_or_else(|| SessionError::new("a list type the program has no heap for"))? as u32
        };
        let (limit, case_max) = match &port.kind {
            PortKind::EventIn { max, case_max, .. } => (
                *max as u32,
                if case_max.iter().any(Option::is_some) {
                    case_max.iter().map(|m| m.map_or(NO_LIMIT, |m| m as u32)).collect()
                } else {
                    Vec::new()
                },
            ),
            PortKind::EventLast { last } => (*last as u32, Vec::new()),
            _ => (0, Vec::new()),
        };
        let (tag_at, tag_w) = match (&l.shape, case_max.is_empty()) {
            (Shape::Union { offset, mem, .. }, false) => (*offset, mem.bytes()),
            (_, true) => (0, 0),
            _ => return err(format!("the port `{}` has a case limit but is no union", port.name)),
        };
        let dflt = match &port.kind {
            PortKind::Value { default: Some(d) } => {
                let v = eval
                    .default_value(d.decl, d.expr)
                    .map_err(|e| SessionError::new(format!("the default of `{}` does not run: {e:?}", port.name)))?;
                let mut mem = Scratch(vec![0; l.size as usize]);
                let codec = Codec {
                    types: &ir.types,
                    params: &ir.params,
                };
                if codec.write(&mut mem, ir_item, &v, 0).is_none() {
                    return err(format!(
                        "the default of the value input `{}` holds text or a list, which the C run cannot bake in",
                        port.name
                    ));
                }
                Some(mem.0)
            }
            _ => None,
        };
        let desc = describe(ck, port.item, &ir.types, ir_item)
            .map_err(|e| SessionError::new(format!("the port `{}` has no descriptor: {e}", port.name)))?;
        descs.push(desc);
        plans.push(PortPlan {
            port: i,
            kind,
            api: !matches!(port.effect, Some(PortEffect::Request(_))),
            ck_item: port.item,
            stride: l.size,
            slot: align_up(l.size.max(1), 8),
            arg: arg_off + ptr,
            items_at,
            res,
            limit,
            case_max,
            tag_at,
            tag_w,
            list_heap,
            dflt,
            shape: l.shape,
        });
    }
    Ok(Planned { plans, descs })
}

fn strip_range(ck: &Checked, mut ty: TyId) -> TyId {
    while let TyKind::Range { base, .. } = ck.types.kind(ty) {
        ty = *base;
    }
    ty
}

/// A `double` as a C constant.
fn c_f64(x: f64) -> String {
    if x == f64::INFINITY {
        "HUGE_VAL".into()
    } else if x == f64::NEG_INFINITY {
        "-HUGE_VAL".into()
    } else {
        format!("{x:?}")
    }
}

/// The functions of one place of a value as an argument: whether a C value fits, and writing it. Both are
/// none for a place that is no argument (text is written by the port's own function).
#[derive(Clone)]
struct Fns {
    ck: Option<String>,
    wr: Option<String>,
}

struct Writers<'a, 'g, 'u> {
    g: &'g mut Gen<'a>,
    ck: &'a Checked,
    desc: &'g Desc,
    tag: String,
    n: u32,
    memo: HashMap<(u32, TyId), Fns>,
    eqs: HashMap<u32, String>,
    out: String,
    /// The names of every name kind, by kind in declaration order: a give of a name not among them
    /// is refused, as the interpreter's reader refuses it.
    names: &'a [(DeclRef, Vec<String>)],
    /// The kinds a give or set took a name of, so the export carries a check for each and no others.
    used: &'u mut BTreeSet<DeclRef>,
}

impl<'a, 'g, 'u> Writers<'a, 'g, 'u> {
    fn fresh(&mut self, what: &str) -> String {
        self.n += 1;
        format!("bs_{}{what}{}", self.tag, self.n)
    }

    fn def(&mut self, sig: String, body: &str) {
        let _ = write!(self.out, "BFN {sig} {{\n{body}}}\n\n");
    }

    fn kids(&self, node: u32) -> Vec<u32> {
        let nd = self.desc.nodes[node as usize];
        (0..u32::from(nd.n))
            .map(|i| self.desc.kids[(nd.a + i) as usize])
            .collect()
    }

    fn range(&self, nd: &crate::desc::Node) -> Option<(f64, f64)> {
        (nd.a > 0).then(|| {
            let r = self.desc.ranges[(nd.a - 1) as usize];
            (f64::from_bits(r.lo), f64::from_bits(r.hi))
        })
    }

    /// `int f(const bs_run *r, u32 a, u32 b)`: whether the values at `a` and `b` (each the place's own base)
    /// are the same. Text compares its bytes, floats as numbers; it reads only the table, so it needs no
    /// C type.
    fn eq(&mut self, node: u32) -> Res<String> {
        if let Some(f) = self.eqs.get(&node) {
            return Ok(f.clone());
        }
        let desc = self.desc;
        let nd = desc.nodes[node as usize];
        let off = nd.off;
        let name = self.fresh("eq");
        let sig = format!("int {name}(const bs_run *r, u32 a, u32 b)");
        let body = match nd.kind {
            Kind::Int | Kind::Char | Kind::Enum => {
                let w = if nd.kind == Kind::Char { 4 } else { u32::from(nd.w) };
                format!("  return bs_cmp(r, a + {off}u, b + {off}u, {w}u);\n")
            }
            Kind::Bool => format!(
                "  return bs_block(r, a + {off}u, 1u) && bs_block(r, b + {off}u, 1u) && ((r->x.mem[a + {off}u] ^ r->x.mem[b + {off}u]) & 1u) == 0;\n"
            ),
            Kind::F64 => format!("  return bs_rdf64(r, a + {off}u) == bs_rdf64(r, b + {off}u);\n"),
            Kind::F32 => format!("  return bs_rdf32(r, a + {off}u) == bs_rdf32(r, b + {off}u);\n"),
            Kind::Str => format!("  return bs_str_eq(r, bs_u32(r, a + {off}u), bs_u32(r, b + {off}u));\n"),
            Kind::Unit => "  (void)r;\n  (void)a;\n  (void)b;\n  return 1;\n".to_string(),
            Kind::Seq | Kind::Record => {
                let mut parts = Vec::new();
                for k in self.kids(node) {
                    parts.push(format!("{}(r, a, b)", self.eq(k)?));
                }
                let cond = if parts.is_empty() {
                    "1".to_string()
                } else {
                    parts.join(" && ")
                };
                format!("  (void)r;\n  (void)a;\n  (void)b;\n  return {cond};\n")
            }
            Kind::Opt => {
                let inner = self.eq(nd.a)?;
                format!(
                    "  int pa = bs_block(r, a + {off}u, 1u) && (r->x.mem[a + {off}u] & 1u), pb = bs_block(r, b + {off}u, 1u) && (r->x.mem[b + {off}u] & 1u);\n  if (pa != pb) return 0;\n  return !pa || {inner}(r, a, b);\n"
                )
            }
            Kind::Union => {
                let mut cases = String::new();
                for i in 0..u32::from(nd.b as u16) {
                    let list = desc.kids[(nd.a + i) as usize];
                    let rec = desc.kids[(list + 1) as usize];
                    let rn = desc.nodes[rec as usize];
                    let mut parts = Vec::new();
                    for j in 0..u32::from(rn.n) {
                        parts.push(format!("{}(r, a, b)", self.eq(desc.kids[(rn.a + j) as usize])?));
                    }
                    let cond = if parts.is_empty() {
                        "1".to_string()
                    } else {
                        parts.join(" && ")
                    };
                    let _ = writeln!(cases, "  case {i}u: return {cond};");
                }
                format!(
                    "  if (!bs_cmp(r, a + {off}u, b + {off}u, {w}u)) return 0;\n  switch (bs_tagat(r, a + {off}u, {w}u)) {{\n{cases}  default: return 1;\n  }}\n",
                    w = nd.w
                )
            }
            k => {
                return err(format!(
                    "a value input holds a value of kind {k:?}, which the C run cannot compare"
                ));
            }
        };
        self.def(sig, &body);
        self.eqs.insert(node, name.clone());
        Ok(name)
    }

    /// The check and the write of one place as a C argument of type `ty`.
    fn node(&mut self, node: u32, ty: TyId) -> Res<Fns> {
        let ck = self.ck;
        let ty = strip_range(ck, ty);
        if let Some(f) = self.memo.get(&(node, ty)) {
            return Ok(f.clone());
        }
        let desc = self.desc;
        let nd = desc.nodes[node as usize];
        let off = nd.off;
        if nd.kind == Kind::Str {
            let f = Fns { ck: None, wr: None };
            self.memo.insert((node, ty), f.clone());
            return Ok(f);
        }
        let c = self
            .g
            .cty(ty)
            .map_err(|e| SessionError::new(format!("a type the header has no C form for: {e}")))?
            .c;
        let (ckn, wrn) = (self.fresh("ck"), self.fresh("wr"));
        let sig_ck = format!("int {ckn}({c} v)");
        let sig_wr = format!("void {wrn}(Cx *x, u32 at, {c} v)");
        let mut fns = Fns {
            ck: Some(ckn),
            wr: Some(wrn),
        };
        match nd.kind {
            Kind::Int => {
                let r = match self.range(&nd) {
                    Some((lo, hi)) => format!("(double)v >= {} && (double)v <= {}", c_f64(lo), c_f64(hi)),
                    None => "1".into(),
                };
                self.def(sig_ck, &format!("  (void)v;\n  return {r};\n"));
                self.def(sig_wr, &format!("  bs_put(x, at + {off}u, &v, {}u);\n", nd.w));
            }
            Kind::Bool => {
                self.def(sig_ck, "  (void)v;\n  return 1;\n");
                self.def(sig_wr, &format!("  st_8(x, at + {off}u, v ? 1u : 0u);\n"));
            }
            Kind::Char => {
                self.def(sig_ck, "  return bs_scalar_value((u32)v);\n");
                self.def(sig_wr, &format!("  st_i32(x, at + {off}u, (u32)v);\n"));
            }
            Kind::F64 | Kind::F32 => {
                let store = if nd.kind == Kind::F64 { "st_f64" } else { "st_f32" };
                let bounds = match self.range(&nd) {
                    Some((lo, hi)) => format!(" && (double)v >= {} && (double)v <= {}", c_f64(lo), c_f64(hi)),
                    None => String::new(),
                };
                self.def(sig_ck, &format!("  return isfinite((double)v){bounds};\n"));
                self.def(sig_wr, &format!("  {store}(x, at + {off}u, v);\n"));
            }
            Kind::Enum => {
                self.def(sig_ck, &format!("  return (unsigned long)v < {}ul;\n", nd.n));
                self.def(sig_wr, &format!("  bs_wru(x, at + {off}u, (u64)v, {}u);\n", nd.w));
            }
            Kind::Unit => {
                self.def(sig_ck, "  (void)v;\n  return 1;\n");
                self.def(sig_wr, "  (void)x;\n  (void)at;\n  (void)v;\n");
            }
            Kind::Seq => self.seq(node, ty, sig_ck, sig_wr, &mut fns)?,
            Kind::Record => self.record(node, ty, &c, sig_ck, sig_wr, &mut fns)?,
            Kind::Opt => {
                let TyKind::Optional(inner) = ck.types.kind(ty).clone() else {
                    return err("an optional node under a type that is not one");
                };
                let f = self.node(nd.a, inner)?;
                match (&f.ck, &f.wr) {
                    (Some(fc), Some(fw)) => {
                        self.def(sig_ck, &format!("  return !v.has || {fc}(v.value);\n"));
                        self.def(
                            sig_wr,
                            &format!("  st_8(x, at + {off}u, v.has ? 1u : 0u);\n  if (v.has) {fw}(x, at, v.value);\n"),
                        );
                    }
                    _ => return err("an optional text in a port record has no C argument"),
                }
            }
            Kind::Union => self.union(node, ty, &c, sig_ck, sig_wr, &mut fns)?,
            k => {
                return err(format!(
                    "a port holds a value of kind {k:?} (`{}`), which has no plain C argument",
                    ck.types.show(ty)
                ));
            }
        }
        self.memo.insert((node, ty), fns.clone());
        Ok(fns)
    }

    fn seq(&mut self, node: u32, ty: TyId, ck: String, wr: String, fns: &mut Fns) -> Res<()> {
        let kids = self.kids(node);
        let (mut cks, mut wrs) = (Vec::new(), String::new());
        match self.ck.types.kind(ty).clone() {
            TyKind::Tuple(items) => {
                for (i, (k, t)) in kids.iter().zip(&items).enumerate() {
                    let f = self.node(*k, *t)?;
                    let (Some(fc), Some(fw)) = (&f.ck, &f.wr) else {
                        return err("a text in a tuple of a port record has no C argument");
                    };
                    cks.push(format!("{fc}(v._{i})"));
                    let _ = writeln!(wrs, "  {fw}(x, at, v._{i});");
                }
            }
            TyKind::Vec(_) | TyKind::VecF(_) => {
                for (i, k) in kids.iter().enumerate() {
                    let comp = ["x", "y", "z", "w"][i];
                    let part = self.desc.nodes[*k as usize];
                    let store = if part.kind == Kind::F32 { "st_f32" } else { "st_f64" };
                    cks.push(format!("isfinite((double)v.{comp})"));
                    let _ = writeln!(wrs, "  {store}(x, at + {}u, v.{comp});", part.off);
                }
            }
            _ => return err(format!("a sequence node under the type `{}`", self.ck.types.show(ty))),
        }
        let cond = if cks.is_empty() {
            "1".to_string()
        } else {
            cks.join(" && ")
        };
        self.def(ck, &format!("  (void)v;\n  return {cond};\n"));
        self.def(wr, &format!("  (void)x;\n  (void)at;\n  (void)v;\n{wrs}"));
        let _ = fns;
        Ok(())
    }

    fn record(&mut self, node: u32, ty: TyId, c: &str, ck: String, wr: String, fns: &mut Fns) -> Res<()> {
        if c == "wb_Blob" {
            return err("a `Blob` in a port record is a file, which the host leaf's run takes");
        }
        if c == "wb_WallTime" || c == "int32_t" || c == "double" {
            return err("a `WallTime` or `Param` in a port record is not given by a caller");
        }
        let TyKind::Record(d) = self.ck.types.kind(ty).clone() else {
            return err("a record node under a type that is not a record");
        };
        let kids = self.kids(node);
        let fields = self.g.fields_of(d);
        let mut scope = Scope::new();
        let (mut cks, mut wrs) = (Vec::new(), String::new());
        for ((fname, fty), k) in fields.iter().zip(&kids) {
            let member = scope.member(fname).map_err(|e| SessionError::new(e.to_string()))?;
            let f = self.node(*k, *fty)?;
            let (Some(fc), Some(fw)) = (&f.ck, &f.wr) else {
                return err("a text in a nested record of a port has no C argument");
            };
            cks.push(format!("{fc}(v.{member})"));
            let _ = writeln!(wrs, "  {fw}(x, at, v.{member});");
        }
        let cond = if cks.is_empty() {
            "1".to_string()
        } else {
            cks.join(" && ")
        };
        self.def(ck, &format!("  (void)v;\n  return {cond};\n"));
        self.def(wr, &format!("  (void)x;\n  (void)at;\n  (void)v;\n{wrs}"));
        let _ = fns;
        Ok(())
    }

    fn union(&mut self, node: u32, ty: TyId, c: &str, ck: String, wr: String, fns: &mut Fns) -> Res<()> {
        let nd = self.desc.nodes[node as usize];
        let (_, consts) = self
            .g
            .union_tags
            .get(c)
            .cloned()
            .ok_or_else(|| SessionError::new(format!("the union `{c}` has no tag constants")))?;
        let TyKind::Union(d) = self.ck.types.kind(ty).clone() else {
            return err("a union node under a type that is not one");
        };
        let cases = self.g.cases_of(d);
        let mut scope = Scope::new();
        scope.reserve("is");
        let (mut cks, mut wrs) = (String::new(), String::new());
        for (i, (cname, fs)) in cases.iter().enumerate() {
            let (mut cc, mut ww) = (Vec::new(), String::new());
            if !fs.is_empty() {
                let arm = scope.member(cname).map_err(|e| SessionError::new(e.to_string()))?;
                let list = self.desc.kids[(nd.a + i as u32) as usize];
                let rec = self.desc.kids[(list + 1) as usize];
                let rn = self.desc.nodes[rec as usize];
                let mut inner = Scope::new();
                for (j, (fname, fty)) in fs.iter().enumerate() {
                    let k = self.desc.kids[(rn.a + j as u32) as usize];
                    let f = self.node(k, *fty)?;
                    let fname = if fname.is_empty() { "value" } else { fname };
                    let m = inner.member(fname).map_err(|e| SessionError::new(e.to_string()))?;
                    let (Some(fc), Some(fw)) = (&f.ck, &f.wr) else {
                        return err("a text in a union of a port has no C argument");
                    };
                    cc.push(format!("{fc}(v.{arm}.{m})"));
                    let _ = writeln!(ww, "      {fw}(x, at, v.{arm}.{m});");
                }
            }
            let cond = if cc.is_empty() {
                "1".to_string()
            } else {
                cc.join(" && ")
            };
            let _ = writeln!(cks, "  case {}: return {cond};", consts[i]);
            let _ = write!(
                wrs,
                "  case {}:\n      bs_wru(x, at + {}u, {i}u, {}u);\n{ww}      break;\n",
                consts[i], nd.off, nd.w
            );
        }
        self.def(ck, &format!("  switch (v.is) {{\n{cks}  default: return 0;\n  }}\n"));
        self.def(wr, &format!("  switch (v.is) {{\n  {wrs}  default: break;\n  }}\n"));
        let _ = fns;
        Ok(())
    }
}

/// The check and the write of a value of `ty` (whose table is `desc`) as one C argument, and the C of both;
/// `None` for text, which the caller writes. `tag` names them apart from every other place's.
pub(super) fn value_fns<'a>(
    g: &mut Gen<'a>,
    ck: &'a Checked,
    desc: &Desc,
    ty: TyId,
    tag: String,
) -> Res<(Option<(String, String)>, String)> {
    let mut used = BTreeSet::new();
    let mut w = Writers {
        g,
        ck,
        desc,
        tag,
        n: 0,
        memo: HashMap::new(),
        eqs: HashMap::new(),
        out: String::new(),
        names: &[],
        used: &mut used,
    };
    let f = w.node(desc.root, ty)?;
    Ok((f.ck.zip(f.wr), w.out))
}

fn union_case_count(g: &Gen<'_>, ck: &Checked, ty: TyId) -> Option<usize> {
    match ck.types.kind(ty) {
        TyKind::Union(d) => Some(g.cases_of(*d).len()),
        _ => None,
    }
}

/// One function the header declares for an input: which port and which case of its union.
struct Wanted {
    plan: usize,
    case: Option<usize>,
}

/// The inputs' C: the walkers and equality of each held port, the config table, and one function per
/// give and set the header declares (`protos`: the header's, in the order it declared them).
pub struct Inputs {
    /// Everything but the `bs_prog` tail, in the order it must stand.
    pub code: String,
    /// The `bs_prog` fields that follow `nsites`.
    pub tail: String,
    /// How many gives and sets the header declared.
    pub n_inputs: usize,
}

#[allow(clippy::too_many_arguments)]
pub fn inputs<'a>(
    g: &mut Gen<'a>,
    ck: &'a Checked,
    lang: &Language,
    planned: &Planned,
    lir: &LirProgram,
    protos: &[Proto],
    prefix: &str,
    run_ty: &str,
    alloc: &str,
    alloc_raw: &str,
    free_raw: &str,
    files: &HashMap<usize, String>,
    names: &'a [(DeclRef, Vec<String>)],
) -> Res<Inputs> {
    let plans = &planned.plans;
    let mut code = String::new();
    // which gives and sets the header declared, in port order
    let mut wanted: Vec<Wanted> = Vec::new();
    for (k, p) in plans.iter().enumerate() {
        let port = &lang.ports[p.port];
        match (&port.kind, p.kind) {
            (PortKind::EventIn { cases, .. }, PKind::Event) => {
                if matches!(port.effect, Some(PortEffect::Outcome(_))) {
                    continue;
                }
                match cases {
                    Some(cs) => wanted.extend((0..cs.len()).map(|c| Wanted { plan: k, case: Some(c) })),
                    None => wanted.push(Wanted { plan: k, case: None }),
                }
            }
            (PortKind::EventLast { .. }, PKind::Last) => match union_case_count(g, ck, port.item) {
                Some(n) => wanted.extend((0..n).map(|c| Wanted { plan: k, case: Some(c) })),
                None => wanted.push(Wanted { plan: k, case: None }),
            },
            (_, PKind::Value) => wanted.push(Wanted { plan: k, case: None }),
            _ => {}
        }
    }
    // the header declares the gives and sets right after the fixed functions (the last is `close`), then the
    // outputs' counts and `_at`s, then the readers
    let after_close = protos
        .iter()
        .position(|p| p.name == format!("{prefix}_close"))
        .map_or(0, |i| i + 1);
    let given: Vec<&Proto> = protos.iter().skip(after_close).take(wanted.len()).collect();
    if given.len() != wanted.len()
        || given
            .iter()
            .any(|p| !p.name.starts_with(&format!("{prefix}_give_")) && !p.name.starts_with(&format!("{prefix}_set_")))
    {
        return err(format!(
            "the header's gives and sets are not the {} the ports have",
            wanted.len()
        ));
    }

    // per port: walker, the nodes' functions, and the function of each give or set
    let mut cfgs: Vec<String> = Vec::new();
    let mut apis = String::new();
    let mut used: BTreeSet<DeclRef> = BTreeSet::new();
    for (k, p) in plans.iter().enumerate() {
        let desc = &planned.descs[k];
        let _ = writeln!(code, "static void bs_pw{k}(Cx *x, u32 at, bs_visit f) {{");
        walk_c(&mut code, &p.shape, &lir.heaps, 0)?;
        code.push_str("  (void)x;\n  (void)at;\n  (void)f;\n}\n\n");
        let mut w = Writers {
            g,
            ck,
            desc,
            tag: format!("p{k}"),
            n: 0,
            memo: HashMap::new(),
            eqs: HashMap::new(),
            out: String::new(),
            names,
            used: &mut used,
        };
        let eq = if p.kind == PKind::Value {
            let f = w.eq(desc.root)?;
            let _ = writeln!(
                w.out,
                "static int bs_pe{k}(const bs_run *r, u32 a, u32 b) {{ return {f}(r, a, b); }}\n"
            );
            format!("bs_pe{k}")
        } else {
            "NULL".to_string()
        };
        // each give and set of this port
        if p.kind == PKind::Event || p.kind == PKind::Last || p.kind == PKind::Value {
            for (wi, wt) in wanted.iter().enumerate().filter(|(_, wt)| wt.plan == k) {
                let proto = given[wi];
                let f = w.api(k, p, wt, proto, files.get(&p.port).map(String::as_str))?;
                apis.push_str(&f);
            }
        }
        code.push_str(&w.out);
        let case_max = if p.case_max.is_empty() {
            "NULL".to_string()
        } else {
            let _ = writeln!(
                code,
                "static const u32 bs_pcm{k}[] = {{{}}};\n",
                p.case_max
                    .iter()
                    .map(|m| if *m == NO_LIMIT {
                        "BS_NO_LIMIT".into()
                    } else {
                        format!("{m}u")
                    })
                    .collect::<Vec<_>>()
                    .join(", ")
            );
            format!("bs_pcm{k}")
        };
        let dflt = match &p.dflt {
            Some(b) if !b.is_empty() => {
                let _ = writeln!(
                    code,
                    "static const uint8_t bs_pd{k}[] = {{{}}};\n",
                    b.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",")
                );
                format!("bs_pd{k}")
            }
            // a default with no bytes (an empty record) still is a default
            Some(_) => "(const uint8_t *)\"\"".to_string(),
            None => "NULL".to_string(),
        };
        let kind = match p.kind {
            PKind::Event => "BS_P_EVENT",
            PKind::Last => "BS_P_LAST",
            PKind::Value => "BS_P_VALUE",
            PKind::Out => "BS_P_OUT",
        };
        // the port's table writes its values as JSON for the record (c/record.c)
        let tab = format!("bs_{prefix}_pt{k}");
        code.push_str(&desc.to_c(&tab));
        code.push_str("\n\n");
        cfgs.push(format!(
            "{{ {kind}, {}u, {}u, {}u, {}u, {}u, {}u, {}u, {case_max}, {}u, {}u, {}u, {dflt}, bs_pw{k}, {eq}, {}, &{tab}_desc }}",
            p.stride,
            p.slot,
            p.arg,
            p.items_at,
            p.res,
            p.limit,
            p.case_max.len(),
            p.tag_at,
            p.tag_w,
            p.list_heap,
            crate::host::c_text(&lang.ports[p.port].name),
        ));
    }
    let n = plans.len();
    let _ = writeln!(
        code,
        "static const bs_pcfg bs_{prefix}_ports[] = {{\n  {}\n}};\n",
        if cfgs.is_empty() {
            "{ 0 }".to_string()
        } else {
            cfgs.join(",\n  ")
        }
    );
    // the name kinds' membership checks: the names baked in are the Program's own (or its data
    // file's), read the way wb-run's reader reads one (json_to_val_names); a kind no give or set
    // takes a name of carries no check and no names
    for (i, (d, list)) in names.iter().enumerate() {
        if !used.contains(d) {
            continue;
        }
        if list.is_empty() {
            let _ = writeln!(code, "BFN int bs_nm{i}(const char *s) {{ (void)s; return 0; }}\n");
        } else {
            let _ = writeln!(
                code,
                "BFN int bs_nm{i}(const char *s) {{\n  static const char *const bs_nm{i}_names[] = {{{}}};\n  for (u32 i = 0; i < sizeof bs_nm{i}_names / sizeof bs_nm{i}_names[0]; i++) {{\n    const char *a = s, *b = bs_nm{i}_names[i];\n    while (*a && *a == *b) {{ a++; b++; }}\n    if (*a == *b) return 1;\n  }}\n  return 0;\n}}\n",
                list.iter()
                    .map(|n| crate::desc::c_string(n))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
        }
    }
    code.push_str(&apis);
    let tail = format!(
        ", bs_{prefix}_ports, {n}u, (u32)sizeof(struct {run_ty}), (u32)offsetof(struct {run_ty}, ps), {alloc}, {alloc_raw}, {free_raw}"
    );
    Ok(Inputs {
        code,
        tail,
        n_inputs: wanted.len(),
    })
}

impl Writers<'_, '_, '_> {
    /// The function of one give or set the header declares.
    fn api(&mut self, k: usize, p: &PortPlan, wt: &Wanted, proto: &Proto, accept: Option<&str>) -> Res<String> {
        let ck = self.ck;
        let desc = self.desc;
        let params = &proto.params[1..];
        let root = desc.nodes[desc.root as usize];
        // the arguments: (name, node, checked type), and the union tag to write first
        let mut args: Vec<(String, u32, TyId)> = Vec::new();
        let mut tag: Option<(u32, u32, usize)> = None;
        match (ck.types.kind(strip_range(ck, p.ck_item)).clone(), wt.case) {
            (TyKind::Union(d), Some(ci)) => {
                let cases = self.g.cases_of(d);
                let (_, fs) = cases
                    .get(ci)
                    .ok_or_else(|| SessionError::new("a case the union has not"))?;
                let list = desc.kids[(root.a + ci as u32) as usize];
                let rec = desc.kids[(list + 1) as usize];
                let rn = desc.nodes[rec as usize];
                if fs.len() != params.len() {
                    return err(format!(
                        "`{}` has {} arguments, its case {}",
                        proto.name,
                        params.len(),
                        fs.len()
                    ));
                }
                for (j, ((_, fty), prm)) in fs.iter().zip(params).enumerate() {
                    args.push((prm.name.clone(), desc.kids[(rn.a + j as u32) as usize], *fty));
                }
                tag = Some((root.off, u32::from(root.w), ci));
            }
            (TyKind::Record(d), None) if root.kind == Kind::Record => {
                let fields = self.g.fields_of(d);
                let kids = self.kids(desc.root);
                if fields.len() == params.len() {
                    for (((_, fty), k), prm) in fields.iter().zip(&kids).zip(params) {
                        args.push((prm.name.clone(), *k, *fty));
                    }
                } else if params.len() == 1 {
                    args.push((params[0].name.clone(), desc.root, p.ck_item));
                } else {
                    return err(format!(
                        "`{}` has arguments that are not its record's fields",
                        proto.name
                    ));
                }
            }
            (_, None) if params.len() == 1 => args.push((params[0].name.clone(), desc.root, p.ck_item)),
            _ => return err(format!("`{}` has a form the C run does not write", proto.name)),
        }
        let (mut nulls, mut utf8, mut cks, mut writes) = (String::new(), String::new(), Vec::new(), String::new());
        let mut checks = String::new();
        // a file: its name, its media type and the blob the host holds (`File`'s three fields)
        let file_args: Option<(String, String)> = accept.and_then(|_| match args.as_slice() {
            [(n, ..), (m, ..), (b, ..)] if is_host(ck, args[2].2, "Blob") => {
                let _ = b;
                Some((n.clone(), m.clone()))
            }
            _ => None,
        });
        for (j, (name, node, ty)) in args.iter().enumerate() {
            let nd = desc.nodes[*node as usize];
            if is_host(ck, *ty, "Blob") {
                let kids = self.kids(*node);
                let (size_at, hash_at) = match kids.as_slice() {
                    [s, h] => (desc.nodes[*s as usize].off, desc.nodes[*h as usize].off),
                    _ => return err("a `Blob` whose table is not `{ size, hash }`"),
                };
                let _ = writeln!(nulls, "  if (!{name}) return WB_BAD_CALL;");
                let _ = writeln!(checks, "  if (!bs_blob_ok(bs_r, {name})) return WB_REFUSED;");
                let _ = writeln!(
                    writes,
                    "  st_i64(&bs_r->x, A(bs_at, {size_at}u), (u64){name}->size);\n  st_i32(&bs_r->x, A(bs_at, {hash_at}u), bs_str_new(bs_r, {name}->hash));\n  bs_blob_take(bs_r, {name});"
                );
            } else if nd.kind == Kind::Str {
                let _ = writeln!(nulls, "  if (!{name}) return WB_BAD_CALL;");
                let _ = writeln!(utf8, "  if (!bs_utf8({name})) return WB_REFUSED;");
                // a name kind's text is one of the Program's names or it is refused (name.kind)
                if let Some(d) = name_kind_of(self.ck, *ty) {
                    let i = self
                        .names
                        .binary_search_by_key(&d, |(d, _)| *d)
                        .map_err(|_| SessionError::new("a name kind the export has no names for"))?;
                    let _ = writeln!(utf8, "  if (!bs_nm{i}({name})) return WB_REFUSED;");
                    self.used.insert(d);
                }
                match &file_args {
                    // the file's media type is what the place reports, else what its extension names
                    Some((n, m)) if j == 1 => {
                        let _ = writeln!(
                            writes,
                            "  st_i32(&bs_r->x, A(bs_at, {}u), bs_str_new(bs_r, bs_media_for({n}, {m})));",
                            nd.off
                        );
                    }
                    _ => {
                        let _ = writeln!(
                            writes,
                            "  st_i32(&bs_r->x, A(bs_at, {}u), bs_str_new(bs_r, {name}));",
                            nd.off
                        );
                    }
                }
            } else {
                let f = self.node(*node, *ty)?;
                let (Some(fc), Some(fw)) = (f.ck, f.wr) else {
                    return err(format!("`{}`: the argument `{name}` has no C writer", proto.name));
                };
                cks.push(format!("{fc}({name})"));
                let _ = writeln!(writes, "  {fw}(&bs_r->x, bs_at, {name});");
            }
        }
        let plist: Vec<String> = proto.params.iter().map(|a| format!("{} {}", a.ty, a.name)).collect();
        let mut s = format!(
            "wb_status {}({}) {{\n  bs_run *bs_r = (bs_run *)run;\n  u32 bs_at;\n",
            proto.name,
            plist.join(", ")
        );
        let is_event = p.kind != PKind::Value;
        if is_event {
            s.push_str("  wb_status bs_st;\n");
        }
        s.push_str("  if (!run || !bs_readable(bs_r)) return WB_BAD_CALL;\n");
        s.push_str(&nulls);
        if !cks.is_empty() {
            let _ = writeln!(s, "  if (!({})) return WB_REFUSED;", cks.join(" && "));
        }
        s.push_str(&utf8);
        // [host.file-control]: a file the Control does not accept is never played
        if let (Some(list), Some((n, m))) = (accept, &file_args) {
            let _ = writeln!(
                s,
                "  if (!bs_accepts({}, {n}, bs_media_for({n}, {m}))) return WB_REFUSED;",
                crate::host::c_text(list)
            );
        }
        s.push_str(&checks);
        s.push_str("  if (setjmp(bs_r->x.fail)) {\n    bs_stop(bs_r, 1, bs_hook_site(bs_r->prog, BS_STEP));\n    return WB_TRAPPED;\n  }\n");
        if is_event {
            let _ = write!(
                s,
                "  bs_st = bs_slot(bs_r, {k}u, &bs_at);\n  if (bs_st != WB_OK) return bs_st;\n"
            );
        } else {
            let _ = writeln!(s, "  bs_at = bs_vslot(bs_r, {k}u);");
        }
        if let Some((off, w, ci)) = tag {
            let _ = writeln!(s, "  bs_wru(&bs_r->x, bs_at + {off}u, {ci}u, {w}u);");
        }
        s.push_str(&writes);
        let _ = writeln!(
            s,
            "  {}(bs_r, {k}u);\n  return WB_OK;\n}}\n",
            if is_event { "bs_commit" } else { "bs_vcommit" }
        );
        Ok(s)
    }
}

/// The kind a name type is: `<Name>` or `<Name><T>` (name.kind, typed.kind), else none.
fn name_kind_of(ck: &Checked, ty: TyId) -> Option<DeclRef> {
    match ck.types.kind(strip_range(ck, ty)) {
        TyKind::NameKind(d) | TyKind::TypedName(d, _) => Some(*d),
        _ => None,
    }
}

/// Whether `ty` is the kit's `host` package record called `name` (`Blob`, `File`).
pub fn is_host(ck: &Checked, ty: TyId, name: &str) -> bool {
    matches!(ck.types.kind(strip_range(ck, ty)), TyKind::Record(d)
        if ck.file(d.file).pkg.as_deref() == Some("host") && ck.decl_name(*d) == Some(name))
}

/// The `accept` list of the `.file` Control called `port` as the checked Program declares it, as the C run
/// carries it: each entry trimmed of whitespace (Rust's `str::trim`, the page's rule in wb-ui) and carried as
/// its length in eight hex digits then its bytes, so an entry holds a newline or a backslash, and an entry
/// empty after trimming is one entry that takes no file rather than the empty list, which takes any file.
/// Empty for none, or a port no `.file` Control plays.
pub fn file_accept(ck: &Checked, eval: &mut EvalProgram<'_>, program: &str, port: &str) -> String {
    let mut s = String::new();
    for t in file_accept_entries(ck, eval, program, port) {
        let _ = write!(s, "{:08x}", t.len());
        s.push_str(&t);
    }
    s
}

/// The entries of that `accept` list, each trimmed; empty for none, or a port no `.file` Control plays.
pub fn file_accept_entries(ck: &Checked, eval: &mut EvalProgram<'_>, program: &str, port: &str) -> Vec<String> {
    let Ok(Some(decl)) = eval.control_decl_for(port, program) else {
        return Vec::new();
    };
    let bench_rt::Val::Case(rec) = &decl.kind else {
        return Vec::new();
    };
    let Some(bench_check::DeclInfo::Union { cases }) = ck.decl(rec.decl) else {
        return Vec::new();
    };
    let Some(case) = cases.get(rec.index as usize).filter(|c| c.name == "file") else {
        return Vec::new();
    };
    let accept = case
        .fields
        .iter()
        .position(|f| f.name == "accept")
        .and_then(|i| rec.fields.get(i));
    match accept {
        Some(bench_rt::Val::List(xs)) => xs
            .iter()
            .filter_map(|x| match x {
                bench_rt::Val::Str(t) => Some(t.trim().to_string()),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// The requests a Program pushes, as `bs_req` rows (`c/session.c`).
pub struct Requests {
    pub code: String,
    pub table: String,
    pub n: usize,
}

/// Where a scalar lies in a record, and how wide it is.
fn scalar_at(shape: Option<&Shape>, what: &str) -> Res<(u32, u32)> {
    match shape {
        Some(Shape::Scalar { offset, mem, .. }) => Ok((*offset, mem.bytes())),
        _ => err(format!("{what} is not a number in memory")),
    }
}

/// Where a block's address lies in a record.
fn pointer_at(shape: Option<&Shape>, what: &str) -> Res<u32> {
    match shape {
        Some(Shape::Pointer { offset, .. }) => Ok(*offset),
        _ => err(format!("{what} is not a block in memory")),
    }
}

/// A `Picture`'s `width`, `height` and `rgba`: `(width, its bytes, height, its bytes, rgba)`.
fn picture_at(shape: Option<&Shape>) -> Res<(u32, u32, u32, u32, u32)> {
    let Some(Shape::Fields(parts)) = shape else {
        return err("a Picture that is not a record in memory");
    };
    let (w, ww) = scalar_at(parts.first(), "a Picture's width")?;
    let (h, hw) = scalar_at(parts.get(1), "a Picture's height")?;
    Ok((w, ww, h, hw, pointer_at(parts.get(2), "a Picture's rgba")?))
}

/// One row for each event output of a request record: where its fields lie, and where the outcome union the
/// host feeds back has its tag, its cases' request and its reasons. `Save`, `Decode` and `Encode` are the
/// requests the host table performs (`save`, `decode`, `encode`).
pub fn requests(ck: &Checked, lang: &Language, planned: &Planned, prefix: &str) -> Res<Option<Requests>> {
    let mut rows = Vec::new();
    for (k, p) in planned.plans.iter().enumerate() {
        let port = &lang.ports[p.port];
        let Some(PortEffect::Request(effect)) = port.effect else {
            continue;
        };
        let kind = match effect.request {
            "Save" => 0u32,
            "Decode" => 1,
            "Encode" => 2,
            other => {
                return err(format!(
                    "the port `{}` pushes `{other}` requests, which the host table has no call for",
                    port.name
                ));
            }
        };
        let (j, answer) = planned
            .plans
            .iter()
            .enumerate()
            .find(|(_, q)| matches!(lang.ports[q.port].effect, Some(PortEffect::Outcome(e)) if e.request == effect.request))
            .ok_or_else(|| SessionError::new(format!("the request port `{}` has no outcome input", port.name)))?;
        let Shape::Fields(parts) = &p.shape else {
            return err(format!("a {} that is not a record in memory", effect.request));
        };
        let req_span = crate::host::span(&p.shape).ok_or_else(|| SessionError::new("an empty request"))?;
        if req_span.0 != 0 {
            return err("a request whose first part is not at its start");
        }
        let Shape::Union { offset, mem, cases, .. } = &answer.shape else {
            return err("the outcome of a request is not a union in memory");
        };
        let TyKind::Union(d) = ck.types.kind(strip_range(ck, lang.ports[answer.port].item)).clone() else {
            return err("the outcome of a request is not a union");
        };
        let Some(bench_check::DeclInfo::Union { cases: names }) = ck.decl(d) else {
            return err("the outcome union has no cases");
        };
        let case_of = |word: &str| -> Res<usize> {
            names
                .iter()
                .position(|c| c.name == word)
                .ok_or_else(|| SessionError::new(format!("the outcome union has no case `{word}`")))
        };
        let (done, refused, failed) = (case_of("done")?, case_of("refused")?, case_of("failed")?);
        let at = |case: usize| -> Res<u32> {
            crate::host::span(
                cases
                    .get(case)
                    .and_then(|c| c.first())
                    .ok_or_else(|| SessionError::new("an outcome case with no request"))?,
            )
            .map(|s| s.0)
            .ok_or_else(|| SessionError::new("an outcome request with no bytes"))
        };
        let why = |case: usize| -> Res<&Shape> {
            cases
                .get(case)
                .and_then(|c| c.get(1))
                .ok_or_else(|| SessionError::new("an outcome case with no reason"))
        };
        let (why_refused, why_refused_w) = scalar_at(Some(why(refused)?), "a refusal")?;
        let why_failed = pointer_at(Some(why(failed)?), "a failure's reason")?;
        // the columns of `bs_req` after the common ones, by what the request is
        let (mut save, mut pic) = ([0u32; 3], [0u32; 15]);
        let done_payload = cases.get(done).and_then(|c| c.get(1));
        match kind {
            0 => {
                save = [
                    pointer_at(parts.first(), "a Save's name")?,
                    pointer_at(parts.get(1), "a Save's media")?,
                    pointer_at(parts.get(2), "a Save's bytes")?,
                ];
            }
            1 => {
                // Decode { blob: Blob { size, hash }, fit }, answered by a Picture
                let Some(Shape::Fields(blob)) = parts.first() else {
                    return err("a Decode whose blob is not a record in memory");
                };
                let (fit, fit_w) = scalar_at(parts.get(1), "a Decode's fit")?;
                let (pw, pww, ph, phw, rgba) = picture_at(done_payload)?;
                pic[0] = pointer_at(blob.get(1), "a Blob's hash")?;
                (pic[13], pic[14]) = scalar_at(blob.first(), "a Blob's size")?;
                (pic[1], pic[2]) = (fit, fit_w);
                (pic[3], pic[4], pic[5], pic[6], pic[7]) = (pw, pww, ph, phw, rgba);
            }
            _ => {
                // Encode { picture, format, quality }, answered by Bytes
                let (pw, pww, ph, phw, rgba) = picture_at(parts.first())?;
                let (format, format_w) = scalar_at(parts.get(1), "an Encode's format")?;
                let (quality, quality_w) = scalar_at(parts.get(2), "an Encode's quality")?;
                (pic[3], pic[4], pic[5], pic[6], pic[7]) = (pw, pww, ph, phw, rgba);
                (pic[8], pic[9], pic[10], pic[11]) = (format, format_w, quality, quality_w);
                pic[12] = pointer_at(done_payload, "an Encode's bytes")?;
            }
        }
        let pic: Vec<String> = pic.iter().map(|v| format!("{v}u")).collect();
        rows.push(format!(
            "{{ {k}u, {j}u, {}u, {}u, {}u, {}u, {offset}u, {}u, {done}u, {refused}u, {failed}u, {}u, {}u, {}u, {why_refused}u, {why_refused_w}u, {why_failed}u, {kind}u, {} }}",
            save[0],
            save[1],
            save[2],
            req_span.1,
            mem.bytes(),
            at(done)?,
            at(refused)?,
            at(failed)?,
            pic.join(", "),
        ));
    }
    if rows.is_empty() {
        return Ok(None);
    }
    let table = format!("bs_{prefix}_reqs");
    let n = rows.len();
    Ok(Some(Requests {
        code: format!("static const bs_req {table}[] = {{\n  {}\n}};\n\n", rows.join(",\n  ")),
        table,
        n,
    }))
}

/// The event outputs' `_count` and `_at`, over the header's own protos for them (after the gives and sets).
pub fn outputs(
    rd: &mut Readers<'_, '_>,
    planned: &Planned,
    protos: &[Proto],
    prefix: &str,
    n_inputs: usize,
) -> Res<String> {
    let mut out = String::new();
    // the outputs' protos come right after the gives and sets, a count and an `_at` for each
    let after: Vec<&Proto> = {
        let start = protos
            .iter()
            .position(|p| p.name == format!("{prefix}_close"))
            .map_or(0, |i| i + 1)
            + n_inputs;
        protos.iter().skip(start).collect()
    };
    let mut at = 0usize;
    for (k, p) in planned.plans.iter().enumerate() {
        if p.kind != PKind::Out || !p.api {
            continue;
        }
        let (count, item) = (
            after
                .get(at)
                .ok_or_else(|| SessionError::new("an event output the header has no count for"))?,
            after
                .get(at + 1)
                .ok_or_else(|| SessionError::new("an event output the header has no _at for"))?,
        );
        at += 2;
        let f = rd.value_fn(Which::Port(k as u32), planned.descs[k].root, p.ck_item, false)?;
        let (run_c, ret) = (count.params[0].ty.clone(), item.ret.clone());
        let _ = write!(
            out,
            "uint32_t {cn}({run_c} run) {{\n  const bs_run *r = (const bs_run *)run;\n  u32 list, n;\n  if (!run || !bs_readable(r)) return 0;\n  list = bs_cps(r, {k}u)->q2;\n  if (!list || !bs_block(r, list, 12u)) return 0;\n  n = bs_u32(r, list + 4u);\n  if ({stride}u && (u64)n * {stride}u > 0xffffffffu) return 0;\n  return bs_block(r, list + {items}u, n * {stride}u) ? n : 0;\n}}\n\n{ret} {an}({run_c} run, uint32_t i) {{\n  {ret} z;\n  memset(&z, 0, sizeof z);\n  if (i >= {cn}(run)) return z;\n  return {f}(((const bs_run *)run)->x.mem, bs_cps((const bs_run *)run, {k}u)->q2 + {items}u + i * {stride}u);\n}}\n\n",
            cn = count.name,
            an = item.name,
            stride = p.stride,
            items = p.items_at,
        );
    }
    Ok(out)
}
