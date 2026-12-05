//! Polymorphic recursion (`[decide.polymorphic-recursion]`): `[gen.monomorphic]` makes one copy
//! of a generic function per type, so a generic function that leads back to itself at a growing
//! type (`f<T>` calling `f([x])`) would make copies without end.

use crate::checked::*;
use crate::codes;
use crate::sema::Sema;
use crate::ty::*;
use wb_base::Span;

/// A call of a generic function of yours from inside a generic function of yours.
pub(crate) struct GenericCall {
    pub caller: DeclRef,
    pub callee: DeclRef,
    /// The callee's type arguments, written with the caller's own type parameters.
    pub type_args: Vec<TyId>,
    pub file: FileId,
    pub span: Span,
    pub name: String,
}

/// A call whose type arguments hold no type parameter starts over from fixed types: whatever
/// passes through it makes finitely many copies, so it is no link of a growing cycle.
fn resets(types: &Types, c: &GenericCall) -> bool {
    c.type_args.iter().all(|&t| !types.has_param(t))
}

/// Whether `from` leads to `to` through generic calls that do not reset the types (a function
/// leads to itself only by a call).
fn leads_to(types: &Types, calls: &[GenericCall], from: DeclRef, to: DeclRef) -> bool {
    let mut seen: Vec<DeclRef> = Vec::new();
    let mut stack = vec![from];
    while let Some(d) = stack.pop() {
        if seen.contains(&d) {
            continue;
        }
        seen.push(d);
        for c in calls.iter().filter(|c| c.caller == d && !resets(types, c)) {
            if c.callee == to {
                return true;
            }
            stack.push(c.callee);
        }
    }
    false
}

/// Refuses each call that grows a type and leads back to its own caller. Passing on the
/// caller's own type parameters, in any order, or a type with none in it, makes a finite number
/// of copies.
pub(crate) fn check_polymorphic_recursion(sema: &mut Sema) {
    let calls = std::mem::take(&mut sema.generic_calls);
    let mut found: Vec<(FileId, Span, String, String)> = Vec::new();
    for c in &calls {
        let grown = c
            .type_args
            .iter()
            .copied()
            .find(|&t| t != ERROR && !matches!(sema.types.kind(t), TyKind::Param(_)) && sema.types.has_param(t));
        let Some(t) = grown else { continue };
        if leads_to(&sema.types, &calls, c.callee, c.caller) {
            found.push((c.file, c.span, c.name.clone(), sema.types.show(t)));
        }
    }
    for (file, span, name, shown) in found {
        sema.err(
            file,
            codes::POLY_RECURSION,
            span,
            format!(
                "`{name}` is called here with `{shown}`, a bigger type than its caller was given, and leads back to itself: that makes a copy of it for each type, without end."
            ),
            "Pass on the same type parameters, or take a function parameter instead of building a bigger type.",
        );
    }
}
