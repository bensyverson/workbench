// Lists inside lists and inside records in the CPU tier (project/2026-12-01-strings-design-draft.md, probes 5, 6, 9):
// an empty list pushed with no item type to take, an aliased push, a string literal's item type, and the arena cases
// run in the interpreter and in emitted JS. Neutral names (nodes, items); `npm test` verifies every lowering.
import { test } from "node:test";
import assert from "node:assert/strict";
import { lowerLayout } from "../../define/test/page-layout.js";
import { run } from "../../interp/index.js";
import { emitKernel, emitHelpers, instantiate } from "../../emit/js/index.js";

const errors = (/** @type {any} */ low) => low.diagnostics.filter((/** @type {any} */ d) => d.severity === "error");
const codes = (/** @type {any} */ low) => errors(low).map((/** @type {any} */ d) => d.code);
const shown = (/** @type {any} */ low) => errors(low).map((/** @type {any} */ d) => `${d.code} ${d.message}`);

/**
 * Lowers a `breaks` body that returns a list of numbers, with optional helper sources; returns what the interpreter
 * and the emitted JS give, and asserts they agree.
 */
function both(/** @type {string} */ body, /** @type {any[]} */ args = /** @type {any[]} */ ([[], 10, 1]), /** @type {Record<string, string>} */ fns = {}) {
  const low = lowerLayout({ breaks: `(items, width, tol) => { ${body} }`, fns });
  assert.deepEqual(shown(low), []);
  const kernel = /** @type {import("../../ir/ir.js").Kernel} */ (low.lambdas[0].result.kernel);
  const helpers = Object.fromEntries(low.helpers.filter((/** @type {any} */ h) => h.kind === "fn" && h.result.kernel).map((/** @type {any} */ h) => [h.name, h.result.kernel]));
  const scope = emitHelpers(Object.values(helpers).map((k) => emitKernel(k)));
  const viaInterp = run(kernel, args, { helpers, globals: { Math } });
  const viaJs = instantiate(emitKernel(kernel), scope)(...args);
  assert.deepEqual(viaJs, viaInterp, "the emitted JS agrees with the interpreter");
  return viaInterp;
}

test("an empty list pushed first onto a list is one L003 naming it, not a V002 from the verifier", () => {
  for (const body of ["const g = []; g.push([]); return [g.length];", "const g = []; g.push({ kids: [] }); return [g.length];", "const g = []; g.push({ kids: [] }); g.push({ kids: [] }); return [g.length];"]) {
    const low = lowerLayout({ breaks: `(items, width, tol) => { ${body} }` });
    assert.deepEqual(codes(low), ["L003"], body);
    assert.match(errors(low)[0].message, /empty list/, body);
    assert.match(errors(low)[0].tip, /item/, body);
  }
});

test("an empty list pushed after the list has its item type takes that type, as a list and as a record field", () => {
  assert.deepEqual(both("const r = []; r.push(4); const g = []; g.push(r); g.push([]); g.push([]); return [g.length];"), [3]);
  assert.deepEqual(both("const a = []; a.push(4); const nodes = []; nodes.push({ kind: 1, kids: a }); nodes.push({ kind: 2, kids: [] }); const n = nodes[1]; return [nodes.length, n != null ? n.kind : -1];"), [2, 2]);
});

test("a push through an alias of a list item changes the item, in the interpreter and in emitted JS", () => {
  assert.deepEqual(both("const r = []; r.push(1); const g = []; g.push(r); const q = g[0]; if (q != null) q.push(2); return [r.length, g.length];"), [2, 1]);
  assert.deepEqual(both("const r = []; r.push(1); const g = []; g.push(r); g.push([]); const q = g[1]; if (q != null) { q.push(5); q.push(6); } const p = g[1]; return [p != null ? p.length : -1, r.length];"), [2, 1]);
  assert.deepEqual(both("const r = []; r.push(1); const g = []; g.push(r); const q = g[0]; if (q == null) return [-1]; q.push(2); return [r.length];"), [2]);
});

