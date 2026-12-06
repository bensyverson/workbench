//! Whether two ports fit (`[wb.wire-fit]`), after a wire's renames and sets. Kinds first, then the
//! types through wb-run's exact seam compare; a wire with a rename or a set is compared field by
//! field, since a rename changes a name and a set removes a field from what the consumer takes.

use crate::ends::{End, Kind};
use bench_check::{Checked, DeclInfo, FieldSig, TyId, TyKind};
use wb_run::seam::{Mismatch, Side, compare};

/// The top fields of what a port carries: a record, a union case's, or (`peel`) the records of a list.
pub fn shape_of(ck: &Checked, e: &End, peel: bool) -> Option<(Vec<FieldSig>, bool)> {
    let mut ty = e.item;
    let mut peeled = false;
    if peel
        && e.kind == Kind::Value
        && let TyKind::List { elem, .. } = ck.types.kind(ty)
    {
        ty = *elem;
        peeled = true;
    }
    match ck.types.kind(ty) {
        TyKind::Record(d) => match ck.decl(*d) {
            Some(DeclInfo::Record { fields }) => Some((fields.clone(), peeled)),
            _ => None,
        },
        TyKind::Union(d) => {
            let case = e.case.as_ref()?;
            match ck.decl(*d) {
                Some(DeclInfo::Union { cases }) => cases
                    .iter()
                    .find(|c| &c.name == case)
                    .map(|c| (c.fields.clone(), peeled)),
                _ => None,
            }
        }
        _ => None,
    }
}

fn join(path: &str, name: &str) -> String {
    if path.is_empty() {
        name.to_string()
    } else {
        format!("{path}.{name}")
    }
}

/// The wire's mismatches. `renames` maps a producer field to the consumer's name; `sets` are the
/// consumer fields a constant gives.
pub fn fit(ck: &Checked, from: &End, to: &End, renames: &[(String, String)], sets: &[String]) -> Vec<Mismatch> {
    let print = |e: &End| ck.types.show(e.ty);
    let word = |e: &End| match e.kind {
        Kind::Event => "an Event",
        Kind::Value => "a value",
    };
    if from.kind != to.kind {
        return vec![Mismatch {
            code: wb_run::seam::S201,
            path: String::new(),
            message: format!(
                "`{}` is {} ({}) and `{}` takes {} ({}): an Event and a value input are different kinds",
                from.text,
                word(from),
                print(from),
                to.text,
                word(to),
                print(to)
            ),
        }];
    }
    let fieldwise = !renames.is_empty() || !sets.is_empty() || to.case.is_some();
    if !fieldwise {
        return compare(Side::new(ck, from.item), Side::new(ck, to.item));
    }
    let (Some((fa, pa)), Some((fb, pb))) = (shape_of(ck, from, true), shape_of(ck, to, true)) else {
        return compare(Side::new(ck, from.item), Side::new(ck, to.item));
    };
    let mut out = Vec::new();
    if pa != pb {
        out.extend(compare(Side::new(ck, from.item), Side::new(ck, to.item)));
        return out;
    }
    if pa {
        // Lists of records: the lists must still agree on `max`.
        let (TyKind::List { max: m, .. }, TyKind::List { max: n, .. }) =
            (ck.types.kind(from.item), ck.types.kind(to.item))
        else {
            return out;
        };
        if m != n {
            out.push(Mismatch {
                code: wb_run::seam::S204,
                path: String::new(),
                message: format!(
                    "the lists differ in `max`: {} in the producer, {} in the consumer",
                    show_max(*m),
                    show_max(*n)
                ),
            });
        }
    }
    let sent = |name: &str| -> Option<(String, TyId)> {
        fa.iter().find_map(|f| {
            let renamed = renames
                .iter()
                .find(|(a, _)| a == &f.name)
                .map_or(f.name.as_str(), |(_, b)| b.as_str());
            (renamed == name).then(|| (f.name.clone(), f.ty))
        })
    };
    for f in fb.iter().filter(|f| !sets.contains(&f.name)) {
        match sent(&f.name) {
            None => out.push(Mismatch {
                code: wb_run::seam::S202,
                path: f.name.clone(),
                message: format!(
                    "field `{}`: the consumer takes {}, which the producer's record lacks",
                    f.name,
                    ck.types.show(f.ty)
                ),
            }),
            Some((_, ty)) => {
                for mut m in compare(Side::new(ck, ty), Side::new(ck, f.ty)) {
                    if m.code == wb_run::seam::S201 && m.path.is_empty() {
                        m.code = wb_run::seam::S202;
                    }
                    m.path = join(&f.name, &m.path);
                    out.push(m);
                }
            }
        }
    }
    for g in &fa {
        let name = renames
            .iter()
            .find(|(a, _)| a == &g.name)
            .map_or(g.name.as_str(), |(_, b)| b.as_str());
        if !fb.iter().any(|f| f.name == name) {
            out.push(Mismatch {
                code: wb_run::seam::S202,
                path: name.to_string(),
                message: format!(
                    "field `{name}`: the producer sends {}, which the consumer's record does not take",
                    ck.types.show(g.ty)
                ),
            });
        }
    }
    out
}

fn show_max(m: Option<u64>) -> String {
    m.map_or("no max".to_string(), |m| format!("max {m}"))
}
