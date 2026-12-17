//! The plain values of a header: vectors, tuples, optionals, enums, records and unions, with the
//! comments their `///` give (design decision 8: C-native structs, never the layout's form).

use super::HeaderError;
use super::ctypes::{CTy, CaseShape, Gen, Res, Touch, comment, param_record};
use super::names::Scope;
use bench_check::ty::{BOOL, CHAR, F64, INT, STRING};
use bench_check::{DeclInfo, DeclRef, TyId, TyKind};
use bench_syntax::ast::Decl;

impl Gen<'_> {
    pub(super) fn vector(&mut self, n: u8, single: bool) -> Res<CTy> {
        let short = format!("vec{n}{}", if single { "f" } else { "" });
        if let Some(t) = self.cache.get(&short) {
            return Ok(t.clone());
        }
        let c = self.global(&short)?;
        let comps = &["x", "y", "z", "w"][..usize::from(n.min(4))];
        let part = if single { "float" } else { "double" };
        self.defs
            .push(format!("typedef struct {c} {{ {part} {}; }} {c};\n", comps.join(", ")));
        self.touches.push(Touch::Struct {
            ty: c.clone(),
            members: comps.iter().map(|s| (*s).to_string()).collect(),
        });
        let t = CTy {
            short: self.short_of(&c),
            c,
        };
        self.cache.insert(short, t.clone());
        Ok(t)
    }

    pub(super) fn tuple(&mut self, parts: Vec<CTy>) -> Res<CTy> {
        let key = format!(
            "tuple:{}",
            parts
                .iter()
                .map(|p| format!("{}:{}", p.c, p.short))
                .collect::<Vec<_>>()
                .join(",")
        );
        if let Some(t) = self.cache.get(&key) {
            return Ok(t.clone());
        }
        let short = format!(
            "tuple_{}",
            parts.iter().map(|p| p.short.as_str()).collect::<Vec<_>>().join("_")
        );
        let c = self.global(&short)?;
        let mut text = format!("typedef struct {c} {{\n");
        let mut members = Vec::new();
        for (i, p) in parts.iter().enumerate() {
            text.push_str(&format!("  {} _{i};\n", p.c));
            members.push(format!("_{i}"));
        }
        text.push_str(&format!("}} {c};\n"));
        self.defs.push(text);
        self.touches.push(Touch::Struct { ty: c.clone(), members });
        let t = CTy {
            short: self.short_of(&c),
            c,
        };
        self.cache.insert(key, t.clone());
        Ok(t)
    }

    pub(super) fn optional(&mut self, inner: CTy) -> Res<CTy> {
        let key = format!("opt:{}:{}", inner.c, inner.short);
        if let Some(t) = self.cache.get(&key) {
            return Ok(t.clone());
        }
        let c = self.global(&format!("opt_{}", inner.short))?;
        self.defs.push(format!(
            "/* An optional: `value` holds something only when `has`; it is zero otherwise. */\n\
             typedef struct {c} {{ bool has; {} value; }} {c};\n",
            inner.c
        ));
        self.touches.push(Touch::Struct {
            ty: c.clone(),
            members: vec!["has".into(), "value".into()],
        });
        let t = CTy {
            short: self.short_of(&c),
            c,
        };
        self.cache.insert(key, t.clone());
        Ok(t)
    }

    pub(super) fn enumeration(&mut self, d: DeclRef) -> Res<CTy> {
        let key = format!("decl:{}.{}", d.file.0, d.index);
        if let Some(t) = self.cache.get(&key) {
            return Ok(t.clone());
        }
        let name = self.ck.decl_name(d).unwrap_or("Enum").to_string();
        let c = self.global(&name)?;
        let t = CTy {
            short: self.short_of(&c),
            c: c.clone(),
        };
        self.cache.insert(key, t.clone());
        let members = match self.ck.decl(d) {
            Some(DeclInfo::Enum { members }) => members.clone(),
            _ => return Err(HeaderError::new(format!("enum `{name}`"), "is not a declared enum")),
        };
        let mut constants = Vec::new();
        for m in &members {
            constants.push(self.global(&format!("{name}_{m}"))?);
        }
        let docs: Vec<Option<String>> = (0..members.len()).map(|i| self.member_doc(d, i)).collect();
        let mut text = self.doc_of(d);
        text.push_str(&self.enum_typedef(&c, &constants, &docs));
        self.defs.push(text);
        self.enum_consts.insert(c, constants.clone());
        self.touches.push(Touch::Enum { constants });
        Ok(t)
    }

    /// The `///` above a declaration, as a comment.
    pub(super) fn doc_of(&self, d: DeclRef) -> String {
        let decl = self.ck.file(d.file).parsed.file.decls.get(d.index as usize);
        decl.and_then(|x| x.head().doc.as_deref())
            .map(|t| comment("", t))
            .unwrap_or_default()
    }

    /// The `///` above field `i` of a record or of a case of a union.
    pub(super) fn field_doc(&self, d: DeclRef, case: Option<usize>, i: usize) -> Option<String> {
        let decl = self.ck.file(d.file).parsed.file.decls.get(d.index as usize)?;
        let fields = match (decl, case) {
            (Decl::Record { fields, .. }, None) | (Decl::Builder { fields, .. }, None) => fields,
            (Decl::Union { cases, .. }, Some(c)) => &cases.get(c)?.fields,
            _ => return None,
        };
        fields.get(i)?.doc.clone()
    }

    /// The `///` above member `i` of an enum or above case `i` of a union.
    pub(super) fn member_doc(&self, d: DeclRef, i: usize) -> Option<String> {
        let decl = self.ck.file(d.file).parsed.file.decls.get(d.index as usize)?;
        match decl {
            Decl::Enum { members, .. } => members.get(i)?.doc.clone(),
            Decl::Union { cases, .. } => cases.get(i)?.doc.clone(),
            _ => None,
        }
    }

    /// A `typedef enum` of the constants: one per line, the doc above or beside each, once any
    /// member carries one; the one line it was before when none does.
    fn enum_typedef(&self, c: &str, constants: &[String], docs: &[Option<String>]) -> String {
        if !docs.iter().any(Option::is_some) {
            return format!("typedef enum {c} {{ {} }} {c};\n", constants.join(", "));
        }
        let mut body = String::new();
        for (i, k) in constants.iter().enumerate() {
            let comma = if i + 1 < constants.len() { "," } else { "" };
            body.push_str(&self.member_text("  ", &format!("{k}{comma}"), docs[i].clone(), Vec::new()));
        }
        format!("typedef enum {c} {{\n{body}}} {c};\n")
    }

    /// The notes a field carries beyond its type: what `out`, `persist` and `keep` mean, a held param,
    /// a range.
    pub(super) fn field_notes(&self, d: DeclRef, i: usize, ty: TyId) -> Vec<String> {
        let mut notes = Vec::new();
        let decl = self.ck.file(d.file).parsed.file.decls.get(d.index as usize);
        if let Some(Decl::Record { fields, .. }) = decl
            && let Some(f) = fields.get(i)
        {
            if f.out {
                notes.push("out".to_string());
            }
            if f.persist {
                notes.push("persist: kept between runs through the host's store".to_string());
            }
            if f.keep {
                notes.push("keep: survives an edit that runs init again".to_string());
            }
        }
        if let TyKind::Record(r) = self.ck.types.kind(ty)
            && let Some(p) = param_record(self.ck, *r)
        {
            let what = if p.c == "double" { "Param<f64>" } else { "Param<int>" };
            notes.push(format!("{what}: its value"));
        }
        if let TyKind::Range { lo, hi, .. } = self.ck.types.kind(ty) {
            notes.push(format!("{} to {}", f64::from_bits(*lo), f64::from_bits(*hi)));
        }
        notes
    }

    /// One member line (or several, with its comment above): `line` is the member as it is
    /// written — a record field `double x;` or an enum constant `C_off,` — and the doc and the
    /// notes go above it or beside it.
    pub(super) fn member_text(&self, indent: &str, line: &str, doc: Option<String>, notes: Vec<String>) -> String {
        let mut parts: Vec<String> = Vec::new();
        if let Some(d) = doc {
            parts.push(d.trim().to_string());
        }
        parts.extend(notes);
        let text = parts.join("\n");
        if text.is_empty() {
            return format!("{indent}{line}\n");
        }
        if !text.contains('\n') && text.len() <= 60 {
            return format!("{indent}{line} /* {} */\n", text.replace("*/", "* /"));
        }
        format!("{}{indent}{line}\n", comment(indent, &text))
    }

    pub(super) fn record(&mut self, d: DeclRef) -> Res<CTy> {
        self.record_of(d, false)
    }

    /// The builder's record: a field with no C form (a function the Program was built with) is left
    /// out and named in the record's comment, since a caller reads the builder only for its values.
    pub fn builder_record(&mut self, d: DeclRef) -> Res<CTy> {
        self.record_of(d, true)
    }

    pub(super) fn record_of(&mut self, d: DeclRef, lenient: bool) -> Res<CTy> {
        let key = format!("decl:{}.{}", d.file.0, d.index);
        if let Some(t) = self.cache.get(&key) {
            return Ok(t.clone());
        }
        let name = self.ck.decl_name(d).unwrap_or("Record").to_string();
        let c = self.global(&name)?;
        let t = CTy {
            short: self.short_of(&c),
            c: c.clone(),
        };
        self.cache.insert(key.clone(), t.clone());
        // A record whose build fails leaves no C type behind, so its entry is not one: it is taken
        // back, and a later ask refuses the same way. The session's readers ask this generator what
        // has a C form, and the two must answer alike.
        let built = self.record_body(d, &name, &c, lenient);
        if built.is_err() {
            self.cache.remove(&key);
        }
        built
    }

    /// A record's body, once its name is claimed and cached: its fields' C types and its members.
    fn record_body(&mut self, d: DeclRef, name: &str, c: &str, lenient: bool) -> Res<CTy> {
        let t = CTy {
            short: self.short_of(c),
            c: c.to_string(),
        };
        let fields = match self.ck.decl(d) {
            Some(DeclInfo::Record { fields }) => fields.clone(),
            _ => return Err(HeaderError::new(format!("record `{name}`"), "is not a declared record")),
        };
        let mut scope = Scope::new();
        let mut body = String::new();
        let mut members = Vec::new();
        let mut skipped: Vec<String> = Vec::new();
        for (i, f) in fields.iter().enumerate() {
            let fty = match self.field_cty(f.ty) {
                Ok(t) => t,
                Err(e) if lenient && e.no_form => {
                    skipped.push(f.name.clone());
                    continue;
                }
                Err(e) => return Err(e.within(&format!("field `{name}.{}`", f.name))),
            };
            let member = scope.member(&f.name)?;
            self.members.insert((d, i), member.clone());
            let notes = self.field_notes(d, i, f.ty);
            body.push_str(&self.member_text(
                "  ",
                &format!("{} {};", fty.c, member),
                self.field_doc(d, None, i),
                notes,
            ));
            members.push(member);
        }
        if body.is_empty() {
            body.push_str("  uint8_t none_; /* the record has no fields */\n");
            members.push("none_".into());
        }
        let mut text = self.doc_of(d);
        if !skipped.is_empty() {
            text.push_str(&comment(
                "",
                &format!("Left out, with no C form: {}.", skipped.join(", ")),
            ));
        }
        text.push_str(&format!("typedef struct {c} {{\n{body}}} {c};\n"));
        self.defs.push(text);
        self.touches.push(Touch::Struct {
            ty: c.to_string(),
            members,
        });
        Ok(t)
    }

    pub(super) fn union(&mut self, d: DeclRef) -> Res<CTy> {
        let key = format!("decl:{}.{}", d.file.0, d.index);
        if let Some(t) = self.cache.get(&key) {
            return Ok(t.clone());
        }
        let name = self.ck.decl_name(d).unwrap_or("Union").to_string();
        let cases = self.cases_of(d);
        let mut shapes: Vec<CaseShape> = Vec::new();
        for (ci, (cname, fs)) in cases.iter().enumerate() {
            let mut v = Vec::new();
            for (fi, (fname, fty)) in fs.iter().enumerate() {
                v.push((fname.clone(), *fty, self.field_doc(d, Some(ci), fi)));
            }
            shapes.push((cname.clone(), v));
        }
        self.union_of(key, &name, Some(d), shapes, false)
    }

    /// A union by its cases: `(name, [(field, type, doc)])`. Also the name value's five kinds.
    pub(super) fn union_of(
        &mut self,
        key: String,
        name: &str,
        decl: Option<DeclRef>,
        cases: Vec<CaseShape>,
        direct: bool,
    ) -> Res<CTy> {
        let c = self.global(name)?;
        let t = CTy {
            short: self.short_of(&c),
            c: c.clone(),
        };
        self.cache.insert(key.clone(), t.clone());
        // A union whose build fails leaves no C type behind, so its entry is not one: it is taken
        // back, as [`Gen::record_of`] takes back a record's.
        let built = self.union_body(name, &c, decl, &cases, direct);
        if built.is_err() {
            self.cache.remove(&key);
        }
        built
    }

    /// A union's body, once its name is claimed and cached: its tag, its cases' fields and members.
    fn union_body(
        &mut self,
        name: &str,
        c: &str,
        decl: Option<DeclRef>,
        cases: &[CaseShape],
        direct: bool,
    ) -> Res<CTy> {
        let t = CTy {
            short: self.short_of(c),
            c: c.to_string(),
        };
        let tag = self.global(&format!("{name}_case"))?;
        let mut consts = Vec::new();
        for (cname, _) in cases {
            consts.push(self.global(&format!("{name}_{cname}"))?);
        }
        let mut scope = Scope::new();
        scope.reserve("is");
        let mut arms = String::new();
        let mut members = vec!["is".to_string()];
        for (cname, fields) in cases {
            if fields.is_empty() {
                continue;
            }
            let arm = scope.member(cname)?;
            if direct {
                let fc = self.field_cty(fields[0].1)?;
                arms.push_str(&format!("    {} {arm};\n", fc.c));
                members.push(arm);
                continue;
            }
            let mut inner = Scope::new();
            let mut body = String::new();
            for (fname, fty, doc) in fields {
                let fname = if fname.is_empty() { "value" } else { fname };
                let m = inner.member(fname)?;
                let fc = self
                    .field_cty(*fty)
                    .map_err(|e| e.within(&format!("case `{name}.{cname}`")))?;
                let doc = doc
                    .as_ref()
                    .map(|d| format!(" /* {} */", d.trim().replace("*/", "* /")));
                body.push_str(&format!(" {} {m};{}", fc.c, doc.unwrap_or_default()));
                members.push(format!("{arm}.{m}"));
            }
            arms.push_str(&format!("    struct {{{body} }} {arm};\n"));
        }
        let mut text = decl.map(|d| self.doc_of(d)).unwrap_or_default();
        let docs: Vec<Option<String>> = match decl {
            Some(d) => cases.iter().enumerate().map(|(ci, _)| self.member_doc(d, ci)).collect(),
            None => vec![None; cases.len()],
        };
        text.push_str("/* A union: `is` says the case, and the member of that name holds its fields. */\n");
        text.push_str(&self.enum_typedef(&tag, &consts, &docs));
        text.push_str(&format!("typedef struct {c} {{\n  {tag} is;\n"));
        if !arms.is_empty() {
            text.push_str(&format!("  union {{\n{arms}  }};\n"));
        }
        text.push_str(&format!("}} {c};\n"));
        self.defs.push(text);
        self.union_tags.insert(c.to_string(), (tag, consts.clone()));
        self.touches.push(Touch::Enum { constants: consts });
        self.touches.push(Touch::Struct {
            ty: c.to_string(),
            members,
        });
        Ok(t)
    }

    /// `<Name>.Value`: the five kinds of value a read by an untyped name gives.
    pub(super) fn name_value(&mut self, d: DeclRef) -> Res<CTy> {
        let key = format!("namevalue:{}.{}", d.file.0, d.index);
        if let Some(t) = self.cache.get(&key) {
            return Ok(t.clone());
        }
        let name = self.ck.decl_name(d).unwrap_or("Name").to_string();
        let kinds = [
            ("int", INT),
            ("float", F64),
            ("string", STRING),
            ("bool", BOOL),
            ("char", CHAR),
        ];
        let cases = kinds
            .iter()
            .map(|(n, t)| ((*n).to_string(), vec![("v".to_string(), *t, None)]))
            .collect();
        self.union_of(key, &format!("{name}_value"), None, cases, true)
    }
}
