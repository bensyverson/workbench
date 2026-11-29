// The CPU tier's budgets, differentially (project/2026-11-27-cpu-tier-draft.md, section 5): the interpreter and the
// emitted JS count steps, depth and cells in the language's units, trap at the same point with the same kind and
// span, and agree on the step and cell counts when a call succeeds.
import { test } from "node:test";
import assert from "node:assert/strict";
import { run } from "../../../interp/index.js";
import { emitKernel, emitHelpers, instantiate, withBudget, usage } from "../index.js";
import { lowerLayout, paragraph, words } from "../../../define/test/page-layout.js";

/** Lowers a breaks lambda (and helper units) and makes both runners. @param {string} breaks @param {Record<string, string>} [fns] */
function both(breaks, fns = {}) {
  const low = lowerLayout({ breaks, fns });
  const errs = low.diagnostics.filter((/** @type {any} */ d) => d.severity === "error");
  assert.deepEqual(errs.map((/** @type {any} */ d) => `${d.code} ${d.message}`), []);
  const kernel = /** @type {import("../../../ir/ir.js").Kernel} */ (low.lambdas[0].result.kernel);
  const helpers = Object.fromEntries(low.helpers.filter((/** @type {any} */ h) => h.kind === "fn" && h.result.kernel).map((/** @type {any} */ h) => [h.name, h.result.kernel]));
  const fn = instantiate(emitKernel(kernel), emitHelpers(Object.values(helpers).map((k) => emitKernel(k))));
  return {
    /** @param {any[]} args @param {{ steps?: number, depth?: number, cells?: number }} [limits] */
    interp: (args, limits = {}) => {
      const meter = { steps: 0, cells: 0 };
      const value = run(kernel, args, { helpers, globals: { Math }, meter, ...(limits.steps ? { maxSteps: limits.steps } : {}), ...(limits.depth ? { maxDepth: limits.depth } : {}), ...(limits.cells ? { maxCells: limits.cells } : {}) });
      return { value, steps: meter.steps, cells: meter.cells };
    },
    /** @param {any[]} args @param {{ steps?: number, depth?: number, cells?: number }} [limits] */
    js: (args, limits = {}) => {
      const value = withBudget(limits, () => fn(...args));
      const u = usage();
      return { value, steps: u.steps, cells: u.cells };
    },
  };
}

/** The trap a call threw, or a failure. @param {() => unknown} f */
function trapOf(f) {
  try { f(); } catch (e) {
    const t = /** @type {any} */ (e).trap;
    assert.ok(t, `threw without a trap: ${/** @type {Error} */ (e).message}`);
    return t;
  }
  assert.fail("did not trap");
}

const ARGS = [paragraph([3, 4], 1), 20, 2];

test("steps: a runaway while traps at the same loop in both, kind steps", () => {
  const b = both("(items, width, tol) => { let k = 0; while (k >= 0) { k = k + 1; } return [k]; }");
  const a = trapOf(() => b.interp(ARGS, { steps: 500 }));
  const j = trapOf(() => b.js(ARGS, { steps: 500 }));
  assert.equal(a.kind, "steps");
  assert.deepEqual(j, a);
  assert.equal(typeof a.line, "number");
});

test("depth: a runaway recursion traps at the same call in both, kind depth", () => {
  const b = both("(items, width, tol) => [down(width)]", { down: "(n) => { return 1 + down(n + 1); }" });
  const a = trapOf(() => b.interp(ARGS, { depth: 40 }));
  const j = trapOf(() => b.js(ARGS, { depth: 40 }));
  assert.equal(a.kind, "depth");
  assert.equal(a.kernel, "down");
  assert.deepEqual(j, a);
});

test("cells: a list that grows past the budget traps at the same push in both, kind cells", () => {
  const b = both("(items, width, tol) => { const xs = []; let k = 0; while (k < 1000) { xs.push(k); k = k + 1; } return [xs.length]; }");
  const a = trapOf(() => b.interp(ARGS, { cells: 100 }));
  const j = trapOf(() => b.js(ARGS, { cells: 100 }));
  assert.equal(a.kind, "cells");
  assert.deepEqual(j, a);
});

test("index: an item store outside the list traps in both, kind index", () => {
  const b = both("(items, width, tol) => { const xs = [1, 2]; xs[width] = 3; return xs; }");
  const a = trapOf(() => b.interp(ARGS));
  const j = trapOf(() => b.js(ARGS));
  assert.equal(a.kind, "index");
  assert.deepEqual(j, a);
  assert.deepEqual(b.interp([ARGS[0], 1, 2]).value, [1, 3], "an index inside the list stores");
});

test("capacity: a growable list returned where the slot declares a max traps at the boundary in both", () => {
  const b = both("(items, width, tol) => { const xs = []; let k = 0; while (k < width) { xs.push(k); k = k + 1; } return xs; }");
  assert.deepEqual(b.interp([ARGS[0], 3, 0]).value, [0, 1, 2]);
  const a = trapOf(() => b.interp([ARGS[0], 300, 0]));
  const j = trapOf(() => b.js([ARGS[0], 300, 0]));
  assert.equal(a.kind, "capacity");
  assert.deepEqual(j, a);
});

test("on success the step and cell counts agree, for breakLines over several paragraphs", () => {
  const b = both("(items, width, tol) => breakLines(items, width, tol)");
  for (const [seed, n, width] of [[1, 30, 60], [2, 50, 40], [5, 8, 20]]) {
    const args = [paragraph(words(seed, n), 3), width, 3];
    const a = b.interp(args), j = b.js(args);
    assert.deepEqual(j, a);
    assert.ok(a.steps > n && a.cells > n, "both counted");
  }
});

test("a trap's line agrees in both whatever ends the source's lines (\\n, \\r\\n, \\r, U+2028)", () => {
  for (const nl of ["\n", "\r\n", "\r", " "]) {
    const b = both(`(items, width, tol) => {${nl}  let k = 0;${nl}  while (k >= 0) {${nl}    k = k + 1;${nl}  }${nl}  return [k];${nl}}`);
    const a = trapOf(() => b.interp(ARGS, { steps: 50 }));
    assert.equal(a.line, 3, JSON.stringify(nl));
    assert.deepEqual(trapOf(() => b.js(ARGS, { steps: 50 })), a);
  }
});

test("a local declared in a while body with a name the emitted code owns ($step, $arr) is renamed, as in a for body", () => {
  for (const loop of ["let k = 0; while (k < 3) { BODY k = k + 1; }", "for (let k = 0; k < 3; k++) { BODY }"]) {
    const b = both(`(items, width, tol) => { let s = 0; ${loop.replace("BODY", "const $step = k * 2; const $arr = [1]; s = s + $step + $arr[0];")} return [s]; }`);
    assert.deepEqual(b.js(ARGS), b.interp(ARGS), loop);
    assert.deepEqual(b.interp(ARGS).value, [9]);
  }
});

test("each entry call starts its counts afresh", () => {
  const b = both("(items, width, tol) => { const xs = []; let k = 0; while (k < width) { xs.push(k); k = k + 1; } return xs; }");
  const first = b.js([ARGS[0], 50, 0], { cells: 60 });
  const second = b.js([ARGS[0], 50, 0], { cells: 60 });
  assert.deepEqual(second, first);
});
