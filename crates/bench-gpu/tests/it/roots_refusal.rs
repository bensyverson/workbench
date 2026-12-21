//! The kit's `roots` package from a `gpu` function: it computes in `f64` with loops no shader can bound and lists with
//! no `max`, so every solver is refused, whole, and the first cause is named at the caller's own line.

use crate::common::*;
use bench_check::check_source;
use bench_gpu::*;

const SOLVERS: [(&str, &str); 3] = [
    ("solveQuadratic", "1.0, -1.0, 0.0"),
    ("solveCubic", "1.0, 0.0, -1.0, 0.0"),
    ("solveQuartic", "1.0, 0.0, -1.0, 0.0, 0.0"),
];

#[test]
fn each_solver_is_refused_by_the_lowering_for_f64_and_while() {
    for (name, args) in SOLVERS {
        let src = format!(
            "use roots {{ {name} }}\nfn p(uv: vec2f) -> vec4f {{\n  let r = {name}({args})\n  \
return vec4f(f32(r.count), uv.y, 0.0, 1.0)\n}}\n"
        );
        let b = build(&src, &["p"]);
        let r = b.refusals(b.entry("p", 0));
        for code in [Code::R001, Code::R002] {
            assert!(r.iter().any(|n| n.code == code), "{name}: no {code} in {r:?}");
        }
    }
}

#[test]
fn the_gpu_slot_check_names_the_f64_at_the_callers_line() {
    for (name, args) in SOLVERS {
        let src = format!(
            "bench 1\nuse roots {{ {name} }}\nfn take(f: gpu (vec2f) -> vec4f) -> int {{ return 0 }}\n\
fn go() -> int {{\n  return take((uv) => {{\n    let r = {name}({args})\n    \
return vec4f(f32(r.count), uv.y, 0.0, 1.0)\n  }})\n}}\n"
        );
        let c = check_source(&src);
        assert!(c.ok(), "{name}: {:?}", c.diagnostics);
        let found = bench_ir::check_gpu_slots(&c);
        let first = found.first().unwrap_or_else(|| panic!("{name}: no refusal"));
        assert_eq!(first.code, "R001", "{name}: {first:?}");
        assert_eq!(first.span.file.0, 0, "{name}: the first cause is in the caller's file");
    }
}
