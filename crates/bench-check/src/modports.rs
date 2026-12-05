//! The ports of a `language` block's `step` (MODULES.md "Ports"): the parameters after the state
//! and the Program are event inputs, a value input, an event output, `Time` or `Rng`; the state's
//! `out` fields are value outputs.

use crate::checked::*;
use crate::codes;
use crate::sema::{Sema, decl_of};
use crate::source::Sources;
use crate::ty::*;
use bench_syntax::ast::*;
use wb_base::Span;

/// What one `step` parameter after `st` and `p` is.
enum Port {
    Time,
    Rng,
    EventIn,
    EventOut,
    Value,
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn check_ports(
    src: &Sources,
    sema: &mut Sema,
    file: FileId,
    step: &FnDecl,
    sig: &FnSig,
    state: Option<TyId>,
    time: Option<TyId>,
    rng: Option<TyId>,
) {
    let ast = &src.files[file.0 as usize].parsed.ast;
    let bad = |sema: &mut Sema, span: Span, msg: String, tip: &str| sema.err(file, codes::PORT, span, msg, tip);
    // `[port.doc]`: a `///` is a port's description, and `Time` and `Rng` are no ports.
    let no_doc = |sema: &mut Sema, p: &Param| {
        if p.doc.is_some() {
            sema.err(
                file,
                codes::PORT,
                p.span,
                format!(
                    "`{}` is no port, so it has no description for the `///` to give.",
                    p.name
                ),
                "Make it an ordinary `//` comment, or describe a port instead.",
            );
        }
    };
    let mut names: Vec<String> = Vec::new();
    let (mut times, mut rngs) = (0, 0);
    for (p, ps) in step.params.iter().zip(&sig.params).skip(2) {
        if ps.ty == ERROR {
            continue;
        }
        let node = &ast[p.param_type];
        let port = if Some(ps.ty) == time {
            Port::Time
        } else if Some(ps.ty) == rng {
            Port::Rng
        } else if let TypeKind::List { max, last, .. } = &node.kind
            && let TyKind::List { elem, .. } = sema.types.kind(ps.ty).clone()
            && matches!(sema.types.kind(elem), TyKind::Record(_) | TyKind::Union(_))
        {
            // `[settle.port-items]`: a list of records or of a union is an event port; any other
            // list is a value input.
            let item = sema.types.kind(elem).clone();
            if let (TyKind::Union(u), true) = (&item, p.inout) {
                let _ = u;
                bad(
                    sema,
                    node.span,
                    format!(
                        "The event output `{}` is a list of a union, which is not in the language yet.",
                        p.name
                    ),
                    "Send records: `inout [<Rec> max <n>]` (`[later.list]`).",
                );
                continue;
            }
            if let (TyKind::Union(u), false) = (&item, p.inout) {
                union_cases(src, sema, *u, &mut names);
            }
            if !p.inout && p.default.is_some() {
                bad(
                    sema,
                    p.span,
                    format!(
                        "The event input `{}` has no default: it is empty when nothing was sent.",
                        p.name
                    ),
                    "Remove the default; only a value input has one (`[port.value]`).",
                );
                continue;
            }
            if p.inout {
                if max.is_none() || last.is_some() {
                    bad(
                        sema,
                        node.span,
                        format!(
                            "The event output `{}` has a most per step: `inout [<Rec> max <n>]`.",
                            p.name
                        ),
                        "Write `inout [<Rec> max <n>]`.",
                    );
                    continue;
                }
                Port::EventOut
            } else {
                if max.is_some() == last.is_some() {
                    bad(
                        sema,
                        node.span,
                        format!(
                            "The event input `{}` takes `max <n>` or `last <n>`, one of them.",
                            p.name
                        ),
                        "Write `[<Rec> max <n>]` (none lost) or `[<Rec> last <n>]` (the latest).",
                    );
                    continue;
                }
                if last.is_some() && matches!(item, TyKind::Union(_)) {
                    bad(
                        sema,
                        node.span,
                        format!("`{}` is a union list: it keeps every event, `max <n>`.", p.name),
                        "A union port is written `[<Union> max <n>]`.",
                    );
                    continue;
                }
                Port::EventIn
            }
        } else {
            Port::Value
        };
        match port {
            Port::Time => {
                times += 1;
                no_doc(sema, p);
                if p.inout {
                    bad(
                        sema,
                        p.span,
                        "`Time` is read, not changed: no `inout`.".to_string(),
                        "Write `t: Time`.",
                    );
                }
            }
            Port::Rng => {
                rngs += 1;
                no_doc(sema, p);
                if !p.inout {
                    bad(
                        sema,
                        p.span,
                        "`Rng` is changed by each number: `rng: inout Rng`.".to_string(),
                        "Write `rng: inout Rng`.",
                    );
                }
            }
            Port::Value => {
                if p.inout {
                    bad(
                        sema,
                        p.span,
                        format!(
                            "`{}` is `inout`, which only an event output (`[<Rec> max <n>]`) or `Rng` is.",
                            p.name
                        ),
                        "Take a value input plainly, `<port>: <T>`.",
                    );
                } else if crate::typeres::holds_function(src, sema, ps.ty) {
                    bad(
                        sema,
                        p.span,
                        format!("The port `{}` holds a function: a port's type may not.", p.name),
                        "Pass an id or an enum, not a function.",
                    );
                }
            }
            Port::EventIn | Port::EventOut => {}
        }
        if !matches!(port, Port::Time | Port::Rng) {
            names.push(p.name.clone());
        }
    }
    for (n, what) in [(times, "Time"), (rngs, "Rng")] {
        if n > 1 {
            bad(
                sema,
                step.head.span,
                format!("`step` takes at most one `{what}`."),
                "Keep one, under any name.",
            );
        }
    }
    // Value outputs: the state's `out` fields.
    if let Some(st) = state
        && let TyKind::Record(r) = sema.types.kind(st).clone()
        && let Decl::Record { fields, .. } = decl_of(src, r)
    {
        let st_file = r.file;
        for f in fields.iter().filter(|f| f.out) {
            let fspan = f.span;
            if let Some(DeclInfo::Record { fields: sigs }) = sema.info(r).cloned()
                && let Some(s) = sigs.iter().find(|s| s.name == f.name)
                && crate::typeres::holds_function(src, sema, s.ty)
            {
                sema.err(
                    st_file,
                    codes::PORT,
                    fspan,
                    format!("The output `{}` holds a function: a port's type may not.", f.name),
                    "Output an id or an enum, not a function.",
                );
            }
            names.push(f.name.clone());
        }
    }
    let mut seen: Vec<&String> = Vec::new();
    for n in &names {
        if seen.contains(&n) {
            bad(
                sema,
                step.head.span,
                format!("The port name `{n}` is used twice: inputs and outputs share one set of names."),
                "Rename one.",
            );
        }
        seen.push(n);
    }
}

/// A union port is one input per case, named by the case (`[port.union]`): the case names are
/// port names (`[settle.port-names]`).
fn union_cases(_src: &Sources, sema: &mut Sema, u: DeclRef, names: &mut Vec<String>) {
    if let Some(DeclInfo::Union { cases }) = sema.info(u) {
        names.extend(cases.iter().map(|c| c.name.clone()));
    }
}
