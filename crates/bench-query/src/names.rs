//! The answer for a declaration, by its name or where it is written: `<name>`, or `<name>.<member>` for a field, an
//! enum member, a union case or a parameter.

use crate::answer::{blank, finish};
use crate::find::name_span;
use crate::fits::{cases, members, of_type, steps_open};
use crate::parents::Index;
use crate::show::{
    SlotIn, const_unit, decl_doc, decl_name, decl_site, field_slot, param_facts, param_slot, range_of, show, signature,
    site, syntax, word_span,
};
use crate::{Answer, DeclKind, Doc, Fit, Fits, FitsKind, Miss, NodeKind};
use bench_check::{Checked, DeclInfo, DeclRef, FileId, StepForm};
use bench_syntax::ast::Decl;

fn decl_kind(d: &Decl) -> DeclKind {
    match d {
        Decl::Fn(_) => DeclKind::Fn,
        Decl::Record { .. } => DeclKind::Record,
        Decl::Enum { .. } => DeclKind::Enum,
        Decl::Union { .. } => DeclKind::Union,
        Decl::Alias { .. } => DeclKind::Alias,
        Decl::Const { .. } => DeclKind::Let,
        Decl::Name { .. } => DeclKind::Name,
        Decl::Builder { .. } => DeclKind::Builder,
        Decl::File { .. } => DeclKind::File,
        Decl::Language { .. } => DeclKind::Language,
        Decl::Ui { .. } => DeclKind::Ui,
        Decl::Frame { .. } => DeclKind::Frame,
    }
}

fn doc(text: Option<String>, of: Option<String>) -> Option<Doc> {
    text.map(|text| Doc { text, of })
}

/// Every step of a builder, none called yet.
fn all_steps(c: &Checked, b: DeclRef) -> Option<Fits> {
    let sigs = c.builders.get(&b)?;
    let items = sigs
        .iter()
        .enumerate()
        .map(|(i, sig)| {
            let written = field_slot(c, b, None, i).map_or(String::new(), |s| s.slot.ty);
            let how = match sig.form {
                StepForm::Once | StepForm::Lambda if sig.required => "required",
                StepForm::Once | StepForm::Lambda => "once",
                _ => "a list",
            };
            Fit {
                name: sig.name.clone(),
                detail: format!("{written}, {how}"),
            }
        })
        .collect();
    Some(Fits {
        kind: FitsKind::Steps,
        of: decl_name(c, b),
        items,
    })
}

fn all_fields(c: &Checked, d: DeclRef, count: usize) -> Fits {
    let items = (0..count)
        .filter_map(|i| field_slot(c, d, None, i))
        .map(|s| Fit {
            detail: match &s.slot.default {
                Some(v) => format!("{} = {v}", s.slot.ty),
                None => s.slot.ty.clone(),
            },
            name: s.slot.name,
        })
        .collect();
    Fits {
        kind: FitsKind::Fields,
        of: decl_name(c, d),
        items,
    }
}

pub(crate) fn decl_answer(c: &Checked, d: DeclRef) -> Answer {
    let decl = syntax(c, d);
    let mut a = blank(
        d.file,
        name_span(c, d.file, d.index as usize),
        NodeKind::Declaration(decl_kind(decl)),
    );
    a.declared = Some(decl_site(c, d));
    a.doc = doc(decl_doc(c, d), None);
    match (decl, c.decl(d)) {
        (Decl::Const { value, .. }, Some(DeclInfo::Const { ty })) => {
            a.ty = show(c, *ty);
            a.range = param_facts(c, d).0.or_else(|| range_of(c, *ty));
            a.unit = const_unit(c, d);
            if d.file != c.core_file {
                let index = Index::new(c, d.file);
                a.fits.extend(steps_open(c, d.file, &index, *value));
            }
        }
        (Decl::Fn(f), Some(DeclInfo::Fn(sig))) => a.ty = Some(signature(c, &f.head.name, sig)),
        (Decl::Alias { .. }, Some(DeclInfo::Alias { ty })) => {
            a.ty = show(c, *ty);
            a.range = range_of(c, *ty);
        }
        (Decl::Builder { .. }, _) => {
            a.ty = Some(decl_name(c, d));
            a.fits.extend(all_steps(c, d));
        }
        (Decl::Record { fields, .. }, _) => {
            a.ty = Some(decl_name(c, d));
            a.fits.push(all_fields(c, d, fields.len()));
        }
        (Decl::Enum { .. }, _) => {
            a.ty = Some(decl_name(c, d));
            a.fits.push(members(c, d));
        }
        (Decl::Union { .. }, _) => {
            a.ty = Some(decl_name(c, d));
            a.fits.push(cases(c, d));
        }
        _ => {}
    }
    a
}

