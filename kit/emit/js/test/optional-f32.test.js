// The interpreter rounds every value to its type, a possibly-empty one included; emitted JS must agree wherever a
// double from outside can reach an f32: an optional, a loop's item, a popped item. The Environment is a surveyed
// optics element's, no founding workbench's.
import { test } from "node:test";
import assert from "node:assert/strict";
import { lowerLambda } from "../../../lower/index.js";
import { run } from "../../../interp/index.js";
import { emitKernel, instantiate } from "../index.js";
import { verify } from "../../../ir/verify.js";

/** @import { Type, Kernel } from "../../../ir/ir.js" */
/** @import { Environment, SlotDecl } from "../../../lower/environment.js" */

/** @type {Type} */
const V2 = { vec: 2, of: "f32" };
/** @type {Type} */
const SURF = { struct: { r: "f32", t: "f32", at: V2 }, optional: ["t", "at"] };

/** @param {Type[]} params @param {Type} returns @param {"cpu"} [tier] @returns {SlotDecl} */
const slot = (params, returns, tier) => ({ params, returns, space: "calc", forbid: [], ...(tier ? { tier } : {}) });

/** @type {Record<string, SlotDecl>} */
const SLOTS = {
  one: slot([SURF], "f32"),
  maybe: slot([SURF], { opt: "f32" }),
  place: slot([SURF], { opt: V2 }),
  given: slot([{ opt: "f32" }], { opt: "f32" }),
  spot: slot([{ opt: V2 }], { opt: V2 }),
  first: slot([{ list: "f32", max: 3 }], "f32"),
  holes: slot([{ list: { opt: "f32" }, max: 3 }], { opt: "f32" }),
  spots: slot([{ list: V2, max: 3 }], "f32"),
  last: slot([{ list: "f32", max: 3 }], "f32", "cpu"),
};

/** @type {Environment} */
const optics = { name: "optics", objects: {}, queries: [], globals: {}, numberType: "f32", slot: ({ kind }) => SLOTS[kind] };

/**
 * Lowers `src`, and asserts that the interpreter and the emitted JS both give `want` on each input.
 * @param {string} kind @param {string} src @param {Array<[unknown[], unknown]>} cases
 */
function agree(kind, src, cases) {
  const r = lowerLambda(optics, src, { id: `s.${kind}`, kind, on: "s" });
  assert.deepEqual(r.diagnostics.map((d) => `${d.code} ${d.message}`), [], src);
  const k = /** @type {Kernel} */ (r.kernel);
  assert.deepEqual(verify(k, k.tier ? { tier: k.tier } : {}), [], src);
  for (const [inputs, want] of cases) {
    assert.deepEqual(run(k, structuredClone(inputs)), want, `interpreter: ${src} on ${JSON.stringify(inputs)}`);
    assert.deepEqual(instantiate(emitKernel(k))(...structuredClone(inputs)), want, `emitted: ${src} on ${JSON.stringify(inputs)}`);
  }
}

const F = Math.fround(0.1);
const P = [F, Math.fround(0.2)];

test("an optional f32 key is rounded however it is read, and an absent one stays absent", () => {
  agree("one", "(s) => s.t ?? 0", [[[{ r: 1, t: 0.1 }], F], [[{ r: 1 }], 0]]);
  agree("one", "(s) => { const t = s.t; if (t == null) return 0; return t; }", [[[{ r: 1, t: 0.1 }], F]]);
  agree("one", "(s) => { const { t } = s; return t ?? 0; }", [[[{ r: 1, t: 0.1 }], F]]);
  agree("maybe", "(s) => s.t", [[[{ r: 1, t: 0.1 }], F], [[{ r: 1 }], undefined], [[{ r: 1, t: null }], null]]);
});

test("an optional vector key is rounded by component", () => {
  agree("place", "(s) => s.at", [[[{ r: 1, at: [0.1, 0.2] }], P], [[{ r: 1 }], undefined]]);
  agree("one", "(s) => { const at = s.at; if (at == null) return 0; return at.y; }", [[[{ r: 1, at: [0.1, 0.2] }], P[1]]]);
});

test("an optional parameter is rounded on the way in", () => {
  agree("given", "(x) => x", [[[0.1], F], [[null], null]]);
  agree("spot", "(v) => v", [[[[0.1, 0.2]], P], [[null], null]]);
});

test("a loop's item from a list the host gave is rounded", () => {
  agree("first", "(xs) => { for (const x of xs) return x; return 0; }", [[[[0.1]], F]]);
  agree("holes", "(xs) => { for (const x of xs) return x; return null; }", [[[[0.1]], F], [[[null]], null]]);
  agree("spots", "(vs) => { for (const v of vs) return v.y; return 0; }", [[[[[0.1, 0.2]]], P[1]]]);
});

test("a popped item of a copied list is rounded", () => {
  agree("last", "(xs) => { const ys = [...xs]; return ys.pop() ?? 0; }", [[[[0.1]], F]]);
});
