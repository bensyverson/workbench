//! The program and helpers the live-param tests of bench-ir and bench-lir share (bench-lir
//! includes this file by path): set each top-level param through bench-rt's `Engine`, then read it
//! every way a program can.
#![allow(dead_code)]

use bench_check::{Checked, check_source};
use bench_rt::{Budget, Engine, Outcome, ParamId, Rec, Val};
use std::rc::Rc;

pub const SRC: &str = "bench 1
let boost = param(10, in: 0...100)
let gain = param(0.5, in: 0.0...1.0)
record Cfg { speed: Param<int>, k: int = 1 }
let cfg: Cfg = Cfg(speed: boost)
let start: int = boost.value + 1
fn top() -> int { return boost.value }
fn topf() -> f64 { return gain.value * 2.0 }
fn held() -> int { return cfg.speed.value }
fn local() -> int {
  let c = Cfg(speed: boost)
  return c.speed.value
}
fn hold() -> Cfg { return Cfg(speed: boost) }
fn read(c: Cfg) -> int { return c.speed.value }
fn built() -> int { return start }
fn listed() -> int {
  let xs = [boost, boost]
  return xs[1].value
}
fn mutated() -> int {
  let c = Cfg(speed: boost)
  var x = c.speed.value
  x += 1
  return x
}
";

pub const ENTRIES: &[&str] = &[
    "top", "topf", "held", "local", "hold", "read", "built", "listed", "mutated",
];

/// Each entry's value before and after [`set_all`].
pub const EXPECTED: &[(&str, &str, &str)] = &[
    ("top", "10", "20"),
    ("topf", "1", "1.5"),
    ("held", "10", "20"),
    ("local", "10", "20"),
    ("hold", "{{10}, 1}", "{{20}, 1}"),
    ("read", "10", "20"),
    ("built", "11", "11"),
    ("listed", "10", "20"),
    ("mutated", "11", "21"),
];

pub fn checked(src: &str) -> Checked {
    let c = check_source(src);
    assert!(c.ok(), "{:?}", c.diagnostics);
    c
}

/// The id of the top-level param `name`: its `let`'s place in `const_order`.
pub fn pid(c: &Checked, name: &str) -> ParamId {
    let at = c
        .const_order
        .iter()
        .position(|d| c.file(d.file).parsed.file.decls[d.index as usize].head().name == name)
        .expect("a top-level let");
    ParamId(at as u32)
}

/// A `Param` record of the same declaration as the `nth` param's (0 `boost`, 1 `gain`), holding `v`.
pub fn param_record(c: &Checked, nth: usize, v: Val) -> Val {
    let p = bench_eval::Program::new(c, Budget::default()).unwrap();
    let d = c.const_order[pid(c, ["boost", "gain"][nth]).index()];
    let Some(Val::Record(r)) = p.constant_value(d) else {
        panic!("a param holds a Param record")
    };
    Val::Record(Rc::new(Rec {
        decl: r.decl,
        index: 0,
        fields: vec![v],
    }))
}

/// Sets `boost` to 20 and `gain` to 0.75.
pub fn set_all(c: &Checked, e: &mut dyn Engine) {
    assert!(e.set_param(pid(c, "boost"), param_record(c, 0, Val::Int(20))));
    assert!(e.set_param(pid(c, "gain"), param_record(c, 1, Val::F64(0.75))));
}

/// The arguments of `entry`: `read` takes a `Cfg` holding a reference to `boost`, as bench-eval's
/// `hold` makes it before any set.
pub fn args(c: &Checked, entry: &str) -> Vec<Val> {
    if entry != "read" {
        return Vec::new();
    }
    let mut p = bench_eval::Program::new(c, Budget::default()).unwrap();
    match p.call("hold", Vec::new()) {
        Ok(Outcome::Value(v)) => vec![v],
        other => panic!("{other:?}"),
    }
}

/// The value `entry` gives, shown, or the error.
pub fn value(e: &mut dyn Engine, entry: &str, args: Vec<Val>) -> String {
    match e.execute(entry, args, Budget::default()).result {
        Ok(Outcome::Value(v)) => v.show(),
        other => format!("{other:?}"),
    }
}

/// Everything a run gives, the param ids in its value included, for comparing engines.
pub fn run(e: &mut dyn Engine, entry: &str, args: Vec<Val>) -> String {
    let x = e.execute(entry, args, Budget::default());
    let shown = match &x.result {
        Ok(Outcome::Value(v)) => format!("{} {}", v.show(), v.show_ids()),
        other => format!("{other:?}"),
    };
    format!("{shown} {:?}", x.counts)
}
