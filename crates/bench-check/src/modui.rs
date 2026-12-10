//! The `ui` block (VIEWS.md "The `ui` block"): views and panels as functions, frame extents,
//! Controls and previews. Each entry's function is an ordinary function whose body the checker
//! checks, as a `language` hook's is; the block fixes their shapes, and a Control is a name of
//! the package typed `Control<R>` with `R` its Event input's record (`[ui.names]`).

use crate::chain::nearest_tip;
use crate::checked::*;
use crate::codes;
use crate::cx::Ctx;
use crate::decls::{check_decl, check_fn_body, resolve_decl, resolve_fn_sig, with_cx};
use crate::sema::{Sema, decl_of};
use crate::source::Sources;
use crate::ty::*;
use bench_syntax::ast::*;

/// The entries of a `ui` block that are functions and the words that name each kind of entry.
fn entry_words() -> Vec<String> {
    bench_syntax::ast::UI_ENTRY_WORDS
        .iter()
        .map(|s| (*s).to_string())
        .collect()
}

/// The kit `view` package's declaration `name`, when a file of this check loaded the package.
pub(crate) fn kit_decl(src: &Sources, name: &str) -> Option<DeclRef> {
    src.files.iter().enumerate().find_map(|(fi, f)| {
        if f.pkg.as_deref() != Some("view") {
            return None;
        }
        f.parsed
            .file
            .decls
            .iter()
            .position(|d| d.head().name == name && d.head().public)
            .map(|i| DeclRef {
                file: FileId(fi as u32),
                index: i as u32,
            })
    })
}

/// Whether `t` is the kit type `name` of the `view` package.
pub(crate) fn is_kit_type(src: &Sources, sema: &Sema, t: TyId, name: &str) -> bool {
    let Some(k) = kit_decl(src, name) else { return false };
    matches!(sema.types.kind(t), TyKind::Record(d) | TyKind::Union(d) if *d == k)
}

/// The `language` block of the root builder `name` a `ui` block names: one of this file's, else
/// the one in the file that declares the builder this file imports (a package's views may live
/// in a file of their own, beside the Program that uses them).
pub(crate) fn language_of(src: &Sources, file: FileId, name: &str) -> Option<(DeclRef, Vec<FnDecl>)> {
    let find = |f: FileId| {
        src.files[f.0 as usize]
            .parsed
            .file
            .decls
            .iter()
            .enumerate()
            .find_map(|(i, d)| match d {
                Decl::Language { head, hooks } if head.name == name => Some((
                    DeclRef {
                        file: f,
                        index: i as u32,
                    },
                    hooks.clone(),
                )),
                _ => None,
            })
    };
    find(file).or_else(|| match src.scopes[file.0 as usize].lookup(name) {
        crate::scope::Lookup::One(b) if b.file != file => find(b.file),
        _ => None,
    })
}

/// The Event inputs of a language's `step`, each with its record type: the names a Control may
/// play (`[control.decl]`, `[port.events]`).
pub(crate) fn event_inputs(src: &Sources, sema: &mut Sema, file: FileId, root: &str) -> Vec<(String, TyId)> {
    list_inputs(src, sema, file, root)
        .into_iter()
        .filter(|(_, elem)| matches!(sema.types.kind(*elem), TyKind::Record(_)))
        .collect()
}

/// Every list parameter of a language's `step`, with its element type, whether or not a Control can
/// play it: the refusal of a Control over a non-record element names that type.
pub(crate) fn list_inputs(src: &Sources, sema: &mut Sema, file: FileId, root: &str) -> Vec<(String, TyId)> {
    let Some((lang, hooks)) = language_of(src, file, root) else {
        return Vec::new();
    };
    let Some(step) = hooks.iter().find(|h| h.head.name == "step") else {
        return Vec::new();
    };
    let sig = resolve_fn_sig(src, sema, lang.file, step);
    sig.params
        .iter()
        .filter_map(|p| match sema.types.kind(p.ty).clone() {
            TyKind::List { elem, .. } => Some((p.name.clone(), elem)),
            _ => None,
        })
        .collect()
}

