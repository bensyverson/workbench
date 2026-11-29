// The CPU tier's stage 1 through the Definition API (project/2026-11-27-cpu-tier-draft.md): a slot that declares
// tier: "cpu", Knuth–Plass's breaker lowered in it and run by the interpreter and the emitted JS against the plain-JS
// probe, and D035 for a CPU-tier slot a GLSL target would take.
import { test } from "node:test";
import assert from "node:assert/strict";
import { defineDialect, exact, tolerance, DEFINE_CODES } from "../index.js";
import { run } from "../../interp/index.js";
import { emitKernel, emitHelpers, instantiate } from "../../emit/js/index.js";
import { pageLayout, lowerLayout, probe, paragraph, words } from "./page-layout.js";

const errors = (/** @type {any} */ low) => low.diagnostics.filter((/** @type {any} */ d) => d.severity === "error");

/** The breaks lambda's kernel and every helper kernel, from one lowering. */
function breaker() {
  const low = lowerLayout({ breaks: "(items, width, tol) => breakLines(items, width, tol)" });
  assert.deepEqual(errors(low).map((/** @type {any} */ d) => `${d.code} ${d.message}`), []);
  const kernel = /** @type {import("../../ir/ir.js").Kernel} */ (low.lambdas[0].result.kernel);
  const helpers = Object.fromEntries(low.helpers.filter((/** @type {any} */ h) => h.kind === "fn" && h.result.kernel).map((/** @type {any} */ h) => [h.name, h.result.kernel]));
  return { kernel, helpers };
}

const PARAGRAPHS = [
  { items: paragraph(words(1, 30), 3), width: 60, tol: 3 },
  { items: paragraph(words(2, 60), 3), width: 45, tol: 2 },
  { items: paragraph(words(3, 12), 2), width: 25, tol: 10 },
  { items: paragraph(words(4, 90), 3), width: 80, tol: 1.5 },
  { items: paragraph([40, 40, 40], 2), width: 30, tol: 1 },
];

test("breakLines lowers in a tier: \"cpu\" slot, and its kernel records loop and heap through the helper", () => {
  const { kernel, helpers } = breaker();
  assert.equal(kernel.tier, "cpu");
  assert.deepEqual(kernel.needs.map((/** @type {any} */ n) => [n.need, n.via]), [["heap", "breakLines"], ["loop", "breakLines"]]);
  assert.deepEqual(helpers.breakLines.needs.map((/** @type {any} */ n) => n.need).sort(), ["heap", "loop"]);
  assert.deepEqual(helpers.isBreak.needs, [], "a helper with no CPU-only feature stays needless, though a CPU slot reaches it");
});

test("breakLines gives the probe's breaks on several paragraphs, in the interpreter and in emitted JS", () => {
  const { kernel, helpers } = breaker();
  const scope = emitHelpers(Object.values(helpers).map((k) => emitKernel(k)));
  const fn = instantiate(emitKernel(kernel), scope);
  let some = 0;
  for (const p of PARAGRAPHS) {
    const want = probe(p.items, p.width, p.tol);
    some += want.length;
    assert.deepEqual(run(kernel, [p.items, p.width, p.tol], { helpers, globals: { Math } }), want, "interpreter");
    assert.deepEqual(fn(p.items, p.width, p.tol), want, "emitted JS");
  }
  assert.ok(some > 10, "the paragraphs break into lines");
  assert.deepEqual(probe(PARAGRAPHS[4].items, 30, 1), [], "a paragraph no set of breaks fits gives []");
});

test("a Bench slot's lambda keeps needs [] and no tier", () => {
  const low = lowerLayout({ measure: "(items) => items.length" });
  assert.deepEqual(errors(low), []);
  const k = /** @type {import("../../ir/ir.js").Kernel} */ (low.lambdas[0].result.kernel);
  assert.deepEqual(k.needs, []);
  assert.equal(k.tier, undefined);
});

test("D035: tier \"cpu\" on a slot whose space a GLSL target takes", () => {
  assert.ok("D035" in DEFINE_CODES);
  const bad = () => pageLayout({ spaces: { pixel: { pure: true } }, targets: { glsl: { accepts: ["pixel"], compare: tolerance(1e-3) } }, slots: { shade: { params: ["f64"], returns: "f64", space: "pixel", tier: "cpu" } } });
  assert.throws(bad, (/** @type {any} */ e) => e.diagnostics?.some((/** @type {any} */ p) => p.code === "D035" && /glsl/.test(p.message) && /shade/.test(p.message)));
  // the same slot in Bench, and a CPU slot in a space GLSL does not take, are fine
  pageLayout({ spaces: { pixel: { pure: true } }, targets: { glsl: { accepts: ["pixel"], compare: tolerance(1e-3) } }, slots: { shade: { params: ["f64"], returns: "f64", space: "pixel" } } });
  pageLayout({ spaces: { pixel: { pure: true } }, targets: { glsl: { accepts: ["pixel"], compare: tolerance(1e-3) } } });
});

test("a tier other than bench or cpu is D011", () => {
  const def = { name: "t", numberType: "f64", text: () => "", spaces: { s: { pure: true } }, targets: { js: { accepts: "*", compare: exact() } }, slots: { k: { params: [], returns: "f64", space: "s", tier: "gpu" } } };
  assert.throws(() => defineDialect(/** @type {any} */ (def)), (/** @type {any} */ e) => e.diagnostics?.some((/** @type {any} */ p) => p.code === "D011" && /tier/.test(p.message)));
  defineDialect(/** @type {any} */ ({ ...def, slots: { k: { params: [], returns: "f64", space: "s", tier: "bench" } } }));
});
