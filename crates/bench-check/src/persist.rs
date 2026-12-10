//! `persist` fields (bench/HOST.md `[host.persist]`, `[host.persist-size]`): only on the state record's own fields
//! (A092), plain data (A093), not `out` (A094), and bounded by their types within [`PERSIST_CAP`] (A101).
//!
//! The bound is the most bytes of JSON the kept object can be. A `String` has no `max` in the language, so it counts
//! [`PERSIST_TEXT`] bytes of text, and the run holds the value it writes to the cap (a map's `max` is likewise counted
//! here and enforced by that cap).

use crate::checked::*;
use crate::codes;
use crate::sema::{Sema, decl_of};
use crate::source::Sources;
use crate::ty::*;
use bench_syntax::ast::{Decl, Field, TypeId, TypeKind};

/// The most bytes of JSON a Program's `persist` fields may write together: well under the 137 KB an artifact's `db`
/// was seen to accept.
pub const PERSIST_CAP: u64 = 64 * 1024;

/// The bytes of text a `String` is counted at by the bound.
pub const PERSIST_TEXT: u64 = 64;

/// A `persist` field of a state record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptField {
    pub name: String,
    /// The field's index in the state record.
    pub index: usize,
    pub ty: TyId,
}

/// The `persist` fields of the record `state`, in declaration order: what the host keeps between visits. Empty for a type
/// that is no record or has none.
pub fn kept_fields(ck: &Checked, state: TyId) -> Vec<KeptField> {
    let TyKind::Record(d) = ck.types.kind(state) else {
        return Vec::new();
    };
    let (Some(Decl::Record { fields, .. }), Some(DeclInfo::Record { fields: sigs })) =
        (ck.file(d.file).parsed.file.decls.get(d.index as usize), ck.decl(*d))
    else {
        return Vec::new();
    };
    fields
        .iter()
        .zip(sigs)
        .enumerate()
        .filter(|(_, (f, _))| f.persist && !f.out)
        .map(|(index, (f, s))| KeptField {
            name: f.name.clone(),
            index,
            ty: s.ty,
        })
        .collect()
}

/// Why a kept field's type is refused.
enum Why {
    /// A093: not plain data, with what it holds.
    Plain(String),
    /// A101: nothing bounds it, with what is missing.
    Unbounded(String),
}

/// The syntax of a type, where there is any: the file and node, which carry a map's `max`.
type Node = Option<(FileId, TypeId)>;

pub(crate) fn check(src: &Sources, sema: &mut Sema) {
    let states = state_records(sema);
    for (fi, f) in src.files.iter().enumerate() {
        let file = FileId(fi as u32);
        if file == sema.core_file || src.is_broken(file) {
            continue;
        }
        for (di, decl) in f.parsed.file.decls.iter().enumerate() {
            let d = DeclRef { file, index: di as u32 };
            match decl {
                Decl::Record { fields, .. } => {
                    let state = states.contains(&d);
                    if !state {
                        refuse_place(sema, file, fields, "a record that is not the state `init` returns");
                    }
                    refuse_out(sema, file, fields);
                    if state {
                        kept_in_held_records(src, sema, d);
                        bounded(src, sema, d, fields);
                    }
                }
                Decl::Union { cases, .. } => {
                    for c in cases {
                        refuse_place(sema, file, &c.fields, "a union case");
                        refuse_out(sema, file, &c.fields);
                    }
                }
                Decl::Builder { fields, .. } => {
                    refuse_place(sema, file, fields, "a builder");
                    refuse_out(sema, file, fields);
                }
                _ => {}
            }
        }
    }
}

/// The records an `init` returns.
fn state_records(sema: &Sema) -> Vec<DeclRef> {
    let mut out = Vec::new();
    for l in &sema.languages {
        if let Some(h) = l.hooks.iter().find(|h| h.name == "init")
            && let TyKind::Record(d) = sema.types.kind(h.sig.ret)
            && !out.contains(d)
        {
            out.push(*d);
        }
    }
    out
}

