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

fn slot_check(body: &str) -> (String, Vec<bench_ir::ProfileFinding>) {
    let src = format!(
        "bench 1\nuse roots {{ solveQuadratic, solveCubic }}\nfn take(f: gpu (vec2f) -> vec4f) -> int {{ return 0 }}\n{body}\n"
    );
    let c = check_source(&src);
    assert!(c.ok(), "{:?}", c.diagnostics);
    let found = bench_ir::check_gpu_slots(&c);
    (src, found)
}

#[test]
fn a_cpu_only_kit_function_is_one_finding_at_its_call() {
    let (src, found) = slot_check(
        "fn count() -> int {
  let r = solveCubic(1.0, 0.0, -1.0, 0.0)
  return r.count
}
fn go() -> int {
  return take((uv) => vec4f(f32(count()), uv.y, 0.0, 1.0))
}",
    );
    assert_eq!(found.len(), 1, "{found:#?}");
    let f = &found[0];
    assert_eq!(
        &src[f.span.range.start..f.span.range.end],
        "solveCubic(1.0, 0.0, -1.0, 0.0)"
    );
    assert_eq!(f.code, "R001", "{f:?}");
    assert!(
        f.message.contains("`solveCubic`") && f.message.contains("`roots`"),
        "{}",
        f.message
    );
    assert!(f.message.contains("`while`"), "it says why: {}", f.message);
    assert_eq!(f.via, ["count"], "{f:?}");
}

#[test]
fn two_kit_functions_are_two_findings_and_the_callers_own_causes_stay() {
    let (_, found) = slot_check(
        "fn go() -> int {
  return take((uv) => {
    let a = solveQuadratic(1.0, -1.0, 0.0)
    let b = solveCubic(1.0, 0.0, -1.0, 0.0)
    var n: int = a.count
    n += b.count
    return vec4f(f32(n), uv.y, 0.0, 1.0)
  })
}",
    );
    let kit = found.iter().filter(|f| f.message.contains("`roots`")).count();
    assert_eq!(kit, 2, "{found:#?}");
    assert_eq!(found.len(), 3, "and the caller's own `n += b.count`: {found:#?}");
}
