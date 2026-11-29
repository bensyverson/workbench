// Leaf 0AGJwU: a Draw op's point is written `[x, y]`, and the docs steer an author to declare a vector once and name
// it by its key in state (`types: { <vec>: vector(2, "f64") }`), so a state list of that vector is what both Lens
// Bench legs fed a `line`'s `points` first. A vector is an array of its components at run time, as a pair is, so a
// Dialect's own 2-vector of its number type is a point; a vector of another length or number type is not. And a
// refusal never prints Number.MAX_SAFE_INTEGER, the open max a line's points carry, as if it were a bound.
// Not a founding example: a lens bench's rays.

import { test } from "node:test";
import assert from "node:assert/strict";
import { vector, list } from "../index.js";
import { screen } from "../../draw/fixtures/draw-dialects.js";

/** @param {(s: any, record: any) => unknown} from @param {Record<string, unknown>} [state] @param {Record<string, unknown>} [types] */
function lowered(from, state = { pts: list("pt", 8), at: "pt" }, types = { pt: vector(2, "f64"), v3: vector(3, "f64") }) {
  const g = /** @type {any} */ (screen((d) => {
    d.types = types;
    d.state = { t: "f64", ...state };
    d.ports.out.view.from = from;
  }));
  const low = g.lower(g("scr").size({ width: 40, height: 32 }).build());
  /** @type {any[]} */
  const errors = low.diagnostics.filter((/** @type {any} */ d) => d.severity === "error");
  return { low, errors };
}

test("0AGJwU: a state list of the Dialect's own 2-vector is a line's points", () => {
  const { low, errors } = lowered((s) => [{ op: "line", points: s.pts, width: 1, stroke: "ink" }]);
  assert.deepEqual(errors.map((d) => `${d.code} ${d.message}`), []);
  assert.ok(low.seams.draws.view.layers.every((/** @type {any} */ l) => l.result.ok && l.result.kernel));
});

test("0AGJwU: the Dialect's own 2-vector is a point where an op takes one, and a literal list of them is points", () => {
  const { errors } = lowered((s) => [
    { op: "ellipse", at: s.at, r: [1, 1], fill: "ink" },
    { op: "line", points: [s.at, s.at], width: 1, stroke: "ink" },
  ]);
  assert.deepEqual(errors.map((d) => `${d.code} ${d.message}`), []);
});

test("0AGJwU: a vector of another length is still no point, and the refusal prints no MAX_SAFE_INTEGER", () => {
  const { errors } = lowered((s) => [{ op: "line", points: s.v, width: 1, stroke: "ink" }], { v: list("v3", 8) });
  assert.deepEqual(errors.map((d) => d.code), ["L003"]);
  assert.doesNotMatch(errors[0].message, new RegExp(String(Number.MAX_SAFE_INTEGER)));
  assert.doesNotMatch(errors[0].message, /9007199254740991/);
});

test("0AGJwU: an f32 2-vector is no point in an f64 Dialect", () => {
  const { errors } = lowered((s) => [{ op: "ellipse", at: s.at, r: [1, 1], fill: "ink" }], { at: "p32" }, { p32: vector(2, "f32") });
  assert.deepEqual(errors.map((d) => d.code), ["L003"]);
});
