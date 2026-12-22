//! The kit's `march` package: each method's order of convergence against the closed form of
//! the oscillator x'' = -x (halving the step divides the error by about 2, 4 and 16), a first-order
//! signal filter, a hanging chain on `verletStep`, and the f32 forms stepping like the f64 ones.

use crate::common;

fn want(src: &str) {
    assert_eq!(common::show(src), "true", "march: {src}");
}

const OSC: &str = "use march { eulerStep, verletStep, rk4Step }

record St { x: f64, v: f64 }

fn rate(s: St) -> St {
  return St(x: s.v, v: -s.x)
}

fn addScaled(s: St, d: St, h: f64) -> St {
  return St(x: s.x + d.x * h, v: s.v + d.v * h)
}

fn kick(s: St, h: f64) -> St {
  return St(x: s.x, v: s.v - s.x * h)
}

fn drift(s: St, h: f64) -> St {
  return St(x: s.x + s.v * h, v: s.v)
}

fn runStep(kind: int, s: St, h: f64) -> St {
  if kind == 0 {
    return eulerStep(s, h, kick, drift)
  }
  if kind == 1 {
    return verletStep(s, h, kick, drift)
  }
  return rk4Step(s, h, rate, addScaled)
}

// x(0) = 1, v(0) = 0: the exact x at t = 1 is cos(1). Each run covers t = 1 whatever the step.
fn err(kind: int, h: f64) -> f64 {
  var s = St(x: 1.0, v: 0.0)
  let n = int(1.0 / h)
  for _ in 0 ..< n {
    s = runStep(kind, s, h)
  }
  return abs(s.x - cos(1.0))
}

fn main() -> bool {
  let e1 = err(0, 0.1)
  let e2 = err(0, 0.05)
  let eulerRatio = e1 / e2
  let v1 = err(1, 0.1)
  let v2 = err(1, 0.05)
  let verletRatio = v1 / v2
  let k1 = err(2, 0.2)
  let k2 = err(2, 0.1)
  let rk4Ratio = k1 / k2
  // halving the step divides the error by about 2 (Euler), 4 (Verlet), 16 (RK4), with margin
  return eulerRatio > 1.5 && eulerRatio < 3.0 &&
    verletRatio > 3.0 && verletRatio < 5.5 &&
    rk4Ratio > 10.0 && rk4Ratio < 24.0
}
";

#[test]
fn each_method_converges_at_its_order_against_the_closed_form() {
    want(OSC);
}

// The two ways the docs say a method loses its order, measured: RK4 with an `addScaled` that
// renormalizes falls to second order, and Verlet with a force that reads the velocity to first.
const LOST_ORDER: &str = "use march { verletStep, rk4Step }

record St { x: f64, v: f64 }

fn rate(s: St) -> St {
  return St(x: s.v, v: -s.x)
}

fn normalizing(s: St, d: St, h: f64) -> St {
  let x = s.x + d.x * h
  let v = s.v + d.v * h
  let l = hypot(x, v)
  return St(x: x / l, v: v / l)
}

// x'' = -x - x', whose force reads the velocity
fn kick(s: St, h: f64) -> St {
  return St(x: s.x, v: s.v + (-s.x - s.v) * h)
}

fn drift(s: St, h: f64) -> St {
  return St(x: s.x + s.v * h, v: s.v)
}

fn rk4Err(n: int) -> f64 {
  var s = St(x: 1.0, v: 0.0)
  for _ in 0 ..< n {
    s = rk4Step(s, 1.0 / f64(n), rate, normalizing)
  }
  return abs(s.x - cos(1.0))
}

fn verletErr(n: int) -> f64 {
  var s = St(x: 1.0, v: 0.0)
  for _ in 0 ..< n {
    s = verletStep(s, 1.0 / f64(n), kick, drift)
  }
  let w = sqrt(0.75)
  return abs(s.x - exp(-0.5) * (cos(w) + 0.5 / w * sin(w)))
}

fn main() -> bool {
  let rk4Ratio = rk4Err(10) / rk4Err(20)
  let verletRatio = verletErr(10) / verletErr(20)
  return rk4Ratio > 3.0 && rk4Ratio < 5.0 && verletRatio > 1.5 && verletRatio < 3.0
}
";

#[test]
fn a_renormalizing_add_scaled_and_a_damped_verlet_lose_their_order() {
    want(LOST_ORDER);
}

const FILTER: &str = "use march { rk4Step, eulerStep }

// A first-order low-pass: y' = (x - y) / tau with input 1.0 and tau 0.5, a signal filter and not
// a physics case. Over t = 1 (two taus) the answer approaches 1 - e^-2 = 0.8646647167633873.
fn rate(y: f64) -> f64 {
  return 2.0 * (1.0 - y)
}

fn addScaled(y: f64, d: f64, h: f64) -> f64 {
  return y + d * h
}

fn kick(y: f64, h: f64) -> f64 {
  return y
}

