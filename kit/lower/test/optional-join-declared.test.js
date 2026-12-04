// A `let` widened by a later assignment is declared with the wider type, and what its declaration binds can itself have
// widened since (a `let` declared from another widened one): the declared type must still take that value, never type
// a key present that the value may leave out. The Environment is a surveyed optics element's, no founding workbench's.
import { test } from "node:test";
import assert from "node:assert/strict";
import { lowerLambda } from "../index.js";
import { run } from "../../interp/index.js";
import { emitKernel, instantiate } from "../../emit/js/index.js";
import { verify } from "../../ir/verify.js";

/** @import { Type, Kernel } from "../../ir/ir.js" */
/** @import { Environment, SlotDecl } from "../environment.js" */

/** @type {Type} */
const FULL = { struct: { r: "f64", t: "f64", u: "f64" } };
/** @type {Type} */
const NO_U = { struct: { r: "f64", t: "f64", u: "f64" }, optional: ["u"] };
/** @type {Type} */
const NO_T = { struct: { r: "f64", t: "f64", u: "f64" }, optional: ["t"] };
/** @type {Type} */
const IN = { struct: { v: "f64" } };
/** @type {Type} */
const MAYBE_V = { struct: { v: "f64" }, optional: ["v"] };
/** @type {Type} */
const HELD = { struct: { k: IN, n: "f64" } };
/** @type {Type} */
const MAYBE_HELD = { struct: { k: IN, n: "f64" }, optional: ["k"] };

/** @param {Type[]} params @returns {SlotDecl} */
const pure = (params) => ({ params, returns: "f64", space: "calc", forbid: [] });

/** @type {Record<string, SlotDecl>} */
const SLOTS = { rec: pure([FULL, NO_U, NO_T, "bool"]), held: pure([HELD, MAYBE_HELD, MAYBE_V, "bool"]) };

/** @type {Environment} */
const optics = { name: "optics", objects: {}, queries: [], globals: {}, slot: ({ kind }) => SLOTS[kind] };

/** @param {string} kind @param {string} src */
const lower = (kind, src) => lowerLambda(optics, src, { id: `s.${kind}`, kind, on: "s" });
/** @param {{ diagnostics: Array<{ code: string, message: string }> }} r */
const said = (r) => r.diagnostics.map((d) => `${d.code} ${d.message}`);

const full = { r: 1, t: 2, u: 3 }, noU = { r: 4, t: 5 }, noT = { r: 6, u: 7 };

/** @param {string} kind @param {string} src @param {unknown[]} inputs @param {unknown} want */
function gives(kind, src, inputs, want) {
  const r = lower(kind, src);
  assert.deepEqual(said(r), [], src);
  const k = /** @type {Kernel} */ (r.kernel);
  assert.deepEqual(verify(k), [], src);
  assert.deepEqual(run(k, structuredClone(inputs)), want, `interpreter: ${src}`);
  assert.deepEqual(instantiate(emitKernel(k))(...structuredClone(inputs)), want, `emitted: ${src}`);
}

test("a widened let declared from another widened let may leave out what either may", () => {
  for (const src of [
    "(f, nu, nt, c) => { let a = f; if (c) a = nt; let b = a; if (!c) b = nu; return b.t + 1; }",
    "(f, nu, nt, c) => { let a = f; if (c) a = nt; const m = a; let b = m; if (!c) b = nu; return b.t + 1; }",
    "(f, nu, nt, c) => { let a = f; if (c) a = nt; let [b] = [a]; if (!c) b = nu; return b.t + 1; }",
    "(f, nu, nt, c) => { let a = f; let s = 0; for (let i = 0; i < 2; i++) { let b = a; if (!c) b = nu; s += b.t; a = nt; } return s; }",
  ]) {
    const r = lower("rec", src);
    assert.deepEqual(r.diagnostics.map((d) => d.code), ["L003"], `${src}: ${said(r).join(" / ")}`);
    assert.equal(r.kernel, null, src);
  }
  gives("rec", "(f, nu, nt, c) => { let a = f; if (c) a = nt; let b = a; if (!c) b = nu; return (b.t ?? 9) + b.r; }", [full, noU, noT, true], 15);
  gives("rec", "(f, nu, nt, c) => { let a = f; if (c) a = nt; let [b] = [a]; if (!c) b = nu; return (b.u ?? 9) + b.r; }", [full, noU, noT, false], 13);
});

test("a widened let whose value has since become possibly empty is refused at its declaration, with a default that lowers", () => {
  const r = lower("held", "(h, mh, i, c) => { let a = h; if (c) a = mh; let b = a.k; if (!c) b = i; return b.v ?? 9; }");
  assert.equal(r.kernel, null, said(r).join(" / "));
  const first = r.diagnostics[0];
  assert.equal(first.code, "L003", said(r).join(" / "));
  assert.match(first.message, /but 'b' needs/);
  assert.match(first.tip ?? "", /a\.k \?\? <default>/);
  gives("held", "(h, mh, i, c) => { let a = h; if (c) a = mh; let b = a.k ?? i; if (!c) b = i; return b.v ?? 9; }", [{ k: { v: 1 }, n: 0 }, { n: 2 }, {}, true], 9);
  const p = lower("held", "(h, mh, i, c) => { let a = h; if (c) a = mh; let { k: b } = a; if (!c) b = i; return b.v ?? 9; }");
  assert.equal(p.kernel, null, said(p).join(" / "));
  assert.equal(p.diagnostics[0].code, "L003", said(p).join(" / "));
  assert.match(p.diagnostics[0].tip ?? "", /\?\? <default>/);
});
