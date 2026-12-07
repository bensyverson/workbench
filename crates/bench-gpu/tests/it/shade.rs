//! The kit's `shade` package (`kit/bench/packages/shade`): each export held to bench-eval, the IR
//! interpreter and this crate's lowering with its test-only interpreter, bit for bit, and `ihash`
//! to the fields reference's recorded answers (`scripts/parity/ihash.js`).

use crate::common::*;
use crate::lir_interp::{LirInterp, V};
use bench_check::{MemorySources, check};
use bench_eval::{Budget, Outcome, Program};
use bench_gpu::*;
use bench_ir::{lower as lower_ir, verify as verify_ir};
use bench_rt::Val;

const SHADE: &str = include_str!("../../../../kit/bench/packages/shade/shade.bench");

/// A parameter or result type of an export.
#[derive(Clone, Copy, PartialEq, Debug)]
enum T {
    F,
    I,
    U,
    V2,
    V3,
    V4,
}

use T::*;

impl T {
    fn bench(self) -> &'static str {
        match self {
            F => "f32",
            I => "int",
            U => "u32",
            V2 => "vec2f",
            V3 => "vec3f",
            V4 => "vec4f",
        }
    }
    fn gtype(self) -> GType {
        match self {
            F => GType::F32,
            I => GType::I32,
            U => GType::U32,
            V2 => GType::Vec(2),
            V3 => GType::Vec(3),
            V4 => GType::Vec(4),
        }
    }
}

/// Every export: its name, parameters and result.
const EXPORTS: &[(&str, &[T], T)] = &[
    ("fract", &[F], F),
    ("clamp", &[F, F, F], F),
    ("smoothstep", &[F, F, F], F),
    ("pmod", &[F, F], F),
    ("fract2", &[V2], V2),
    ("clamp2", &[V2, F, F], V2),
    ("smoothstep2", &[F, F, V2], V2),
    ("pmod2", &[V2, F], V2),
    ("fract3", &[V3], V3),
    ("clamp3", &[V3, F, F], V3),
    ("smoothstep3", &[F, F, V3], V3),
    ("pmod3", &[V3, F], V3),
    ("fract4", &[V4], V4),
    ("clamp4", &[V4, F, F], V4),
    ("smoothstep4", &[F, F, V4], V4),
    ("pmod4", &[V4, F], V4),
    ("ihash", &[U, U, U], F),
    ("vnoise", &[V2, I], F),
    ("fbm", &[V2, I], F),
];

/// Exports the GPU path refuses until the bench-gpu plan's `proof` leaf (their float-to-int steps are
/// R007 today): they are held to bench-eval and the IR interpreter only.
const CPU_ONLY: &[&str] = &["vnoise", "fbm"];

/// The entry program: one wrapper `w_<name>` per export (what bench-eval and the IR run by name),
/// and a pixel function `p` that reaches every wrapper, so lowering holds them all.
fn program() -> String {
    let names: Vec<&str> = EXPORTS.iter().map(|e| e.0).collect();
    let mut s = format!("use \"shade\" {{ {} }}\n", names.join(", "));
    let mut reach = String::new();
    for (name, params, ret) in EXPORTS {
        let decl: Vec<String> = params
            .iter()
            .enumerate()
            .map(|(i, t)| format!("a{i}: {}", t.bench()))
            .collect();
        let call: Vec<String> = (0..params.len()).map(|i| format!("a{i}")).collect();
        s += &format!(
            "fn w_{name}({}) -> {} {{ return {name}({}) }}\n",
            decl.join(", "),
            ret.bench(),
            call.join(", ")
        );
        let args: Vec<String> = params
            .iter()
            .map(|t| match t {
                F => "uv.x".to_string(),
                I => "7".to_string(),
                U => "7".to_string(),
                V2 => "uv".to_string(),
                V3 => "vec3f(uv.x, uv.y, 0.5)".to_string(),
                V4 => "vec4f(uv.x, uv.y, 0.5, 1.0)".to_string(),
            })
            .collect();
        let call = format!("w_{name}({})", args.join(", "));
        if CPU_ONLY.contains(name) {
            continue;
        }
        reach += &match ret {
            F => format!("  s = s + {call}\n"),
            _ => format!("  s = s + {call}.x\n"),
        };
    }
    s += &format!("fn p(uv: vec2f) -> vec4f {{\n  var s: f32 = 0.0\n{reach}  return vec4f(s, 0.0, 0.0, 1.0)\n}}\n");
    s
}

