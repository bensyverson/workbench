//! The `language` block (MODULES.md "The language block"): its root builder and its six hooks.
//! Each hook is an ordinary function whose body the checker checks; the block fixes their names,
//! parameters and return types, and which need which.

use crate::chain::nearest_tip;
use crate::checked::*;
use crate::codes;
use crate::decls::{check_fn_body, resolve_fn_sig};
use crate::scope::Lookup;
use crate::sema::{Sema, decl_of};
use crate::source::Sources;
use crate::ty::*;
use bench_syntax::ast::*;

const HOOKS: [&str; 6] = ["check", "describe", "clock", "init", "step", "text"];

pub(crate) fn check_language(src: &Sources, sema: &mut Sema, d: DeclRef, head: &Head, hooks: &[FnDecl]) {
    let file = d.file;
    let bad = |sema: &mut Sema, span, msg: String, tip: &str| sema.err(file, codes::LANGUAGE, span, msg, tip);
    // [lang.root] [settle.language-one]: one language, written pub; its builder is pub, here.
    if !head.public {
        bad(
            sema,
            head.span,
            "A package's `language` is written `pub`.".to_string(),
            "Write `pub language <B> { ... }`.",
        );
    }
    let earlier_language = src.files[file.0 as usize]
        .parsed
        .file
        .decls
        .iter()
        .enumerate()
        .any(|(i, x)| i < d.index as usize && matches!(x, Decl::Language { .. }));
    if earlier_language {
        bad(
            sema,
            head.span,
            "A package has at most one `language`.".to_string(),
            "Keep one `language` block and move its hooks in.",
        );
    }
    let root = match src.scopes[file.0 as usize].own.get(&head.name).copied() {
        Some(b) if matches!(decl_of(src, b), Decl::Builder { .. }) => Some(b),
        _ => None,
    };
    let Some(root) = root else {
        bad(
            sema,
            head.span,
            format!("`language {}` names no builder declared in this package.", head.name),
            "The root builder is declared with `pub builder <B> { ... }` in the same package.",
        );
        return;
    };
    if !decl_of(src, root).head().public {
        bad(
            sema,
            head.span,
            format!("The root builder `{}` is `pub`: a Program imports it.", head.name),
            "Write `pub builder <B> { ... }`.",
        );
    }
    sema.roots.push(root);
    let root_ty = sema.types.intern(TyKind::Record(root));
    sema.types.name_nominal(root, &head.name);

    // [lang.hooks]: only these six, each once, a typo refused with the nearest.
    let mut sigs: Vec<(String, FnSig)> = Vec::new();
    let mut infos: Vec<HookInfo> = Vec::new();
    for (index, f) in hooks.iter().enumerate() {
        let name = f.head.name.as_str();
        if !HOOKS.contains(&name) {
            let names: Vec<String> = HOOKS.iter().map(|s| s.to_string()).collect();
            bad(
                sema,
                f.head.span,
                format!("`{name}` is not one of the six hooks."),
                &nearest_tip(name, &names),
            );
            continue;
        }
        if sigs.iter().any(|(n, _)| n == name) {
            bad(sema, f.head.span, format!("The hook `{name}` is written twice."), "");
            continue;
        }
        let sig = resolve_fn_sig(src, sema, file, f);
        sema.current_hook = HOOKS.iter().copied().find(|h| *h == name);
        let before = sema.files[file.0 as usize].bodies[d.index as usize].locals.len();
        check_fn_body(src, sema, d, f, &sig);
        sema.current_hook = None;
        // The hooks share the block's local numbering: this one's parameters follow the locals
        // of the hooks before it (and any lambda in a parameter default, numbered first).
        let first_local = sema.files[file.0 as usize].bodies[d.index as usize].locals[before..]
            .iter()
            .position(|l| matches!(l.kind, LocalKind::Param | LocalKind::InoutParam))
            .map_or(before, |i| before + i);
        infos.push(HookInfo {
            name: name.to_string(),
            span: f.head.span,
            index: index as u32,
            sig: sig.clone(),
            first_local: first_local as u32,
        });
        sigs.push((name.to_string(), sig));
    }
    sema.languages.push(LanguageInfo {
        decl: d,
        root,
        hooks: infos,
    });
    let span_of = |n: &str| {
        hooks
            .iter()
            .find(|f| f.head.name == n)
            .map(|f| f.head.span)
            .unwrap_or(head.span)
    };
    let sig_of = |n: &str| sigs.iter().find(|(m, _)| m == n).map(|(_, s)| s.clone());

    // [lang.optional] step and text need init; describe and check go together.
    for need in ["step", "text"] {
        if sig_of(need).is_some() && sig_of("init").is_none() {
            bad(
                sema,
                span_of(need),
                format!("`{need}` needs `init`: it takes the state `init` makes."),
                "Add `fn init(p: <B>) -> <State> { ... }`.",
            );
        }
    }
    if sig_of("describe").is_some() && sig_of("check").is_none() {
        bad(
            sema,
            span_of("describe"),
            "`describe` needs `check`: it says the problems `check` finds.".to_string(),
            "Add `fn check(p: <B>) -> [<Problem>] { ... }`.",
        );
    }

    // [settle.hook-shapes]: parameter types, their order and the return type are fixed.
    let state = sig_of("init").map(|s| s.ret);
    let mut problem: Option<TyId> = None;
    if let Some(s) = sig_of("check") {
        let (ok_params, ret) = (s.params.len() == 1 && s.params[0].ty == root_ty, s.ret);
        let item = match sema.types.kind(ret).clone() {
            TyKind::List { elem, .. } => Some(elem),
            _ => None,
        };
        if !ok_params || item.is_none() {
            bad(
                sema,
                span_of("check"),
                "`check` is `fn check(p: <B>) -> [<Problem>]`.".to_string(),
                "One parameter, the root builder, and a list of problems.",
            );
        }
        if let Some(i) = item {
            // [settle.problem-type] a union or an enum the package declares, holding no function.
            if !matches!(sema.types.kind(i), TyKind::Union(_) | TyKind::Enum(_)) {
                bad(
                    sema,
                    span_of("check"),
                    format!(
                        "`check` lists `{}`, but a problem is a union or an enum.",
                        sema.types.show(i)
                    ),
                    "Declare `union <Problem> { <case>(...), ... }`.",
                );
            } else {
                problem = Some(i);
                for n in kit_shaped_cases(sema, i) {
                    bad(
                        sema,
                        span_of("check"),
                        format!("The problem `{n}` is named like a kit code."),
                        "Name it for what is wrong, in words (`tooBig`): letter-and-digits codes stay the kit's own.",
                    );
                }
            }
        }
    }
    if let Some(s) = sig_of("describe") {
        let report = prelude_type(src, sema, file, "Report");
        let fits = s.params.len() == 1 && Some(s.ret) == report && problem.is_none_or(|p| s.params[0].ty == p);
        if !fits {
            bad(
                sema,
                span_of("describe"),
                "`describe` is `fn describe(e: <Problem>) -> Report`.".to_string(),
                "One parameter, the problem type `check` lists, and a `Report`.",
            );
        }
    }
    if let Some(s) = sig_of("clock") {
        let clock = prelude_type(src, sema, file, "Clock");
        if !(s.params.len() == 1 && s.params[0].ty == root_ty && Some(s.ret) == clock) {
            bad(
                sema,
                span_of("clock"),
                "`clock` is `fn clock(p: <B>) -> Clock`.".to_string(),
                "One parameter, the root builder.",
            );
        }
    }
    if let Some(s) = sig_of("init") {
        // [settle.state-record] init's return type is a record.
        if !(s.params.len() == 1 && s.params[0].ty == root_ty) {
            bad(
                sema,
                span_of("init"),
                "`init` is `fn init(p: <B>) -> <State>`.".to_string(),
                "One parameter, the root builder.",
            );
        } else if !matches!(sema.types.kind(s.ret), TyKind::Record(_)) {
            bad(
                sema,
                span_of("init"),
                format!("`init` gives `{}`, but the state is a record.", sema.types.show(s.ret)),
                "Declare `record <State> { ... }` and return it.",
            );
        }
    }
    if let Some(s) = sig_of("step") {
        let ok = s.params.len() >= 2
            && s.params[0].inout
            && Some(s.params[0].ty) == state
            && s.params[1].ty == root_ty
            && s.ret == UNIT;
        if !ok {
            bad(
                sema,
                span_of("step"),
                "`step` is `fn step(st: inout <State>, p: <B>, <ports...>)`.".to_string(),
                "The state `init` makes (`inout`), the root builder, then the ports; it gives nothing.",
            );
        } else if let Some(f) = hooks.iter().find(|f| f.head.name == "step") {
            let time = prelude_type(src, sema, file, "Time");
            let rng = prelude_type(src, sema, file, "Rng");
            let audio = crate::modports::check_ports(src, sema, file, f, &s, state, time, rng);
            if audio > 0 && sig_of("clock").is_none() {
                bad(
                    sema,
                    span_of("step"),
                    "`step` has an audio output, but the language has no `clock` hook.".to_string(),
                    "Add `fn clock(p: <B>) -> Clock { return .audio(rate: <rate>, block: <block>) }` (`[audio.pair]`).",
                );
            }
        }
    }
    if let Some(s) = sig_of("text") {
        let ok = s.params.len() == 2
            && Some(s.params[0].ty) == state
            && !s.params[0].inout
            && s.params[1].ty == root_ty
            && s.ret == STRING;
        if !ok {
            bad(
                sema,
                span_of("text"),
                "`text` is `fn text(st: <State>, p: <B>) -> String`.".to_string(),
                "The state, the root builder, and a `String`.",
            );
        }
    }
}