fn refuse_place(sema: &mut Sema, file: FileId, fields: &[Field], what: &str) {
    for f in fields.iter().filter(|f| f.persist) {
        sema.err(
            file,
            codes::PERSIST_PLACE,
            f.span,
            format!(
                "`persist` marks a field of the state record only, not {what}: `{}`.",
                f.name
            ),
            "Move it to the record `init` returns, or drop `persist` (`[host.persist]`).",
        );
    }
}

fn refuse_out(sema: &mut Sema, file: FileId, fields: &[Field]) {
    for f in fields.iter().filter(|f| f.persist && f.out) {
        sema.err(
            file,
            codes::PERSIST_OUT,
            f.span,
            format!("`{}` is both `persist` and `out`.", f.name),
            "Keep the value in one field and output another (`[host.persist]`).",
        );
    }
}

/// A092: a field of the state whose type holds a record with `persist` fields (a state of another Program, say), where
/// the fields would not be kept.
fn kept_in_held_records(src: &Sources, sema: &mut Sema, state: DeclRef) {
    let Some(DeclInfo::Record { fields: sigs }) = sema.info(state).cloned() else {
        return;
    };
    let Decl::Record { fields, .. } = decl_of(src, state) else {
        return;
    };
    for (f, s) in fields.iter().zip(&sigs) {
        let mut seen = vec![state];
        if let Some(name) = holds_kept(src, sema, s.ty, &mut seen) {
            sema.err(
                state.file,
                codes::PERSIST_PLACE,
                f.span,
                format!(
                    "`{}` holds the record `{name}`, whose `persist` fields would not be kept there.",
                    f.name
                ),
                "Mark the field of the state `persist`, and drop `persist` inside the record (`[host.persist]`).",
            );
        }
    }
}

fn holds_kept(src: &Sources, sema: &Sema, t: TyId, seen: &mut Vec<DeclRef>) -> Option<String> {
    match sema.types.kind(t) {
        TyKind::Record(d) => {
            if seen.contains(d) {
                return None;
            }
            seen.push(*d);
            if let Decl::Record { head, fields, .. } = decl_of(src, *d)
                && fields.iter().any(|f| f.persist)
            {
                return Some(head.name.clone());
            }
            let Some(DeclInfo::Record { fields }) = sema.info(*d) else {
                return None;
            };
            fields.iter().find_map(|f| holds_kept(src, sema, f.ty, seen))
        }
        TyKind::Union(d) => {
            if seen.contains(d) {
                return None;
            }
            seen.push(*d);
            let Some(DeclInfo::Union { cases }) = sema.info(*d) else {
                return None;
            };
            cases
                .iter()
                .flat_map(|c| c.fields.iter())
                .find_map(|f| holds_kept(src, sema, f.ty, seen))
        }
        TyKind::List { elem, .. } | TyKind::Set(elem) | TyKind::Optional(elem) => holds_kept(src, sema, *elem, seen),
        TyKind::Map(k, v) => holds_kept(src, sema, *k, seen).or_else(|| holds_kept(src, sema, *v, seen)),
        TyKind::Tuple(items) => items.iter().find_map(|i| holds_kept(src, sema, *i, seen)),
        _ => None,
    }
}