struct Rig {
    checked: bench_check::Checked,
    b: Built,
    m: Module,
}

fn rig() -> Rig {
    let text = format!("bench 1\n{}", program());
    let sources = MemorySources::new().with_package_files("shade", &[("shade.bench", SHADE)]);
    let checked = check("main.bench", &text, &sources);
    assert!(checked.ok(), "does not check: {:?}", checked.diagnostics);
    let cpu: Vec<String> = CPU_ONLY.iter().map(|n| format!("w_{n}")).collect();
    let mut entries: Vec<&str> = vec!["p"];
    entries.extend(cpu.iter().map(|s| s.as_str()));
    let prog = lower_ir(&checked, &entries).unwrap_or_else(|e| panic!("IR lowering: {e}"));
    let found = verify_ir(&prog);
    assert!(found.is_empty(), "IR verifier: {found:?}");
    let b = Built { text, prog };
    let m = b.module(b.entry("p", 0));
    Rig { checked, b, m }
}

impl Rig {
    /// Runs wrapper `w_<name>` on bench-eval, the IR interpreter and the LIR interpreter.
    fn run(&self, name: &str, args: &[V]) -> Vec<V> {
        let ret = EXPORTS.iter().find(|e| e.0 == name).unwrap().2.gtype();
        let wrapper = format!("w_{name}");
        let vals: Vec<Val> = args.iter().map(to_val).collect();
        let mut eval = Program::new(&self.checked, Budget::default()).expect("bench-eval builds");
        let from_eval = match eval.call(&wrapper, vals.clone()) {
            Ok(Outcome::Value(v)) => from_val(&v, ret),
            other => panic!("bench-eval {name}({args:?}): {other:?}"),
        };
        let from_ir = from_val(&self.b.ir_run(self.b.func(&wrapper), vals), ret);
        let mut all = vec![from_eval, from_ir];
        if !CPU_ONLY.contains(&name) {
            let idx = self
                .m
                .funcs
                .iter()
                .position(|f| f.source == wrapper)
                .unwrap_or_else(|| panic!("`{wrapper}` was not lowered"));
            let lir = LirInterp {
                module: &self.m,
                uniforms: Vec::new(),
            };
            all.push(lir.run(idx, args.to_vec()));
        }
        all
    }

    /// The runners agree bit for bit (three, or two for a CPU-only export); the value is returned.
    fn agree(&self, name: &str, args: &[V]) -> V {
        let all = self.run(name, args);
        for (i, other) in all.iter().enumerate().skip(1) {
            let who = ["bench-eval", "IR", "LIR"][i];
            assert!(
                all[0].same(other),
                "{name}({args:?}): bench-eval {:?} vs {who} {other:?}",
                all[0]
            );
        }
        all[0].clone()
    }
}

/// A fixed-seed generator (xorshift32): the sweep is the same on every run.
struct Rng(u32);