/// A kit type by name, as a file sees it (`Report`, `Clock`).
pub(crate) fn prelude_type(src: &Sources, sema: &mut Sema, file: FileId, name: &str) -> Option<TyId> {
    let Lookup::One(d) = src.scopes[file.0 as usize].lookup(name) else {
        return None;
    };
    Some(crate::typeres::decl_type(
        src,
        sema,
        d,
        file,
        name,
        wb_base::Span::new(0, 0),
    ))
}

/// `[check.code]`: a problem's case is its code, and the letter-and-digits codes (`A012`) stay the kit's own.
fn kit_shaped_cases(sema: &Sema, problem: TyId) -> Vec<String> {
    let names: Vec<String> = match sema.types.kind(problem).clone() {
        TyKind::Union(u) => match sema.info(u) {
            Some(DeclInfo::Union { cases }) => cases.iter().map(|c| c.name.clone()).collect(),
            _ => Vec::new(),
        },
        TyKind::Enum(e) => match sema.info(e) {
            Some(DeclInfo::Enum { members }) => members.clone(),
            _ => Vec::new(),
        },
        _ => Vec::new(),
    };
    names
        .into_iter()
        .filter(|n| {
            let b = n.as_bytes();
            b.len() == 4 && b[0].is_ascii_uppercase() && b[1..].iter().all(u8::is_ascii_digit)
        })
        .collect()
}
