//! The `action` entry of a `ui` block (VIEWS.md `[action.decl]`): its signature. The body is checked as any function's.

use crate::checked::*;
use crate::codes;
use crate::modui::is_kit_type;
use crate::sema::Sema;
use crate::source::Sources;
use crate::ty::*;
use bench_syntax::ast::*;

/// `[action.decl]`: `action <name>(st: <State>, p: <B>) -> Gives`, or `(st, p, w: inout <Work>) -> Step`. A `Gives`
/// action has no work record and a `Step` action has exactly one, `inout`; the parameters are pure inputs (no `Time`, no
/// input log: `[action.cannot-read]`) and the action does not fail.
pub(crate) fn check_action_sig(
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
    let gives = is_kit_type(src, sema, sig.ret, "Gives");
    let step = is_kit_type(src, sema, sig.ret, "Step");
    if !gives && !step {
        if sig.ret != ERROR {
            bad(
                sema,
                f.head.span,
                format!(
                    "`{name}` returns `{}`, and an action returns `Gives` or `Step`.",
                    sema.types.show(sig.ret)
                ),
                "Write `action <name>(st: <State>, p: <B>) -> Gives`, or `action <name>(st: <State>, p: <B>, w: inout <Work>) -> Step`, and import them with `use \"view\" { Gives, Step }`.",
            );
        }
        return;
    }
    let want = if gives { 2 } else { 3 };
    let shape = if gives {
        "`action <name>(st: <State>, p: <B>) -> Gives`"
    } else {
        "`action <name>(st: <State>, p: <B>, w: inout <Work>) -> Step`"
    };
    if sig.params.len() != want {
        let msg = if gives {
            format!("`{name}` returns `Gives`, so it takes the state and the Program and has no work record.")
        } else {
            format!("`{name}` returns `Step`, so it takes the state, the Program and one `inout` work record.")
        };
        bad(
            sema,
            f.head.span,
            msg,
            &format!("Write {shape}. An action reads nothing but its state, its Program and its work."),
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
                "An action's first parameter is the state `init` makes, `{}`.",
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
                "An action's second parameter is the Program, `{}`.",
                sema.types.show(root_ty)
            ),
            &format!("Write {shape}."),
        );
    }
    if sig.params[0].inout || sig.params[1].inout {
        bad(
            sema,
            f.head.span,
            "An action does not change its state or its Program: only its work record is `inout`.".to_string(),
            "",
        );
    }
    if step && !sig.params[2].inout {
        bad(
            sema,
            f.params[2].span,
            "A sliced action keeps its work in an `inout` record.".to_string(),
            "Write `w: inout <Work>`.",
        );
    }
    // `[action.slices]`: the first call gets `<Work>()`, so every field of the work record has a default
    if step
        && let TyKind::Record(d) = sema.types.kind(sig.params[2].ty)
        && let Some(DeclInfo::Record { fields }) = sema.info(*d)
        && let Some(bare) = fields.iter().find(|fl| fl.default.is_none())
    {
        let msg = format!(
            "`{name}`'s work record `{}` has no default for `{}`, and the first slice starts from `{}()`.",
            sema.types.show(sig.params[2].ty),
            bare.name,
            sema.types.show(sig.params[2].ty)
        );
        bad(
            sema,
            f.params[2].span,
            msg,
            &format!("Give `{}` a default: `{}: <type> = <value>`.", bare.name, bare.name),
        );
    }
    if sig.fails != Fails::No {
        bad(
            sema,
            f.head.span,
            "An action does not fail: it gives `.nothing(why:)` when there is nothing to give.".to_string(),
            "",
        );
    }
}
