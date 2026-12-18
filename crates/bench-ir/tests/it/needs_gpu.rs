//! Needs, as the `gpu` slot check reads them: what a function asks of a target that grants none.

use crate::run_common::*;
use bench_ir::{Need, needs_of};

fn needs_main(src: &str) -> Vec<Need> {
    let c = checked(src);
    let p = lowered(&c, "main").expect("lowers");
    needs_of(&p, p.entries[0].1).into_iter().map(|n| n.need).collect()
}

/// `vec2f` to `vec4f` hold `f32` components (`[decide.vectors-f32]`): they ask for no `f64`.
#[test]
fn an_f32_vector_does_not_need_f64() {
    let ns = needs_main("fn main() -> vec2f { return vec2f(1.0, 2.0) }");
    assert!(!ns.contains(&Need::F64), "{ns:?}");
    let ns = needs_main("fn main() -> vec4f { return vec4f(1.0, 2.0, 3.0, 4.0) + vec4f(1.0, 1.0, 1.0, 1.0) }");
    assert!(!ns.contains(&Need::F64), "{ns:?}");
}

/// The one `f64` a `gpu` lambda may hold: `f32(<p>.value)` of a `Param<f64>`, narrowed at upload.
#[test]
fn a_narrowed_param_read_is_no_f64_need() {
    let gain = "let gain = param(0.5, in: 0.0...1.0)\n";
    let ns = needs_main(&format!("{gain}fn main() -> f32 {{ return f32(gain.value) * 2.0 }}"));
    assert!(!ns.contains(&Need::F64), "{ns:?}");
    // The same read, not narrowed, is an `f64`.
    let ns = needs_main(&format!("{gain}fn main() -> f64 {{ return gain.value * 2.0 }}"));
    assert!(ns.contains(&Need::F64), "{ns:?}");
    // Narrowing some other `f64` is not the exception.
    let ns = needs_main("record R { v: f64 }\nfn main() -> f32 { let r = R(v: 0.5)\nreturn f32(r.v) }");
    assert!(ns.contains(&Need::F64), "{ns:?}");
    // A captured param (here a parameter holding one) reads the same way.
    let ns = needs_main(&format!(
        "{gain}fn read(g: Param<f64>) -> f32 {{ return f32(g.value) }}\nfn main() -> f32 {{ return read(gain) }}"
    ));
    assert!(!ns.contains(&Need::F64), "{ns:?}");
}

#[test]
fn the_integer_widths_a_gpu_has_no_form_for_are_a_need() {
    for ty in ["u8", "u16", "i16"] {
        let ns = needs_main(&format!("fn main() -> {ty} {{ return {ty}(3) }}"));
        assert!(ns.contains(&Need::SmallInt), "{ty}: {ns:?}");
    }
    for ty in ["int", "u32"] {
        let ns = needs_main(&format!("fn main() -> {ty} {{ return {ty}(3) }}"));
        assert!(!ns.contains(&Need::SmallInt), "{ty}: {ns:?}");
    }
}

#[test]
fn failure_is_a_need_summed_through_calls() {
    let ns = needs_main(
        "fn t(x: int) -> bool fails { return x > 0 }\nfn main() -> bool { return match t(1) {\n.ok(v) => v\n.failed(e) => false\n} }",
    );
    assert!(ns.contains(&Need::Fail), "{ns:?}");
    let ns = needs_main("fn t(x: int) -> bool { return x > 0 }\nfn main() -> bool { return t(1) }");
    assert!(!ns.contains(&Need::Fail), "{ns:?}");
}

/// `f32(<int>)` is lowered through an exact `f64` widening: the widening is no `f64` the author wrote.
#[test]
fn an_integer_converted_to_f32_is_no_f64_need() {
    let ns = needs_main("fn main() -> f32 { let n: int = 3\nreturn f32(n) * 2.0 }");
    assert!(!ns.contains(&Need::F64), "{ns:?}");
    let ns = needs_main("fn main() -> f32 { let n: u32 = u32(3)\nreturn f32(n) }");
    assert!(!ns.contains(&Need::F64), "{ns:?}");
    // An `f64` made of an integer and then used as an `f64` still is one.
    let ns = needs_main("fn main() -> f64 { let n: int = 3\nreturn f64(n) * 2.0 }");
    assert!(ns.contains(&Need::F64), "{ns:?}");
}

/// `[gpu.f64]`: `f32(<k>)` of an `f64` known at build time is rounded once and holds no `f64`.
#[test]
fn an_f32_of_a_build_time_f64_is_no_f64_need() {
    for body in ["f32(0.5)", "f32(pi)", "f32(K) * 2.0"] {
        let ns = needs_main(&format!("let K: f64 = 0.25\nfn main() -> f32 {{ return {body} }}"));
        assert!(!ns.contains(&Need::F64), "{body}: {ns:?}");
    }
    // Arithmetic before the narrowing, or a local, is an `f64`.
    for body in ["f32(K * 2.0)", "f32(K + 1.0)"] {
        let ns = needs_main(&format!("let K: f64 = 0.25\nfn main() -> f32 {{ return {body} }}"));
        assert!(ns.contains(&Need::F64), "{body}: {ns:?}");
    }
}

/// The `f64` vectors still do.
#[test]
fn an_f64_vector_needs_f64() {
    let ns = needs_main("fn main() -> vec3 { return vec3(1.0, 2.0, 3.0) }");
    assert!(ns.contains(&Need::F64), "{ns:?}");
}

/// The real `shade.texel` called from CPU code: the body's own needs are the CPU's (the index
/// into the bytes traps), so a `--target` profile check must see them. Only the `gpu` slot check
/// treats the call as a fetch.
#[test]
fn the_kit_texel_called_from_cpu_code_reports_its_body_needs() {
    let src = "use host { Picture }\nuse shade { texel }\nfn main(pic: Picture) -> vec4f { return texel(pic, 1, 1) }";
    let ns = needs_main(src);
    assert!(ns.contains(&Need::Trap), "{ns:?}");
}

/// A user function named `texel` is summed like any other function.
#[test]
fn a_user_texel_reports_its_body_needs() {
    let src = "use host { Picture }\nfn texel(pic: Picture, i: int, j: int) -> vec4f { return vec4f(f32(pic.rgba[i]), 0.0, 0.0, 1.0) }\nfn main(pic: Picture) -> vec4f { return texel(pic, 1, 1) }";
    let ns = needs_main(src);
    assert!(ns.contains(&Need::Trap), "{ns:?}");
}