fn slot_answer(c: &Checked, file: FileId, s: SlotIn, kind: NodeKind) -> Answer {
    let (_, span) = s.slot.site.at.unwrap_or((file, wb_base::Span::new(0, 0)));
    let mut a = blank(file, span, kind);
    a.ty = Some(s.slot.ty.clone());
    a.range = s.ty.and_then(|t| range_of(c, t));
    a.unit = s.unit;
    a.doc = doc(s.doc, None).or_else(|| doc(s.owner_doc, Some(s.slot.owner.clone())));
    a.declared = Some(s.slot.site.clone());
    if let (Some(t), true) = (s.ty, file != c.core_file) {
        let index = Index::new(c, file);
        a.fits.extend(of_type(c, file, &index, None, t));
    }
    a
}

/// A parameter named from the parse alone: the checker has no signature for its function, because the file does not
/// parse. It has a name and a place and no type.
pub(crate) fn unchecked_param(c: &Checked, d: DeclRef, index: usize) -> Answer {
    let (name, span) = match syntax(c, d) {
        Decl::Fn(f) => f
            .params
            .get(index)
            .map(|p| (p.name.clone(), word_span(c, d.file, p.span, &p.name))),
        _ => None,
    }
    .unwrap_or_else(|| (String::new(), name_span(c, d.file, d.index as usize)));
    let mut a = blank(d.file, span, NodeKind::Param);
    a.declared = Some(site(c, d.file, &name, span));
    a.degraded =
        Some("the file does not parse, so there is no type; fix the findings of `wb bench check` first".to_owned());
    a
}

pub(crate) fn field_answer(c: &Checked, d: DeclRef, case: Option<usize>, field: usize) -> Answer {
    match field_slot(c, d, case, field) {
        Some(s) => slot_answer(c, d.file, s, NodeKind::Field),
        None => blank(d.file, name_span(c, d.file, d.index as usize), NodeKind::Field),
    }
}

pub(crate) fn member_answer(c: &Checked, d: DeclRef, member: usize) -> Answer {
    let span = match syntax(c, d) {
        Decl::Enum { members, .. } => members.get(member).map(|m| (m.name.clone(), m.span)),
        _ => None,
    };
    let (name, span) = span.unwrap_or_else(|| (String::new(), name_span(c, d.file, d.index as usize)));
    let mut a = blank(d.file, span, NodeKind::EnumMember);
    a.ty = Some(decl_name(c, d));
    a.doc = doc(decl_doc(c, d), Some(decl_name(c, d)));
    a.declared = Some(site(c, d.file, &name, span));
    a.fits.push(members(c, d));
    a
}

/// The names a member query may take, for the near-miss list.
fn member_names(c: &Checked, d: DeclRef) -> Vec<String> {
    match syntax(c, d) {
        Decl::Record { fields, .. } | Decl::Builder { fields, .. } => fields.iter().map(|f| f.name.clone()).collect(),
        Decl::Enum { members, .. } => members.iter().map(|m| m.name.clone()).collect(),
        Decl::Union { cases, .. } => cases.iter().map(|x| x.name.clone()).collect(),
        Decl::Fn(f) => f.params.iter().map(|p| p.name.clone()).collect(),
        _ => Vec::new(),
    }
}

