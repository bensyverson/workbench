// Review 54d probes against the check cdylib. Probes named `red_probe_*` are confirmed findings
// still to be filed: they are skipped (marked TO FILE) and fail when run with REVIEW54D_RED=1.
import assert from "node:assert/strict";
import test from "node:test";
import { ask, load } from "./harness.mjs";

const red = (name, fn) => test(name, { skip: process.env.REVIEW54D_RED ? false : "red probe for rWMg9M" }, fn);
const prog = (body) => `bench 1\nfn bad(z: int) -> int {\n${body}\nreturn t }\n`;

// Fixed in review 54d (was red: the cache key left out expression spans).
test("a cached module is not reused for a program whose trap places differ", () => {
  const core = load();
  // Same IR text and same statement spans; only the division's own span differs.
  const a = ask(core, { src: prog("let t = (10 / z) + 2"), entry: "bad", args: [0], fresh: true });
  assert.ok(a.startsWith("ok"), a);
  const b = ask(core, { src: prog("let t = 10 / (z) + 2"), entry: "bad", args: [0] });
  assert.ok(b.startsWith("ok"), `a cache hit served the first program's trap place: ${b}`);
});

// A fat frame: 60 f64s live across the recursive call, so a frame is far bigger than the
// measured `down`'s. The default depth ceiling (4000) must keep it inside the engine's stack.
const FAT = (() => {
  const names = Array.from({ length: 60 }, (_, i) => `a${i}`);
  const lets = names.map((n, i) => `let ${n} = x * ${i + 1}.5 + 1.0`).join("\n");
  const sum = names.join(" + ");
  return `bench 1\nfn down(n: int, x: f64) -> f64 {\n${lets}\nif n == 0 { return ${sum} }\nreturn down(n - 1, x + 1.0) + ${sum} }\n`;
})();

red("red_probe_depth_ceiling_overflows_the_engine_stack_on_fat_frames", () => {
  const core = load();
  let r;
  try {
    r = ask(core, { src: FAT, entry: "down", args: [3990, 1.0], depth: 4000, steps: 100000000, bare: true });
  } catch (e) {
    assert.fail(`the compiled run threw out of the core (${e.constructor.name}: ${e.message}); the core is left mid-call`);
  }
  assert.ok(r.startsWith("ok compiled"), r);
});

test("an entry with a default parameter, given fewer arguments, agrees with bench-eval", () => {
  const core = load();
  const src = "bench 1\nfn f(a: int, b: int = 5) -> int { return a * 10 + b }\n";
  for (const args of [[1], [1, 2]]) {
    const r = ask(core, { src, entry: "f", args });
    assert.ok(r.startsWith("ok compiled"), `${args}: ${r}`);
  }
});

test("an image that holds pointers (a constant list of lists of strings) is placed at the baked base", () => {
  const core = load();
  const src = 'bench 1\nrecord R { names: [String], n: int }\nfn f(i: int) -> String {\n  let t = [R(names: ["a", "bc"], n: 1), R(names: ["d"], n: 2)]\n  return t[i].names[0] + t[1].names[0]\n}\n';
  for (const i of [0, 1]) {
    const r = ask(core, { src, entry: "f", args: [i] });
    assert.ok(r.startsWith("ok compiled"), `${i}: ${r}`);
  }
});

// Green probes: things the review checked and found sound, kept as guards.
const MATH = `bench 1
fn all(x: f64, y: f64) -> f64 {
  return exp(x) + log(y) + sin(x) + cos(y) + tan(x) + sign(x - y) + roundHalfUp(x) + roundHalfAway(y) + roundHalfEven(x) + atan2(x, y) + pow(y, x) + hypot(x, y) + hypot(x, y, 2.0) + x % y
}
`;

test("every bench_math import and fmod link and agree with bench-eval", () => {
  const core = load();
  for (const args of [[0.5, 2.5], [1.5, 2.0], [-2.5, 3.5]]) {
    const r = ask(core, { src: MATH, entry: "all", args });
    assert.ok(r.startsWith("ok compiled"), `${args}: ${r}`);
  }
});

const CONSTS = `bench 1
fn pick(i: int) -> String {
  let xs = ["alpha", "beta", "gamma"]
  var ys = xs
  ys.push("delta")
  return ys[i] + xs[0]
}
`;

test("constants in the image survive repeated runs and copy-on-write of them", () => {
  const core = load();
  for (let i = 0; i < 6; i++) {
    for (const a of [0, 1, 3]) {
      const r = ask(core, { src: CONSTS, entry: "pick", args: [a] });
      assert.ok(r.startsWith("ok compiled"), r);
    }
  }
});
