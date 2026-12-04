// Records that differ only in optional keys join into one record, which is a member of no union of the two. Where a
// union of them is expected, the choice is typed as that union instead, so each record stays a member; a choice made
// where nothing expects the union (a let, a helper's returns) is refused with a fix that lowers. The Environment is a
// surveyed optics element's, no founding workbench's.
import { test } from "node:test";
import assert from "node:assert/strict";
import { lowerProgram } from "../index.js";
import { run } from "../../interp/index.js";
import { emitKernel, emitHelpers, instantiate } from "../../emit/js/index.js";
import { verify } from "../../ir/verify.js";

/** @import { Type, Kernel } from "../../ir/ir.js" */
/** @import { Environment, SlotDecl } from "../environment.js" */

/** @type {Type} */
const A = { struct: { r: "f64", t: "f64", u: "f64" }, optional: ["t"] };
/** @type {Type} */
const B = { struct: { r: "f64", t: "f64", u: "f64" }, optional: ["u"] };
/** @type {Type} */
const U = { union: [A, B] };

/** @param {Type[]} params @param {Type} returns @returns {SlotDecl} */
const pure = (params, returns) => ({ params, returns, space: "calc", forbid: [] });

/** @type {Record<string, SlotDecl>} */
const SLOTS = {
  one: pure([A, B, "bool"], U),
  maybe: pure([A, B, "bool"], { opt: U }),
  many: pure([A, B, "bool"], { list: U, max: 3 }),
  held: pure([A, B, "bool"], { struct: { pick: U } }),
  or: pure([{ opt: A }, B, "bool"], U),
};

/** @type {Environment} */
const optics = {
  name: "optics",
  objects: {},
  queries: [],
  globals: {},
  slot: ({ kind }) => (kind === "helper" ? { params: [], inferParams: true, returns: "infer", space: "calc", forbid: [] } : SLOTS[kind]),
};

/** @param {string} kind @param {string} src @param {Record<string, string>} [helpers] */
const lower = (kind, src, helpers = {}) => lowerProgram(optics, [{ src, slot: { id: `s.${kind}`, kind, on: "s" } }], Object.entries(helpers).map(([name, h]) => ({ name, kind: /** @type {const} */ ("fn"), src: h })));

const a = { r: 1, u: 2 };
const b = { r: 3, t: 4 };

/** @param {string} kind @param {string} src @param {Array<[unknown[], unknown]>} cases @param {Record<string, string>} [helpers] */
function runs(kind, src, cases, helpers = {}) {
  const p = lower(kind, src, helpers);
  const all = [p.results[0], ...p.helpers.map((h) => h.result)];
  assert.deepEqual(all.flatMap((r) => r.diagnostics.map((d) => `${d.code} ${d.message}`)), [], src);
  const kernels = all.map((r) => /** @type {Kernel} */ (r.kernel));
  assert.deepEqual(kernels.flatMap((k) => verify(k).map((d) => `${k.name}: ${d.code} ${d.message}`)), [], src);
  const [main, ...rest] = kernels;
  const env = { helpers: Object.fromEntries(p.helpers.map((h, i) => [h.name, rest[i]])) };
  for (const [inputs, want] of cases) {
    assert.deepEqual(run(main, structuredClone(inputs), env), want, `interpreter: ${src}`);
    assert.deepEqual(instantiate(emitKernel(main), emitHelpers(rest.map((k) => emitKernel(k))))(...structuredClone(inputs)), want, `emitted: ${src}`);
  }
}

test("a ternary where the union is expected keeps each record a member of it", () => {
  runs("one", "(a, b, c) => c ? a : b", [[[a, b, true], a], [[a, b, false], b]]);
  runs("one", "(a, b, c) => { return c ? b : a; }", [[[a, b, true], b]]);
  runs("maybe", "(a, b, c) => c ? a : b", [[[a, b, false], b]]);
  runs("maybe", "(a, b, c) => c ? a : (c ? b : null)", [[[a, b, false], null]]);
  runs("held", "(a, b, c) => ({ pick: c ? a : b })", [[[a, b, false], { pick: b }]]);
  runs("or", "(a, b, c) => a ?? b", [[[a, b, true], a], [[null, b, true], b]]);
});

