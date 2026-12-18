//! The `gpu` slot check (`[decide.gpu]`): each function value that flows into a `gpu (<P>) -> <R>`
//! place is lowered (a lambda with its captures as leading parameters) and held to the `gpu`
//! profile ([`GPU`], `profile.rs`): the GPU supplies only `f32`, so every other need is a finding,
//! with its code, the span of its first cause and the functions it came through. The checker cannot
//! do this itself: bench-ir depends on bench-check, so the check runs after lowering, where the
//! render check's findings join the run's report. The codes are the profile check's (`profile.rs`).

use crate::ir::Program;
use crate::lower::{GpuSlot, lower_gpu_slots};
use crate::needs::Need;
use crate::profile::{Profile, ProfileFinding, R_UNCHECKABLE, check_function_in};
use crate::span::SrcSpan;
use crate::types::{FloatTy, IntTy, Ty};
use bench_check::Checked;
use wb_base::Severity;

/// The GPU: it has `f32` and nothing else of what code can ask for.
pub static GPU: Profile = Profile {
    name: "gpu",
    subject: "A Program on the `gpu` target",
    supplies: &[Need::F32],
    emulates: &[],
    tip: gpu_tip,
    limits: crate::profile::Limits::NONE,
};

/// How a `gpu` function's refusals are opened.
const SLOT_SUBJECT: &str = "A `gpu` function";

/// The findings of every function value in a `gpu` place of `c`: empty when there is none.
pub fn check_gpu_slots(c: &Checked) -> Vec<ProfileFinding> {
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
            vec![ProfileFinding {
                code: R_UNCHECKABLE,
                severity: Severity::Error,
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

/// Whether `t` is the host's `Picture` ([host.picture]): the record named `Picture` of `int`, `int`
/// and `Bytes` declared in the kit's built-in `host` package, as [`is_texel`] recognizes
/// `shade.texel` by its declaration — a user record of the same name and shape is ordinary Bench.
/// A `gpu` function reads one through `shade.texel` and `shade.sample`; the GPU lowering takes it
/// apart into a texture and its two `int`s (bench-gpu recognizes it by this).
pub fn is_picture(p: &Program, t: crate::types::TypeId) -> bool {
    match p.types.get(t) {
        Some(Ty::Record { decl, name, fields, .. }) => {
            name == "Picture"
                && fields.len() == 3
                && matches!(p.types.get(fields[0].ty), Some(Ty::Int(IntTy::I32)))
                && matches!(p.types.get(fields[1].ty), Some(Ty::Int(IntTy::I32)))
                && matches!(p.types.get(fields[2].ty), Some(Ty::Bytes))
                && p.kit_package.get(decl.file.0 as usize).and_then(|k| k.as_deref()) == Some("host")
        }
        _ => false,
    }
}

/// Whether `f` is the `shade.texel` the GPU lowers to a texture fetch: the function named `texel`,
/// declared in a file of the kit's built-in `shade` package (a user function of the same name and
/// signature is ordinary Bench), taking a `Picture` and two `int`s and giving a `vec4f`. Its Bench
/// body is the CPU's meaning and the lowering never reads it; the `gpu` slot check's needs sum
/// skips it (that check sees the fetch, not the bytes the body would index), and no other does.
pub fn is_texel(p: &Program, f: crate::ir::FuncId) -> bool {
    let Some(func) = p.funcs.get(f.index()) else {
        return false;
    };
    if func.name != "texel" || func.params.len() != 3 {
        return false;
    }
    let kit = func
        .exprs
        .first()
        .map(|e| e.span.file)
        .and_then(|f| p.kit_package.get(f.0 as usize))
        .and_then(|k| k.as_deref());
    if kit != Some("shade") {
        return false;
    }
    let is = |i: usize, ok: fn(&Ty) -> bool| {
        func.params
            .get(i)
            .and_then(|p| func.local(p.local))
            .is_some_and(|l| p.types.get(l.ty).is_some_and(ok))
    };
    is(0, |t| matches!(t, Ty::Record { .. }))
        && is(1, |t| matches!(t, Ty::Int(IntTy::I32)))
        && is(2, |t| matches!(t, Ty::Int(IntTy::I32)))
        && matches!(
            p.types.get(func.result),
            Some(Ty::Vec(v)) if v.of == FloatTy::F32 && v.n == 4
        )
        && func
            .params
            .first()
            .and_then(|p| func.local(p.local))
            .is_some_and(|l| is_picture(p, l.ty))
}

fn slot_findings(c: &Checked, p: &Program, slot: &GpuSlot) -> Vec<ProfileFinding> {
    if let Some(name) = &slot.captured_function {
        return vec![ProfileFinding {
            code: R_UNCHECKABLE,
            severity: Severity::Error,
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
        return vec![ProfileFinding {
            code: R_UNCHECKABLE,
            severity: Severity::Error,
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
    check_function_in(c, p, func, slot.span, &GPU, SLOT_SUBJECT, true)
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

/// The way out of each need the GPU lacks.
fn gpu_tip(need: Need, cause: &str) -> Option<&'static str> {
    Some(match need {
        // A conversion to an integer traps when the float is not whole or out of range: its way out is
        // the three steps to a whole number, not the wrapping operators.
        Need::Trap if is_conversion_call(cause) => CONVERSION_TIP,
        Need::F32 => "A GPU has `f32`.",
        Need::F64 => {
            "A GPU has no `f64`: use `f32`, `vec2f` to `vec4f`. The only `f64` a `gpu` function may hold is narrowed where it is read: `f32(<p>.value)` of a captured `Param<f64>`, or `f32(<k>)` of an `f64` known at build time (a literal, `pi`, a top-level `let`)."
        }
        Need::Text => "A GPU has no text: use numbers, `bool` and vectors.",
        Need::Heap => {
            "Give each list a `max`, and keep maps, sets and recursive types out: a GPU holds fixed-size values."
        }
        Need::Loop => "Use `for <i> in <lo> ..< <hi>`, or a `for` over a list with a `max`: a GPU loop has a bound.",
        Need::Fail => "A GPU cannot fail: return a value that says so, such as an `Optional` or a `bool`.",
        Need::SmallInt | Need::WideInt => "A GPU has `int` and `u32`: use one of them.",
        Need::FloatRem => {
            "GLSL's `mod` floors where Bench's `%` truncates: write `<x> - <n> * floor(<x> / <n>)` for a floored remainder (`pmod`)."
        }
        Need::Saturating => {
            "A GPU has no saturating `+|` or `-|`: write `+%` or `-%`, which wrap, or keep the operands in a range where the sum cannot pass it."
        }
        Need::Recursion => "A GPU has no call stack: write the recursion as a `for` over a range with a bound.",
        Need::Trap => {
            "A GPU cannot trap: write `+%`, `-%` or `*%` for integer `+`, `-` or `*` (they wrap; `<x> = <x> +% <n>` for `<x> += <n>`), `0 -% <x>` for a unary `-` or `abs` on an integer, and keep a list index, a division or a conversion to an integer where it cannot fail."
        }
    })
}
