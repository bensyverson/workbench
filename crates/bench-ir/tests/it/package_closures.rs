//! Lambdas a Program's builder value holds in data: a union case, a list, a map, a nested
//! builder, an optional function field. Each lowers as a closure union (a case per lambda the
//! constants hold, captures as case fields) and every run agrees with bench-eval, counts included.

use crate::package_common;

use bench_rt::{Outcome, Val};
use package_common::*;
use std::rc::Rc;

const MOD: &str = "name Op
record State { level: f64 }
pub union Fx { scale(by: f64, f: (f64) -> f64), shift(f: (f64) -> f64), skip }
pub builder Layer {
  gain: f64 = 1.0,
  shape: (f64) -> f64,
}
pub builder Patch {
  title: String,
  curve: (f64) -> f64,
  warp: ((f64) -> f64)?,
  fx: [Fx],
  layer: [Layer],
  shaper: [Op: (f64) -> f64],
}
pub language Patch {
  fn init(p: Patch) -> State { return State(level: 1.0) }
  fn step(st: inout State, p: Patch, nudge: [f64 max 4]) {
    for n in nudge {
      var y = p.curve(st.level + n)
      if p.warp != none {
        y += 0.125
      }
      for e in p.fx {
        match e {
          .scale(by, f) => { y = f(y) * by }
          .shift(f) => { y += f(y) }
          .skip => {}
        }
      }
      for l in p.layer {
        y += l.shape(y) * l.gain
      }
      for (k, s) in p.shaper {
        y += s(y)
      }
      st.level = y
    }
  }
  fn text(st: State, p: Patch) -> String { return \"{p.name} {st.level} {p.fx.count} {p.layer.count}\" }
}
";

const PROGS: &str = "use \"m.bench\" { Patch, Layer }
let k: f64 = 3.0
pub let plain = Patch().title(\"plain\").curve((x) => x + 1.0)
pub let rich = Patch()
  .title(\"rich\")
  .curve((x) => x * k)
  .warp((x) => x - 0.5)
  .scale(by: 2.0, f: (x) => x + k)
  .shift((x) => x * x)
  .skip()
  .layer(Layer().gain(0.5).shape((x) => x / 4.0))
  .layer(Layer().shape((x) => x + 100.0))
  .shaper(lo, (x) => x * 0.25)
  .shaper(hi, (x) => x - k)
";

fn level_after(program: &str, nudges: &[Vec<f64>]) -> Vec<String> {
    let mut rig = Rig::source(PROGS, &[("m.bench", MOD)]);
    rig.name = program.to_string();
    if let Err(e) = rig.lowering("step") {
        panic!("{program} does not lower: {e}");
    }
    let p = rig.p();
    let Outcome::Value(mut st) = rig.run("init", vec![p.clone()]).outcome else {
        panic!("init failed")
    };
    let mut out = Vec::new();
    for n in nudges {
        let events = Val::List(Rc::new(n.iter().map(|x| Val::F64(*x)).collect()));
        st = rig
            .run("step", vec![st.clone(), p.clone(), events])
            .inouts
            .into_iter()
            .next()
            .expect("state");
        out.push(format!("{:?}", rig.run("text", vec![st.clone(), p.clone()]).outcome));
    }
    out
}

/// Lambdas in a union case, an optional field, a nested builder's field and a map run as the
/// Program's own, whichever Program is lowered.
#[test]
fn lambdas_held_in_builder_values_run_as_the_programs_own() {
    let nudges = [vec![], vec![0.25, -3.0], vec![f64::NAN], vec![1.0, 2.0, 7.5, 9.0]];
    let plain = level_after("plain", &nudges);
    let rich = level_after("rich", &nudges);
    assert_eq!(
        plain[1], "Value(Str(\"plain 0.25 0 0\"))",
        "(1 + 0.25 + 1) = 2.25, then 2.25 - 3 + 1"
    );
    assert_ne!(plain[3], rich[3]);
}

const NAMED_PROGS: &str = "use \"m.bench\" { Patch, Layer }
fn twice(x: f64) -> f64 { return x * 2.0 }
pub let named = Patch().title(\"named\").curve(twice).layer(Layer().shape(twice))
pub let corefn = Patch().title(\"core\").curve(abs)
";

/// A function of the file used by name is a case of the union too.
#[test]
fn a_function_used_by_name_in_a_builder_runs_alike() {
    let mut rig = Rig::source(NAMED_PROGS, &[("m.bench", MOD)]);
    rig.name = "named".to_string();
    let p = rig.p();
    let Outcome::Value(st) = rig.run("init", vec![p.clone()]).outcome else {
        panic!("init failed")
    };
    let events = Val::List(Rc::new(vec![Val::F64(2.0), Val::F64(-1.0)]));
    let r = rig.run("step", vec![st, p.clone(), events]);
    let st = r.inouts.into_iter().next().expect("state");
    let t = rig.run("text", vec![st, p]);
    assert!(matches!(t.outcome, Outcome::Value(Val::Str(_))));
}

/// A core function held in data (`.curve(abs)`) is a case of the union too.
#[test]
fn a_core_function_held_in_a_builder_runs_alike() {
    let mut rig = Rig::source(NAMED_PROGS, &[("m.bench", MOD)]);
    rig.name = "corefn".to_string();
    if let Err(e) = rig.lowering("step") {
        panic!("a core function in data does not lower: {e}");
    }
    let p = rig.p();
    let Outcome::Value(st) = rig.run("init", vec![p.clone()]).outcome else {
        panic!("init failed")
    };
    let events = Val::List(Rc::new(vec![Val::F64(-3.0)]));
    let r = rig.run("step", vec![st, p.clone(), events]);
    let st = r.inouts.into_iter().next().expect("state");
    let t = rig.run("text", vec![st, p]);
    assert_eq!(format!("{:?}", t.outcome), "Value(Str(\"corefn 2 0 0\"))", "abs(1 - 3)");
}
