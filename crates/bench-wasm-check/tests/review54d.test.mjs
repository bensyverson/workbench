// Review 54d probes against the check cdylib.
import assert from "node:assert/strict";
import test from "node:test";
import { ask, load } from "./harness.mjs";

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

// What `down(n, x)` of FAT returns, summed in the program's order.
function fatDown(n, x) {
  const terms = Array.from({ length: 60 }, (_, i) => x * (i + 1.5) + 1.0);
  const sum = terms.reduce((a, t) => a + t);
  return n === 0 ? sum : fatDown(n - 1, x + 1.0) + sum;
}

test("a wide frame over the stack budget falls back with its reason and agrees with bench-eval", () => {
  const core = load();
  // `stack` shrinks the budget so bench-eval, which has its own deep frames, can be the reference.
  // The frame is 66 locals (592 bytes) now that the lowering reuses locals, so 30 frames are 17,760
  // bytes: over 10,000. The old 20,000 was over with a local per temporary and is not any more.
  const r = ask(core, { src: FAT, entry: "down", args: [20, 1.0], depth: 30, steps: 100000000, stack: 10000 });
  assert.match(r, /^ok interpreted: the depth budget 30 of frames of \d+ locals \(\d+ bytes each\) is over the compiled stack of 10000 bytes/, r);
});

test("a wide frame within the stack budget still runs compiled and agrees with bench-eval", () => {
  const core = load();
  const r = ask(core, { src: FAT, entry: "down", args: [20, 1.0], depth: 30, steps: 100000000 });
  assert.ok(r.startsWith("ok compiled"), r);
});

test("the default ceiling no longer lets a wide frame overflow the engine's stack", () => {
  const core = load();
  // Was red_probe_depth_ceiling_overflows_the_engine_stack_on_fat_frames: a RangeError out of the
  // core at depth 4000. Guarded, the program falls back, and the interpreter's answer is right.
  const r = ask(core, { src: FAT, entry: "down", args: [3990, 1.0], depth: 4000, steps: 100000000, bare: true, guarded: true });
  assert.match(r, /^ok interpreted: the depth budget 4000 of frames of \d+ locals/, r);
  const got = Number(/F64\(([-0-9.e+]+)\)/.exec(r)?.[1]);
  assert.ok(Math.abs(got - fatDown(3990, 1.0)) <= Math.abs(got) * 1e-12, `${got} vs ${fatDown(3990, 1.0)}: ${r}`);
});

test("compiled code that throws is caught: the run repeats on the interpreter and the core still works", () => {
  const core = load();
  // Unguarded (no ceiling, no stack rule) the fat frame overflows the engine's stack at ~400 deep.
  const r = ask(core, { src: FAT, entry: "down", args: [2000, 1.0], depth: 2010, steps: 100000000, bare: true });
  assert.match(r, /^ok interpreted: compiled code threw/, r);
  const small = "bench 1\nfn f(a: int) -> int { return a + 1 }\n";
  assert.ok(ask(core, { src: small, entry: "f", args: [1] }).startsWith("ok compiled"));
  assert.ok(ask(core, { src: small, entry: "f", args: [2], bare: true }).startsWith("ok compiled"));
  // A run of the same program that fits compiles and agrees with bench-eval right after the throw.
  const again = ask(core, { src: FAT, entry: "down", args: [20, 1.0], depth: 30, steps: 100000000 });
  assert.ok(again.startsWith("ok compiled"), again);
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
  return exp(x) + log(y) + sin(x) + cos(y) + tan(x) + sign(x - y) + roundHalfUp(x) + roundHalfAway(y) + roundHalfEven(x) + atan2(x, y) + asin(sin(x)) + acos(cos(y)) + cbrt(x - y) + pow(y, x) + hypot(x, y) + hypot(x, y, 2.0) + x % y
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
