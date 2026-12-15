//! The functions of a Program's ports: one give or set per input, a count and an `_at` per event
//! output, with arguments read from the port's record (design decisions 4 and 5).

use super::HeaderError;
use super::ctypes::{Gen, Param, Proto, Res};
use super::names::Scope;
use bench_check::{Checked, DeclInfo, DeclRef, TyId, TyKind};
use bench_syntax::ast::{Decl, UiEntry};
use wb_run::{Language, Port};

/// The C type of a `Blob` argument.
const BLOB_ARG: &str = "const wb_Blob *";

/// What a give with a file adds: the caps `c/session.c` (`bs_blob_ok`) holds it to (`[host.blob-cap]`).
const BLOB_CAPS: &str = "\nA file over 134217728 bytes (128 MiB) answers WB_REFUSED, as does one that would take the files this run has been given past 268435456 bytes (256 MiB) together; `options.note` hears why (N028).";

/// The `///` of the step's parameter for port `index`, else the label of the Control of that name.
pub(crate) fn port_label(ck: &Checked, lang: &Language, index: usize, port: &Port) -> Option<String> {
    let file = ck.file(lang.info.decl.file);
    if let (Some(Decl::Language { hooks, .. }), Some(step)) = (
        file.parsed.file.decls.get(lang.info.decl.index as usize),
        lang.step.as_ref(),
    ) && let Some(doc) = hooks
        .get(step.index as usize)
        .and_then(|f| f.params.get(index + 2))
        .and_then(|p| p.doc.clone())
    {
        return Some(doc);
    }
    for ui in ck.uis.iter().filter(|u| u.root == lang.info.root) {
        if let Some(Decl::Ui { entries, .. }) = ck.file(ui.decl.file).parsed.file.decls.get(ui.decl.index as usize) {
            for e in entries {
                if let UiEntry::Control { head, .. } = e
                    && head.name == port.name
                    && head.doc.is_some()
                {
                    return head.doc.clone();
                }
            }
        }
    }
    None
}

pub(super) fn record_doc(ck: &Checked, ty: TyId) -> Option<String> {
    let (TyKind::Record(d) | TyKind::Union(d)) = ck.types.kind(ty) else {
        return None;
    };
    ck.file(d.file)
        .parsed
        .file
        .decls
        .get(d.index as usize)?
        .head()
        .doc
        .clone()
}

/// One argument of a give or set: its C declaration and what to say about it.
pub(super) struct Arg {
    name: String,
    ty: String,
    note: Option<String>,
}

