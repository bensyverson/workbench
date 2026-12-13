// Fast tests of the Chrome half of gpu-parity: no browser needed.
import { test } from "node:test";
import assert from "node:assert/strict";
import { plantDifference } from "../lib.js";
import { KNOWN } from "../known.js";

test("the planted difference moves one float far enough out of the figure and nothing else", () => {
  const src = Buffer.alloc(12);
  src.writeFloatLE(0.5, 0);
  src.writeFloatLE(1, 4);
  src.writeFloatLE(0, 8);
  const out = plantDifference(src);
  assert.equal(out.length, 12);
  assert.ok(Math.abs(out.readFloatLE(0) - 0.5) > 1e-3, "the moved float is outside the kit's figure");
  assert.equal(out.readFloatLE(4), 1);
  assert.equal(out.readFloatLE(8), 0);
  // A zero float must still move: multiplying a zero by any factor keeps it zero.
  const zero = Buffer.alloc(4);
  assert.ok(Math.abs(plantDifference(zero).readFloatLE(0)) > 1e-3);
});

test("every known record names a leaf and a reason", () => {
  for (const [key, rec] of KNOWN) {
    assert.ok(rec.leaf && rec.leaf.length >= 6, key);
    assert.ok(rec.why && rec.why.length > 20, key);
  }
});
