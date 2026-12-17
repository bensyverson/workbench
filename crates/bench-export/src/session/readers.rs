//! The readers of a run's memory: `<p>_state`, `<p>_builder` and every accessor the header declares
//! (design decisions 7 and 8). Each reads a value where it lies, following the descriptor table
//! (`desc.rs`: the layout function's offsets, so no layout rule is written twice) and the checked type
//! (the C names the header chose), and copies a record's own fields into the header's plain C struct.
//! Heap values stay in place behind handles.

use super::SessionError;
use crate::desc::{Desc, Kind};
use crate::header::{Gen, Proto, Scope};
use bench_check::ty::{BOOL, CHAR, F64, INT, STRING};
use bench_check::{Checked, TyId, TyKind};
use std::collections::{HashMap, HashSet};
use std::fmt::Write;

type Res<T> = Result<T, SessionError>;

/// Which table a node index belongs to.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Which {
    State,
    P,
    /// The `i`th port's own table (an event output's item), made by the ports half of the session.
    Port(u32),
}

fn at(w: Which) -> usize {
    match w {
        Which::State => 0,
        Which::P => 1,
        Which::Port(i) => 2 + i as usize,
    }
}

/// A union case: its name and its fields' names and types.
type Case = (String, Vec<(String, TyId)>);

/// A handle type that needs its accessors: what it points at.
struct Job {
    handle: String,
    kind: Kind,
    which: Which,
    node: u32,
    ty: TyId,
}

pub struct Readers<'a, 'g> {
    g: &'g mut Gen<'a>,
    ck: &'a Checked,
    descs: Vec<Option<&'g Desc>>,
    memo: HashMap<(usize, u32, TyId), String>,
    protos: String,
    bodies: String,
    counter: u32,
    jobs: Vec<Job>,
    seen: HashSet<String>,
    /// The param table's place of each top-level param, in table order (a held Param's reference is
    /// one more than its index); set by the session, empty when the Program has no params.
    pub ptab: Vec<u32>,
    ptab_used: bool,
}

/// The conjunction of C conditions: none is true, one stands as it is (a comparison needs no extra
/// parentheses), several are grouped.
fn conj(parts: &[String]) -> String {
    match parts {
        [] => "1".to_string(),
        [one] => one.clone(),
        many => format!("({})", many.join(" && ")),
    }
}

fn strip_range(ck: &Checked, mut ty: TyId) -> TyId {
    while let TyKind::Range { base, .. } = ck.types.kind(ty) {
        ty = *base;
    }
    ty
}

impl<'a, 'g> Readers<'a, 'g> {
    pub fn new(g: &'g mut Gen<'a>, state: &'g Desc, p: Option<&'g Desc>, ports: &'g [Desc]) -> Readers<'a, 'g> {
        let ck = g.ck;
        let mut descs = vec![Some(state), p];
        descs.extend(ports.iter().map(Some));
        Readers {
            g,
            ck,
            descs,
            memo: HashMap::new(),
            protos: String::new(),
            bodies: String::new(),
            counter: 0,
            jobs: Vec::new(),
            seen: HashSet::new(),
            ptab: Vec::new(),
            ptab_used: false,
        }
    }

