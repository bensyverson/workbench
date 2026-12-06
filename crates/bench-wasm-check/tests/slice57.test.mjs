// Native `slice` through the real wasm: a constant list (in the shared immortal image) sliced by
// successive calls of one cached module must agree with bench-eval every call, and a run must not
// write the image.
import assert from "node:assert/strict";
import test from "node:test";
import { ask, load } from "./harness.mjs";

const SRC = [
  "bench 1",
  "let L: [int] = [" + Array.from({ length: 30 }, (_, i) => i * 7).join(", ") + "]",
  'let S: [String] = ["a", "bb", "ccc", "dddd", "eeeee"]',
  "fn mid(a: int, b: int) -> int { var t = 0\nfor x in L.slice(a, b) { t += x }\nreturn t }",
  "fn words(a: int) -> int { var t = 0\nfor w in S.slice(a) { t += w.chars.count }\nreturn t }",
  "fn keep(a: int) -> [String] { var xs = S.slice(a)\nxs.push(\"z\")\nxs.swapAt(0, 1)\nreturn xs + S }",
  "fn bytes(a: int) -> int { let b = Bytes([1, 2, 3, 4, 5])\nreturn b.slice(a).count }",
  "",
].join("\n");

test("native slice agrees on every call of a cached module and leaves the constants alone", () => {
  const core = load();
  const run = (entry, args) =>
    ask(core, { src: SRC, entry, args, steps: 1000000, depth: 60, cells: 1000000 });
  for (let round = 0; round < 4; round++) {
    for (const [a, b] of [[0, 30], [3, 9], [-4, 5], [28, 99], [9, 3], [30, 30], [1, 1]]) {
      const got = run("mid", [a, b]);
      assert.ok(got.startsWith("ok compiled"), `round ${round} mid(${a}, ${b}): ${got}`);
    }
    for (const a of [0, 1, 4, 5, 9, -1]) {
      for (const entry of ["words", "keep", "bytes"]) {
        const got = run(entry, [a]);
        assert.ok(got.startsWith("ok compiled"), `round ${round} ${entry}(${a}): ${got}`);
      }
    }
  }
});
