//! Bench types as C types: scalars, plain structs and enums for what a caller holds by value, and
//! handles (with their accessor prototypes) for what stays in the run's memory (decisions 7 and 8).

use super::HeaderError;
use super::names::{Scope, check_ident};
use bench_check::{Checked, DeclInfo, DeclRef, FloatTy, IntTy, TyId, TyKind};
use std::collections::HashMap;

pub type Res<T> = Result<T, HeaderError>;

/// A union case as the generator holds it: its name and its fields (name, type, `///`).
pub(super) type CaseShape = (String, Vec<(String, TyId, Option<String>)>);

/// A C type of the header: how it is written, and the name it lends to generated names around it.
#[derive(Clone, Debug)]
pub struct CTy {
    pub c: String,
    pub short: String,
}

impl CTy {
    pub(super) fn new(c: impl Into<String>, short: impl Into<String>) -> CTy {
        CTy {
            c: c.into(),
            short: short.into(),
        }
    }
}

/// One argument of a prototype.
#[derive(Clone, Debug)]
pub struct Param {
    pub ty: String,
    pub name: String,
}

/// A function the header declares; the stub is made from these.
#[derive(Clone, Debug)]
pub struct Proto {
    pub ret: String,
    pub name: String,
    pub params: Vec<Param>,
    /// Written above the declaration; none for the accessors.
    pub doc: Option<String>,
}

/// What the stub's main reads of a type, so it touches every member.
#[derive(Clone, Debug)]
pub enum Touch {
    /// A struct and the member paths it has (`x`, `leaf.n`).
    Struct {
        ty: String,
        members: Vec<String>,
    },
    Enum {
        constants: Vec<String>,
    },
}

/// What a Bench state, a port record or a builder becomes, read from the checked tree.
pub struct Gen<'a> {
    pub ck: &'a Checked,
    pub prefix: String,
    pub globals: Scope,
    pub(super) cache: HashMap<String, CTy>,
    pub(super) boxed_memo: HashMap<DeclRef, bool>,
    /// `typedef` lines of the handles, in the order they were first needed.
    pub handles: Vec<String>,
    /// Struct and enum definitions, each after the ones it holds by value.
    pub defs: Vec<String>,
    /// Every accessor, in the order the handles were made.
    pub readers: Vec<Proto>,
    pub touches: Vec<Touch>,
    /// The constants an enum's members became, by the enum's C name (the session's readers cast to it).
    pub enum_consts: HashMap<String, Vec<String>>,
    /// A union's tag type and its case constants, by the union's C name.
    pub union_tags: HashMap<String, (String, Vec<String>)>,
    /// The C member of a record's field, by declaration and field index.
    pub(super) members: HashMap<(DeclRef, usize), String>,
}

/// A doc comment as a C comment at `indent`.
pub fn comment(indent: &str, text: &str) -> String {
    let clean = text.replace("*/", "* /");
    let lines: Vec<&str> = clean.lines().collect();
    match lines.as_slice() {
        [] => String::new(),
        [one] => format!("{indent}/* {} */\n", one.trim()),
        many => {
            let mut s = format!("{indent}/* {}\n", many[0].trim());
            for l in &many[1..] {
                let l = l.trim();
                if l.is_empty() {
                    s.push_str(&format!("{indent} *\n"));
                } else {
                    s.push_str(&format!("{indent} * {l}\n"));
                }
            }
            s.push_str(&format!("{indent} */\n"));
            s
        }
    }
}

fn int_c(i: IntTy) -> &'static str {
    match i {
        IntTy::Int => "int32_t",
        IntTy::U8 => "uint8_t",
        IntTy::U16 => "uint16_t",
        IntTy::I16 => "int16_t",
        IntTy::U32 => "uint32_t",
        IntTy::I64 => "int64_t",
        IntTy::U64 => "uint64_t",
    }
}

/// The kit's `host` package record called `name`, which `wb.h` writes once for every export.
pub(super) fn host_record(ck: &Checked, d: DeclRef, name: &str) -> bool {
    ck.file(d.file).pkg.as_deref() == Some("host") && ck.decl_name(d) == Some(name)
}

