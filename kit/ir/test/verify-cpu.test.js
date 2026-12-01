// The verifier's two profiles (project/2026-11-27-cpu-tier-draft.md, "The IR, the interpreter and the JS backend"):
// Bench, the default, refuses the CPU tier's nodes and types; verify(kernel, { tier: "cpu" }) takes them, and holds
// a kernel to recording the needs its own body uses. Also the trap's one shape (trapError).
import { test } from "node:test";
import assert from "node:assert/strict";
import { verify, trapError, GROWABLE_MAX, showType, assignable, strictJoin } from "../index.js";
import { lowerLayout } from "../../define/test/page-layout.js";

const kernelOf = (/** @type {string} */ breaks) => {
  const low = lowerLayout({ breaks });
  assert.deepEqual(low.diagnostics.filter((/** @type {any} */ d) => d.severity === "error"), []);
  return /** @type {import("../ir.js").Kernel} */ (structuredClone(low.lambdas[0].result.kernel));
};
const vcodes = (/** @type {any} */ k, /** @type {any} */ o = {}) => verify(k, o).map((d) => d.code);

test("a while is V009 in the Bench profile and clean in the CPU profile", () => {
  const k = kernelOf("(items, width, tol) => { let k = 3; while (k > 0) { k = k - 1; } return [k]; }");
  assert.deepEqual(vcodes(k, { tier: "cpu" }), []);
  assert.ok(vcodes(k).includes("V009"));
});

test("a CPU kernel that uses a loop or the heap it does not record is V013", () => {
  const loop = kernelOf("(items, width, tol) => { let k = 3; while (k > 0) { k = k - 1; } return [k]; }");
  loop.needs = [];
  assert.ok(verify(loop, { tier: "cpu" }).some((d) => d.code === "V013" && /loop/.test(d.message)));
  const heap = kernelOf("(items, width, tol) => { const xs = []; xs.push(width); return xs; }");
  heap.needs = [];
  assert.ok(verify(heap, { tier: "cpu" }).some((d) => d.code === "V013" && /heap/.test(d.message)));
});

test("a need the tier does not have yet (fnref) is V013 in the CPU profile too; text is built (verify-text.test.js)", () => {
  const k = kernelOf("(items, width, tol) => [width]");
  k.needs = [{ need: "fnref", span: k.span }];
  assert.ok(vcodes(k, { tier: "cpu" }).includes("V013"));
  k.needs = [{ need: "text", span: k.span }];
  assert.ok(!vcodes(k, { tier: "cpu" }).includes("V013"));
});

test("growable list types: shown, joined and assigned by the draft's rules", () => {
  const mut = { list: "f64", max: GROWABLE_MAX, grow: true, mut: true };
  const ro = { list: "f64", max: GROWABLE_MAX, grow: true };
  const eight = { list: "f64", max: 8 };
  assert.equal(showType(/** @type {any} */ (mut)), "[f64; growable, mutable]");
  assert.deepEqual(strictJoin(/** @type {any} */ (mut), /** @type {any} */ (eight)), ro, "a growable and a max-8 list join growable and read-only");
  assert.deepEqual(strictJoin(/** @type {any} */ (mut), /** @type {any} */ (mut)), mut);
  assert.equal(strictJoin(/** @type {any} */ (eight), /** @type {any} */ ({ list: "f64", max: 3 })), null, "Bench lists still join only when identical");
  assert.ok(assignable(/** @type {any} */ (mut), /** @type {any} */ (ro)));
  assert.ok(!assignable(/** @type {any} */ (ro), /** @type {any} */ (mut)), "a read-only list is not a mutable one");
  assert.ok(!assignable(/** @type {any} */ (mut), /** @type {any} */ (eight)), "a growable list needs a capacity check to fit a max");
});

test("a loop narrowed over a growable list is refused when a call in its body is handed a mutable alias of it", () => {
  const k = kernelOf("(items, width, tol) => { const xs = [1, 2, 3]; xs.push(4); const b = xs; let s = 0; for (let i = 0; i < xs.length; i++) { s = s + xs[i]; } return [s]; }");
  assert.deepEqual(vcodes(k, { tier: "cpu" }), [], "narrowed while nothing shortens it");
  const loop = /** @type {any} */ (k.body.find((s) => s.k === "for"));
  const b = /** @type {any} */ (k.locals.find((l) => l.name === "b"));
  loop.body.unshift({ k: "do", value: { k: "helper", name: "drop", args: [{ k: "local", name: "b", t: b.t, span: loop.span }], effects: [], t: "f64", span: loop.span }, effects: ["call drop"], span: loop.span });
  k.effects = ["call drop", ...k.effects];
  assert.ok(vcodes(k, { tier: "cpu" }).includes("V002"), JSON.stringify(verify(k, { tier: "cpu" })));
});

test("a trap is an Error carrying { kind, span, kernel, line }, its message naming the budget", () => {
  const e = trapError("steps", [3, 8], "k", 2, 500);
  assert.ok(e instanceof Error);
  assert.deepEqual(/** @type {any} */ (e).trap, { kind: "steps", span: [3, 8], kernel: "k", line: 2 });
  assert.match(e.message, /step budget \(500\)/);
});