impl Rng {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }
    /// Mostly modest floats, some huge, some special.
    fn float(&mut self) -> f32 {
        const SPECIAL: [f32; 10] = [
            0.0,
            -0.0,
            1.0,
            -1.0,
            0.5,
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
            1e30,
            -3.0e6,
        ];
        match self.next() % 8 {
            0 => SPECIAL[(self.next() % 10) as usize],
            1 => (self.next() as i32 as f32) / 4096.0,
            _ => ((self.next() % 40_000) as f32 - 20_000.0) / 256.0,
        }
    }
    fn int(&mut self) -> i32 {
        const EDGE: [i32; 6] = [0, 1, -1, i32::MAX, i32::MIN, 0x1234_5678];
        if self.next().is_multiple_of(6) {
            EDGE[(self.next() % 6) as usize]
        } else {
            self.next() as i32
        }
    }
    fn arg(&mut self, t: T) -> V {
        match t {
            F => V::F(self.float()),
            I => V::I(self.int()),
            U => V::U(self.next()),
            V2 => V::Vec((0..2).map(|_| self.float()).collect()),
            V3 => V::Vec((0..3).map(|_| self.float()).collect()),
            V4 => V::Vec((0..4).map(|_| self.float()).collect()),
        }
    }
}

#[test]
fn the_package_checks_lowers_and_verifies_with_every_export_reached() {
    let r = rig();
    for (name, _, _) in EXPORTS.iter().filter(|e| !CPU_ONLY.contains(&e.0)) {
        let wrapper = format!("w_{name}");
        assert!(
            r.m.funcs.iter().any(|f| f.source == wrapper),
            "{wrapper} not in the module"
        );
        assert!(r.m.funcs.iter().any(|f| f.source == *name), "{name} not in the module");
    }
    assert!(verify(&r.m).is_empty());
    let (_, glsl) = compile(&r.b.prog, r.b.entry("p", 0)).expect("emits");
    assert!(glsl.source.contains("ihash"));
}

#[test]
fn every_export_agrees_on_the_three_runners_bit_for_bit() {
    let r = rig();
    let mut rng = Rng(0x5eed_1234);
    for (name, params, _) in EXPORTS {
        for _ in 0..300 {
            let args: Vec<V> = params.iter().map(|t| rng.arg(*t)).collect();
            // vnoise and fbm stop on a `nan` (a conversion trap) until the proof leaf: finite places only.
            let args = if CPU_ONLY.contains(name) {
                args.into_iter().map(finite).collect()
            } else {
                args
            };
            r.agree(name, &args);
        }
    }
}

/// A vector with each non-finite component made 0.5.
fn finite(v: V) -> V {
    match v {
        V::Vec(c) => V::Vec(c.into_iter().map(|x| if x.is_finite() { x } else { 0.5 }).collect()),
        other => other,
    }
}

fn f(v: V) -> f32 {
    match v {
        V::F(x) => x,
        other => panic!("{other:?}"),
    }
}

fn vec(v: V) -> Vec<f32> {
    match v {
        V::Vec(x) => x,
        other => panic!("{other:?}"),
    }
}

#[test]
fn each_export_means_what_its_comment_says() {
    let r = rig();
    let one = |name: &str, args: &[f32]| f(r.agree(name, &args.iter().map(|x| V::F(*x)).collect::<Vec<_>>()));
    assert_eq!(one("fract", &[-0.25]), 0.75);
    assert_eq!(one("fract", &[3.5]), 0.5);
    assert_eq!(one("clamp", &[5.0, 0.0, 1.0]), 1.0);
    assert_eq!(one("clamp", &[-5.0, 0.0, 1.0]), 0.0);
    assert_eq!(one("smoothstep", &[0.0, 1.0, 0.5]), 0.5);
    assert_eq!(one("smoothstep", &[0.0, 1.0, -3.0]), 0.0);
    assert_eq!(one("smoothstep", &[0.0, 1.0, 9.0]), 1.0);
    assert_eq!(one("pmod", &[-1.0, 10.0]), 9.0);
    assert_eq!(one("pmod", &[12.0, 10.0]), 2.0);
    let v = |x: &[f32]| V::Vec(x.to_vec());
    assert_eq!(vec(r.agree("fract3", &[v(&[1.25, -0.5, 2.0])])), [0.25, 0.5, 0.0]);
    assert_eq!(
        vec(r.agree("clamp4", &[v(&[-1.0, 0.5, 2.0, 1.0]), V::F(0.0), V::F(1.0)])),
        [0.0, 0.5, 1.0, 1.0]
    );
    assert_eq!(
        vec(r.agree("smoothstep2", &[V::F(0.0), V::F(2.0), v(&[1.0, 4.0])])),
        [0.5, 1.0]
    );
    assert_eq!(
        vec(r.agree("pmod4", &[v(&[-1.0, 11.0, -11.0, 5.0]), V::F(10.0)])),
        [9.0, 1.0, 9.0, 5.0]
    );
}

