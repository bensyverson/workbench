// Leaf 0AGJwU: a vector is a fixed list of its components (an array of them in JS, as a list is), so a vector of n
// `T` may be read where a read-only list of `T` holding n is expected: a Dialect's own 2-vector is a Draw point,
// `[f64; 2]`. Not the reverse, and not into a list the CPU tier may change or grow. And a list whose max is the open
// bound (Number.MAX_SAFE_INTEGER: a Draw line's points, a state list declared with no max) reads as any length.
import { test } from "node:test";
import assert from "node:assert/strict";
import { assignable, showType, dialectVector, growable } from "../types.js";

const pt = dialectVector("pt", 2, "f64");
/** @type {import("../ir.js").Type} */
const pair = { list: "f64", max: 2 };

test("0AGJwU: a vector of n T is a read-only list of T that holds n", () => {
  assert.equal(assignable(pt, pair), true);
  assert.equal(assignable(pt, { list: "f64", max: 8 }), true, "a longer max holds it");
  assert.equal(assignable({ list: pt, max: 34 }, { list: pair, max: Number.MAX_SAFE_INTEGER }), true, "a list of them is a list of points");
  assert.equal(assignable({ vec: 2, of: "f64" }, pair), true, "a structural vector too");
});

test("0AGJwU: not another length, another number type, a list that may change, or the reverse", () => {
  assert.equal(assignable(dialectVector("v3", 3, "f64"), pair), false, "three components are no pair");
  assert.equal(assignable(pt, { list: "f64", max: 1 }), false);
  assert.equal(assignable(pt, { list: "f64", max: 3, len: 3 }), false, "an exact length must be n");
  assert.equal(assignable(dialectVector("p32", 2, "f32"), pair), false, "f32 components are no f64s");
  assert.equal(assignable(pt, { list: "f64", max: 2, mut: true }), false, "a mutable list");
  assert.equal(assignable(pt, growable("f64", true)), false, "a growable list, even read-only");
  assert.equal(assignable(pair, pt), false, "a list is no vector");
  assert.equal(assignable(pt, dialectVector("q", 2, "f64")), false, "vectors stay nominal");
});

test("bZ1loy: a mutable list is no mutable list of a wider item, so no store through it breaks the narrower one", () => {
  // `b = a; b.push(<three numbers>)` put three components in a list of 2-vectors, and a longer list in a list of pairs
  /** @type {import("../ir.js").Type} */
  const triple = { list: "f64", max: 3 };
  assert.equal(assignable(growable(pt), growable(pair)), false, "a push of a pair would put a list in a vector's place");
  assert.equal(assignable(growable(pt), growable(triple)), false);
  assert.equal(assignable(growable(pair), growable(triple)), false, "a push of a triple would overfill a pair");
  assert.equal(assignable(growable(pair), growable(pair)), true, "the same item type still is");
  assert.equal(assignable(growable(pt), growable(pair, true)), true, "read-only, a list of vectors is still a list of pairs");
  assert.equal(assignable(growable(pair), growable(triple, true)), true, "read-only, a wider item still holds a narrower one");
});

test("0AGJwU: a list of the open max reads as any length, not as Number.MAX_SAFE_INTEGER", () => {
  assert.equal(showType({ list: pair, max: Number.MAX_SAFE_INTEGER }), "[[f64; 2]; any length]");
  assert.equal(showType({ list: "f64", max: 24 }), "[f64; 24]");
});