/// The core's `Param<T>` records: a held value the caller reads as the value.
pub(super) fn param_record(ck: &Checked, d: DeclRef) -> Option<CTy> {
    if d.file != ck.core_file {
        return None;
    }
    match ck.decl_name(d)? {
        "ParamInt" => Some(CTy::new("int32_t", "int")),
        "ParamF64" => Some(CTy::new("double", "f64")),
        _ => None,
    }
}

impl<'a> Gen<'a> {
    pub fn new(ck: &'a Checked, prefix: &str) -> Gen<'a> {
        Gen {
            ck,
            prefix: prefix.to_string(),
            globals: Scope::new(),
            cache: HashMap::new(),
            boxed_memo: HashMap::new(),
            handles: Vec::new(),
            defs: Vec::new(),
            readers: Vec::new(),
            touches: Vec::new(),
            enum_consts: HashMap::new(),
            union_tags: HashMap::new(),
            members: HashMap::new(),
        }
    }

    /// A new global name `<prefix>_<name>`.
    pub fn global(&mut self, name: &str) -> Res<String> {
        check_ident(name)?;
        let want = format!("{}_{name}", self.prefix);
        Ok(self.globals.claim(&want))
    }

    /// The name without its prefix: what a composite's name is built from.
    pub(super) fn short_of(&self, c: &str) -> String {
        c.strip_prefix(&format!("{}_", self.prefix)).unwrap_or(c).to_string()
    }

    pub fn is_stringlike(&self, ty: TyId) -> bool {
        match self.ck.types.kind(ty) {
            TyKind::String | TyKind::NameKind(_) | TyKind::TypedName(..) => true,
            TyKind::Range { base, .. } => self.is_stringlike(*base),
            _ => false,
        }
    }

    pub fn is_host_blob(&self, ty: TyId) -> bool {
        matches!(self.ck.types.kind(ty), TyKind::Record(d) if host_record(self.ck, *d, "Blob"))
    }

    /// Whether a value of `ty` holds a counted block (a string, list, map, set, bytes or box), so a
    /// caller cannot give one as plain arguments.
    pub fn has_heap(&mut self, ty: TyId) -> bool {
        let ck = self.ck;
        match ck.types.kind(ty).clone() {
            TyKind::String
            | TyKind::NameKind(_)
            | TyKind::TypedName(..)
            | TyKind::Bytes
            | TyKind::List { .. }
            | TyKind::Map(..)
            | TyKind::Set(_) => true,
            TyKind::Tuple(items) => items.iter().any(|t| self.has_heap(*t)),
            TyKind::Optional(i) => self.has_heap(i),
            TyKind::Range { base, .. } => self.has_heap(base),
            TyKind::Record(d) => {
                !host_record(ck, d, "Blob")
                    && (self.is_boxed(ty) || self.fields_of(d).iter().any(|(_, t)| self.has_heap(*t)))
            }
            TyKind::Union(d) => {
                self.is_boxed(ty)
                    || self
                        .cases_of(d)
                        .iter()
                        .any(|(_, fs)| fs.iter().any(|(_, t)| self.has_heap(*t)))
            }
            _ => false,
        }
    }

    pub fn fields_of(&self, d: DeclRef) -> Vec<(String, TyId)> {
        match self.ck.decl(d) {
            Some(DeclInfo::Record { fields }) => fields.iter().map(|f| (f.name.clone(), f.ty)).collect(),
            _ => Vec::new(),
        }
    }

    pub fn cases_of(&self, d: DeclRef) -> Vec<(String, Vec<(String, TyId)>)> {
        match self.ck.decl(d) {
            Some(DeclInfo::Union { cases }) => cases
                .iter()
                .map(|c| {
                    (
                        c.name.clone(),
                        c.fields.iter().map(|f| (f.name.clone(), f.ty)).collect(),
                    )
                })
                .collect(),
            _ => Vec::new(),
        }
    }

    /// A record or union that contains itself without a counted block between (bench-lir's
    /// `is_boxed`): a field of it is held through a box.
    pub fn is_boxed(&mut self, ty: TyId) -> bool {
        let ck = self.ck;
        let d = match ck.types.kind(ty) {
            TyKind::Record(d) | TyKind::Union(d) => *d,
            _ => return false,
        };
        if let Some(b) = self.boxed_memo.get(&d) {
            return *b;
        }
        let mut seen: Vec<TyId> = Vec::new();
        let mut stack = self.inline_children(ty);
        let mut found = false;
        while let Some(t) = stack.pop() {
            if t == ty {
                found = true;
                break;
            }
            if seen.contains(&t) {
                continue;
            }
            seen.push(t);
            stack.extend(self.inline_children(t));
        }
        self.boxed_memo.insert(d, found);
        found
    }

    pub(super) fn inline_children(&self, ty: TyId) -> Vec<TyId> {
        match self.ck.types.kind(ty) {
            TyKind::Tuple(items) => items.clone(),
            TyKind::Optional(i) => vec![*i],
            TyKind::Range { base, .. } => vec![*base],
            TyKind::Record(d) => self.fields_of(*d).into_iter().map(|(_, t)| t).collect(),
            TyKind::Union(d) => self
                .cases_of(*d)
                .into_iter()
                .flat_map(|(_, fs)| fs.into_iter().map(|(_, t)| t))
                .collect(),
            _ => Vec::new(),
        }
    }

    /// The type of a field, tuple item or optional's value: a recursive type is held through its box.
    pub fn field_cty(&mut self, ty: TyId) -> Res<CTy> {
        if self.is_boxed(ty) {
            let inner = self.cty(ty)?;
            return self.boxed(inner);
        }
        self.cty(ty)
    }

    /// The C type of a value of `ty`, made (with what it needs) the first time it is asked for.
    pub fn cty(&mut self, ty: TyId) -> Res<CTy> {
        let ck = self.ck;
        match ck.types.kind(ty).clone() {
            TyKind::Int(i) => Ok(CTy::new(int_c(i), i.name())),
            TyKind::Float(FloatTy::F64) => Ok(CTy::new("double", "f64")),
            TyKind::Float(_) => Ok(CTy::new("float", "f32")),
            TyKind::Bool => Ok(CTy::new("bool", "bool")),
            TyKind::Char => Ok(CTy::new("uint32_t", "Char")),
            TyKind::String | TyKind::NameKind(_) | TyKind::TypedName(..) => self.string(),
            TyKind::Bytes => self.bytes(),
            TyKind::Vec(n) => self.vector(n, false),
            TyKind::VecF(n) => self.vector(n, true),
            TyKind::Range { base, .. } => self.cty(base),
            TyKind::List { elem, .. } => {
                let e = self.cty(elem)?;
                self.list(e)
            }
            TyKind::Set(elem) => {
                let e = self.cty(elem)?;
                self.set(e, elem)
            }
            TyKind::Map(k, v, _) => {
                let kc = self.cty(k)?;
                let vc = self.cty(v)?;
                self.map(kc, k, vc)
            }
            TyKind::Tuple(items) => {
                let mut parts = Vec::new();
                for t in items {
                    parts.push(self.field_cty(t)?);
                }
                self.tuple(parts)
            }
            TyKind::Optional(inner) => {
                let i = self.field_cty(inner)?;
                self.optional(i)
            }
            TyKind::Enum(d) => self.enumeration(d),
            TyKind::Record(d) => {
                if host_record(ck, d, "Blob") {
                    return Ok(CTy::new("wb_Blob", "Blob"));
                }
                if host_record(ck, d, "WallTime") {
                    return Ok(CTy::new("wb_WallTime", "WallTime"));
                }
                if let Some(p) = param_record(ck, d) {
                    return Ok(p);
                }
                self.record(d)
            }
            TyKind::Union(d) => self.union(d),
            TyKind::NameValue(d) | TyKind::Entry(d) => self.name_value(d),
            TyKind::Func { .. } => err_no_form(ck, ty, "a function value"),
            TyKind::Handle(_) | TyKind::Path(_) | TyKind::Control(_) => {
                err_no_form(ck, ty, "a workbench handle, path or control")
            }
            TyKind::RecordOf(..) => err_no_form(ck, ty, "the view package's generic record"),
            TyKind::Unit | TyKind::Never | TyKind::Error | TyKind::Param(_) => err_no_form(ck, ty, "this type"),
        }
    }

    // ---- handles ----

    pub(super) fn handle(&mut self, key: String, short: String) -> Res<(CTy, bool)> {
        if let Some(t) = self.cache.get(&key) {
            return Ok((t.clone(), false));
        }
        let c = self.global(&short)?;
        let short = self.short_of(&c);
        self.handles.push(format!("typedef struct {{ uint32_t at_; }} {c};\n"));
        let t = CTy { c, short };
        self.cache.insert(key, t.clone());
        Ok((t, true))
    }

    pub(super) fn reader(&mut self, ret: &str, name: String, rest: &[(&str, &str)]) {
        let mut params = vec![Param {
            ty: format!("const {}_run *", self.prefix),
            name: "run".into(),
        }];
        params.extend(rest.iter().map(|(t, n)| Param {
            ty: (*t).to_string(),
            name: (*n).to_string(),
        }));
        self.readers.push(Proto {
            ret: ret.into(),
            name,
            params,
            doc: None,
        });
    }

    pub fn string(&mut self) -> Res<CTy> {
        let (t, new) = self.handle("String".into(), "String".into())?;
        if new {
            self.reader("wb_text", format!("{}_text", t.c), &[(&t.c, "s")]);
        }
        Ok(t)
    }

    pub(super) fn bytes(&mut self) -> Res<CTy> {
        let (t, new) = self.handle("Bytes".into(), "Bytes".into())?;
        if new {
            self.reader("uint32_t", format!("{}_count", t.c), &[(&t.c, "b")]);
            self.reader("const uint8_t *", format!("{}_data", t.c), &[(&t.c, "b")]);
        }
        Ok(t)
    }

    pub(super) fn list(&mut self, e: CTy) -> Res<CTy> {
        let (t, new) = self.handle(format!("list:{}:{}", e.c, e.short), format!("list_{}", e.short))?;
        if new {
            self.reader("uint32_t", format!("{}_count", t.c), &[(&t.c, "l")]);
            self.reader(&e.c, format!("{}_at", t.c), &[(&t.c, "l"), ("uint32_t", "i")]);
        }
        Ok(t)
    }

    pub(super) fn set(&mut self, e: CTy, elem: TyId) -> Res<CTy> {
        let (t, new) = self.handle(format!("set:{}:{}", e.c, e.short), format!("set_{}", e.short))?;
        if new {
            let member = self.arg_c(&e, elem);
            self.reader("uint32_t", format!("{}_count", t.c), &[(&t.c, "s")]);
            self.reader(&e.c, format!("{}_at", t.c), &[(&t.c, "s"), ("uint32_t", "i")]);
            self.reader("bool", format!("{}_has", t.c), &[(&t.c, "s"), (&member, "member")]);
        }
        Ok(t)
    }

    pub(super) fn map(&mut self, k: CTy, key: TyId, v: CTy) -> Res<CTy> {
        let (t, new) = self.handle(
            format!("map:{}:{}:{}:{}", k.c, k.short, v.c, v.short),
            format!("map_{}_{}", k.short, v.short),
        )?;
        if new {
            let key_arg = self.arg_c(&k, key);
            let out = format!("{} *", v.c);
            self.reader("uint32_t", format!("{}_count", t.c), &[(&t.c, "m")]);
            self.reader(&k.c, format!("{}_key", t.c), &[(&t.c, "m"), ("uint32_t", "i")]);
            self.reader(&v.c, format!("{}_value", t.c), &[(&t.c, "m"), ("uint32_t", "i")]);
            self.reader(
                "bool",
                format!("{}_get", t.c),
                &[(&t.c, "m"), (&key_arg, "key"), (&out, "value")],
            );
        }
        Ok(t)
    }

    /// A box: what a recursive type's field is.
    pub(super) fn boxed(&mut self, inner: CTy) -> Res<CTy> {
        let (t, new) = self.handle(format!("ref:{}", inner.c), format!("ref_{}", inner.short))?;
        if new {
            self.reader(&inner.c, format!("{}_get", t.c), &[(&t.c, "r")]);
        }
        Ok(t)
    }

    /// How a key or member is written in a lookup: text as `const char *`, anything else as itself.
    pub(super) fn arg_c(&self, c: &CTy, ty: TyId) -> String {
        if self.is_stringlike(ty) {
            "const char *".into()
        } else {
            c.c.clone()
        }
    }
}

fn err_no_form(ck: &Checked, ty: TyId, what: &str) -> Res<CTy> {
    Err(HeaderError::no_form(
        format!("type `{}`", ck.types.show(ty)),
        format!("is {what}, which has no C form"),
    ))
}
