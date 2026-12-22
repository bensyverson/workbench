//! The requests a Program sends the host (bench/HOST.md `[host.effect]`): each is a record of the built-in `host`
//! package pushed on an event output, answered by a union of that package on an event input. One table row is a request
//! type; everything that treats a request or an outcome reads it here.

use crate::checked::Checked;
use crate::sema::{Sema, decl_of};
use crate::source::Sources;
use crate::ty::{TyId, TyKind};

/// One request type of the `host` package and the union its outcomes are.
#[derive(Debug, PartialEq, Eq)]
pub struct Effect {
    pub request: &'static str,
    pub outcome: &'static str,
    pub on_loss: OnLoss,
}

/// What a request still unanswered when its run is lost gets (bench/HOST.md `[host.outcome]`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnLoss {
    /// No outcome: asking again does no harm.
    Unanswered,
    /// `.failed(why: "interrupted")`: the request may or may not have landed.
    Interrupted,
}

/// Every request type.
pub const EFFECTS: [Effect; 6] = [
    Effect {
        request: "Save",
        outcome: "Saved",
        on_loss: OnLoss::Unanswered,
    },
    Effect {
        request: "Decode",
        outcome: "Decoded",
        on_loss: OnLoss::Unanswered,
    },
    Effect {
        request: "Encode",
        outcome: "Encoded",
        on_loss: OnLoss::Unanswered,
    },
    Effect {
        request: "Fetch",
        outcome: "Fetched",
        on_loss: OnLoss::Interrupted,
    },
    Effect {
        request: "Ask",
        outcome: "Answered",
        on_loss: OnLoss::Interrupted,
    },
    Effect {
        request: "Invoke",
        outcome: "Invoked",
        on_loss: OnLoss::Interrupted,
    },
];

/// The effect whose request record `ty` is.
pub fn request_effect(ck: &Checked, ty: TyId) -> Option<&'static Effect> {
    let TyKind::Record(d) = ck.types.kind(ty) else {
        return None;
    };
    let name = ck.decl_name(*d)?;
    (ck.file(d.file).pkg.as_deref() == Some("host"))
        .then(|| EFFECTS.iter().find(|e| e.request == name))
        .flatten()
}

/// The effect whose outcome union `ty` is.
pub fn outcome_effect(ck: &Checked, ty: TyId) -> Option<&'static Effect> {
    let TyKind::Union(d) = ck.types.kind(ty) else {
        return None;
    };
    let name = ck.decl_name(*d)?;
    (ck.file(d.file).pkg.as_deref() == Some("host"))
        .then(|| EFFECTS.iter().find(|e| e.outcome == name))
        .flatten()
}

/// What a type is to the effects, while the file is still being checked: the request or outcome it is, through any
/// list or optional around it.
#[derive(Clone, Copy)]
pub(crate) enum Part {
    Request(&'static Effect),
    Outcome(&'static Effect),
}

pub(crate) fn part_of(src: &Sources, sema: &Sema, ty: TyId) -> Option<Part> {
    if let Some(inner) = sema.types.optional_inner(ty) {
        return part_of(src, sema, inner);
    }
    let d = match sema.types.kind(ty) {
        TyKind::List { elem, .. } => return part_of(src, sema, *elem),
        TyKind::Record(d) | TyKind::Union(d) => *d,
        _ => return None,
    };
    if src.files[d.file.0 as usize].pkg.as_deref() != Some("host") {
        return None;
    }
    let name = &decl_of(src, d).head().name;
    EFFECTS.iter().find_map(|e| match name {
        n if n == e.request => Some(Part::Request(e)),
        n if n == e.outcome => Some(Part::Outcome(e)),
        _ => None,
    })
}
