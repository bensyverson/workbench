// What crosses a seam is data: the seam vocabulary has no picture kind. The written form that once named one is
// refused as any unknown word is, and every other kind parses and compares as before.

import { test } from "node:test";
import assert from "node:assert/strict";
import { parseSeam, printSeam, compareSeams, frameOf, framesOf } from "../index.js";

/** @param {string} s */
const ok = (s) => {
  const r = parseSeam(s);
  assert.ok(r.ok, `'${s}' should parse: ${"error" in r ? r.error : ""}`);
  return /** @type {any} */ (r).type;
};

test("a picture is not a seam type: the word is refused like any other unknown word, and a list beside it parses", () => {
  for (const text of ["Draw<8>@cell", "Draw< 256 >@cell", "list<Draw<8>@cell, 2>", "{ a: Draw<8>@cell }"]) {
    const r = /** @type {any} */ (parseSeam(text));
    assert.equal(r.ok, false, text);
    assert.match(r.error, /'Draw' is not a seam type; use f64, bool, str/, text);
  }
  assert.equal(printSeam(ok("list<point2@cell, 8>")), "list<point2@cell, 8>");
  assert.equal(printSeam(ok("{ a: list<f64, 8> }")), "{ a: list<f64, 8> }");
});

test("only a quantity, a point and a vector carry a frame, and a wire's tagged leaves are of those three kinds", () => {
  assert.equal(frameOf(ok("point2@cell")), "cell");
  assert.equal(frameOf(ok("list<f64, 3>")), null);
  assert.deepEqual(framesOf(ok("{ at: point2@cell, by: vec2@px, far: f64@m }")), ["cell", "px", "m"]);
  const cmp = compareSeams(ok("{ at: point2@cell, by: vec2@px/s, far: f64@m }"), ok("{ at: point2@px, by: vec2@cell/s, far: f64@cm }"));
  assert.deepEqual(cmp.problems, []);
  assert.deepEqual(cmp.tagged.map((t) => t.kind), ["point", "vector", "quantity"]);
  // a list's max still compares across a wire
  assert.deepEqual(compareSeams(ok("list<f64, 9>"), ok("list<f64, 8>")).problems.map((p) => p.code), ["S204"]);
});