test("a ternary as an item where a list of the union is expected keeps each record a member", () => {
  runs("many", "(a, b, c) => [c ? a : b]", [[[a, b, false], [b]]]);
  runs("many", "(a, b, c) => [a, c ? a : b]", [[[a, b, false], [a, b]]]);
  runs("many", "(a, b, c) => [...[a], c ? b : a]", [[[a, b, true], [a, b]]]);
});

test("a `??` around a choice, where the union is expected, keeps each record a member", () => {
  runs("or", "(a, b, c) => a ?? (c ? (a ?? b) : b)", [[[null, b, false], b]]);
  runs("maybe", "(a, b, c) => (c ? a : null) ?? (c ? (c ? b : null) : b)", [[[a, b, false], b], [[a, b, true], a]]);
  runs("or", "(a, b, c) => (c ? a : null) ?? (c ? a : null) ?? b", [[[a, b, true], a], [[a, b, false], b]]);
});

test("a list holding a helper's choice beside a member is refused with the same fix", () => {
  for (const src of ["(a, b, c) => [a, pick(a, b, c)]", "(a, b, c) => [...[a], pick(a, b, c)]"]) {
    const r = lower("many", src, { pick: "(a, b, c) => { if (c) return a; return b; }" }).results[0];
    assert.equal(r.kernel, null, src);
    assert.deepEqual(r.diagnostics.map((d) => d.code), ["L003"], src);
    assert.match(r.diagnostics[0].tip ?? "", /<test> \? <first record> : <second record>/, src);
  }
});

test("a choice a let or a helper made first is refused with a fix that lowers", () => {
  for (const [kind, src, helpers] of /** @type {Array<[string, string, Record<string, string>]>} */ ([
    ["one", "(a, b, c) => { const x = c ? a : b; return x; }", {}],
    ["one", "(a, b, c) => { let x = c ? a : b; return x; }", {}],
    ["one", "(a, b, c) => { let x = a; if (c) x = b; return x; }", {}],
    ["one", "(a, b, c) => pick(a, b, c)", { pick: "(a, b, c) => { if (c) return a; return b; }" }],
    ["many", "(a, b, c) => { const xs = [c ? a : b]; return xs; }", {}],
  ])) {
    const r = lower(kind, src, helpers).results[0];
    assert.equal(r.kernel, null, src);
    assert.deepEqual(r.diagnostics.map((d) => d.code), ["L003"], src);
    assert.match(r.diagnostics[0].tip ?? "", /<test> \? <first record> : <second record>.*if \(<test>\) \{ return <first record>; \} return <second record>;/, src);
  }
  // The two fixes the tip names.
  runs("one", "(a, b, c) => { if (c) { return a; } return b; }", [[[a, b, false], b]]);
  runs("many", "(a, b, c) => { return [c ? a : b]; }", [[[a, b, true], [a]]]);
});

test("a union's other mismatches keep their own tip", () => {
  const r = lower("one", "(a, b, c) => ({ r: 1 })").results[0];
  assert.equal(r.kernel, null);
  assert.doesNotMatch(r.diagnostics.map((d) => d.tip).join(" "), /<first record>/);
});

test("a helper handed the union at one call and a ternary of its records at another takes the union, in either order", () => {
  /** @type {Environment} */
  const passing = { ...optics, slot: (s) => (s.kind === "pass" ? pure([U, A, B, "bool"], U) : optics.slot(s)) };
  for (const src of ["(u, a, b, c) => { if (c) return h(u); return h(c ? a : b); }", "(u, a, b, c) => { if (!c) return h(c ? a : b); return h(u); }"]) {
    const p = lowerProgram(passing, [{ src, slot: { id: "s.pass", kind: "pass", on: "s" } }], [{ name: "h", kind: "fn", src: "(v) => v" }]);
    const all = [p.results[0], p.helpers[0].result];
    assert.deepEqual(all.flatMap((r) => r.diagnostics.map((d) => `${d.code} ${d.message}`)), [], src);
    assert.deepEqual(all.flatMap((r) => verify(/** @type {Kernel} */ (r.kernel)).map((d) => d.message)), [], src);
    assert.deepEqual(run(/** @type {Kernel} */ (p.results[0].kernel), [b, a, b, false], { helpers: { h: /** @type {Kernel} */ (p.helpers[0].result.kernel) } }), b, src);
  }
});