#[test]
fn noise_stays_in_range_and_depends_on_its_seed_and_place() {
    let r = rig();
    let mut rng = Rng(77);
    let mut distinct = std::collections::BTreeSet::new();
    for _ in 0..400 {
        let p = V::Vec(vec![
            (rng.next() % 6400) as f32 / 64.0 - 50.0,
            (rng.next() % 6400) as f32 / 64.0 - 50.0,
        ]);
        let n = f(r.agree("vnoise", &[p.clone(), V::I(3)]));
        assert!((0.0..=1.0).contains(&n), "vnoise {n}");
        let o = f(r.agree("fbm", &[p, V::I(3)]));
        assert!((0.0..=1.0).contains(&o), "fbm {o}");
        distinct.insert(n.to_bits());
    }
    assert!(distinct.len() > 300);
    let at = |s: i32| f(r.agree("vnoise", &[V::Vec(vec![0.3, 0.7]), V::I(s)]));
    assert_ne!(at(1), at(2));
    // On a lattice point value noise is the hash itself.
    let lattice = f(r.agree("vnoise", &[V::Vec(vec![4.0, -9.0]), V::I(5)]));
    assert_eq!(lattice, f(r.agree("ihash", &[V::U(4), V::U(-9i32 as u32), V::U(5)])));
}

#[test]
fn ihash_matches_the_fields_reference_on_its_recorded_inputs() {
    let text = include_str!("../golden/ihash.json");
    let golden = wb_base::json::parse(text).expect("the golden parses");
    let rows = golden.as_array().expect("an array");
    assert!(rows.len() >= 1000, "{} recorded inputs", rows.len());
    let r = rig();
    let num =
        |row: &wb_base::json::Value, k: &str| row.get(k).and_then(|v| v.as_f64()).unwrap_or_else(|| panic!("no {k}"));
    for row in rows {
        let (x, y, s) = (
            num(row, "x") as i32 as u32,
            num(row, "y") as i32 as u32,
            num(row, "s") as i32 as u32,
        );
        let want = num(row, "out") as f32;
        let got = f(r.agree("ihash", &[V::U(x), V::U(y), V::U(s)]));
        assert_eq!(
            got.to_bits(),
            want.to_bits(),
            "ihash({x}, {y}, {s}) = {got}, the reference gives {want}"
        );
    }
}

#[test]
fn vnoise_and_fbm_wait_for_the_proof_leaf_on_the_gpu() {
    // Their float-to-int steps are refused R007 today (MODULES.md "Until the later leaves land").
    // When the `proof` leaf admits them this test fails: move vnoise and fbm out of CPU_ONLY.
    for call in ["vnoise(uv, 3)", "fbm(uv, 3)"] {
        let src = format!(
            "use \"shade\" {{ vnoise, fbm }}\nfn p(uv: vec2f) -> vec4f {{ return vec4f({call}, 0.0, 0.0, 1.0) }}\n"
        );
        let text = format!("bench 1\n{src}");
        let sources = MemorySources::new().with_package_files("shade", &[("shade.bench", SHADE)]);
        let checked = check("main.bench", &text, &sources);
        assert!(checked.ok(), "does not check: {:?}", checked.diagnostics);
        let prog = lower_ir(&checked, &["p"]).expect("IR lowering");
        let b = Built { text, prog };
        let refused = b.refusals(b.entry("p", 0));
        assert!(
            !refused.is_empty() && refused.iter().all(|n| n.code == Code::R007),
            "{call}: {refused:?}"
        );
    }
}
