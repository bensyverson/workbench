// The primitive bridge through the real wasm: a compiled module imports `env.rt_prim`, which the
// web layer's generic rule resolves to the core's export `rt_prim`; bench-rt's own primitive runs
// in the core with the run block as its meter. Each case runs compiled and agrees with bench-eval
// on the budget and with steps, depth and cells each cut one short (the check cdylib compares).
import assert from "node:assert/strict";
import test from "node:test";
import { ask, load } from "./harness.mjs";

const bridge = (core) => {
  const n = core.x.check_bridge();
  const text = new TextDecoder().decode(new Uint8Array(core.x.memory.buffer, core.x.check_out(), n).slice());
  const [throws, ...calls] = text.split(" ");
  return { throws: Number(throws), calls: Object.fromEntries(calls.map((c) => c.split("=")).map(([k, v]) => [k, Number(v)])) };
};

const CASES = [
  ['fn f(s: String) -> [String] { return s.split(",") }', ["a,b,,c"]],
  ['fn f(s: String) -> String { return s.split(" ").join("-") }', ["x y z"]],
  ['fn f(s: String) -> String { return s.trim().repeat(2) }', ["  hi "]],
  ['fn f(s: String) -> String { return s.slice(1, 3) + s.replace("l", "L") }', ["héllo"]],
  ["fn f(x: f64) -> String { return \"x = {x} and {x:.2}\" }", [2.0 / 3.0]],
  ['fn f(n: int) -> String { return "{n:,} items" }', [1234567]],
  ['fn f(s: String) -> int? { return s.toInt() }', ["42"]],
  ['fn f(s: String) -> [Char] { return s.chars }', ["abc"]],
  ['fn f(s: String) -> String? { let xs = s.words()\nreturn xs.first }', [" one two "]],
];

test("bridged string primitives run compiled and agree with bench-eval at every cut budget", () => {
  const core = load();
  for (const [body, args] of CASES) {
    const r = ask(core, { src: `bench 1\n${body}\n`, entry: "f", args });
    assert.ok(r.startsWith("ok compiled"), `${body}: ${r}`);
  }
});

test("a cells trap inside split reports bench-eval's kind and place through the real wasm", () => {
  const core = load();
  const src = 'bench 1\nfn f(s: String) -> int { let xs = s.split(",")\nreturn xs.count }\n';
  // The check compares the trap's kind, place and function and the counts with bench-eval's.
  for (const cells of [2, 3, 5, 100]) {
    const r = ask(core, { src, entry: "f", args: ["a,b,c,d,e,f"], cells });
    assert.ok(r.startsWith("ok compiled"), `cells ${cells}: ${r}`);
  }
  const g = 'bench 1\nfn f(n: int) -> int { return "abc".repeat(n).chars.count }\n';
  assert.ok(ask(core, { src: g, entry: "f", args: [1000], cells: 100 }).startsWith("ok compiled"));
});

test("the bridge counts its calls per primitive in the module", () => {
  const core = load();
  const src = 'bench 1\nfn f(n: int) -> int { var k = 0\nfor i in 0..<n { k = k + "{i:x}".chars.count }\nreturn k }\n';
  const r = ask(core, { src, entry: "f", args: [7], bare: true });
  assert.ok(r.startsWith("ok compiled"), r);
  assert.equal(bridge(core).calls.format, 7);
});

// Each level formats (a hex, the one bridged primitive left that makes a string) before it recurses, so the deepest point of every level is the bridged call
// (the core's Rust, then `rt_alloc` called back): unguarded, the engine's stack runs out there.
const DOWN = 'bench 1\nfn down(n: int, s: String) -> int {\nlet t = "{n:x}"\nif n == 0 { return t.chars.count }\nreturn down(n - 1, s) + 1 }\n';

test("a throw out of compiled code during a bridged call leaves the core usable", () => {
  const core = load();
  const before = bridge(core).throws;
  const r = ask(core, { src: DOWN, entry: "down", args: [200000, " ab "], depth: 200010, steps: 100000000, bare: true });
  assert.match(r, /^ok interpreted: compiled code threw/, r);
  assert.ok(/Value\(Int\(200001\)\)/.test(r), `the interpreter's rerun answers: ${r}`);
  assert.ok(bridge(core).throws > before, "the throw happened inside a bridged call");
  // The next calls run compiled and agree with bench-eval, the same program included.
  const again = ask(core, { src: DOWN, entry: "down", args: [20, " ab "], depth: 30 });
  assert.ok(again.startsWith("ok compiled"), again);
  const other = ask(core, { src: `bench 1\n${CASES[1][0]}\n`, entry: "f", args: CASES[1][1] });
  assert.ok(other.startsWith("ok compiled"), other);
});