test("a push through an alias of a whole list, and a list field, change the one list", () => {
  assert.deepEqual(both("const r = []; r.push(1); const s = r; s.push(2); return [r.length, s.length];"), [2, 2]);
  assert.deepEqual(both("const a = []; a.push(1); const nodes = []; nodes.push({ kind: 1, kids: a }); const n = nodes[0]; if (n != null) n.kids.push(9); return [a.length];"), [2]);
});

test("a string literal pushed first types the list str, so another literal can follow", () => {
  const low = lowerLayout({ breaks: "(items, width, tol) => { const ks = []; ks.push(\"a\"); ks.push(\"b\"); return [ks.length]; }" });
  assert.deepEqual(shown(low), []);
  assert.deepEqual(both("const ks = []; ks.push(\"a\"); ks.push(\"b\"); ks.push(\"a\" + \"c\"); return [ks.length];"), [3]);
});

test("arena cases: push a record, pop, store a whole record, recursion by index; interpreter and emitted JS agree", () => {
  const ARENA = { sum: "(nodes, idx) => { const n = nodes[idx]; if (n == null) return 0; return n.val + sum(nodes, n.left) + sum(nodes, n.right); }" };
  // a tree of three nodes held by index (-1 is no child), then one node replaced whole
  const build = "const nodes = []; nodes.push({ val: 1, left: 1, right: 2 }); nodes.push({ val: 10, left: -1, right: -1 }); nodes.push({ val: 100, left: -1, right: -1 });";
  assert.deepEqual(both(`${build} return [sum(nodes, 0), nodes.length];`, undefined, ARENA), [111, 3]);
  assert.deepEqual(both(`${build} nodes[1] = { val: 20, left: -1, right: -1 }; return [sum(nodes, 0)];`, undefined, ARENA), [121]);
  assert.deepEqual(both(`${build} const last = nodes.pop(); return [last != null ? last.val : -1, nodes.length, sum(nodes, 0)];`, undefined, ARENA), [100, 2, 11]);
  assert.deepEqual(both(`${build} const n = nodes[0]; if (n != null) nodes[0] = { val: n.val + 5, left: n.left, right: n.right }; return [sum(nodes, 0)];`, undefined, ARENA), [116]);
  assert.deepEqual(both(`${build} const e = nodes.pop(); const f = nodes.pop(); const g = nodes.pop(); const h = nodes.pop(); return [nodes.length, h == null ? 1 : 0, g != null ? g.val : -1, sum(nodes, 0)];`, undefined, ARENA), [0, 1, 1, 0]);
});

test("arena cases: the cell and the depth traps", () => {
  const low = lowerLayout({ breaks: "(items, width, tol) => { const xs = []; for (let i = 0; i < width; i++) xs.push({ v: i }); return [xs.length]; }" });
  assert.deepEqual(shown(low), []);
  const kernel = /** @type {import("../../ir/ir.js").Kernel} */ (low.lambdas[0].result.kernel);
  assert.throws(() => run(kernel, [[], 50, 1], { maxCells: 10 }), (/** @type {any} */ e) => e.trap?.kind === "cells");
  const deep = lowerLayout({ breaks: "(items, width, tol) => [down(width)]", fns: { down: "(n) => { if (n <= 0) return 0; return 1 + down(n - 1); }" } });
  assert.deepEqual(shown(deep), []);
  const dk = /** @type {import("../../ir/ir.js").Kernel} */ (deep.lambdas[0].result.kernel);
  const helpers = Object.fromEntries(deep.helpers.filter((/** @type {any} */ h) => h.kind === "fn" && h.result.kernel).map((/** @type {any} */ h) => [h.name, h.result.kernel]));
  assert.throws(() => run(dk, [[], 10000, 1], { helpers }), (/** @type {any} */ e) => e.trap?.kind === "depth");
  assert.deepEqual(run(dk, [[], 100, 1], { helpers }), [100]);
});
