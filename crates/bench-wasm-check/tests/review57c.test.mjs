// rev57c: constants and chunks through the real wasm. (1) The core's page hint table and chunk
// lists: more modules than the cache keeps (so a module's state chunk is freed and its address is
// reused by another's image) with string primitives on constants in each. (2) Two modules whose
// images put different strings at the same offset must each read their own. (3) The core survives
// a throw out of compiled code. Every answer must be "ok compiled" (agreed with bench-eval).
import assert from "node:assert/strict";
import test from "node:test";
import { ask, load, stats } from "./harness.mjs";

const ask1 = (core, src, entry, args, extra = {}) =>
  ask(core, { src, entry, args, steps: 10000000, depth: 60, cells: 10000000, ...extra });

// A program whose constants differ by `k`, in size too, so images of the same entry land at the
// same address with different content once an earlier module's chunk is freed.
const program = (k) => {
  const pad = "p".repeat(10 + (k % 7) * 37);
  return [
    "bench 1",
    `fn f(s: String) -> String { return "${k}:${pad}".replace("p", s) + "K${k}".replace("K", "k") }`,
    `fn g(n: int) -> int { var c = 0\nvar i = 0\nwhile i < n { if "${k}:${pad}".startsWith("${k}:") { c += 1 }\nif "${k}:${pad}".startsWith("${k + 1}:") { c += 100 }\ni += 1 }\nreturn c }`,
    "",
  ].join("\n");
};

test("modules evicted and rebuilt at reused addresses still read their own constants", () => {
  const core = load();
  const before = stats(core);
  for (let round = 0; round < 3; round++) {
    for (let k = 0; k < 24; k++) {
      const src = program(k);
      const a = ask1(core, src, "f", ["xy"]);
      assert.ok(a.startsWith("ok compiled"), `round ${round} f k=${k}: ${a}`);
      const b = ask1(core, src, "g", [3]);
      assert.ok(b.startsWith("ok compiled"), `round ${round} g k=${k}: ${b}`);
    }
  }
  assert.ok(stats(core).evicted > before.evicted, "the cache evicted modules");
});

test("many constants of one entry, and a constant longer than a chunk, each read right", () => {
  const core = load();
  const names = Array.from({ length: 40 }, (_, i) => `c${String(i).padStart(2, "0")}${"z".repeat(i * 3)}`);
  const big = "B".repeat(6000);
  const src = [
    "bench 1",
    `fn f(s: String) -> int { var t = 0\n${names.map((n) => `if s.startsWith("${n}") { t += 1 }`).join("\n")}\nif "${big}".startsWith(s) { t += 1000 }\nreturn t }`,
    "",
  ].join("\n");
  for (let round = 0; round < 3; round++) {
    for (const s of [...names, "", "B", big, "c0", big + "!"]) {
      const r = ask1(core, src, "f", [s]);
      assert.ok(r.startsWith("ok compiled"), `round ${round} f(${s.slice(0, 10)}): ${r}`);
    }
  }
});

// A run that changes "its" copy of a constant must leave the immortal block alone: the module's
// image is shared by every call of it, so a write there would show in the next call.
const MUTATE = [
  "bench 1",
  'let K: String = "hello world"',
  'let L: [String] = ["aa", "bb", "cc"]',
  'fn f(n: int) -> int {\nvar t = K\nt = t + "!"\nvar xs = L\nxs.push("dd")\nxs.swapAt(0, 3)\nvar c = t.chars.count\nif K.startsWith("hello") { c += 1 }\nif K.replace("o", "0") == "hell0 w0rld" { c += 10 }\nif "hello world".startsWith(K) { c += 100 }\nif xs[0] == "dd" { c += 1000 }\nif L[0] == "aa" { c += 10000 }\nreturn c + n }',
  "",
].join("\n");

test("mutating a copy of a constant never changes the constant", () => {
  const core = load();
  for (let i = 0; i < 6; i++) {
    const r = ask1(core, MUTATE, "f", [i]);
    assert.ok(r.startsWith("ok compiled"), `call ${i}: ${r}`);
  }
});

const DOWN =
  'bench 1\nfn down(n: int, s: String) -> int {\nlet t = s.trim()\nif "ab".startsWith("a") { }\nif n == 0 { return t.chars.count }\nreturn down(n - 1, s) + 1 }\n';

test("the core is intact after a throw in the middle of a deep recursion", () => {
  const core = load();
  for (let round = 0; round < 2; round++) {
    const r = ask1(core, DOWN, "down", [200000, " ab "], { depth: 200010, steps: 100000000, bare: true });
    assert.match(r, /^ok interpreted: compiled code threw/, r);
    for (const s of [" ab ", "x", "  long  string with  spaces  "]) {
      const again = ask1(core, DOWN, "down", [20, s], { depth: 30 });
      assert.ok(again.startsWith("ok compiled"), `${s}: ${again}`);
    }
  }
});
