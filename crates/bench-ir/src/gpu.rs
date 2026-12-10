//! The `gpu` slot check (`[decide.gpu]`): each function value that flows into a `gpu (<P>) -> <R>`
//! place is lowered (a lambda with its captures as leading parameters) and its summed needs are
//! asked of [`needs_of`]. The GPU grants no need, so each one is a finding, with its code, the span
//! of its first cause and the functions it came through. The checker cannot do this itself:
//! bench-ir depends on bench-check, so the check runs after lowering, where the render check's
//! findings join the run's report.
//!
//! Codes (the retired JS lir module's, where the meaning carries over): `R001` an `f64`, `R002` a value or
//! statement a GPU has no form for (text, a map, a list with no `max`, a recursive type, a `while`,
//! failure, `u8`, `u16`, `i16`, `i64`, `u64`), `R004` recursion, `R006` a float `%`, `R007` an operation that can trap, `R009` a
//! function value the check cannot follow to its definition.

use crate::ir::Program;
use crate::lower::{GpuSlot, lower_gpu_slots};
use crate::needs::{Need, needs_with_all_traps};
use crate::span::SrcSpan;
use bench_check::Checked;

/// An `f64` the lambda depends on.
pub const R_F64: &str = "R001";
/// A float `%`.
pub const R_FLOAT_REM: &str = "R006";
/// A value or statement with no form on the GPU.
pub const R_NO_FORM: &str = "R002";
/// Recursion.
pub const R_RECURSION: &str = "R004";
/// An operation that can trap, with nothing proving it cannot.
pub const R_TRAP: &str = "R007";
/// A function value the check cannot follow to its definition (a local, a call's result, a generic
/// function), or one that did not lower.
pub const R_UNCHECKABLE: &str = "R009";

/// One refusal of a function value in a `gpu` place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlotFinding {
    pub code: &'static str,
    /// The need behind it; `None` for [`R_UNCHECKABLE`].
    pub need: Option<Need>,
    /// The first cause of the need, in the source (the site's own span when the cause is in the
    /// core library, which has no text of the author's).
    pub span: SrcSpan,
    /// The function value in the `gpu` place.
    pub site: SrcSpan,
    /// The functions between the value and the cause, nearest first, by name.
    pub via: Vec<String>,
    pub message: String,
    pub tip: String,
}

/// The findings of every function value in a `gpu` place of `c`: empty when there is none.
pub fn check_gpu_slots(c: &Checked) -> Vec<SlotFinding> {
    if c.files.iter().all(|f| f.gpu_sites.is_empty()) {
        return Vec::new();
    }
    match lower_gpu_slots(c) {
        Ok((p, slots)) => slots.iter().flat_map(|s| slot_findings(c, &p, s)).collect(),
        Err(e) => {
            let site = c
                .files
                .iter()
                .enumerate()
                .find_map(|(i, f)| {
                    f.gpu_sites
                        .first()
                        .map(|s| SrcSpan::new(i as u32, f.parsed.ast[s.expr].span.start, f.parsed.ast[s.expr].span.end))
                })
                .unwrap_or(e.span);
            vec![SlotFinding {
                code: R_UNCHECKABLE,
                need: None,
                span: site,
                site,
                via: Vec::new(),
                message: format!(
                    "A function value in a `gpu` place could not be lowered to check it: {}.",
                    e.message
                ),
                tip: "Write the lambda in the `gpu` place itself, with its captures plain values.".to_string(),
            }]
        }
    }
}

fn slot_findings(c: &Checked, p: &Program, slot: &GpuSlot) -> Vec<SlotFinding> {
    if let Some(name) = &slot.captured_function {
        return vec![SlotFinding {
            code: R_UNCHECKABLE,
            need: None,
            span: slot.span,
            site: slot.span,
            via: Vec::new(),
            message: format!(
                "This lambda in a `gpu` place captures a function `{name}`, and a shader's captures are numbers."
            ),
            tip: "Write the function as a top-level `fn` and call it by name, or write its body in the lambda."
                .to_string(),
        }];
    }
    let Some(func) = slot.func else {
        return vec![SlotFinding {
            code: R_UNCHECKABLE,
            need: None,
            span: slot.span,
            site: slot.span,
            via: Vec::new(),
            message: "This function value goes into a `gpu` place, and the check cannot follow it to its definition."
                .to_string(),
            tip: "Pass a lambda written in place, or the name of a function that is not generic and takes no function."
                .to_string(),
        }];
    };
    let mut out = Vec::new();
    for n in needs_with_all_traps(p, func) {
        let core = n.span.file == c.core_file || (n.span.range.start == 0 && n.span.range.end == 0);
        let span = if core { slot.span } else { n.span };
        let text = c
            .files
            .get(span.file.0 as usize)
            .and_then(|f| f.text.get(span.range.start..span.range.end))
            .unwrap_or("")
            .to_string();
        let via: Vec<String> = n
            .via
            .iter()
            .map(|f| p.funcs.get(f.index()).map_or_else(String::new, |f| f.name.clone()))
            .collect();
        let (code, what, tip) = describe(n.need);
        // A conversion to an integer traps when the float is not whole or out of range: its way out is
        // the three steps to a whole number, not the wrapping operators.
        let is_conversion = n.need == Need::Trap && is_conversion_call(&text);
        let tip = if is_conversion { CONVERSION_TIP } else { tip };
        let through = if via.is_empty() {
            String::new()
        } else {
            format!(", through `{}`", via.join("` > `"))
        };
        let shown = if text.is_empty() || text.len() > 60 {
            String::new()
        } else {
            format!(" (`{text}`)")
        };
        out.push(SlotFinding {
            code,
            need: Some(n.need),
            span,
            site: slot.span,
            via,
            message: format!("A `gpu` function cannot use {what}{shown}{through}."),
            tip: tip.to_string(),
        });
    }
    out
}

