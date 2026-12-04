// Records with the same keys and key types that differ only in which may be left out join to the record that may leave
// out either: a ternary's, a let's over what it is assigned, a helper's over its returns. The Environment is a
// surveyed optics element's, no founding workbench's.
import { test } from "node:test";
import assert from "node:assert/strict";
import { lowerLambda, lowerProgram } from "../index.js";
import { run } from "../../interp/index.js";
import { emitKernel, emitHelpers, instantiate } from "../../emit/js/index.js";
import { verify } from "../../ir/verify.js";
import { join, sameType } from "../../ir/types.js";

/** @import { Type, Kernel } from "../../ir/ir.js" */
/** @import { Environment, SlotDecl } from "../environment.js" */

/** @type {Type} */
const A = { struct: { r: "f64", t: "f64", u: "f64" }, optional: ["t"] };
/** @type {Type} */
const B = { struct: { r: "f64", t: "f64", u: "f64" }, optional: ["u"] };
/** @type {Type} */
const C = { struct: { r: "f64", t: "f64", u: "f64" }, optional: ["r"] };
/** @type {Type} */
const BOTH = { struct: { r: "f64", t: "f64", u: "f64" }, optional: ["t", "u"] };

/** @param {Type[]} params @param {Type} returns @returns {SlotDecl} */
const pure = (params, returns) => ({ params, returns, space: "calc", forbid: [] });

/** @type {Record<string, SlotDecl>} */
const SLOTS = {
  r: pure([A, B, "bool"], "f64"),
  u: pure([A, B, "bool"], "f64"),
  three: pure([A, B, C, "bool"], "f64"),
  whole: pure([A, B, "bool"], A),
  nest: pure([{ struct: { in: A } }, { struct: { in: B } }, "bool"], "f64"),
};

/** @type {Environment} */
const optics = {
  name: "optics",
  objects: {},
  queries: [],
  globals: {},
  slot: ({ kind }) => (kind === "helper" ? { params: [], inferParams: true, returns: "infer", space: "calc", forbid: [] } : SLOTS[kind]),
};

/** @param {string} kind @param {string} src */
const lower = (kind, src) => lowerLambda(optics, src, { id: `s.${kind}`, kind, on: "s" });
/** @param {{ diagnostics: Array<{ code: string, message: string }> }} r */
const said = (r) => r.diagnostics.map((d) => `${d.code} ${d.message}`);

/** @param {string} kind @param {string} src @param {Array<[unknown[], unknown]>} cases */
function runs(kind, src, cases) {
  const r = lower(kind, src);
  assert.deepEqual(said(r), [], src);
  const k = /** @type {Kernel} */ (r.kernel);
  assert.deepEqual(verify(k), [], src);
  for (const [inputs, want] of cases) {
    assert.deepEqual(run(k, structuredClone(inputs)), want, `interpreter: ${src}`);
    assert.deepEqual(instantiate(emitKernel(k))(...structuredClone(inputs)), want, `emitted: ${src}`);
  }
}

const a = { r: 1, u: 2 };
const b = { r: 3, t: 4 };

test("the join of two records that differ only in optional keys may leave out either's", () => {
  assert.ok(sameType(join(A, B), BOTH));
  assert.ok(sameType(join(B, A), BOTH));
  assert.ok(sameType(join({ opt: A }, B), { opt: BOTH }));
  assert.ok(sameType(join({ struct: { in: A } }, { struct: { in: B } }), { struct: { in: BOTH } }));
});

test("records that differ in anything else still join as a union", () => {
  assert.ok("union" in /** @type {object} */ (join(A, { struct: { r: "f64", t: "str", u: "f64" }, optional: ["u"] })));
  assert.ok("union" in /** @type {object} */ (join(A, { struct: { r: "f64", t: "f64", v: "f64" }, optional: ["v"] })));
});