    fn desc(&self, w: Which) -> Res<&'g Desc> {
        self.descs
            .get(at(w))
            .copied()
            .flatten()
            .ok_or_else(|| SessionError::new("a reader of a table that was not made"))
    }

    /// The function reading the value of `ty` at node `node` of table `w`: `T f(const uint8_t *m, u32 at)`.
    pub fn value_fn(&mut self, w: Which, node: u32, ty: TyId, lenient: bool) -> Res<String> {
        let key = (at(w), node, ty);
        if let Some(n) = self.memo.get(&key) {
            return Ok(n.clone());
        }
        let name = format!("bs_val{}", self.counter);
        self.counter += 1;
        self.memo.insert(key, name.clone());
        let desc = self.desc(w)?;
        let nd = desc.nodes[node as usize];
        let ck = self.ck;
        let ty = strip_range(ck, ty);
        // a box node reads as the handle a recursive type's field is; any other node as the type itself
        let cty = if nd.kind == Kind::Box {
            self.field_cty(ty)?
        } else {
            self.g
                .cty(ty)
                .map_err(|e| SessionError::new(format!("a type the header has no C form for: {e}")))?
        };
        let c = cty.c.clone();
        let mut b = String::new();
        let sig = format!("static {c} {name}(const uint8_t *m, uint32_t at)");
        let off = nd.off;
        let scalar = |b: &mut String| {
            let _ = write!(b, "  {c} v;\n  memcpy(&v, m + at + {off}u, sizeof v);\n  return v;\n");
        };
        match nd.kind {
            Kind::Int | Kind::IntX | Kind::Char | Kind::F64 | Kind::F32 => scalar(&mut b),
            Kind::Bool => {
                let _ = writeln!(b, "  return (m[at + {off}u] & 1u) != 0;");
            }
            Kind::Enum => {
                let _ = writeln!(b, "  return ({c})bs_rdu(m, at + {off}u, {}u);", nd.w);
            }
            Kind::Str | Kind::Bytes | Kind::List | Kind::Set | Kind::Map | Kind::Box => {
                let _ = write!(b, "  {c} v;\n  v.at_ = bs_rd32(m, at + {off}u);\n  return v;\n");
                self.job(w, nd.kind, node, ty, &c)?;
            }
            Kind::Unit => {
                return Err(SessionError::new(format!(
                    "a value of type `{}` has no bytes",
                    ck.types.show(ty)
                )));
            }
            Kind::Seq => self.seq(w, node, ty, &c, &mut b)?,
            Kind::Record => self.record(w, node, ty, &c, lenient, &mut b)?,
            Kind::Opt => {
                let TyKind::Optional(inner) = ck.types.kind(ty).clone() else {
                    return Err(SessionError::new("an optional node under a type that is not one"));
                };
                let f = self.value_fn(w, nd.a, inner, false)?;
                let _ = write!(
                    b,
                    "  {c} v;\n  memset(&v, 0, sizeof v);\n  v.has = (m[at + {off}u] & 1u) != 0;\n  if (v.has) v.value = {f}(m, at);\n  return v;\n"
                );
            }
            Kind::Union => self.union(w, node, ty, &c, &mut b)?,
        }
        let _ = writeln!(self.protos, "{sig};");
        let _ = write!(self.bodies, "{sig} {{\n{b}}}\n\n");
        Ok(name)
    }

    fn field_cty(&mut self, ty: TyId) -> Res<crate::header::CTy> {
        self.g
            .field_cty(ty)
            .map_err(|e| SessionError::new(format!("a type the header has no C form for: {e}")))
    }

    /// Notes that a handle's accessors are needed, once.
    fn job(&mut self, w: Which, kind: Kind, node: u32, ty: TyId, handle: &str) -> Res<()> {
        if self.seen.insert(handle.to_string()) {
            self.jobs.push(Job {
                handle: handle.to_string(),
                kind,
                which: w,
                node,
                ty,
            });
        }
        Ok(())
    }

    fn seq(&mut self, w: Which, node: u32, ty: TyId, c: &str, b: &mut String) -> Res<()> {
        let desc = self.desc(w)?;
        let nd = desc.nodes[node as usize];
        let kids: Vec<u32> = (0..u32::from(nd.n)).map(|i| desc.kids[(nd.a + i) as usize]).collect();
        let _ = write!(b, "  {c} v;\n  memset(&v, 0, sizeof v);\n");
        match self.ck.types.kind(ty).clone() {
            TyKind::Tuple(items) => {
                for (i, (k, t)) in kids.iter().zip(&items).enumerate() {
                    let f = self.value_fn(w, *k, *t, false)?;
                    let _ = writeln!(b, "  v._{i} = {f}(m, at);");
                }
            }
            TyKind::Vec(_) | TyKind::VecF(_) => {
                for (i, k) in kids.iter().enumerate() {
                    let comp = ["x", "y", "z", "w"][i];
                    let part = desc.nodes[*k as usize];
                    let _ = writeln!(b, "  memcpy(&v.{comp}, m + at + {}u, sizeof v.{comp});", part.off);
                }
            }
            _ => {
                return Err(SessionError::new(format!(
                    "a sequence node under the type `{}`",
                    self.ck.types.show(ty)
                )));
            }
        }
        b.push_str("  return v;\n");
        Ok(())
    }

    fn record(&mut self, w: Which, node: u32, ty: TyId, c: &str, lenient: bool, b: &mut String) -> Res<()> {
        let desc = self.desc(w)?;
        let nd = desc.nodes[node as usize];
        let TyKind::Record(d) = self.ck.types.kind(ty).clone() else {
            return Err(SessionError::new("a record node under a type that is not a record"));
        };
        let kids: Vec<u32> = (0..u32::from(nd.n)).map(|i| desc.kids[(nd.a + i) as usize]).collect();
        let fields = self.g.fields_of(d);
        if c == "wb_Blob" {
            // the host package's Blob: its size and its 64 hex digits of hash
            let size = kids
                .first()
                .copied()
                .ok_or_else(|| SessionError::new("a Blob with no size"))?;
            let hash = kids
                .get(1)
                .copied()
                .ok_or_else(|| SessionError::new("a Blob with no hash"))?;
            let (so, ho) = (desc.nodes[size as usize].off, desc.nodes[hash as usize].off);
            let _ = write!(
                b,
                "  wb_Blob v;\n  uint32_t p = bs_rd32(m, at + {ho}u);\n  uint32_t n = p ? bs_rd32(m, p + 4u) : 0u;\n  memset(&v, 0, sizeof v);\n  memcpy(&v.size, m + at + {so}u, sizeof v.size);\n  if (n > 64u) n = 64u;\n  if (p) memcpy(v.hash, m + p + 12u, n);\n  return v;\n"
            );
            return Ok(());
        }
        if c == "wb_WallTime" {
            let (e, o) = (kids[0], kids[1]);
            let (eo, oo) = (desc.nodes[e as usize].off, desc.nodes[o as usize].off);
            let _ = write!(
                b,
                "  wb_WallTime v;\n  memset(&v, 0, sizeof v);\n  memcpy(&v.epochMs, m + at + {eo}u, sizeof v.epochMs);\n  memcpy(&v.offsetMinutes, m + at + {oo}u, sizeof v.offsetMinutes);\n  return v;\n"
            );
            return Ok(());
        }
        if c == "int32_t" || c == "double" {
            // a held `Param`: its value is the record's one field, and the slot after it is a reference
            // to the param's place in the param table, which holds the value the run has now (an
            // adjust writes only there). So the read follows the reference: one source of truth for
            // every hold of the param, however many fields or records hold it. A copy with no
            // reference (0) is the record's own value.
            let k = kids
                .first()
                .copied()
                .ok_or_else(|| SessionError::new("a held Param with no value"))?;
            let f = self.value_fn(w, k, if c == "double" { F64 } else { INT }, false)?;
            if nd.w > 0 && !self.ptab.is_empty() {
                self.ptab_used = true;
                let at_ref = nd.w;
                let n = self.ptab.len();
                let _ = write!(
                    b,
                    "  u32 r = bs_rd32(m, at + {at_ref}u);\n  if (r >= 1u && r <= {n}u) {{\n    {c} v;\n    memcpy(&v, m + bs_ptab[r - 1u], sizeof v);\n    return v;\n  }}\n"
                );
            }
            let _ = writeln!(b, "  return {f}(m, at);");
            return Ok(());
        }
        let _ = write!(b, "  {c} v;\n  memset(&v, 0, sizeof v);\n");
        // The table's fields by name, not by place: a builder's table leaves out the fields it cannot
        // describe, as the header leaves out the fields with no C form, so the two lists differ in
        // length. A record's fields align with the table's by name; a field either leaves out is
        // not read, and a member name is claimed for every read field, in declaration order, as the
        // header's struct claims its members.
        let at_of: HashMap<&str, usize> = (0..usize::from(nd.n))
            .map(|i| (desc.names[nd.off as usize + i].as_str(), i))
            .collect();
        let declared: HashSet<&str> = fields.iter().map(|(n, _)| n.as_str()).collect();
        if let Some(n) = at_of.keys().find(|n| !declared.contains(*n)) {
            return Err(SessionError::new(format!(
                "the table has a field `{n}` that the record does not declare"
            )));
        }
        let mut scope = Scope::new();
        let mut any = false;
        for (fname, fty) in fields.iter() {
            match self.g.field_cty(*fty) {
                Ok(_) => {
                    let k = at_of.get(fname.as_str()).copied().ok_or_else(|| {
                        SessionError::new(format!(
                            "the field `{fname}` has a C form, but the table has no node for it"
                        ))
                    })?;
                    let member = scope.member(fname).map_err(|e| SessionError::new(e.to_string()))?;
                    let f = self.value_fn(w, kids[k], *fty, false)?;
                    let _ = writeln!(b, "  v.{member} = {f}(m, at);");
                    any = true;
                }
                // The header left the field out, as the table may have left it out too: neither reads it.
                Err(e) if lenient && e.no_form => {}
                Err(e) => return Err(SessionError::new(format!("{e}"))),
            }
        }
        if !any {
            b.push_str("  v.none_ = 0;\n");
        }
        b.push_str("  return v;\n");
        Ok(())
    }

    fn union(&mut self, w: Which, node: u32, ty: TyId, c: &str, b: &mut String) -> Res<()> {
        let desc = self.desc(w)?;
        let nd = desc.nodes[node as usize];
        let (tag_t, consts) = self
            .g
            .union_tags
            .get(c)
            .cloned()
            .ok_or_else(|| SessionError::new(format!("the union `{c}` has no tag constants")))?;
        let _ = tag_t;
        let (direct, cases): (bool, Vec<Case>) = match self.ck.types.kind(ty).clone() {
            TyKind::Union(d) => (false, self.g.cases_of(d)),
            TyKind::NameValue(_) | TyKind::Entry(_) => (
                true,
                ["int", "float", "string", "bool", "char"]
                    .iter()
                    .zip([INT, F64, STRING, BOOL, CHAR])
                    .map(|(n, t)| ((*n).to_string(), vec![("v".to_string(), t)]))
                    .collect(),
            ),
            _ => return Err(SessionError::new("a union node under a type that is not one")),
        };
        let mut scope = Scope::new();
        scope.reserve("is");
        let mut arms: Vec<Option<String>> = Vec::new();
        for (cname, fs) in &cases {
            if fs.is_empty() {
                arms.push(None);
            } else {
                arms.push(Some(scope.member(cname).map_err(|e| SessionError::new(e.to_string()))?));
            }
        }
        let _ = write!(
            b,
            "  {c} v;\n  memset(&v, 0, sizeof v);\n  switch (bs_rdu(m, at + {}u, {}u)) {{\n",
            nd.off, nd.w
        );
        for (i, (cname, fs)) in cases.iter().enumerate() {
            let _ = cname;
            let _ = writeln!(b, "    case {i}u:\n      v.is = {};", consts[i]);
            if let Some(arm) = &arms[i] {
                let list = desc.kids[(nd.a + i as u32) as usize];
                let rec = desc.kids[(list + 1) as usize];
                let rn = desc.nodes[rec as usize];
                let mut inner = Scope::new();
                for (j, (fname, fty)) in fs.iter().enumerate() {
                    let k = desc.kids[(rn.a + j as u32) as usize];
                    let f = self.value_fn(w, k, *fty, false)?;
                    if direct {
                        let _ = writeln!(b, "      v.{arm} = {f}(m, at);");
                    } else {
                        let fname = if fname.is_empty() { "value" } else { fname };
                        let m = inner.member(fname).map_err(|e| SessionError::new(e.to_string()))?;
                        let _ = writeln!(b, "      v.{arm}.{m} = {f}(m, at);");
                    }
                }
            }
            b.push_str("      break;\n");
        }
        b.push_str("    default:\n      break;\n  }\n  return v;\n");
        Ok(())
    }

    /// The expression `a == b` of two values of `ty` as C reads them (both in the run `r`), for a set's
    /// `has` and a map's `get`: floats are SameValueZero, text compares its bytes.
    fn eq(&mut self, ty: TyId, a: &str, b: &str) -> Res<String> {
        let ck = self.ck;
        let ty = strip_range(ck, ty);
        Ok(match ck.types.kind(ty).clone() {
            TyKind::Int(_) | TyKind::Bool | TyKind::Char | TyKind::Enum(_) => format!("{a} == {b}"),
            TyKind::Float(_) => format!("({a} == {b} || ({a} != {a} && {b} != {b}))"),
            TyKind::String | TyKind::NameKind(_) | TyKind::TypedName(..) => {
                format!("bs_str_eq(&run->bs, {a}.at_, {b}.at_)")
            }
            TyKind::Tuple(items) => {
                let mut parts = Vec::new();
                for (i, t) in items.iter().enumerate() {
                    parts.push(self.eq(*t, &format!("{a}._{i}"), &format!("{b}._{i}"))?);
                }
                conj(&parts)
            }
            TyKind::Vec(n) | TyKind::VecF(n) => {
                let parts: Vec<String> = ["x", "y", "z", "w"][..usize::from(n.min(4))]
                    .iter()
                    .map(|m| format!("({a}.{m} == {b}.{m} || ({a}.{m} != {a}.{m} && {b}.{m} != {b}.{m}))"))
                    .collect();
                conj(&parts)
            }
            TyKind::Optional(inner) => {
                let e = self.eq(inner, &format!("{a}.value"), &format!("{b}.value"))?;
                format!("({a}.has == {b}.has && (!{a}.has || {e}))")
            }
            TyKind::Record(d) => {
                let fields = self.g.fields_of(d);
                let mut scope = Scope::new();
                let mut parts = Vec::new();
                for (n, t) in &fields {
                    let m = scope.member(n).map_err(|e| SessionError::new(e.to_string()))?;
                    parts.push(self.eq(*t, &format!("{a}.{m}"), &format!("{b}.{m}"))?);
                }
                conj(&parts)
            }
            _ => {
                return Err(SessionError::new(format!(
                    "a lookup by a key of type `{}` (only numbers, text, enums, tuples, vectors, optionals and records of those can be searched for)",
                    ck.types.show(ty)
                )));
            }
        })
    }

    /// Writes every accessor the header declares, then answers the whole text: prototypes, then bodies.
    pub fn finish(mut self, protos: &[Proto]) -> Res<(String, String)> {
        let mut defined: HashSet<String> = HashSet::new();
        let mut done = 0;
        while done < self.jobs.len() {
            let (handle, kind, which, node, ty) = {
                let j = &self.jobs[done];
                (j.handle.clone(), j.kind, j.which, j.node, j.ty)
            };
            done += 1;
            self.accessors(&handle, kind, which, node, ty, protos, &mut defined)?;
        }
        for p in protos {
            if !defined.contains(&p.name) {
                return Err(SessionError::new(format!(
                    "the header declares `{}`, a reader of a type this leaf does not reach (a type only a port holds)",
                    p.name
                )));
            }
        }
        if self.ptab_used {
            let at: Vec<String> = self.ptab.iter().map(|a| format!("{a}u")).collect();
            let table = format!("static const u32 bs_ptab[] = {{ {} }};\n\n", at.join(", "));
            return Ok((self.protos, table + &self.bodies));
        }
        Ok((self.protos, self.bodies))
    }

    #[allow(clippy::too_many_arguments)]
    fn accessors(
        &mut self,
        handle: &str,
        kind: Kind,
        w: Which,
        node: u32,
        ty: TyId,
        protos: &[Proto],
        defined: &mut HashSet<String>,
    ) -> Res<()> {
        let desc = self.desc(w)?;
        let nd = desc.nodes[node as usize];
        let ck = self.ck;
        let find = |suffix: &str| -> Res<&Proto> {
            let want = format!("{handle}_{suffix}");
            protos
                .iter()
                .find(|p| p.name == want)
                .ok_or_else(|| SessionError::new(format!("the header does not declare `{want}`")))
        };
        let sig = |p: &Proto| {
            let params: Vec<String> = p.params.iter().map(|a| format!("{} {}", a.ty, a.name)).collect();
            format!("{} {}({})", p.ret, p.name, params.join(", "))
        };
        let zero = |c: &str| format!("  {c} z;\n  memset(&z, 0, sizeof z);\n");
        let mut out = String::new();
        let define = |p: &Proto, body: String, out: &mut String, defined: &mut HashSet<String>| {
            let _ = write!(out, "{} {{\n{body}}}\n\n", sig(p));
            defined.insert(p.name.clone());
        };
        match kind {
            Kind::Str => {
                let p = find("text")?;
                let body = "  wb_text t;\n  t.utf8 = \"\";\n  t.len = 0;\n  if (bs_readable(&run->bs) && s.at_ && bs_block(&run->bs, s.at_, 12u)) {\n    uint32_t n = bs_u32(&run->bs, s.at_ + 4u);\n    if (bs_block(&run->bs, s.at_ + 12u, n)) {\n      t.utf8 = (const char *)run->bs.x.mem + s.at_ + 12u;\n      t.len = n;\n    }\n  }\n  return t;\n".to_string();
                define(p, body, &mut out, defined);
            }
            Kind::Bytes => {
                let (pc, pd) = (find("count")?, find("data")?);
                let body = "  return bs_readable(&run->bs) && b.at_ && bs_block(&run->bs, b.at_, 12u) ? bs_u32(&run->bs, b.at_ + 4u) : 0u;\n".to_string();
                define(pc, body, &mut out, defined);
                let body = "  uint32_t n = bs_readable(&run->bs) && b.at_ && bs_block(&run->bs, b.at_, 12u) ? bs_u32(&run->bs, b.at_ + 4u) : 0u;\n  return n && bs_block(&run->bs, b.at_ + 12u, n) ? run->bs.x.mem + b.at_ + 12u : NULL;\n".to_string();
                define(pd, body, &mut out, defined);
            }
            Kind::List | Kind::Set => {
                let elem = match ck.types.kind(ty).clone() {
                    TyKind::List { elem, .. } | TyKind::Set(elem) => elem,
                    _ => return Err(SessionError::new("a list node under a type that is not one")),
                };
                let h = if kind == Kind::List { "l" } else { "s" };
                let f = self.value_fn(w, nd.a, elem, false)?;
                let ec = self.field_cty(elem)?.c;
                let (pc, pa) = (find("count")?, find("at")?);
                let count = format!(
                    "  return bs_readable(&run->bs) && {h}.at_ && bs_block(&run->bs, {h}.at_, 12u) ? bs_u32(&run->bs, {h}.at_ + 4u) : 0u;\n"
                );
                define(pc, count, &mut out, defined);
                let body = format!(
                    "{}  if (i < {}_count(run, {h}))\n    return {f}(run->bs.x.mem, {h}.at_ + {}u + i * {}u);\n  return z;\n",
                    zero(&ec),
                    handle,
                    nd.n,
                    nd.b
                );
                define(pa, body, &mut out, defined);
                if kind == Kind::Set {
                    let ph = find("has")?;
                    let arg = ph.params.last().map(|a| a.ty.clone()).unwrap_or_default();
                    let cmp = if arg == "const char *" {
                        "bs_str_eq_c(&run->bs, item.at_, member)".to_string()
                    } else {
                        self.eq(elem, "item", "member")?
                    };
                    let body = format!(
                        "  uint32_t n = {handle}_count(run, s);\n  uint32_t i;\n  for (i = 0; i < n; i++) {{\n    {ec} item = {handle}_at(run, s, i);\n    if ({cmp}) return true;\n  }}\n  return false;\n"
                    );
                    define(ph, body, &mut out, defined);
                }
            }
            Kind::Map => {
                let (kt, vt) = match ck.types.kind(ty).clone() {
                    TyKind::Map(k, v, _) => (k, v),
                    _ => return Err(SessionError::new("a map node under a type that is not one")),
                };
                let (kn, vn) = (desc.kids[nd.a as usize], desc.kids[nd.a as usize + 1]);
                let (kf, vf) = (self.value_fn(w, kn, kt, false)?, self.value_fn(w, vn, vt, false)?);
                let (kc, vc) = (self.field_cty(kt)?.c, self.field_cty(vt)?.c);
                let (pc, pk, pv, pg) = (find("count")?, find("key")?, find("value")?, find("get")?);
                define(
                    pc,
                    "  return bs_readable(&run->bs) && m.at_ && bs_block(&run->bs, m.at_, 12u) ? bs_u32(&run->bs, m.at_ + 4u) : 0u;\n"
                        .to_string(),
                    &mut out,
                    defined,
                );
                define(
                    pk,
                    format!(
                        "{}  if (i < {handle}_count(run, m))\n    return {kf}(run->bs.x.mem, m.at_ + {}u + i * {}u);\n  return z;\n",
                        zero(&kc),
                        nd.n,
                        nd.b
                    ),
                    &mut out,
                    defined,
                );
                define(
                    pv,
                    format!(
                        "{}  if (i < {handle}_count(run, m))\n    return {vf}(run->bs.x.mem, m.at_ + {}u + i * {}u);\n  return z;\n",
                        zero(&vc),
                        nd.n,
                        nd.b
                    ),
                    &mut out,
                    defined,
                );
                let arg = pg.params.get(2).map(|a| a.ty.clone()).unwrap_or_default();
                let cmp = if arg == "const char *" {
                    "bs_str_eq_c(&run->bs, item.at_, key)".to_string()
                } else {
                    self.eq(kt, "item", "key")?
                };
                define(
                    pg,
                    format!(
                        "  uint32_t n = {handle}_count(run, m);\n  uint32_t i;\n  for (i = 0; i < n; i++) {{\n    {kc} item = {handle}_key(run, m, i);\n    if ({cmp}) {{\n      if (value) *value = {handle}_value(run, m, i);\n      return true;\n    }}\n  }}\n  return false;\n"
                    ),
                    &mut out,
                    defined,
                );
            }
            Kind::Box => {
                let pg = find("get")?;
                let f = self.value_fn(w, nd.a, ty, false)?;
                let c = self.g.cty(ty).map_err(|e| SessionError::new(e.to_string()))?.c;
                define(
                    pg,
                    format!(
                        "{}  if (bs_readable(&run->bs) && r.at_ && bs_block(&run->bs, r.at_, {}u))\n    return {f}(run->bs.x.mem, r.at_ + {}u);\n  return z;\n",
                        zero(&c),
                        nd.b.max(4),
                        nd.b
                    ),
                    &mut out,
                    defined,
                );
            }
            _ => return Err(SessionError::new("a handle that is not a block")),
        }
        self.bodies.push_str(&out);
        Ok(())
    }
}