/// The Controls a `ui` block declares, each typed `Control<R>` (`[ui.names]`); a name that is no
/// Event input has the type `Control<error>`, which the block's check refuses. A Control with `to:` is
/// `Control<Value<T>>`, known once its entry is checked: `check_ui` checks the Controls first and puts
/// their types here, so the block's views read them; read before that, it is `Control<error>`.
pub(crate) fn controls_of(src: &Sources, sema: &mut Sema, d: DeclRef) -> Vec<(String, TyId)> {
    if let Some(c) = sema.ui_controls.get(&d) {
        return c.clone();
    }
    let Decl::Ui { head, entries } = decl_of(src, d) else {
        return Vec::new();
    };
    let inputs = event_inputs(src, sema, d.file, &head.name);
    let mut out = Vec::new();
    for e in entries {
        if let UiEntry::Control { head: h, .. } = e {
            let r = inputs.iter().find(|(n, _)| *n == h.name).map_or(ERROR, |(_, r)| *r);
            let t = sema.types.intern(TyKind::Control(r));
            out.push((h.name.clone(), t));
        }
    }
    sema.ui_controls.insert(d, out.clone());
    out
}

pub(crate) fn check_ui(src: &Sources, sema: &mut Sema, d: DeclRef, head: &Head, entries: &[UiEntry]) {
    let file = d.file;
    let bad = |sema: &mut Sema, span, msg: String, tip: &str| sema.err(file, codes::UI_BLOCK, span, msg, tip);
    // [ui.block]: `pub`, one per package, beside the language of the same root builder.
    if !head.public {
        bad(
            sema,
            head.span,
            "A package's `ui` block is written `pub`.".to_string(),
            "Write `pub ui <B> { ... }`.",
        );
    }
    let decls = &src.files[file.0 as usize].parsed.file.decls;
    if decls
        .iter()
        .enumerate()
        .any(|(i, x)| i < d.index as usize && matches!(x, Decl::Ui { .. }))
    {
        bad(
            sema,
            head.span,
            "A package has at most one `ui` block.".to_string(),
            "Keep one `ui` block and move its entries in.",
        );
    }
    let Some((lang, _)) = language_of(src, file, &head.name) else {
        bad(
            sema,
            head.span,
            format!("`ui {}` names no `language` of this package.", head.name),
            "`ui <B>` takes the root builder of the package's `language <B>`.",
        );
        return;
    };
    // The block may sit in the builder's file or its own, so the in-file test above misses a
    // second block for the same language in another file.
    if sema.uis.iter().any(|u| u.language == lang && u.decl.file != file) {
        bad(
            sema,
            head.span,
            "A package has at most one `ui` block.".to_string(),
            "Keep one `ui` block and move its entries in.",
        );
    }
    // The block's State is `init`'s return type: check the language first so it is known.
    check_decl(src, sema, lang);
    let Some(info) = sema.languages.iter().find(|l| l.decl == lang).cloned() else {
        return;
    };
    let root_ty = sema.types.intern(TyKind::Record(info.root));
    let state_ty = info.hooks.iter().find(|h| h.name == "init").map(|h| h.sig.ret);
    // Every entry needs the kit's `view` package, to type its nodes, Extent and Controls.
    if kit_decl(src, "Node").is_none() && !entries.is_empty() {
        let f = &src.files[file.0 as usize];
        // After the file's last `use`, else after the edition line.
        let at = f
            .parsed
            .file
            .uses
            .iter()
            .map(|u| u.span.end)
            .max()
            .unwrap_or_else(|| f.text.find('\n').unwrap_or(f.text.len()));
        sema.err_edits(
            file,
            codes::UI_BLOCK,
            head.span,
            "A `ui` block needs the kit's `view` package.".to_string(),
            "Write `use view` at the top of the file; the block's nodes are then `view.Node`, `view.el`, or name what you use: `use view { Node, el }`.",
            vec![wb_base::Edit {
                range: wb_base::Span::new(at, at),
                text: "\nuse view".to_string(),
            }],
            wb_base::Applicability::Suggested,
        );
        return;
    }

    let mut names: Vec<(String, &'static str)> = Vec::new();
    let mut frames_declared: Vec<(String, wb_base::Span)> = Vec::new();
    let mut frames_used: Vec<String> = Vec::new();
    let mut infos: Vec<UiEntryInfo> = Vec::new();
    let inputs = event_inputs(src, sema, file, &head.name);
    // The Controls first: a Control's type is known once its entry is checked (`[control.to]`).
    let mut checked: Vec<(usize, TyId, Option<TyId>)> = Vec::new();
    let mut controls: Vec<(String, TyId)> = Vec::new();
    for (index, entry) in entries.iter().enumerate() {
        if let UiEntry::Control { head: h, value } = entry
            && !controls.iter().any(|(n, _)| *n == h.name)
        {
            let (rec, target) = crate::modcontrol::check_control(src, sema, d, h, *value, &inputs, (root_ty, state_ty));
            let ty = sema.types.intern(TyKind::Control(rec));
            controls.push((h.name.clone(), ty));
            checked.push((index, ty, target));
        }
    }
    sema.ui_controls.insert(d, controls);

    for (index, entry) in entries.iter().enumerate() {
        let (name, kind, span) = match entry {
            UiEntry::Fn(f) => (f.head.name.clone(), "view", f.head.span),
            UiEntry::Frame(f) => (f.head.name.clone(), "frame", f.head.span),
            UiEntry::Action(f) => (f.head.name.clone(), "action", f.head.span),
            UiEntry::Preview { f, .. } => (f.head.name.clone(), "preview", f.head.span),
            UiEntry::Control { head: h, .. } => (h.name.clone(), "control", h.span),
            UiEntry::Page { head: h, .. } => (h.name.clone(), "page", h.span),
            UiEntry::Unknown { word, span } => {
                bad(
                    sema,
                    *span,
                    format!("`{word}` is no entry of a `ui` block."),
                    &nearest_tip(word, &entry_words()),
                );
                continue;
            }
        };
        // Views, panels and previews share one namespace per kind; a Control's is the package's.
        if names.iter().any(|(n, k)| *n == name && *k == kind) {
            bad(sema, span, format!("The {kind} `{name}` is written twice."), "");
            continue;
        }
        names.push((name.clone(), kind));
        match entry {
            UiEntry::Fn(f) => {
                let (mut shape, frame) = split_frame(src, file, f);
                let sig = resolve_fn_sig(src, sema, file, &shape);
                let role = view_role(src, sema, sig.ret);
                check_view_sig(
                    src,
                    sema,
                    file,
                    f,
                    &sig,
                    role,
                    frame.as_ref().map(|x| x.0.as_str()),
                    root_ty,
                    state_ty,
                );
                if let Some((frame_name, frame_span)) = &frame {
                    if role == Some(UiRole::Panel) {
                        bad(
                            sema,
                            *frame_span,
                            "A panel has no frame: its boxes are laid out by the kit.".to_string(),
                            "Remove `@ <F>`, or return `Node` to draw in a frame.",
                        );
                    } else {
                        frames_used.push(frame_name.clone());
                    }
                }
                shape.ret = f.ret;
                sema.current_hook = Some("ui");
                let before = sema.files[file.0 as usize].bodies[d.index as usize].locals.len();
                check_fn_body(src, sema, d, &shape, &sig);
                sema.current_hook = None;
                infos.push(UiEntryInfo {
                    name,
                    kind: match role {
                        Some(UiRole::Panel) => UiEntryKind::Panel,
                        _ => UiEntryKind::View,
                    },
                    index: index as u32,
                    sig: Some(sig),
                    first_local: first_param_local(sema, d, before),
                    frame: frame.map(|x| x.0),
                    unit: None,
                    control: None,
                    target: None,
                });
            }
            UiEntry::Frame(f) => {
                let sig = resolve_fn_sig(src, sema, file, f);
                check_frame_entry(src, sema, file, f, &sig, root_ty, state_ty);
                frames_declared.push((name.clone(), f.head.span));
                sema.current_hook = Some("ui");
                let before = sema.files[file.0 as usize].bodies[d.index as usize].locals.len();
                check_fn_body(src, sema, d, f, &sig);
                sema.current_hook = None;
                let unit = frame_unit(src, sema, file, &name);
                infos.push(UiEntryInfo {
                    name,
                    kind: UiEntryKind::Frame,
                    index: index as u32,
                    sig: Some(sig),
                    first_local: first_param_local(sema, d, before),
                    frame: None,
                    unit,
                    control: None,
                    target: None,
                });
            }
            UiEntry::Preview { f, old_args } => {
                check_preview(src, sema, d, f, old_args, root_ty, state_ty);
                infos.push(UiEntryInfo {
                    name,
                    kind: UiEntryKind::Preview,
                    index: index as u32,
                    sig: None,
                    first_local: 0,
                    frame: None,
                    unit: None,
                    control: None,
                    target: None,
                });
            }
            UiEntry::Control { .. } => {
                let (ty, target) = checked
                    .iter()
                    .find(|(i, _, _)| *i == index)
                    .map_or((None, None), |(_, t, target)| (Some(*t), *target));
                infos.push(UiEntryInfo {
                    name,
                    kind: UiEntryKind::Control,
                    index: index as u32,
                    sig: None,
                    first_local: 0,
                    frame: None,
                    unit: None,
                    control: ty,
                    target,
                });
            }
            UiEntry::Action(f) => {
                let sig = resolve_fn_sig(src, sema, file, f);
                crate::modaction::check_action_sig(src, sema, file, f, &sig, root_ty, state_ty);
                sema.current_hook = Some("ui");
                let before = sema.files[file.0 as usize].bodies[d.index as usize].locals.len();
                check_fn_body(src, sema, d, f, &sig);
                sema.current_hook = None;
                infos.push(UiEntryInfo {
                    name,
                    kind: UiEntryKind::Action,
                    index: index as u32,
                    sig: Some(sig),
                    first_local: first_param_local(sema, d, before),
                    frame: None,
                    unit: None,
                    control: None,
                    target: None,
                });
            }
            UiEntry::Page { value, .. } => {
                check_page(src, sema, d, *value, entries);
                infos.push(UiEntryInfo {
                    name,
                    kind: UiEntryKind::Page,
                    index: index as u32,
                    sig: None,
                    first_local: 0,
                    frame: None,
                    unit: None,
                    control: None,
                    target: None,
                });
            }
            UiEntry::Unknown { .. } => {}
        }
    }
    // [ui.frame]: every frame a view draws in has an entry; an entry no view uses is a warning.
    for used in &frames_used {
        if !frames_declared.iter().any(|(n, _)| n == used) {
            let span = entries
                .iter()
                .find_map(|e| match e {
                    UiEntry::Fn(f) => split_frame(src, file, f).1.filter(|x| &x.0 == used).map(|x| x.1),
                    _ => None,
                })
                .unwrap_or(head.span);
            bad(
                sema,
                span,
                format!("A view draws in the frame `{used}`, and the `ui` block has no `frame {used}(...)` entry."),
                "Add `frame <F>(st: <State>, p: <B>) -> Extent { ... }` for the frame's extent.",
            );
        }
    }
    for (name, span) in &frames_declared {
        if !frames_used.contains(name) {
            sema.err(
                file,
                codes::UI_FRAME_UNUSED,
                *span,
                format!("The frame entry `{name}` is drawn in by no view."),
                "Remove it, or write `-> Node @ <F>` on the view that uses it.",
            );
        }
    }
    sema.uis.push(UiInfo {
        decl: d,
        root: info.root,
        language: lang,
        entries: infos,
    });
}

/// `page = <cell>` (`[ui.page]`): a cell of the kit's `Page`, whose panes are the block's views and panels named bare.
/// A view placed twice is refused.
fn check_page(src: &Sources, sema: &mut Sema, d: DeclRef, value: ExprId, entries: &[UiEntry]) {
    let Some(pd) = kit_decl(src, "Page") else { return };
    let views: Vec<String> = entries
        .iter()
        .filter_map(|e| match e {
            UiEntry::Fn(f) => Some(f.head.name.clone()),
            _ => None,
        })
        .collect();
    let ty = sema.types.intern(TyKind::Union(pd));
    sema.page_views = Some((d, views));
    with_cx(src, sema, d, Ctx::Const, |cx| {
        cx.expr_as(value, ty);
    });
    sema.page_views = None;
    let file = d.file;
    let ast = &src.files[file.0 as usize].parsed.ast;
    let within = ast[value].span;
    let mut seen: Vec<String> = Vec::new();
    let mut twice: Vec<(wb_base::Span, String)> = Vec::new();
    for (i, info) in sema.files[file.0 as usize].exprs.iter().enumerate() {
        let Some(info) = info else { continue };
        let Res::Handle(h) = &info.res else { continue };
        if h.kind != HandleKind::View || h.part != d {
            continue;
        }
        let span = ast[ExprId::from_index(i)].span;
        if span.start < within.start || span.end > within.end {
            continue;
        }
        if seen.contains(&h.port) {
            twice.push((span, h.port.clone()));
        } else {
            seen.push(h.port.clone());
        }
    }
    for (span, view) in twice {
        sema.err(
            file,
            codes::UI_BLOCK,
            span,
            format!("The view `{view}` is placed twice in the `page`."),
            "Place each view once (`[ui.page]`).",
        );
    }
    // the generated panes are Page cases with no handle: the page's own spelling is what repeats
    let mut generated: Vec<&str> = Vec::new();
    let mut panes_twice: Vec<(wb_base::Span, String)> = Vec::new();
    for i in 0..sema.files[file.0 as usize].exprs.len() {
        let e = &ast[ExprId::from_index(i)];
        let ExprKind::Dot { name, args: None } = &e.kind else {
            continue;
        };
        if !matches!(name.as_str(), "controls" | "editor" | "diagnostics")
            || e.span.start < within.start
            || e.span.end > within.end
        {
            continue;
        }
        if generated.contains(&name.as_str()) {
            panes_twice.push((e.span, name.clone()));
        } else {
            generated.push(name);
        }
    }
    for (span, pane) in panes_twice {
        sema.err(
            file,
            codes::UI_BLOCK,
            span,
            format!("The generated pane `.{pane}` is placed twice in the `page`."),
            "Place each generated pane once (`[ui.page]`).",
        );
    }
}

/// The slot of a function's first parameter among the block's shared locals.
fn first_param_local(sema: &Sema, d: DeclRef, before: usize) -> u32 {
    let locals = &sema.files[d.file.0 as usize].bodies[d.index as usize].locals;
    locals[before..]
        .iter()
        .position(|l| matches!(l.kind, LocalKind::Param | LocalKind::InoutParam))
        .map_or(before, |i| before + i) as u32
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum UiRole {
    View,
    Panel,
}

/// What a view's return type makes it: `Node` a view, `Box` a panel (`[ui.view]`, `[ui.panel]`).
fn view_role(src: &Sources, sema: &Sema, ret: TyId) -> Option<UiRole> {
    if is_kit_type(src, sema, ret, "Node") {
        Some(UiRole::View)
    } else if is_kit_type(src, sema, ret, "Box") {
        Some(UiRole::Panel)
    } else {
        None
    }
}

/// `-> Node @ <F>` as a function with `-> Node`, and the frame's name and span.
fn split_frame(src: &Sources, file: FileId, f: &FnDecl) -> (FnDecl, Option<(String, wb_base::Span)>) {
    let mut shape = f.clone();
    let ast = &src.files[file.0 as usize].parsed.ast;
    let mut frame = None;
    if let Some(r) = f.ret
        && let TypeKind::Tagged {
            base,
            frame: name,
            frame_span,
            ..
        } = &ast[r].kind
    {
        shape.ret = Some(*base);
        frame = Some((name.clone(), *frame_span));
    }
    (shape, frame)
}

#[allow(clippy::too_many_arguments)]
fn check_view_sig(
    src: &Sources,
    sema: &mut Sema,
    file: FileId,
    f: &FnDecl,
    sig: &FnSig,
    role: Option<UiRole>,
    _frame: Option<&str>,
    root_ty: TyId,
    state_ty: Option<TyId>,
) {
    let bad = |sema: &mut Sema, span, msg: String, tip: &str| sema.err(file, codes::UI_BLOCK, span, msg, tip);
    if role.is_none() && sig.ret != ERROR {
        bad(
            sema,
            f.head.span,
            format!(
                "`{}` returns `{}`, and a view returns `Node` or `Box`.",
                f.head.name,
                sema.types.show(sig.ret)
            ),
            "Return a `Node` (web markup) from a view, or a `Box` from a panel.",
        );
    }
    let shape = "`fn <view>(st: <State>, p: <B>, v: View) -> Node`";
    if sig.params.len() != 3 {
        bad(
            sema,
            f.head.span,
            format!(
                "`{}` takes three parameters: the state, the Program and the `View`.",
                f.head.name
            ),
            &format!("Write {shape}."),
        );
        return;
    }
    if let Some(s) = state_ty
        && sig.params[0].ty != s
        && sig.params[0].ty != ERROR
    {
        bad(
            sema,
            f.params[0].span,
            format!(
                "A view's first parameter is the state `init` makes, `{}`.",
                sema.types.show(s)
            ),
            &format!("Write {shape}."),
        );
    }
    if sig.params[1].ty != root_ty && sig.params[1].ty != ERROR {
        bad(
            sema,
            f.params[1].span,
            format!(
                "A view's second parameter is the Program, `{}`.",
                sema.types.show(root_ty)
            ),
            &format!("Write {shape}."),
        );
    }
    if !is_kit_type(src, sema, sig.params[2].ty, "View") && sig.params[2].ty != ERROR {
        bad(
            sema,
            f.params[2].span,
            "A view's third parameter is the kit's `View`.".to_string(),
            "Import it with `use view { View }`.",
        );
    }
    if sig.params.iter().any(|p| p.inout) || sig.fails != Fails::No {
        bad(
            sema,
            f.head.span,
            "A view is pure: no `inout` parameter and no failure.".to_string(),
            "",
        );
    }
}

fn check_frame_entry(
    src: &Sources,
    sema: &mut Sema,
    file: FileId,
    f: &FnDecl,
    sig: &FnSig,
    root_ty: TyId,
    state_ty: Option<TyId>,
) {
    let bad = |sema: &mut Sema, span, msg: String, tip: &str| sema.err(file, codes::UI_BLOCK, span, msg, tip);
    let name = &f.head.name;
    // `<F>` is a frame the package declares, never a unit (a unit has no origin).
    let found = src.scopes[file.0 as usize].lookup(name);
    let declared = match found {
        crate::scope::Lookup::One(fd) => {
            resolve_decl(src, sema, fd);
            match sema.info(fd) {
                Some(DeclInfo::Frame(fi)) => Some(fi.dims),
                _ => None,
            }
        }
        _ => None,
    };
    match declared {
        None => bad(
            sema,
            f.head.span,
            format!("`frame {name}(...)` names no frame this package declares."),
            "Declare it with `frame <F>: 2` (two axes) in the package.",
        ),
        Some(None) => bad(
            sema,
            f.head.span,
            format!("`{name}` is a unit, and a unit has no origin: a frame entry gives a frame's extent."),
            "Name a frame declared with `frame <F>: 2`.",
        ),
        Some(Some(n)) if n != 2 => bad(
            sema,
            f.head.span,
            format!("A view draws in a 2-D frame, and `{name}` has {n} axes."),
            "Name a frame declared with `frame <F>: 2`.",
        ),
        Some(Some(_)) => {}
    }
    if sig.params.len() != 2
        || (state_ty.is_some_and(|s| sig.params[0].ty != s && sig.params[0].ty != ERROR))
        || (sig.params[1].ty != root_ty && sig.params[1].ty != ERROR)
    {
        bad(
            sema,
            f.head.span,
            format!("`frame {name}` takes the state and the Program."),
            "Write `frame <F>(st: <State>, p: <B>) -> Extent { ... }`.",
        );
    }
    if !is_kit_type(src, sema, sig.ret, "Extent") && sig.ret != ERROR {
        bad(
            sema,
            f.head.span,
            format!("`frame {name}` returns an `Extent`."),
            "Return `Extent(min: vec2(<x0>, <y0>), max: vec2(<x1>, <y1>))`.",
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn check_preview(
    src: &Sources,
    sema: &mut Sema,
    d: DeclRef,
    f: &FnDecl,
    old_args: &[ExprId],
    root_ty: TyId,
    state_ty: Option<TyId>,
) {
    let file = d.file;
    let ast = &src.files[file.0 as usize].parsed.ast;
    if let (Some(first), Some(last)) = (old_args.first(), old_args.last()) {
        let span = wb_base::Span {
            start: ast[*first].span.start,
            end: ast[*last].span.end,
        };
        sema.err(
            file,
            codes::UI_BLOCK,
            span,
            "A preview has no size: it is a situation (a state and a Program), and a cell size belongs to the view being laid out.".to_string(),
            "Write `preview <sample>() -> (<State>, <B>) { ... }` and give a size with `wb preview --size <w>x<h>` (reference/VIEWS.md `[ui.preview]`).",
        );
    }
    let sig = resolve_fn_sig(src, sema, file, f);
    sema.current_hook = Some("ui");
    check_fn_body(src, sema, d, f, &sig);
    sema.current_hook = None;
    if let Some(s) = state_ty {
        let want = sema.types.tuple(vec![s, root_ty]);
        if sig.ret != want && sig.ret != ERROR {
            sema.err(
                file,
                codes::UI_BLOCK,
                f.head.span,
                format!(
                    "A preview returns `{}`: the state and the Program.",
                    sema.types.show(want)
                ),
                "Write `-> (<State>, <B>)`.",
            );
        }
    }
}

impl crate::cx::Cx<'_> {
    /// `play(<input>, <value>)`: `<value>` is of the type of the Control's record's `value`
    /// (`[gesture.play]`), which the generic signature cannot say.
    pub(crate) fn check_play_value(&mut self, args: &[Arg], rec: TyId, shown: TyId) {
        let Some((_, fields)) = self.record_fields(rec) else {
            return;
        };
        let span = args
            .get(1)
            .map_or_else(|| self.span(args[0].value), |a| self.span(a.value));
        let Some(value) = fields.iter().find(|f| f.name == "value") else {
            self.err(
                span,
                codes::MISMATCH,
                format!(
                    "`play` takes a one-value Control, and `{}` has no `value` field.",
                    self.show(rec)
                ),
                "Play a `number`, `toggle`, `choice`, `text` or `color` Control, whose record is `{ value: <T> }`.",
            );
            return;
        };
        let (want, have) = (self.sema.types.decay(value.ty), self.sema.types.decay(shown));
        if want != have && have != ERROR && want != ERROR {
            let msg = format!(
                "Expected `{}`, the type of `{}`'s `value`, found `{}`.",
                self.show(want),
                self.show(rec),
                self.show(have)
            );
            self.err(
                span,
                codes::MISMATCH,
                msg,
                "Show the value the state keeps for this Control.",
            );
        }
    }
}

impl crate::cx::Cx<'_> {
    /// `pick(<input>)` and `drop(<input>)` (`[host.gestures]`): `<input>` is a `.file` Control of the file (A097). An
    /// argument that is no Control at all is the call's own type error.
    pub(crate) fn check_file_gesture(&mut self, args: &[Arg], gesture: &str) {
        let Some((name, kind)) = args.first().and_then(|a| self.control_kind(a)) else {
            return;
        };
        if kind == "file" {
            return;
        }
        let span = self.span(args[0].value);
        self.err(
            span,
            codes::FILE_GESTURE,
            format!("`{gesture}` takes a `.file` Control, and `{name}` is `.{kind}`."),
            "Name a Control declared `control <input> = .file(…)`.",
        );
    }

    /// The name and the kind of the Control `arg` names, read from the declaration in the syntax of its file.
    fn control_kind(&self, arg: &Arg) -> Option<(String, String)> {
        let ExprInfo {
            res: Res::Control(ui), ..
        } = self.info(arg.value).cloned()?
        else {
            return None;
        };
        let ExprKind::Ident(name) = self.ast()[arg.value].kind.clone() else {
            return None;
        };
        let Decl::Ui { entries, .. } = decl_of(self.src, ui) else {
            return None;
        };
        let ast = &self.src.files[ui.file.0 as usize].parsed.ast;
        let value = entries.iter().find_map(|e| match e {
            UiEntry::Control { head, value } if head.name == name => Some(*value),
            _ => None,
        })?;
        match &ast[value].kind {
            ExprKind::Dot { name: kind, .. } => Some((name, kind.clone())),
            _ => None,
        }
    }

    /// `hold(<input>, <index>)` (`[gesture.hold]`): the Control is a `.triggers` or a `.buttons`, and a literal `<index>` is
    /// one of its places: a trigger's `index` (`first` up to `first + count - 1`) or a button's place in the record. The
    /// generic signature cannot say either, so the declaration is read here, in the syntax of the file that declares it.
    pub(crate) fn check_hold(&mut self, args: &[Arg], rec: TyId) {
        let (Some(c), Some(i)) = (args.first(), args.get(1)) else {
            return;
        };
        let Some(ExprInfo {
            res: Res::Control(ui), ..
        }) = self.info(c.value).cloned()
        else {
            return;
        };
        let ExprKind::Ident(name) = self.ast()[c.value].kind.clone() else {
            return;
        };
        let Decl::Ui { entries, .. } = decl_of(self.src, ui) else {
            return;
        };
        let ast = &self.src.files[ui.file.0 as usize].parsed.ast;
        let Some(value) = entries.iter().find_map(|e| match e {
            UiEntry::Control { head, value } if head.name == name => Some(*value),
            _ => None,
        }) else {
            return;
        };
        let (kind, kargs) = match &ast[value].kind {
            ExprKind::Dot { name, args } => (name.clone(), args.clone().unwrap_or_default()),
            _ => return,
        };
        let int_arg = |label: &str| {
            kargs
                .iter()
                .find(|a| a.label.as_deref() == Some(label))
                .and_then(|a| match &ast[a.value].kind {
                    ExprKind::Int { value, .. } => Some(*value as i64),
                    _ => None,
                })
        };
        let has_first = kargs.iter().any(|a| a.label.as_deref() == Some("first"));
        let (count, first) = (int_arg("count"), if has_first { int_arg("first") } else { Some(0) });
        let span = self.span(i.value);
        let range = match kind.as_str() {
            "triggers" => count
                .zip(first)
                .map(|(n, f)| (f, f + n - 1, "the `index` of one of its triggers")),
            "buttons" => self.record_fields(rec).map(|(_, fields)| {
                (
                    0,
                    fields.len() as i64 - 1,
                    "the place of one of its buttons in the record",
                )
            }),
            _ => {
                let shown = self.show(rec);
                self.err(
                    span,
                    codes::MISMATCH,
                    format!(
                        "`hold` takes a `.triggers` or `.buttons` Control, and `{name}` is `.{kind}` (its record is `{shown}`)."
                    ),
                    "Hold a trigger or a button; to send a record on a click use `send(<input>, <record>)`, and to send one as a drag moves use `drag: drag(<input>, <record>)`.",
                );
                return;
            }
        };
        let (Some((lo, hi, what)), ExprKind::Int { value, .. }) = (range, &self.ast()[i.value].kind) else {
            return;
        };
        let value = *value;
        if value < lo as f64 || value > hi as f64 {
            self.err(
                span,
                codes::LITERAL_RANGE,
                format!("`{name}` has {what} from {lo} to {hi}, and {value} is outside it."),
                &format!("Write an index in {lo}...{hi}."),
            );
        }
    }
}

/// The unit a `frame <F>: <dims> in <unit>` declaration names, for the frame entry of the same name.
fn frame_unit(src: &Sources, sema: &Sema, file: FileId, name: &str) -> Option<DeclRef> {
    let fd = crate::frames::find_frame(src, file, name, None)?;
    match sema.info(fd) {
        Some(DeclInfo::Frame(fi)) => fi.unit,
        _ => None,
    }
}