test("a ternary of the two reads a key both always have", () => {
  runs("r", "(a, b, c) => { const x = c ? a : b; return x.r; }", [[[a, b, true], 1], [[a, b, false], 3]]);
  runs("u", "(a, b, c) => { const x = c ? a : b; return x.u ?? 9; }", [[[a, b, true], 2], [[a, b, false], 9]]);
  runs("nest", "(a, b, c) => { const x = c ? a : b; return x.in.r; }", [[[{ in: a }, { in: b }, false], 3]]);
});

test("a let assigned the other may leave out either's keys from its declaration on", () => {
  runs("r", "(a, b, c) => { let x = a; if (c) x = b; return x.r; }", [[[a, b, false], 1], [[a, b, true], 3]]);
  runs("r", "(a, b, c) => { let x = a; x = b; return x.r; }", [[[a, b, false], 3]]);
  runs("u", "(a, b, c) => { let x = a; if (c) x = b; return x.u ?? 9; }", [[[a, b, false], 2], [[a, b, true], 9]]);
  runs("three", "(a, b, d, c) => { let x = a; if (c) x = b; if (c) x = d; return x.t ?? 9; }", [[[a, b, { t: 7, u: 1 }, true], 7]]);
  runs("r", "(a, b, c) => { let x = a; x = c ? b : a; return x.r; }", [[[a, b, true], 3]]);
});

test("a read before the assignment is possibly empty too, and the let does not fit where a key is required", () => {
  const early = lower("u", "(a, b, c) => { let x = a; const u = x.u; x = b; return u; }");
  assert.deepEqual(early.diagnostics.map((d) => d.code), ["L003"], said(early).join(" / "));
  assert.match(early.diagnostics[0].message, /^This is f64\?, but a u's result/);
  assert.match(early.diagnostics[0].tip ?? "", /\?\? <default>/);
  const whole = lower("whole", "(a, b, c) => { let x = a; if (c) x = b; return x; }");
  assert.deepEqual(whole.diagnostics.map((d) => d.code), ["L003"], said(whole).join(" / "));
  assert.match(whole.diagnostics[0].message, /but a whole's result needs/);
  assert.match(whole.diagnostics[0].tip ?? "", /'u' may be absent/);
});

test("a let assigned a record of another shape is still refused", () => {
  const r = lower("r", "(a, b, c) => { let x = a; x = { r: 1 }; x = { r: 1, v: 2 }; return x.r; }");
  assert.ok(r.diagnostics.some((d) => d.code === "L003"), said(r).join(" / "));
  assert.equal(r.kernel, null);
});

test("a helper that returns either has the type that may leave out both", () => {
  const p = lowerProgram(optics, [{ src: "(a, b, c) => { const x = pick(a, b, c); return x.r + (x.u ?? 0); }", slot: { id: "s.r", kind: "r", on: "s" } }],
    [{ name: "pick", kind: "fn", src: "(a, b, c) => { if (c) return a; return b; }" }]);
  assert.deepEqual([...said(p.results[0]), ...said(p.helpers[0].result)], []);
  const main = /** @type {Kernel} */ (p.results[0].kernel), pick = /** @type {Kernel} */ (p.helpers[0].result.kernel);
  assert.ok(sameType(pick.returns, BOTH));
  assert.deepEqual([...verify(main), ...verify(pick)], []);
  const helpers = emitHelpers([emitKernel(pick)]);
  for (const [c, want] of /** @type {const} */ ([[true, 3], [false, 3]])) {
    assert.equal(run(main, [a, b, c], { helpers: { pick } }), want);
    assert.equal(instantiate(emitKernel(main), helpers)(a, b, c), want);
  }
});

test("a let bound by a pattern widens the same way", () => {
  runs("nest", "(a, b, c) => { let { in: x } = a; if (c) x = b.in; return x.r; }", [[[{ in: a }, { in: b }, true], 3], [[{ in: a }, { in: b }, false], 1]]);
});