fn member_of(c: &Checked, d: DeclRef, member: &str) -> Option<Answer> {
    match syntax(c, d) {
        Decl::Record { fields, .. } | Decl::Builder { fields, .. } => {
            let i = fields.iter().position(|f| f.name == member)?;
            Some(field_answer(c, d, None, i))
        }
        Decl::Enum { members, .. } => {
            let i = members.iter().position(|m| m.name == member)?;
            Some(member_answer(c, d, i))
        }
        Decl::Union { cases, .. } => {
            let case = cases.iter().find(|x| x.name == member)?;
            let mut a = blank(d.file, case.span, NodeKind::Case);
            a.ty = Some(decl_name(c, d));
            a.doc = doc(decl_doc(c, d), Some(decl_name(c, d)));
            a.declared = Some(site(c, d.file, &case.name, case.span));
            Some(a)
        }
        Decl::Fn(f) => {
            let i = f.params.iter().position(|p| p.name == member)?;
            param_slot(c, d, i)
                .map(|s| slot_answer(c, d.file, s, NodeKind::Param))
                .or_else(|| Some(unchecked_param(c, d, i)))
        }
        _ => None,
    }
}

/// Declarations named `name` in `files`, the `language` and `ui` blocks left out: their name is their builder's.
fn declared(c: &Checked, files: &[FileId], name: &str) -> Vec<DeclRef> {
    let mut out = Vec::new();
    for &file in files {
        for (i, d) in c.file(file).parsed.file.decls.iter().enumerate() {
            if d.head().name == name && !matches!(d, Decl::Language { .. } | Decl::Ui { .. }) {
                out.push(DeclRef { file, index: i as u32 });
            }
        }
    }
    out
}

pub(crate) fn by_name(c: &Checked, only: Option<FileId>, name: &str) -> Result<Answer, Miss> {
    let (head, member) = match name.split_once('.') {
        Some((h, m)) => (h, Some(m)),
        None => (name, None),
    };
    let users: Vec<FileId> = (0..c.files.len())
        .map(|i| FileId(i as u32))
        .filter(|&f| f != c.core_file)
        .collect();
    let found = match only {
        Some(f) => declared(c, &[f], head),
        None => {
            let own = declared(c, &[FileId(0)], head);
            if !own.is_empty() {
                own
            } else {
                let others = declared(c, &users[1.min(users.len())..], head);
                if others.is_empty() {
                    // the core's overloads are one function to a reader
                    declared(c, &[c.core_file], head).into_iter().take(1).collect()
                } else {
                    others
                }
            }
        }
    };
    let d = match found.as_slice() {
        [] => {
            return Err(Miss::NotFound {
                near: near(c, only, &users, head, None),
            });
        }
        [d] => *d,
        many => return Err(Miss::Ambiguous(many.iter().map(|d| decl_site(c, *d)).collect())),
    };
    let mut a = match member {
        None => decl_answer(c, d),
        Some(m) => match member_of(c, d, m) {
            Some(a) => a,
            None => {
                return Err(Miss::NotFound {
                    near: near(c, only, &users, head, Some((d, m))),
                });
            }
        },
    };
    finish(c, &mut a);
    Ok(a)
}

/// The names within two edits of what was asked.
fn near(
    c: &Checked,
    only: Option<FileId>,
    users: &[FileId],
    head: &str,
    member: Option<(DeclRef, &str)>,
) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    match member {
        Some((d, m)) => {
            for n in member_names(c, d) {
                // the name asked is no near miss: the member exists, the checker had no more to say of it
                if n != m && distance(&n, m) <= 2 {
                    out.push(format!("{head}.{n}"));
                }
            }
        }
        None => {
            let files: Vec<FileId> = only.map_or_else(|| users.to_vec(), |f| vec![f]);
            for f in files {
                for d in &c.file(f).parsed.file.decls {
                    let n = &d.head().name;
                    if n != head && distance(n, head) <= 2 && !out.contains(n) {
                        out.push(n.clone());
                    }
                }
            }
        }
    }
    out
}

fn distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut cur = vec![i + 1];
        for (j, cb) in b.iter().enumerate() {
            cur.push((prev[j] + usize::from(ca != cb)).min(prev[j + 1] + 1).min(cur[j] + 1));
        }
        prev = cur;
    }
    prev[b.len()]
}