/// Whether `text` is one call of an integer type's conversion, its parenthesis closing at the end:
/// `int(<x>)` is, `int(<x>) + 1` is not.
fn is_conversion_call(text: &str) -> bool {
    let Some(open) = ["int(", "u32(", "u8(", "u16(", "i16("]
        .iter()
        .find(|p| text.starts_with(**p))
        .map(|p| p.len() - 1)
    else {
        return false;
    };
    let mut depth = 0usize;
    for (i, c) in text.char_indices().skip_while(|(i, _)| *i < open) {
        match c {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return i + 1 == text.len();
                }
            }
            _ => {}
        }
    }
    false
}

const CONVERSION_TIP: &str = "A GPU cannot trap, and `int(<x>)` or `u32(<x>)` traps when `<x>` is not whole or out of range: take a float to a whole number in three steps, `floor(<x>)`, held to a range with `.clamped()` into a `f32 in <lo>...<hi>`, then the conversion (`[gpu.whole]` in reference/MODULES.md).";

/// A need's code, what it names in a sentence, and the way out.
fn describe(n: Need) -> (&'static str, &'static str, &'static str) {
    match n {
        Need::F64 => (
            R_F64,
            "an `f64`",
            "A GPU has no `f64`: use `f32`, `vec2f` to `vec4f`. The only `f64` a `gpu` function may hold is narrowed where it is read: `f32(<p>.value)` of a captured `Param<f64>`, or `f32(<k>)` of an `f64` known at build time (a literal, `pi`, a top-level `let`).",
        ),
        Need::Text => (
            R_NO_FORM,
            "a `String`",
            "A GPU has no text: use numbers, `bool` and vectors.",
        ),
        Need::Heap => (
            R_NO_FORM,
            "a map, a set, `Bytes`, a list with no `max` or a type that holds itself",
            "Give each list a `max`, and keep maps, sets and recursive types out: a GPU holds fixed-size values.",
        ),
        Need::Loop => (
            R_NO_FORM,
            "`while` or `loop`",
            "Use `for <i> in <lo> ..< <hi>`, or a `for` over a list with a `max`: a GPU loop has a bound.",
        ),
        Need::Fail => (
            R_NO_FORM,
            "failure (`fails`)",
            "A GPU cannot fail: return a value that says so, such as an `Optional` or a `bool`.",
        ),
        Need::SmallInt => (
            R_NO_FORM,
            "a `u8`, `u16` or `i16`",
            "A GPU has `int` and `u32`: use one of them.",
        ),
        Need::WideInt => (
            R_NO_FORM,
            "an `i64` or `u64`",
            "A GPU has `int` and `u32`: use one of them.",
        ),
        Need::FloatRem => (
            R_FLOAT_REM,
            "`%` on floats",
            "GLSL's `mod` floors where Bench's `%` truncates: write `<x> - <n> * floor(<x> / <n>)` for a floored remainder (`pmod`).",
        ),
        Need::Saturating => (
            R_NO_FORM,
            "a saturating operation",
            "A GPU has no saturating `+|` or `-|`: write `+%` or `-%`, which wrap, or keep the operands in a range where the sum cannot pass it.",
        ),
        Need::Recursion => (
            R_RECURSION,
            "recursion",
            "A GPU has no call stack: write the recursion as a `for` over a range with a bound.",
        ),
        Need::Trap => (
            R_TRAP,
            "an operation that can trap",
            "A GPU cannot trap: write `+%`, `-%` or `*%` for integer `+`, `-` or `*` (they wrap; `<x> = <x> +% <n>` for `<x> += <n>`), `0 -% <x>` for a unary `-` or `abs` on an integer, and keep a list index, a division or a conversion to an integer where it cannot fail.",
        ),
    }
}
