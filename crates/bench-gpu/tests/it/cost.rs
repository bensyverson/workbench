//! The static cost estimate `wb gpu` prints: operations per pixel in the worst case, from each loop's trip bound and
//! the operations of its body over the GPU LIR.

use crate::common::*;
use bench_gpu::*;

fn cost_of(src: &str, captures: usize) -> (Built, Cost) {
    let b = build(src, &["p"]);
    let m = b.module(b.entry("p", captures));
    let c = estimate(&m);
    (b, c)
}

/// The source text of the heaviest loop's first line.
fn line<'a>(b: &'a Built, c: &Cost) -> &'a str {
    b.at(c.heaviest.expect("a loop").span).lines().next().unwrap_or("")
}

#[test]
fn a_loop_counts_its_trips_times_its_body_and_the_test() {
    let (b, c) = cost_of(
        "fn p(uv: vec2f) -> vec4f {
  var s: f32 = 0.0
  for i in 0 ..< 10 { s += 1.0 }
  return vec4f(s, 0.0, 0.0, 1.0)
}",
        0,
    );
    // ten trips of one add and one loop step; nothing else is an operation
    assert_eq!(c.per_pixel, 20);
    let h = c.heaviest.expect("a loop");
    assert_eq!((h.iterations, h.operations), (10, 20));
    assert!(line(&b, &c).starts_with("for i in"), "{}", line(&b, &c));
    assert!(c.unbounded.is_empty());
}

#[test]
fn nested_loops_multiply_and_the_heaviest_is_the_one_whose_own_operations_are_most() {
    let (b, c) = cost_of(
        "fn p(uv: vec2f) -> vec4f {
  var s: f32 = 0.0
  for a in 0 ..< 8 {
    s += 1.0
    for k in 0 ..< 401 { s += uv.x * 2.0 }
  }
  return vec4f(s, 0.0, 0.0, 1.0)
}",
        0,
    );
    // inner: 401 x (mul + add + step) = 1203; outer: 8 x (1203 + add + step)
    assert_eq!(c.per_pixel, 8 * (1203 + 2));
    let h = c.heaviest.expect("a loop");
    assert_eq!((h.iterations, h.operations), (8 * 401, 8 * 1203));
    assert!(line(&b, &c).starts_with("for k"), "{}", line(&b, &c));
}

#[test]
fn a_branch_takes_the_costlier_side_and_a_helper_counts_at_each_call() {
    let (_, c) = cost_of(
        "fn work(x: f32) -> f32 {
  var s: f32 = x
  for i in 0 ..< 5 { s += 1.0 }
  return s
}
fn p(uv: vec2f) -> vec4f {
  var s: f32 = 0.0
  for a in 0 ..< 3 {
    if uv.x > 0.5 {
      s += work(s)
    } else {
      s += 1.0
    }
  }
  return vec4f(s, 0.0, 0.0, 1.0)
}",
        0,
    );
    // work: 5 x 2 = 10. Each of 3 trips: the test (1) + the costlier side (add 1 + work 10) + step 1
    assert_eq!(c.per_pixel, 3 * (1 + 11 + 1));
    let h = c.heaviest.expect("a loop");
    assert_eq!((h.iterations, h.operations), (15, 30));
}

#[test]
fn a_list_loop_is_bounded_by_its_max_uniform_or_data_texture() {
    let src = "fn sum(xs: [f32 max 2000]) -> f32 {
  var s: f32 = 0.0
  for x in xs { s += x }
  return s
}
fn p(small: [f32 max 10], big: [f32 max 1000], uv: vec2f) -> vec4f {
  var t: f32 = 0.0
  for x in small { t += x }
  return vec4f(t + sum(big), 0.0, 0.0, 1.0)
}";
    let (_, c) = cost_of(src, 2);
    assert!(c.unbounded.is_empty(), "{c:?}");
    // the helper holds 2000 but is handed the 1000-item texture
    assert_eq!(c.heaviest.expect("a loop").iterations, 1000);
}

#[test]
fn a_clamped_bound_is_the_clamps_top_and_an_unbounded_one_is_named() {
    let (_, c) = cost_of(
        "fn p(n: int, uv: vec2f) -> vec4f {
  var s: f32 = 0.0
  let steps: int in 0...64 = n.clamped()
  for i in 0 ..< steps { s += 1.0 }
  return vec4f(s, 0.0, 0.0, 1.0)
}",
        1,
    );
    assert!(c.unbounded.is_empty(), "{c:?}");
    assert_eq!(c.heaviest.expect("a loop").iterations, 64);
    let (b, c) = cost_of(
        "fn p(n: int, uv: vec2f) -> vec4f {
  var s: f32 = 0.0
  for i in 0 ..< n { s += 1.0 }
  return vec4f(s, 0.0, 0.0, 1.0)
}",
        1,
    );
    assert_eq!(c.unbounded.len(), 1, "{c:?}");
    assert!(b.at(c.unbounded[0]).starts_with("for i"));
    // counted once
    assert_eq!(c.per_pixel, 2);
}

/// A chain of helpers each called with two new argument ranges has 2^depth distinct walks: the estimate stops
/// telling them apart, says so, and returns.
#[test]
fn a_chain_of_helpers_with_ever_new_arguments_is_cut_short_not_walked_forever() {
    let depth = 40;
    let mut src = String::from(
        "fn g0(k: int) -> f32 {\n  var s: f32 = 0.0\n  for i in 0 ..< 3 { s += 1.0 }\n  return s + f32(k)\n}\n",
    );
    for d in 1..depth {
        let c = d - 1;
        src.push_str(&format!(
            "fn g{d}(k: int) -> f32 {{ return g{c}(k *% 2) + g{c}(k *% 2 +% 1) }}\n"
        ));
    }
    let top = depth - 1;
    src.push_str(&format!(
        "fn p(uv: vec2f) -> vec4f {{ return vec4f(g{top}(1), 0.0, 0.0, 1.0) }}"
    ));
    let started = std::time::Instant::now();
    let (_, c) = cost_of(&src, 0);
    assert!(
        started.elapsed() < std::time::Duration::from_secs(20),
        "{:?}",
        started.elapsed()
    );
    assert!(c.cut_short, "{c:?}");
    // the operations are still those of every call: the loop runs 3 times in each of 2^39 calls
    assert_eq!(c.heaviest.expect("a loop").iterations, 3 << (depth - 1));
}
