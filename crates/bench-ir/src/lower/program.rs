//! A Program's builder value, as the hooks see it as `p` (Bench stage 2). The value is a
//! build-time constant (`constval.rs`) the hook receives as an ordinary record: a function-valued
//! field of it (or of any builder, union case, list or map it holds) is a value of a closure
//! union (`defun.rs`), so a call of `p.curve(x)` is the union's `apply`, whichever Program's value
//! `p` is. The Program is named when the hooks are lowered (`lower_program`) only to find its
//! constant (the value `Interp::program_value` gives a host).

use bench_check::{Checked, DeclRef};

/// The Program named `name`, by bench-eval's rule (`bench_eval::find_programs`): a top-level `pub
/// let` whose type is a language's root builder, or such a `let` of a workbench file, `pub` or not.
pub(crate) fn find_program(c: &Checked, name: &str) -> Option<DeclRef> {
    bench_eval::find_programs(c)
        .into_iter()
        .find_map(|(n, d)| (n == name).then_some(d))
}
