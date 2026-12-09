//! `[param.id]`: a param is an id of a value the host owns, and a run holds params by name, so
//! two params in reach of one name are refused here rather than the run silently playing the first.
//!
//! The params a run holds are every top-level `let` of every file the Program reaches whose type
//! is the core's `Param<f64>` or `Param<int>` (`wb-run`'s `params_of`); a played name reaches the
//! first of them in file order. A package module's private `let` counts: the run holds it too.

use crate::checked::*;
use crate::codes;
use crate::handles::is_core_record;
use crate::sema::{Sema, decl_of};
use bench_syntax::ast::*;

/// The 1-based line a span starts on in its file's text.
fn line_of(text: &str, span: wb_base::Span) -> usize {
    text.get(..span.start).map_or(1, |t| t.matches('\n').count() + 1)
}

/// `[param.id]`: refuse a name two of the run's params share, one error naming both places.
pub(crate) fn check_param_names(src: &crate::source::Sources, sema: &mut Sema) {
    let mut by_name: Vec<(&str, Vec<(FileId, wb_base::Span)>)> = Vec::new();
    for fi in 0..src.files.len() {
        let file = FileId(fi as u32);
        if file == sema.core_file || src.is_broken(file) {
            continue;
        }
        for di in 0..src.files[fi].parsed.file.decls.len() {
            let d = DeclRef { file, index: di as u32 };
            let Some(DeclInfo::Const { ty }) = sema.info(d).cloned() else {
                continue;
            };
            let is_param = is_core_record(src, sema, ty, "ParamF64") || is_core_record(src, sema, ty, "ParamInt");
            if let (Decl::Const { head, .. }, true) = (decl_of(src, d), is_param) {
                match by_name.iter_mut().find(|(n, _)| *n == head.name.as_str()) {
                    Some((_, places)) => places.push((file, head.span)),
                    None => by_name.push((head.name.as_str(), vec![(file, head.span)])),
                }
            }
        }
    }
    for (name, places) in by_name {
        // two in one file are already a duplicate declaration (A003)
        if places.len() < 2 || places.iter().all(|(f, _)| *f == places[0].0) {
            continue;
        }
        let where_at = |i: usize| {
            let (file, span) = places[i];
            let path = &src.files[file.0 as usize].path;
            format!("`{path}` line {}", line_of(&src.files[file.0 as usize].text, span))
        };
        let listed: Vec<String> = (0..places.len()).map(where_at).collect();
        let (first_file, first_span) = places[0];
        sema.err(
            first_file,
            codes::PARAM_NAME_CLASH,
            first_span,
            format!(
                "Two params share the name `{name}`: {}. A run holds params by name, so a played `{name}` reaches only {}.",
                listed.join(" and "),
                where_at(0)
            ),
            "Rename one of the params so the name is a param once.",
        );
    }
}
