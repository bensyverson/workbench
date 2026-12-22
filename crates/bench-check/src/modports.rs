//! The ports of a `language` block's `step` (MODULES.md "Ports"): the parameters after the state
//! and the Program are event inputs, a value input, an event output, `Time` or `Rng`; the state's
//! `out` fields are value outputs.

use crate::checked::*;
use crate::codes;
use crate::effect::{EFFECTS, Part, part_of};
use crate::sema::{Sema, decl_of};
use crate::source::Sources;
use crate::ty::*;
use bench_syntax::ast::*;
use wb_base::Span;

/// What one `step` parameter after `st` and `p` is.
enum Port {
    Time,
    Rng,
    /// `<port>: WallTime` of the `host` package (`[host.date]`).
    Wall,
    EventIn,
    EventOut,
    Value,
    /// `<port>: inout Mono` or `inout Stereo` (`[audio.output]`).
    Audio,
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
) -> usize {
    let mono = crate::modlang::prelude_type(src, sema, file, "Mono");
    let stereo = crate::modlang::prelude_type(src, sema, file, "Stereo");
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
    // per request type: the event outputs that send it, and the event inputs that take its outcomes
    let (mut sends, mut takes) = ([0usize; EFFECTS.len()], [0usize; EFFECTS.len()]);
    let index = |e| EFFECTS.iter().position(|x| x == e).unwrap_or(0);
    let (mut times, mut rngs, mut audios, mut walls, mut starts) = (0, 0, 0, 0, 0);
    for (p, ps) in step.params.iter().zip(&sig.params).skip(2) {
        if ps.ty == ERROR {
            continue;
        }
        let node = &ast[p.param_type];
        let effect = part_of(src, sema, ps.ty);
        match effect {
            Some(Part::Request(e)) if !p.inout => {
                sema.err(
                    file,
                    codes::REQUEST_DIRECTION,
                    p.span,
                    format!("`{}` is a request, which a Program sends: it is no input.", e.request),
                    "Push it on an event output, `<asks>: inout [<Request> max <n>]` (`[host.outcome-needed]`).",
                );
                continue;
            }
            Some(Part::Outcome(e)) if p.inout => {
                sema.err(
                    file,
                    codes::REQUEST_DIRECTION,
                    p.span,
                    format!("`{}` is an outcome, which the host gives: it is no output.", e.outcome),
                    "Take it as an event input, `<answers>: [<Outcome> max <m>]` (`[host.outcome-needed]`).",
                );
                continue;
            }
            _ => {}
        }
        let port = if Some(ps.ty) == mono || Some(ps.ty) == stereo {
            Port::Audio
        } else if Some(ps.ty) == time {
            Port::Time
        } else if Some(ps.ty) == rng {
            Port::Rng
        } else if is_wall_time(src, sema, ps.ty) {
            Port::Wall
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
            // the host feeds an outcome by its request's port, so its cases are no inputs of their own and clash with
            // none (`[host.outcome-port]`)
            if let (TyKind::Union(u), false) = (&item, p.inout)
                && !matches!(effect, Some(Part::Outcome(_)))
            {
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
                refuse_case_limits(sema, file, node, "an event output");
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
                if event_max_zero(src, sema, file, p, node) {
                    continue;
                }
                case_limits(src, sema, file, p, node, &item);
                Port::EventIn
            }
        } else if let TyKind::Map(k, v, _) = sema.types.kind(ps.ty).clone()
            && matches!(sema.types.kind(k), TyKind::NameKind(_))
        {
            // `[port.each]`: a port per declared name.
            match each_port(src, sema, file, p, node, k, v) {
                Some(port) => port,
                None => continue,
            }
        } else {
            Port::Value
        };
        // `[host.started]`: the run alone gives it, once, so it is an event input
        if holds_started(src, sema, ps.ty) {
            starts += 1;
            if !matches!(port, Port::EventIn) || starts > 1 {
                bad(
                    sema,
                    node.span,
                    format!("`{}`: `step` takes `Started` at most once, as an event input.", p.name),
                    "Write `<name>: [Started max 1]` (`[host.started]`).",
                );
                continue;
            }
        }
        match (&port, effect) {
            (Port::EventOut, Some(Part::Request(e))) => sends[index(e)] += 1,
            (Port::EventIn, Some(Part::Outcome(e))) => takes[index(e)] += 1,
            _ => {}
        }
        match port {
            Port::Time => {
                times += 1;
                refuse_case_limits(sema, file, node, "`Time`");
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
            Port::Wall => {
                walls += 1;
                refuse_case_limits(sema, file, node, "`WallTime`");
                no_doc(sema, p);
                if p.inout {
                    sema.err(
                        file,
                        codes::WALL_TIME_PARAM,
                        p.span,
                        "`WallTime` is read, not changed: no `inout`.".to_string(),
                        "Write `<name>: WallTime` (`[host.date]`).",
                    );
                }
            }
            Port::Rng => {
                rngs += 1;
                refuse_case_limits(sema, file, node, "`Rng`");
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
                refuse_case_limits(sema, file, node, "a value input");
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
                } else if crate::typeres::holds_function_strict(src, sema, ps.ty) {
                    bad(
                        sema,
                        p.span,
                        format!("The port `{}` holds a function: a port's type may not.", p.name),
                        "Pass an id or an enum, not a function.",
                    );
                }
            }
            Port::Audio => {
                audios += 1;
                refuse_case_limits(sema, file, node, "an audio output");
                if !p.inout {
                    bad(
                        sema,
                        p.span,
                        format!("The audio output `{}` is written by the step: `inout`.", p.name),
                        "Write `<port>: inout Mono` (or `inout Stereo`): there is no audio input (`[audio.output]`).",
                    );
                }
            }
            Port::EventIn | Port::EventOut => {}
        }
        if !matches!(port, Port::Time | Port::Rng | Port::Wall) {
            names.push(p.name.clone());
        }
    }
    for (i, e) in EFFECTS.iter().enumerate() {
        let mut why = Vec::new();
        if sends[i] > 1 {
            why.push((
                format!(
                    "`step` has more than one `{}` output, so an outcome could not say which sent it.",
                    e.request
                ),
                "Keep one output of each request type (`[host.outcome-port]`).",
            ));
        }
        if takes[i] > 1 {
            why.push((
                format!(
                    "`step` has more than one `{}` input, so an outcome could go to either.",
                    e.outcome
                ),
                "Keep one input of each outcome union (`[host.outcome-port]`).",
            ));
        }
        if sends[i] > 0 && takes[i] == 0 {
            why.push((
                format!(
                    "`step` sends `{}` and takes no `{}`: a failure would go unheard.",
                    e.request, e.outcome
                ),
                "Add `<answers>: [<Outcome> max <m>]` and handle `.refused` and `.failed` (`[host.outcome-needed]`).",
            ));
        }
        for (msg, tip) in why {
            sema.err(file, codes::OUTCOME_MISSING, step.head.span, msg, tip);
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
    if walls > 1 {
        sema.err(
            file,
            codes::WALL_TIME_PARAM,
            step.head.span,
            "`step` takes at most one `WallTime`.".to_string(),
            "Keep one, under any name (`[host.date]`).",
        );
    }
    if audios > 1 {
        bad(
            sema,
            step.head.span,
            "`step` has more than one audio output: one is heard (`[audio.pair]`).".to_string(),
            "Keep one `Mono` or `Stereo`; a mix of several is a package of its own.",
        );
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
                && let Some(Part::Outcome(e)) = part_of(src, sema, s.ty)
            {
                sema.err(
                    st_file,
                    codes::REQUEST_DIRECTION,
                    fspan,
                    format!(
                        "The output `{}` gives `{}`, an outcome, which no Program gives.",
                        f.name, e.outcome
                    ),
                    "Keep it in the state without `out`, or give out what you made of it (`[host.outcome-needed]`).",
                );
            }
            if let Some(DeclInfo::Record { fields: sigs }) = sema.info(r).cloned()
                && let Some(s) = sigs.iter().find(|s| s.name == f.name)
                && crate::typeres::holds_function_strict(src, sema, s.ty)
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
    audios
}

/// Whether `ty` is the record `Started` of the built-in `host` package, or a list or an optional of it.
fn holds_started(src: &Sources, sema: &Sema, ty: TyId) -> bool {
    if let Some(inner) = sema.types.optional_inner(ty) {
        return holds_started(src, sema, inner);
    }
    match sema.types.kind(ty) {
        TyKind::List { elem, .. } => holds_started(src, sema, *elem),
        TyKind::Record(d) => {
            src.files[d.file.0 as usize].pkg.as_deref() == Some("host") && crate::sema::decl_name(src, *d) == "Started"
        }
        _ => false,
    }
}

/// Whether `ty` is the record `WallTime` of the built-in `host` package (`[host.date]`).
fn is_wall_time(src: &Sources, sema: &Sema, ty: TyId) -> bool {
    let TyKind::Record(d) = sema.types.kind(ty) else {
        return false;
    };
    let file = &src.files[d.file.0 as usize];
    file.pkg.as_deref() == Some("host")
        && matches!(decl_of(src, *d), Decl::Record { head, .. } if head.name == "WallTime")
}

/// `<port>: [<Name>: <T>]`, `[<Name>: <T>?]` and `[<Name>: [<Rec> max <n>]]` (`[port.each]`,
/// `[port.each-events]`): one input for each name of a kind the Program declares. `None` when the
/// parameter is refused.
fn each_port(src: &Sources, sema: &mut Sema, file: FileId, p: &Param, node: &Type, k: TyId, v: TyId) -> Option<Port> {
    let bad = |sema: &mut Sema, span: Span, msg: String, tip: &str| sema.err(file, codes::PORT, span, msg, tip);
    let TyKind::NameKind(kd) = sema.types.kind(k).clone() else {
        return None;
    };
    // `[port.each-kind]`: a kind the Program declares, not one read from a data file.
    if matches!(decl_of(src, kd), Decl::Name { kind, .. } if kind.from.is_some()) {
        bad(
            sema,
            node.span,
            format!(
                "`{}` is a port per name of a kind read from a data file: the names are the Program's.",
                p.name
            ),
            "Use a kind the Program declares, `name <Name>` and `[new <Name>]` (`[port.each-kind]`).",
        );
        return None;
    }
    if p.inout {
        bad(
            sema,
            p.span,
            format!(
                "`{}` is `inout`: an output per declared name is not in this stage.",
                p.name
            ),
            "Send records on one event output, or a value on one `out` field (`[port.each-family]`, `[later.list]`).",
        );
        return None;
    }
    if p.default.is_some() {
        bad(
            sema,
            p.span,
            format!("The input `{}` per declared name has no default.", p.name),
            "Write `<Name>: <T>?` and the fallback in `step`, `<port>[<n>] ?? <fallback>` (`[port.each-required]`).",
        );
        return None;
    }
    let inner = sema.types.optional_inner(v).unwrap_or(v);
    let item = match sema.types.kind(inner).clone() {
        TyKind::List { elem, .. } if matches!(sema.types.kind(elem), TyKind::Record(_) | TyKind::Union(_)) => {
            Some(sema.types.kind(elem).clone())
        }
        _ => None,
    };
    let Some(item) = item else {
        if crate::typeres::holds_function_strict(src, sema, v) {
            bad(
                sema,
                p.span,
                format!("The port `{}` holds a function: a port's type may not.", p.name),
                "Pass an id or an enum, not a function.",
            );
            return None;
        }
        refuse_case_limits(sema, file, node, "a value input");
        return Some(Port::Value);
    };
    // `[port.each-events]`: each name's events have their own `max`, or `last`.
    let ast = &src.files[file.0 as usize].parsed.ast;
    let TypeKind::Map { value, .. } = &node.kind else {
        return None;
    };
    let value_node = &ast[*value];
    let list_node = match &value_node.kind {
        TypeKind::Optional(_) => {
            bad(
                sema,
                value_node.span,
                format!(
                    "`{}`: an event input per name is never optional: it is empty when nothing was sent.",
                    p.name
                ),
                "Write `[<Name>: [<Rec> max <n>]]`.",
            );
            return None;
        }
        _ => value_node,
    };
    let TypeKind::List { max, last, .. } = &list_node.kind else {
        return None;
    };
    if max.is_some() == last.is_some() {
        bad(
            sema,
            list_node.span,
            format!(
                "The event input `{}` takes `max <n>` or `last <n>`, one of them.",
                p.name
            ),
            "Write `[<Name>: [<Rec> max <n>]]` (none lost) or `[<Name>: [<Rec> last <n>]]` (the latest).",
        );
        return None;
    }
    if last.is_some() && matches!(item, TyKind::Union(_)) {
        bad(
            sema,
            list_node.span,
            format!("`{}` is a union list: it keeps every event, `max <n>`.", p.name),
            "A union port is written `[<Union> max <n>]`.",
        );
        return None;
    }
    if event_max_zero(src, sema, file, p, list_node) {
        return None;
    }
    Some(Port::EventIn)
}

/// `[port.events]`: an event input with `max 0` could never queue an event, which is a mistake
/// (a `last 0` is not refused here). True when it was refused.
fn event_max_zero(src: &Sources, sema: &mut Sema, file: FileId, p: &Param, node: &Type) -> bool {
    let TypeKind::List { max: Some(m), .. } = &node.kind else {
        return false;
    };
    if crate::typeres::const_int(src, file, *m, 0) != Some(0) {
        return false;
    }
    sema.err(
        file,
        codes::EVENT_MAX_ZERO,
        node.span,
        format!(
            "The event input `{}` has `max 0`, so it could never queue an event.",
            p.name
        ),
        "A limit is at least 1: write `max 1` or more, or remove the port.",
    );
    true
}

/// A union port is one input per case, named by the case (`[port.union]`): the case names are
/// port names (`[settle.port-names]`).
fn union_cases(_src: &Sources, sema: &mut Sema, u: DeclRef, names: &mut Vec<String>) {
    if let Some(DeclInfo::Union { cases }) = sema.info(u) {
        names.extend(cases.iter().map(|c| c.name.clone()));
    }
}

/// `[port.case-max]`: `[<Union> max <n>, <case> max <m>, ...]` on an event input. Each name is a
/// case of the union, named once, with `1 <= m <= n`; a plain record list has none.
fn case_limits(src: &Sources, sema: &mut Sema, file: FileId, p: &Param, node: &Type, item: &TyKind) {
    let TypeKind::List { max, cases, .. } = &node.kind else {
        return;
    };
    if cases.is_empty() {
        return;
    }
    let ast = &src.files[file.0 as usize].parsed.ast;
    let bad = |sema: &mut Sema, span: Span, msg: String, tip: &str| sema.err(file, codes::PORT, span, msg, tip);
    let TyKind::Union(u) = item else {
        bad(
            sema,
            node.span,
            format!(
                "`{}` is a list of records: only a union list has cases to limit.",
                p.name
            ),
            "Write `[<Rec> max <n>]`, or make the item a union.",
        );
        return;
    };
    let union_name = decl_of(src, *u).head().name.clone();
    let case_names: Vec<String> = match sema.info(*u) {
        Some(DeclInfo::Union { cases }) => cases.iter().map(|c| c.name.clone()).collect(),
        _ => Vec::new(),
    };
    let total = max.and_then(|m| crate::typeres::const_int(src, file, m, 0));
    let mut seen: Vec<&str> = Vec::new();
    for c in cases {
        if !case_names.contains(&c.name) {
            bad(
                sema,
                c.span,
                format!("`{}` is not a case of `{union_name}`.", c.name),
                &format!("Its cases are {}.", case_names.join(", ")),
            );
            continue;
        }
        if seen.contains(&c.name.as_str()) {
            bad(
                sema,
                c.span,
                format!("`{}` is limited twice.", c.name),
                "Give each case one `<case> max <m>`.",
            );
            continue;
        }
        seen.push(&c.name);
        let Some(m) = crate::typeres::const_int(src, file, c.max, 0) else {
            sema.err(
                file,
                codes::CAPACITY,
                ast[c.max].span,
                "A case's `max` is a literal or a constant whole number.".to_string(),
                "Write a number, or a constant: `let CAP: int = 8`.",
            );
            continue;
        };
        if m < 1 {
            bad(
                sema,
                c.span,
                format!(
                    "`{} max {m}` would never deliver the case: a limit is at least 1.",
                    c.name
                ),
                "Write `max 1` or more.",
            );
        } else if let Some(n) = total
            && m > n
        {
            bad(
                sema,
                c.span,
                format!("`{} max {m}` is more than the total, `max {n}`.", c.name),
                "A case's limit is at most the total.",
            );
        }
    }
}

/// A case limit is written only in an event input's type.
fn refuse_case_limits(sema: &mut Sema, file: FileId, node: &Type, what: &str) {
    if matches!(&node.kind, TypeKind::List { cases, .. } if !cases.is_empty()) {
        sema.err(
            file,
            codes::PORT,
            node.span,
            format!("`<case> max <m>` is for an event input's type, not {what}."),
            "Write it in a `step` parameter's type: `<port>: [<Union> max <n>, <case> max <m>]`.",
        );
    }
}

/// `[port.case-max]`: a case limit anywhere but a `step` parameter's type is refused.
pub(crate) fn check_case_limit_places(src: &Sources, sema: &mut Sema, file: FileId) {
    let parsed = &src.files[file.0 as usize].parsed;
    let mut at_ports: Vec<usize> = Vec::new();
    for d in &parsed.file.decls {
        if let Decl::Language { hooks, .. } = d {
            for f in hooks.iter().filter(|f| f.head.name == "step") {
                at_ports.extend(f.params.iter().skip(2).map(|p| p.param_type.index()));
            }
        }
    }
    for (i, t) in parsed.ast.types.iter().enumerate() {
        if !at_ports.contains(&i) {
            refuse_case_limits(sema, file, t, "a type outside a `step` parameter, so an event input");
        }
    }
}