/// A093 and A101 for the kept fields of the state record `d`: each field's own bound, then the whole object's.
fn bounded(src: &Sources, sema: &mut Sema, d: DeclRef, fields: &[Field]) {
    let Some(DeclInfo::Record { fields: sigs }) = sema.info(d).cloned() else {
        return;
    };
    let mut kept: Vec<(&Field, u64)> = Vec::new();
    let mut refused = false;
    for (f, s) in fields.iter().zip(&sigs).filter(|(f, _)| f.persist && !f.out) {
        if s.ty == ERROR {
            continue;
        }
        match size(src, sema, s.ty, Some((d.file, f.field_type)), &mut Vec::new()) {
            Ok(n) => kept.push((f, n)),
            Err(why) => {
                refused = true;
                let (code, message, tip) = match why {
                    Why::Plain(what) => (
                        codes::PERSIST_TYPE,
                        format!("The kept field `{}` holds {what}, which is not plain data.", f.name),
                        "Keep numbers, text, lists, maps, records, enums and unions; of a file, keep what you read from it \
                         (`[host.persist]`).",
                    ),
                    Why::Unbounded(what) => (
                        codes::PERSIST_SIZE,
                        format!("The kept field `{}` has no bound: {what}.", f.name),
                        "Give every list and map a `max`, so the kept size can be checked (`[host.persist-size]`).",
                    ),
                };
                sema.err(d.file, code, f.span, message, tip);
            }
        }
    }
    if refused {
        return;
    }
    // `{"name":value,...}`
    let total = kept.iter().fold(2u64, |a, (f, n)| {
        a.saturating_add(f.name.len() as u64 + 4).saturating_add(*n)
    });
    if total <= PERSIST_CAP {
        return;
    }
    let over: Vec<&(&Field, u64)> = kept.iter().filter(|(_, n)| *n > PERSIST_CAP).collect();
    let tip = "Keep less: a smaller `max` on its lists and maps (`[host.persist-size]`). A `String` counts as 64 bytes \
               of text.";
    if over.is_empty() {
        let names: Vec<String> = kept.iter().map(|(f, _)| format!("`{}`", f.name)).collect();
        sema.err(
            d.file,
            codes::PERSIST_SIZE,
            decl_of(src, d).head().span,
            format!(
                "The kept fields {} together can write up to {total} bytes of JSON; the cap is {PERSIST_CAP}.",
                names.join(", ")
            ),
            tip,
        );
    } else {
        for (f, n) in over {
            sema.err(
                d.file,
                codes::PERSIST_SIZE,
                f.span,
                format!(
                    "The kept field `{}` can write up to {n} bytes of JSON; the cap is {PERSIST_CAP}.",
                    f.name
                ),
                tip,
            );
        }
    }
}

/// The node an alias stands for, followed to the end.
fn unaliased(src: &Sources, sema: &Sema, mut node: Node) -> Node {
    for _ in 0..16 {
        let (file, id) = node?;
        let Some((_, d)) = sema.files[file.0 as usize].aliases.iter().find(|(n, _)| *n == id) else {
            break;
        };
        let Decl::Alias { alias_of, .. } = decl_of(src, *d) else {
            break;
        };
        node = Some((d.file, *alias_of));
    }
    node
}

fn kind_of(src: &Sources, node: Node) -> Option<(FileId, &TypeKind)> {
    node.map(|(f, id)| (f, &src.files[f.0 as usize].parsed.ast[id].kind))
}