fn drift(y: f64, h: f64) -> f64 {
  return y + 2.0 * (1.0 - y) * h
}

fn main() -> bool {
  var y = 0.0
  for _ in 0 ..< 100 {
    y = rk4Step(y, 0.01, rate, addScaled)
  }
  let rk4Ok = abs(y - 0.8646647167633873) < 1e-6
  var z = 0.0
  for _ in 0 ..< 100 {
    z = eulerStep(z, 0.01, kick, drift)
  }
  let eulerOk = abs(z - 0.8646647167633873) < 0.02
  // no overshoot on the way up: the output stays below the input
  return rk4Ok && eulerOk && y < 1.0 && z < 1.0
}
";

#[test]
fn rk4_and_euler_step_a_signal_filter_to_theory() {
    want(FILTER);
}

const CHAIN: &str = "use march { verletStep }

// A hanging chain: six masses on springs (rest 0.1, stiffness 40) under gravity 1, marched with
// verletStep. The spring forces are reciprocal (each pair pulls both ends), so the energy stays
// bounded; the chain hangs below its ceiling at about the rest lengths plus the tensions.
record Chain { y: [f64], v: [f64] }

fn kick(c: Chain, h: f64) -> Chain {
  var v: [f64] = []
  for i in 0 ..< c.y.count {
    let top = if i == 0 { 0.0 } else { c.y[i - 1] }
    var f = 40.0 * ((top - c.y[i]) - 0.1) - 1.0
    if i + 1 < c.y.count {
      f += 40.0 * ((c.y[i + 1] - c.y[i]) + 0.1)
    }
    v.push(c.v[i] + f * h)
  }
  return Chain(y: c.y, v: v)
}

fn drift(c: Chain, h: f64) -> Chain {
  var y: [f64] = []
  for i in 0 ..< c.v.count {
    y.push(c.y[i] + c.v[i] * h)
  }
  return Chain(y: y, v: c.v)
}

fn main() -> bool {
  var c = Chain(y: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0], v: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0])
  for _ in 0 ..< 2000 {
    c = verletStep(c, 0.005, kick, drift)
  }
  var finite = true
  for i in 0 ..< c.y.count {
    if c.y[i] - c.y[i] != 0.0 || c.v[i] - c.v[i] != 0.0 {
      finite = false
    }
  }
  // the equilibrium hangs at about -1.125 (rest lengths plus the tensions); the release from a
  // compressed state swings around it, bounded
  var worst = 0.0
  for i in 0 ..< c.y.count {
    if abs(c.y[i]) > worst {
      worst = abs(c.y[i])
    }
  }
  return finite && worst < 3.0 && c.y[5] < -0.4
}
";

#[test]
fn a_hanging_chain_runs_on_verlet_step() {
    want(CHAIN);
}

const F32: &str = "use march { eulerStep, rk4Step, eulerStepf, rk4Stepf }

record St { x: f32, v: f32 }

fn kick(s: St, h: f32) -> St {
  return St(x: s.x, v: s.v - s.x * h)
}

fn drift(s: St, h: f32) -> St {
  return St(x: s.x + s.v * h, v: s.v)
}

fn rate(s: St) -> St {
  return St(x: s.v, v: -s.x)
}

fn addScaled(s: St, d: St, h: f32) -> St {
  return St(x: s.x + d.x * h, v: s.v + d.v * h)
}

fn main() -> bool {
  // the f32 forms step like the f64 ones to f32 precision over one second
  var a = St(x: 1.0, v: 0.0)
  var b = St64(x: 1.0, v: 0.0)
  for _ in 0 ..< 100 {
    a = eulerStepf(a, 0.01, kick, drift)
    b = eulerStep(b, 0.01, kick64, drift64)
  }
  let eulerOk = abs(f64(a.x) - b.x) < 1e-4 && abs(f64(a.v) - b.v) < 1e-4
  var c = St(x: 1.0, v: 0.0)
  var d = St64(x: 1.0, v: 0.0)
  for _ in 0 ..< 100 {
    c = rk4Stepf(c, 0.01, rate, addScaled)
    d = rk4Step(d, 0.01, rate64, addScaled64)
  }
  let rk4Ok = abs(f64(c.x) - d.x) < 1e-4 && abs(f64(c.v) - d.v) < 1e-4
  return eulerOk && rk4Ok
}

fn kick64(s: St64, h: f64) -> St64 {
  return St64(x: s.x, v: s.v - s.x * h)
}

fn drift64(s: St64, h: f64) -> St64 {
  return St64(x: s.x + s.v * h, v: s.v)
}

fn rate64(s: St64) -> St64 {
  return St64(x: s.v, v: -s.x)
}

fn addScaled64(s: St64, d: St64, h: f64) -> St64 {
  return St64(x: s.x + d.x * h, v: s.v + d.v * h)
}

record St64 { x: f64, v: f64 }
";

#[test]
fn the_f32_forms_step_like_the_f64_ones() {
    want(F32);
}
