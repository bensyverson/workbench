//! A handle resolved against its part: which port it is, of what kind, with what type.

use crate::parts::PartInfo;
use crate::value::Handle;
use bench_check::{Checked, FileId, TyId, TyKind};
use bench_syntax::ast::TypeId;
use wb_run::PortKind;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Event,
    Value,
}

/// An input or an output of a part.
#[derive(Clone, Debug)]
pub struct End {
    /// The part's index in the workbench.
    pub part: usize,
    /// The handle as the file writes it, without a field.
    pub text: String,
    pub kind: Kind,
    /// The port's type as the package writes it (`[Rec max 8]`), for messages.
    pub ty: TyId,
    /// What is compared: an event's record or union, a value's type.
    pub item: TyId,
    /// The union case a case handle names.
    pub case: Option<String>,
    /// An event output's `max` per step, an event input's `max` (or `last`).
    pub max: usize,
    /// A `last <n>` input.
    pub last: bool,
    pub file: FileId,
    pub node: Option<TypeId>,
    /// An event input of a union with cases and each case's own limit.
    pub case_max: Vec<Option<usize>>,
    pub cases: Vec<String>,
    /// The most records of the case a case handle names, when its port gives that case its own limit
    /// (`[port.case-max]`).
    pub case_limit: Option<usize>,
    /// The port the end belongs to (a case handle names its port's case).
    pub port: String,
    /// A value input that has a default.
    pub has_default: bool,
}

pub fn part_index(parts: &[PartInfo], name: &str) -> Option<usize> {
    parts.iter().position(|p| p.name == name)
}

/// The message and tip when a wire ends in an input of `Started` (`[host.started]`): the run alone gives it.
pub fn started_refusal(ck: &Checked, to: &End) -> Option<(String, &'static str)> {
    let TyKind::Record(d) = ck.types.kind(to.item) else {
        return None;
    };
    let host = ck.files.get(d.file.0 as usize)?.pkg.as_deref() == Some("host");
    (host && ck.decl_name(*d) == Some("Started")).then(|| {
        (
            format!(
                "the input `{}` takes `Started`, which the run alone gives, once",
                to.text
            ),
            "remove the wire: every part that takes `Started` gets its own at its first instant",
        )
    })
}

/// The output a handle names.
pub fn resolve_out(parts: &[PartInfo], h: &Handle) -> Option<End> {
    let part = part_index(parts, &h.part)?;
    let p = &parts[part];
    let base = |kind, ty, item, file, node| End {
        part,
        text: h.port_only().text(),
        kind,
        ty,
        item,
        case: None,
        max: 0,
        last: false,
        file,
        node,
        case_max: Vec::new(),
        cases: Vec::new(),
        case_limit: None,
        port: h.port.clone(),
        has_default: false,
    };
    if let Some(pi) = p.ports.iter().find(|pi| pi.port.name == h.port)
        && let PortKind::EventOut { max } = pi.port.kind
    {
        let mut e = base(Kind::Event, pi.port.ty, pi.port.item, pi.file, pi.node);
        e.max = max;
        return Some(e);
    }
    let o = p.outs.iter().find(|o| o.name == h.port)?;
    Some(base(Kind::Value, o.ty, o.ty, o.file, o.node))
}

/// The input a handle names (a union case's handle names its port).
pub fn resolve_in(parts: &[PartInfo], h: &Handle) -> Option<End> {
    let part = part_index(parts, &h.part)?;
    let p = &parts[part];
    for pi in &p.ports {
        let port = &pi.port;
        let mut e = End {
            part,
            text: h.port_only().text(),
            kind: Kind::Value,
            ty: port.ty,
            item: port.item,
            case: None,
            max: 0,
            last: false,
            file: pi.file,
            node: pi.node,
            case_max: Vec::new(),
            cases: Vec::new(),
            case_limit: None,
            port: port.name.clone(),
            has_default: false,
        };
        match &port.kind {
            PortKind::EventIn { max, cases, case_max } => {
                let case = h.port != port.name && cases.as_ref().is_some_and(|c| c.contains(&h.port));
                if port.name != h.port && !case {
                    continue;
                }
                e.kind = Kind::Event;
                e.max = *max;
                e.cases = cases.clone().unwrap_or_default();
                e.case_max = case_max.clone();
                e.case = case.then(|| h.port.clone());
                e.case_limit = e
                    .case
                    .as_ref()
                    .and_then(|c| e.cases.iter().position(|n| n == c))
                    .and_then(|i| e.case_max.get(i).copied().flatten());
            }
            PortKind::EventLast { last } if port.name == h.port => {
                e.kind = Kind::Event;
                e.max = *last;
                e.last = true;
            }
            PortKind::Value { default } if port.name == h.port => {
                e.has_default = default.is_some();
            }
            PortKind::ValueEach { .. } if port.name == h.port => {}
            PortKind::EventEach { limit, last, .. } if port.name == h.port => {
                e.kind = Kind::Event;
                e.max = *limit;
                e.last = *last;
            }
            _ => continue,
        }
        return Some(e);
    }
    None
}