/// The most bytes of JSON a value of `t` can be; `seen` is the records and unions on the way down.
fn size(src: &Sources, sema: &mut Sema, t: TyId, node: Node, seen: &mut Vec<DeclRef>) -> Result<u64, Why> {
    let node = unaliased(src, sema, node);
    let plain = |what: &str| Err(Why::Plain(what.to_string()));
    let unbounded = |what: &str| Err(Why::Unbounded(what.to_string()));
    Ok(match sema.types.kind(t).clone() {
        TyKind::Int(it) => match it {
            // a 64-bit integer is a string of digits in the kit's JSON
            IntTy::I64 | IntTy::U64 => 22,
            _ => it.min().to_string().len().max(it.max().to_string().len()) as u64,
        },
        TyKind::Float(_) => 25,
        TyKind::Bool => 5,
        TyKind::Char => 8,
        TyKind::String => PERSIST_TEXT + 2,
        TyKind::Vec(n) | TyKind::VecF(n) => 2 + u64::from(n) * 26,
        TyKind::Range { base, .. } => size(src, sema, base, None, seen)?,
        TyKind::Optional(inner) => {
            let node = match kind_of(src, node) {
                Some((f, TypeKind::Optional(i))) => Some((f, *i)),
                _ => None,
            };
            size(src, sema, inner, node, seen)?.max(4)
        }
        TyKind::List { elem, max } => {
            let Some(max) = max else {
                return unbounded("a list without a `max`");
            };
            let node = match kind_of(src, node) {
                Some((f, TypeKind::List { elem, .. })) => Some((f, *elem)),
                _ => None,
            };
            let each = size(src, sema, elem, node, seen)?;
            each.saturating_add(1).saturating_mul(max).saturating_add(2)
        }
        TyKind::Map(k, v) => {
            let Some((f, TypeKind::Map { key, value, max, .. })) = kind_of(src, node) else {
                return unbounded("a map without a `max`");
            };
            let (key, value) = (*key, *value);
            let Some(max) = max.and_then(|m| crate::typeres::const_int(src, f, m, 0)) else {
                return unbounded("a map without a `max`");
            };
            let k = size(src, sema, k, Some((f, key)), seen)?;
            let v = size(src, sema, v, Some((f, value)), seen)?;
            k.saturating_add(v)
                .saturating_add(4)
                .saturating_mul(max)
                .saturating_add(2)
        }
        TyKind::Tuple(items) => {
            let nodes = match kind_of(src, node) {
                Some((f, TypeKind::Tuple(ns))) => ns.iter().map(|n| Some((f, *n))).collect(),
                _ => vec![None; items.len()],
            };
            let mut n = 2u64;
            for (item, node) in items.into_iter().zip(nodes) {
                n = n.saturating_add(size(src, sema, item, node, seen)?).saturating_add(1);
            }
            n
        }
        TyKind::Enum(d) => {
            let Some(DeclInfo::Enum { members }) = sema.info(d) else {
                return Ok(0);
            };
            members.iter().map(|m| m.len() as u64 + 2).max().unwrap_or(2)
        }
        TyKind::Record(d) => {
            let name = decl_of(src, d).head().name.clone();
            if src.files[d.file.0 as usize].pkg.as_deref() == Some("host") && name == "Blob" {
                return plain("a `Blob`");
            }
            if crate::ctor::opaque_kit(sema.is_core(d), &name).is_some() {
                return plain(&format!("`{name}`, which the kit makes"));
            }
            if seen.contains(&d) {
                return unbounded(&format!("`{name}` holds itself"));
            }
            let (Some(DeclInfo::Record { fields: sigs }), Decl::Record { fields, .. }) =
                (sema.info(d).cloned(), decl_of(src, d))
            else {
                return Ok(0);
            };
            seen.push(d);
            let mut n = 2u64;
            for (f, s) in fields.iter().zip(&sigs) {
                // an `out ... =` path is read, never stored
                if s.derived.is_some() {
                    continue;
                }
                let field = size(src, sema, s.ty, Some((d.file, f.field_type)), seen)?;
                n = n.saturating_add(f.name.len() as u64 + 4).saturating_add(field);
            }
            seen.pop();
            n
        }
        TyKind::Union(d) => {
            if crate::modui::kit_decl(src, "Node") == Some(d) {
                return plain("a `Node`");
            }
            let name = decl_of(src, d).head().name.clone();
            if seen.contains(&d) {
                return unbounded(&format!("`{name}` holds itself"));
            }
            let (Some(DeclInfo::Union { cases: sigs }), Decl::Union { cases, .. }) =
                (sema.info(d).cloned(), decl_of(src, d))
            else {
                return Ok(0);
            };
            seen.push(d);
            let mut most = 0u64;
            for (c, s) in cases.iter().zip(&sigs) {
                // `"case"`, or `{"case":{fields}}`
                let mut n = c.name.len() as u64 + 2;
                if !s.fields.is_empty() {
                    n = n.saturating_add(5);
                    for (f, fs) in c.fields.iter().zip(&s.fields) {
                        let field = size(src, sema, fs.ty, Some((d.file, f.field_type)), seen)?;
                        n = n.saturating_add(fs.name.len() as u64 + 4).saturating_add(field);
                    }
                }
                most = most.max(n);
            }
            seen.pop();
            most
        }
        TyKind::Func { .. } => return plain("a function"),
        TyKind::Bytes => return unbounded("`Bytes` has no `max`"),
        TyKind::Set(_) => return unbounded("a `Set` has no `max` (keep a list with one)"),
        TyKind::Error | TyKind::Never => 0,
        _ => return plain(&format!("`{}`", sema.types.show(t))),
    })
}