impl Gen<'_> {
    /// How a port's value is written as an argument: text as `const char *`, a `Blob` as a pointer,
    /// anything with no counted block as its own C type by value.
    pub(super) fn arg_ty(&mut self, ty: TyId, port: &str) -> Res<String> {
        if self.is_stringlike(ty) {
            return Ok("const char *".into());
        }
        if self.is_host_blob(ty) {
            return Ok(BLOB_ARG.into());
        }
        if self.has_heap(ty) {
            return Err(HeaderError::new(
                format!("port `{port}`"),
                format!(
                    "holds `{}`, a list, map, set, Bytes or a box (or a union with one), which a caller cannot give as plain arguments; a port record of numbers, text, enums, files and nested plain records has a C form",
                    self.ck.types.show(ty)
                ),
            ));
        }
        Ok(self.cty(ty)?.c)
    }

    /// The arguments that give or set a value of `ty`: a record's fields in order, else `value`.
    pub(super) fn args_of(&mut self, ty: TyId, port: &str, scope: &mut Scope) -> Res<Vec<Arg>> {
        let ck = self.ck;
        let fields = match ck.types.kind(ty) {
            TyKind::Record(d) if !self.is_host_blob(ty) && !is_core_or_host_kit(ck, *d) => match ck.decl(*d) {
                Some(DeclInfo::Record { fields }) => Some((*d, fields.clone())),
                _ => None,
            },
            _ => None,
        };
        let range = |t: TyId| match ck.types.kind(t) {
            TyKind::Range { lo, hi, .. } => Some((f64::from_bits(*lo), f64::from_bits(*hi))),
            _ => None,
        };
        let Some((d, fields)) = fields else {
            let a = Arg {
                name: scope.member("value")?,
                ty: self.arg_ty(ty, port)?,
                note: range(ty).map(|(l, h)| format!("`value` is {l} to {h}, else WB_REFUSED.")),
            };
            return Ok(vec![a]);
        };
        let mut out = Vec::new();
        for (i, f) in fields.iter().enumerate() {
            let name = scope.member(&f.name)?;
            let doc = field_doc(ck, d, i);
            let mut note = String::new();
            if let Some(doc) = doc {
                note.push_str(&format!("`{name}`: {}", doc.trim()));
            }
            if let Some((l, h)) = range(f.ty) {
                if !note.is_empty() {
                    note.push(' ');
                }
                note.push_str(&format!("`{name}` is {l} to {h}, else WB_REFUSED."));
            }
            out.push(Arg {
                ty: self.arg_ty(f.ty, port)?,
                name,
                note: (!note.is_empty()).then_some(note),
            });
        }
        Ok(out)
    }

    pub(super) fn input(
        &mut self,
        verb: &str,
        port: &str,
        case: Option<&str>,
        ty: TyId,
        doc: String,
        protos: &mut Vec<Proto>,
    ) -> Res<()> {
        let mut scope = Scope::new();
        scope.reserve("run");
        let (args, ty_note) = match case {
            None => (self.args_of(ty, port, &mut scope)?, None),
            Some(c) => {
                let fields = self.case_fields(ty, c);
                let mut args = Vec::new();
                for (n, t) in fields {
                    let name = scope.member(&n)?;
                    args.push(Arg {
                        ty: self.arg_ty(t, port)?,
                        name,
                        note: None,
                    });
                }
                (args, None::<String>)
            }
        };
        let _ = ty_note;
        let name = match case {
            None => self.global(&format!("{verb}_{port}"))?,
            Some(c) => self.global(&format!("{verb}_{port}_{c}"))?,
        };
        let mut params = vec![Param {
            ty: format!("{}_run *", self.prefix),
            name: "run".into(),
        }];
        let mut notes = String::new();
        for a in &args {
            params.push(Param {
                ty: a.ty.clone(),
                name: a.name.clone(),
            });
            if let Some(n) = &a.note {
                notes.push_str(&format!("\n{n}"));
            }
        }
        if args.iter().any(|a| a.ty == BLOB_ARG) {
            notes.push_str(BLOB_CAPS);
        }
        protos.push(Proto {
            ret: "wb_status".into(),
            name,
            params,
            doc: Some(format!("{doc}{notes}")),
        });
        Ok(())
    }

    pub(super) fn case_fields(&self, ty: TyId, case: &str) -> Vec<(String, TyId)> {
        let TyKind::Union(d) = self.ck.types.kind(ty) else {
            return Vec::new();
        };
        match self.ck.decl(*d) {
            Some(DeclInfo::Union { cases }) => cases
                .iter()
                .find(|c| c.name == case)
                .map(|c| {
                    c.fields
                        .iter()
                        .map(|f| {
                            (
                                if f.name.is_empty() {
                                    "value".to_string()
                                } else {
                                    f.name.clone()
                                },
                                f.ty,
                            )
                        })
                        .collect()
                })
                .unwrap_or_default(),
            _ => Vec::new(),
        }
    }

    pub(super) fn fixed(&mut self, ret: &str, name: &str, params: &[(&str, &str)], doc: String) -> Res<Proto> {
        Ok(Proto {
            ret: ret.into(),
            name: name.to_string(),
            params: params
                .iter()
                .map(|(t, n)| Param {
                    ty: (*t).into(),
                    name: (*n).into(),
                })
                .collect(),
            doc: Some(doc),
        })
    }
}

/// A record the kit made, which is no port record of the Program's own (`Blob`, `WallTime`, `Param`).
pub(super) fn is_core_or_host_kit(ck: &Checked, d: DeclRef) -> bool {
    d.file == ck.core_file || ck.file(d.file).pkg.as_deref() == Some("host") && ck.decl_name(d) == Some("WallTime")
}

pub(super) fn field_doc(ck: &Checked, d: DeclRef, i: usize) -> Option<String> {
    match ck.file(d.file).parsed.file.decls.get(d.index as usize)? {
        Decl::Record { fields, .. } => fields.get(i)?.doc.clone(),
        _ => None,
    }
}

pub(super) fn union_cases(ck: &Checked, ty: TyId) -> Option<Vec<String>> {
    let TyKind::Union(d) = ck.types.kind(ty) else {
        return None;
    };
    match ck.decl(*d) {
        Some(DeclInfo::Union { cases }) => Some(cases.iter().map(|c| c.name.clone()).collect()),
        _ => None,
    }
}
