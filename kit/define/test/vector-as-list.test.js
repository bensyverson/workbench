// Leaf 0AGJwU: a vector is an array of its components at run time, as a pair is, so a Dialect's own 2-vector of its
// number type may be read where a read-only list of two numbers is expected, and a list of such vectors is a list of
// pairs; a vector of another length or number type is not. The rule is the IR's (kit/ir/types.js, `assignable`; its
// own tests are kit/ir/test/vector-list.test.js), shown here through a Dialect's intrinsic whose parameter is such a
// list, called from a Runtime Lambda that is handed the vectors.
// Not a founding example: a lens bench's rays.

import { test } from "node:test";
import assert from "node:assert/strict";
import { defineDialect, defineGrammar, vector, list, name, data, lambda } from "../index.js";
import { lensDecl } from "../fixtures/controls-dialects.js";

const PAIR = list("f64", 2);
const REF = (/** @type {number[]} */ a) => a.length;

/**
 * Lowers the Program `one(<src>)` on a Dialect whose lambda is handed a vector `p` (of `type`) and a list `ps` of eight
 * of them, and whose intrinsics read a pair (`pair(p)`) and a list of pairs (`pairs(ps)`).
 * @param {string} src @param {{ vec?: any }} [o]
 */
function lowered(src, o = {}) {
  const vec = o.vec ?? vector(2, "f64");
  const decl = lensDecl();
  const dialect = defineDialect(/** @type {any} */ ({
    ...decl,
    types: { pt: vec },
    state: { t: "f64" },
    ports: { in: {}, out: {} },
    intrinsics: {
      pair: { params: [PAIR], returns: "f64", ref: REF, spell: { js: "($0).length" } },
      pairs: { params: [list(PAIR, 8)], returns: "f64", ref: REF, spell: { js: "($0).length" } },
    },
    slots: { ...decl.slots, one: { params: ["pt", list("pt", 8)], returns: "f64", space: "s" } },
  }));
  const g = defineGrammar(dialect, { root: "bench", params: { slot: "param" }, constructs: { bench: { opens: [name()], slots: {
    param: { kind: "decl", args: [name("param"), data({ value: "number", "min?": "number", "max?": "number" })], as: "params" },
    one: { kind: "decl", args: [lambda("one")] },
  } } } });
  const low = g.lower(/** @type {any} */ (g("b")).one(`(p, ps) => ${src}`).build());
  /** @type {any[]} */
  const errors = low.diagnostics.filter((/** @type {any} */ d) => d.severity === "error");
  return { low, errors };
}

test("0AGJwU: a list of the Dialect's own 2-vector is a list of pairs", () => {
  const { errors } = lowered("pairs(ps)");
  assert.deepEqual(errors.map((d) => `${d.code} ${d.message}`), []);
});

test("0AGJwU: the Dialect's own 2-vector is a pair where a parameter takes one, and a literal list of them is pairs", () => {
  assert.deepEqual(lowered("pair(p)").errors.map((d) => `${d.code} ${d.message}`), []);
  assert.deepEqual(lowered("pairs([p, p])").errors.map((d) => `${d.code} ${d.message}`), []);
});

test("0AGJwU: a vector of another length is still no pair, and the refusal prints no MAX_SAFE_INTEGER", () => {
  const { errors } = lowered("pair(p)", { vec: vector(3, "f64") });
  assert.deepEqual(errors.map((d) => d.code), ["L003"]);
  assert.doesNotMatch(errors[0].message, new RegExp(String(Number.MAX_SAFE_INTEGER)));
  assert.doesNotMatch(errors[0].message, /9007199254740991/);
  assert.deepEqual(lowered("pairs(ps)", { vec: vector(3, "f64") }).errors.map((d) => d.code), ["L003"]);
});

test("0AGJwU: an f32 2-vector is no pair of f64s", () => {
  assert.deepEqual(lowered("pair(p)", { vec: vector(2, "f32") }).errors.map((d) => d.code), ["L003"]);
});
