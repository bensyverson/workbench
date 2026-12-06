//! Probes from review 55a: an argument made by bench-eval (holding references) given to each
//! engine after each set_param step; engines must agree, ids included.

#[path = "../../bench-ir/tests/live_params_common/mod.rs"]
mod live_params_common;
use bench_lir::lower::LirEngine;
use bench_rt::{Budget, Engine, Outcome, Val};
use live_params_common::*;

const HEAD: &str = "bench 1
let boost = param(10, in: 0...100)
let gain = param(0.5, in: 0.0...1.0)
record Inner { speed: Param<int> }
record Mid { inner: Inner, g: Param<f64> }
record Outer { mid: Mid, n: int = 3 }
fn lst2() -> [Inner] { return [Inner(speed: boost), Inner(speed: boost)] }
fn mkOuter() -> Outer { return Outer(mid: Mid(inner: Inner(speed: boost), g: gain)) }
";

const S: &[(&str, f64)] = &[
    ("run", 0.0),
    ("boost", 20.0),
    ("run", 0.0),
    ("gain", 0.75),
    ("boost", 33.0),
    ("run", 0.0),
];

fn arg_probe(name: &str, src: &str, maker: &str) {
    arg_probe_with(name, src, maker, false);
    arg_probe_with(&format!("{name} (stale)"), src, maker, true);
}

fn arg_probe_with(name: &str, src: &str, maker: &str, stale: bool) {
    let first = {
        let c = bench_check::check_source(&format!("{HEAD}{src}"));
        let mut p = bench_eval::Program::new(&c, Budget::default()).unwrap();
        match p.call(maker, Vec::new()) {
            Ok(Outcome::Value(v)) => v,
            other => panic!("{other:?}"),
        }
    };
    let c = bench_check::check_source(&format!("{HEAD}{src}"));
    assert!(c.ok(), "{name}: {:?}", c.diagnostics);
    let ir = bench_ir::lower(&c, &["t"]).unwrap();
    let mut tree = bench_eval::Program::new(&c, Budget::default()).unwrap();
    let mut it = bench_ir::interp::Interp::new(&ir).unwrap().with_checked(&c);
    let mut lir = LirEngine::new(&ir, &["t"]).expect("lir compiles").with_checked(&c);
    let mut bad = Vec::new();
    for (what, x) in S {
        // The argument is made by a fresh bench-eval after the same sets, so its copy is current.
        let mut maker_p = bench_eval::Program::new(&c, Budget::default()).unwrap();
        let arg_sets = |e: &mut dyn Engine| match *what {
            "boost" => assert!(e.set_param(pid(&c, "boost"), param_record(&c, 0, Val::Int(*x as i64)))),
            "gain" => assert!(e.set_param(pid(&c, "gain"), param_record(&c, 1, Val::F64(*x)))),
            _ => {}
        };
        arg_sets(&mut maker_p);
        let arg = match maker_p.call(maker, Vec::new()) {
            Ok(Outcome::Value(v)) => v,
            other => panic!("{other:?}"),
        };
        let arg = if stale { first.clone() } else { arg };
        let mut seen = Vec::new();
        let engines: [&mut dyn Engine; 3] = [&mut tree, &mut it, &mut lir];
        for e in engines {
            arg_sets(e);
            seen.push(run(e, "t", vec![arg.clone()]));
        }
        if seen[0] != seen[1] || seen[0] != seen[2] {
            bad.push(format!(
                "{what} {x}\n eval {}\n ir   {}\n lir  {}",
                seen[0], seen[1], seen[2]
            ));
        } else if std::env::var("PROBE_ALL").is_ok() {
            println!("   agree {what} {x}: {}", seen[0]);
        }
    }
    assert!(bad.is_empty(), "{name}:\n{}", bad.join("\n"));
}

#[test]
fn arg_probes() {
    arg_probe(
        "listargs",
        "fn t(xs: [Inner]) -> int { return xs[0].speed.value * 1000 + xs[1].speed.value }",
        "lst2",
    );
    arg_probe("listargsret", "fn t(xs: [Inner]) -> [Inner] { return xs }", "lst2");
    arg_probe(
        "listargsmut",
        "fn t(xs: [Inner]) -> int { var ys = xs\n ys[0].speed.value = 1\n return xs[0].speed.value * 1000 + ys[0].speed.value }",
        "lst2",
    );
    arg_probe(
        "outerarg",
        "fn t(o: Outer) -> int { return o.mid.inner.speed.value }",
        "mkOuter",
    );
    arg_probe("outerargret", "fn t(o: Outer) -> Outer { return o }", "mkOuter");
    arg_probe("outerargf", "fn t(o: Outer) -> f64 { return o.mid.g.value }", "mkOuter");
}
