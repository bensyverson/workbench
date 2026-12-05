//! rev51b-mod: does the IR path agree with bench-eval on a state with an `out <port> = <path>` field?

mod run_common;

use bench_rt::Budget;
use run_common::*;

const SRC: &str = "record Osc { level: f64 }
record St { osc: Osc, n: int, out gain = osc.level }
pub builder B { t: [int] }
pub language B {
  fn init(p: B) -> St { return St(osc: Osc(level: 0.5), n: 0) }
  fn step(st: inout St, p: B) { st.n += 1 }
}
fn main() -> f64 {
  var s = St(osc: Osc(level: 0.5), n: 0)
  s.osc.level = 3.0
  return s.gain
}
fn whole() -> St {
  var s = St(osc: Osc(level: 0.5), n: 0)
  s.osc.level = 3.0
  return s
}";

#[test]
#[ignore = "red probe: 7mVr6y"]
fn red_probe_ir_reads_derived_field() {
    let c = checked(SRC);
    let p = bench_ir::lower(&c, &["main", "whole"]).expect("lowers");
    let t = tree(&c, "main", Vec::new(), Budget::default());
    let i = ir(&c, &p, "main", Vec::new(), Budget::default());
    assert_eq!(account(&t), account(&i), "main");
    let t = tree(&c, "whole", Vec::new(), Budget::default());
    let i = ir(&c, &p, "whole", Vec::new(), Budget::default());
    assert_eq!(account(&t), account(&i), "whole");
}
