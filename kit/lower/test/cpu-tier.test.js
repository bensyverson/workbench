// The CPU tier's needs and its refusals (project/2026-11-27-cpu-tier-draft.md, sections 1–3): what a lambda in a
// tier: "cpu" slot records, how needs sum through calls, and what a Bench slot says instead. The Dialect is the Page
// Layout one declared in kit/define/test/page-layout.js.
import { test } from "node:test";
import assert from "node:assert/strict";
import { lowerLayout } from "../../define/test/page-layout.js";
import { printKernel, verify } from "../../ir/index.js";
import { LOWER_CODES } from "../index.js";

const errors = (/** @type {any} */ low) => low.diagnostics.filter((/** @type {any} */ d) => d.severity === "error");
const codes = (/** @type {any} */ low) => errors(low).map((/** @type {any} */ d) => d.code);
const clean = (/** @type {any} */ low) => assert.deepEqual(errors(low).map((/** @type {any} */ d) => `${d.code} ${d.message}`), []);
const kernelOf = (/** @type {any} */ low, i = 0) => low.lambdas[i].result.kernel;
const helperOf = (/** @type {any} */ low, /** @type {string} */ n) => low.helpers.find((/** @type {any} */ h) => h.name === n).result.kernel;
/** A need's text in its kernel's source. @param {any} k @param {any} n */
const at = (k, n) => k.src.slice(n.span[0], n.span[1]);

