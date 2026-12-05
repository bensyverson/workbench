//! A Program's builder value, as the hooks see it as `p` (Bench stage 2). The value is a
//! build-time constant (`constval.rs`) the hook receives as an ordinary record: a function-valued
//! field of it (or of any builder, union case, list or map it holds) is a value of a closure
//! union (`defun.rs`), so a call of `p.curve(x)` is the union's `apply`, whichever Program's value
//! `p` is. The Program is named when the hooks are lowered (`lower_program`) only to find its
//! constant (the value `Interp::program_value` gives a host).

use bench_check::{Checked, DeclInfo, DeclRef, FileId, TyKind};
use bench_syntax::ast::Decl;

/// The Program named `name`: a top-level `pub let` whose type is a language's root builder.
pub(crate) fn find_program(c: &Checked, name: &str) -> Option<DeclRef> {
    for (fi, f) in c.files.iter().enumerate() {
        if FileId(fi as u32) == c.core_file {
            continue;
        }
        for (di, d) in f.parsed.file.decls.iter().enumerate() {
            let Decl::Const { head, .. } = d else { continue };
            let Some(DeclInfo::Const { ty }) = f.decls.get(di) else {
                continue;
            };
            let is_root = matches!(c.types.kind(*ty), TyKind::Record(b) if c.languages.iter().any(|l| l.root == *b));
            if head.public && is_root && head.name == name {
                return Some(DeclRef {
                    file: FileId(fi as u32),
                    index: di as u32,
                });
            }
        }
    }
    None
}
