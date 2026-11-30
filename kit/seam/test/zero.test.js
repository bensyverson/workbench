// zeroOf: the value an unfed required value input of an example run alone reads.
import { test } from "node:test";
import assert from "node:assert/strict";
import { parseSeam, valueProblem, zeroOf } from "../index.js";

const seam = (/** @type {string} */ text) => { const p = parseSeam(text); assert.ok(p.ok, text); return /** @type {{ type: import("../seam.js").Seam }} */ (p).type; };

test("each type with a zero gives a value that fits it: numbers 0, bool false, text empty, vectors zeros, a list none", () => {
  for (const [text, want] of /** @type {Array<[string, unknown]>} */ ([
    ["f64", 0], ["bool", false], ["str", ""], ["f64@px", 0], ["f64@px/s", 0], ["point1@px", 0], ["point2@px", [0, 0]], ["point3@px", [0, 0, 0]],
    ["vec2", [0, 0]], ["vec3@px/s", [0, 0, 0]], ["list<'a' | 'b', 4>", []], ["{ n: f64, on: bool, at: point2@px }", { n: 0, on: false, at: [0, 0] }],
  ])) {
    assert.deepEqual(zeroOf(seam(text)), want, text);
    assert.equal(valueProblem(seam(text), zeroOf(seam(text))), null, text);
  }
});

test("an enum has no zero, nor has a record with one in it, nor an Event", () => {
  for (const text of ["'rock' | 'open'", "{ n: f64, kind: 'a' | 'b' }", "{ inner: { kind: 'a' | 'b' } }", "Event<{ n: f64 }>"]) assert.equal(zeroOf(seam(text)), undefined, text);
});

test("each call gives a fresh value", () => {
  assert.notEqual(zeroOf(seam("point2@px")), zeroOf(seam("point2@px")));
});

test("a record field with a declared default reads it, as a wire fills it, an enum's among them", () => {
  assert.deepEqual(zeroOf(seam("{ gain: f64 = 1, kind: 'a' | 'b' = 'b', n: f64 }")), { gain: 1, kind: "b", n: 0 });
});