test("loop: a while, a do…while and a for Bench cannot bound are each a recorded loop need, at the first one", () => {
  const w = lowerLayout({ breaks: "(items, width, tol) => { let k = 3; while (k > 0) { k = k - 1; } do { k = k + 1; } while (k < 2); return [k]; }" });
  clean(w);
  const k = kernelOf(w);
  assert.deepEqual(k.needs.map((/** @type {any} */ n) => n.need), ["loop"]);
  assert.match(at(k, k.needs[0]), /^while \(k > 0\)/);
  const f = lowerLayout({ breaks: "(items, width, tol) => { let s = 0; for (let i = items.length - 1; i >= 0; i--) { s = s + i; } return [s]; }" });
  clean(f);
  assert.match(at(kernelOf(f), kernelOf(f).needs[0]), /^for \(let i = items.length - 1/);
  assert.equal(kernelOf(f).tier, "cpu");
});

test("a counted for loop in a CPU slot is no need", () => {
  const low = lowerLayout({ breaks: "(items, width, tol) => { let s = 0; for (let i = 0; i < items.length; i++) { s = s + items[i].width; } return [s]; }" });
  clean(low);
  assert.deepEqual(kernelOf(low).needs, []);
});

test("recursion: a helper that calls itself, and every helper of a cycle, records it; a caller gets it via the helper", () => {
  const low = lowerLayout({
    breaks: "(items, width, tol) => [depth(width), ping(3)]",
    fns: {
      depth: "(n) => { if (n <= 0) return 0; return 1 + depth(n - 1); }",
      ping: "(n) => { if (n <= 0) return 0; return pong(n - 1); }",
      pong: "(n) => { if (n <= 0) return 1; return ping(n - 1); }",
    },
  });
  clean(low);
  const depth = helperOf(low, "depth");
  assert.deepEqual(depth.needs.map((/** @type {any} */ n) => n.need), ["recursion"]);
  assert.equal(at(depth, depth.needs[0]), "depth(n - 1)");
  for (const n of ["ping", "pong"]) assert.ok(helperOf(low, n).needs.some((/** @type {any} */ x) => x.need === "recursion"), `${n} is in the cycle`);
  const k = kernelOf(low);
  assert.deepEqual(k.needs.map((/** @type {any} */ n) => [n.need, n.via]), [["recursion", "depth"]]);
  assert.equal(at(k, k.needs[0]), "depth(width)");
});

test("heap: [] and push, an item store, pop, and a literal the lambda changes", () => {
  const low = lowerLayout({ breaks: "(items, width, tol) => { const xs = []; xs.push(width); const ys = [1, 2]; ys[0] = tol; const z = ys.pop(); return z != null ? [...xs, z] : xs; }" });
  clean(low);
  const k = kernelOf(low);
  assert.deepEqual(k.needs.map((/** @type {any} */ n) => n.need), ["heap"]);
  assert.equal(at(k, k.needs[0]), "[]");
  assert.deepEqual(verify(k, { tier: "cpu" }), []);
  assert.ok(verify(k).some((d) => d.code === "V013"), "the Bench profile refuses it");
});

test("needs sum through calls, each with the callee it came through, and printKernel shows them", () => {
  const low = lowerLayout({
    breaks: "(items, width, tol) => outer(width)",
    fns: { outer: "(n) => inner(n)", inner: "(n) => { const xs = []; let i = n; while (i > 0) { xs.push(i); i = i - 1; } return xs; }" },
  });
  clean(low);
  const k = kernelOf(low);
  assert.deepEqual(k.needs.map((/** @type {any} */ n) => [n.need, n.via]), [["heap", "outer"], ["loop", "outer"]]);
  assert.deepEqual(helperOf(low, "outer").needs.map((/** @type {any} */ n) => n.via), ["inner", "inner"]);
  assert.match(printKernel(k), /; needs: heap \(\d+\.\.\d+, via outer\), loop \(\d+\.\.\d+, via outer\)/);
});

test("an empty list's item type comes from its first push; a read before it is L003", () => {
  const ok = lowerLayout({ breaks: "(items, width, tol) => { const xs = []; xs.push(width); return xs; }" });
  clean(ok);
  const bad = lowerLayout({ breaks: "(items, width, tol) => { const xs = []; const n = xs.length; xs.push(n); return xs; }" });
  const d = errors(bad).find((/** @type {any} */ x) => x.code === "L003");
  assert.ok(d, JSON.stringify(codes(bad)));
  assert.match(d.message + d.tip, /first push/);
});

test("S101 in a Bench slot names the tier", () => {
  const low = lowerLayout({ measure: "(items) => { let k = 0; while (k < 3) { k = k + 1; } return k; }" });
  const d = errors(low).find((/** @type {any} */ x) => x.code === "S101");
  assert.ok(d, JSON.stringify(codes(low)));
  assert.match(d.message, /CPU-only/);
  assert.match(d.message, /Bench/);
});

test("L007 in a Bench slot names the tier: a for Bench cannot bound", () => {
  const low = lowerLayout({ measure: "(items) => { let s = 0; for (let i = items.length - 1; i >= 0; i--) { s = s + i; } return s; }" });
  const d = errors(low).find((/** @type {any} */ x) => x.code === "L007");
  assert.ok(d, JSON.stringify(codes(low)));
  assert.match(d.message, /CPU-only/);
});

test("L012 in a Bench slot names the tier: an empty list and an item store", () => {
  const low = lowerLayout({ measure: "(items) => { const xs = []; return 0; }" });
  const d = errors(low).find((/** @type {any} */ x) => x.code === "L012");
  assert.ok(d, JSON.stringify(codes(low)));
  assert.match(d.message, /CPU-only/);
  const store = lowerLayout({ measure: "(items) => { const xs = [1, 2]; xs[0] = 3; return xs[1] ?? 0; }" });
  assert.ok(errors(store).some((/** @type {any} */ x) => x.code === "L012" && /CPU-only/.test(x.message)), JSON.stringify(codes(store)));
});

test("L019: a Bench slot that reaches a CPU-only helper through calls, naming the chain and the first need", () => {
  assert.ok("L019" in LOWER_CODES && "L020" in LOWER_CODES);
  const low = lowerLayout({
    breaks: "(items, width, tol) => [score(width)]",
    measure: "(items) => score(items.length)",
    fns: { score: "(n) => rank(n) + 1", rank: "(n) => { if (n <= 0) return 0; return rank(n - 1); }" },
  });
  const ds = errors(low);
  assert.deepEqual(ds.map((/** @type {any} */ d) => d.code), ["L019"]);
  assert.match(ds[0].message, /`score` calls `rank`, which is CPU-only: `rank` calls itself \(line 1\)/);
  assert.match(ds[0].tip, /tier: "cpu"|CPU/);
  assert.equal(low.lambdas.find((/** @type {any} */ l) => l.ref.kind === "breaks")?.result.ok, true, "the CPU slot still lowers");
});

test("L019 for a helper a Bench slot shares with a CPU slot that passes it a growable list (the known cost of inference)", () => {
  const low = lowerLayout({
    breaks: "(items, width, tol) => { const xs = []; xs.push(width); return [total(xs)]; }",
    measure: "(items) => total([1, 2, 3])",
    fns: { total: "(xs) => { let s = 0; for (const x of xs) { s = s + x; } return s; }" },
  });
  const ds = errors(low);
  assert.deepEqual(ds.map((/** @type {any} */ d) => d.code), ["L019"]);
  assert.match(ds[0].message, /`total`, which is CPU-only/);
  assert.match(ds[0].message, /growable/);
});

test("without a CPU slot, a helper keeps Bench's codes at the helper (no L019)", () => {
  const low = lowerLayout({ measure: "(items) => rank(3)", fns: { rank: "(n) => { if (n <= 0) return 0; return rank(n - 1); }" } });
  assert.deepEqual(codes(low), ["L007"]);
});

test("L020: changing a list the slot handed in, with the tip to copy it first", () => {
  const low = lowerLayout({ breaks: "(items, width, tol) => { items.pop(); return [width]; }" });
  const d = errors(low).find((/** @type {any} */ x) => x.code === "L020");
  assert.ok(d, JSON.stringify(codes(low)));
  assert.match(d.tip, /\[\.\.\.items\]/);
  const copy = lowerLayout({ breaks: "(items, width, tol) => { const mine = [...items]; mine.pop(); return [width]; }" });
  clean(copy);
});

// A list is a reference in the CPU tier, so a loop over one is narrowed (`xs[i]` present) only where nothing in its
// body could shorten it under any name: a pop of anything, or a call handed a mutable list (the list, an alias, a
// struct holding it). A read-only list may be a view of a mutable one, so it is held to the same rule.
const DROP = { drop: "(ys) => { ys.pop(); return 0; }" };
const DROP_IN = { dropIn: "(h) => { h.l.pop(); return 0; }" };
const shortened = {
  "an alias handed to a helper": "{ const xs = [1, 2, 3]; xs.push(4); const b = xs; let s = 0; for (let i = 0; i < xs.length; i++) { drop(b); drop(b); const v = xs[i]; s = s + v; } return [s]; }",
  "a struct holding it handed to a helper": "{ const xs = [1, 2, 3]; xs.push(4); const h = { l: xs }; let s = 0; for (let i = 0; i < xs.length; i++) { dropIn(h); dropIn(h); const v = xs[i]; s = s + v; } return [s]; }",
  "an alias, with the read copied": "{ const xs = [1, 2, 3]; xs.push(4); const b = xs; let s = 0; for (let i = 0; i < xs.length; i++) { drop(b); drop(b); const v = xs[i]; const w = v; s = s + w; } return [s]; }",
  "an alias made in the body":"{ const xs = [1, 2, 3]; xs.push(4); let s = 0; for (let i = 0; i < xs.length; i++) { const b = xs; drop(b); drop(b); const v = xs[i]; s = s + v; } return [s]; }",
};

for (const [what, body] of Object.entries(shortened)) {
  test(`a loop over a mutable list is not narrowed when its body shortens it through ${what}`, () => {
    const low = lowerLayout({ breaks: `(items, width, tol) => ${body}`, fns: body.includes("dropIn") ? DROP_IN : DROP });
    assert.deepEqual(codes(low), ["L003"], "the read is possibly empty");
    const kept = lowerLayout({ breaks: `(items, width, tol) => ${body.replace("const v = xs[i];", "const v = xs[i] ?? 0;")}`, fns: body.includes("dropIn") ? DROP_IN : DROP });
    clean(kept);
  });
}

test("a loop over a read-only list is not narrowed when its body shortens the mutable list it is a view of", () => {
  const low = lowerLayout({
    breaks: "(items, width, tol) => { const xs = [1, 2, 3]; xs.push(4); const ys = [7, 8]; return [look(xs, xs), look([...ys], xs)]; }",
    fns: { look: "(r, w) => { let s = 0; for (let i = 0; i < r.length; i++) { w.pop(); w.pop(); const v = r[i]; s = s + v; } return s; }" },
  });
  assert.deepEqual(codes(low), ["L003"]);
});

test("a kernel's effects include those inside a while or do…while body, as the verifier counts them (V008)", () => {
  for (const loop of ["while (k < 3) { s = s + twice(k); k = k + 1; }", "do { s = s + twice(k); k = k + 1; } while (k < 3);"]) {
    const low = lowerLayout({ breaks: `(items, width, tol) => { let k = 0; let s = 0; ${loop} return [s]; }`, fns: { twice: "(n) => n * 2" } });
    clean(low);
    const k = kernelOf(low);
    assert.deepEqual(k.effects, ["call twice"], loop);
    assert.deepEqual(verify(k, { tier: "cpu" }), []);
  }
});

test("a loop over a mutable list stays narrowed when nothing in its body can shorten it", () => {
  const low = lowerLayout({ breaks: "(items, width, tol) => { const xs = [1, 2, 3]; xs.push(4); const n = [width]; let s = 0; for (let i = 0; i < xs.length; i++) { s = s + rank(n.length) + rank(i); const v = xs[i]; s = s + v; } return [s]; }", fns: { rank: "(k) => k + 1" } });
  clean(low);
});
