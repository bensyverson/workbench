// Which Library units a program reaches: a name a source binds itself (a parameter, a local) is not a read of the
// Library unit of that name. The text scan that picked units used to count it, so an uncalled unit was lowered and
// refused L014 (leaf `u7FIlc`, the `at` parameter).
import { test } from "node:test";
import assert from "node:assert/strict";
import { pageLayout, lowerLayout } from "./page-layout.js";

const names = (/** @type {string[]} */ srcs) => pageLayout().libraryFor(srcs).map((/** @type {any} */ u) => u.name);

test("a parameter named like a Library unit does not pull the unit in", () => {
  assert.deepEqual(names(["(xs, at) => xs + at"]), []);
});

test("a local, a loop variable and a callback parameter named like a unit do not pull it in", () => {
  assert.deepEqual(names(["(xs) => { const at = 1; return xs + at; }"]), []);
  assert.deepEqual(names(["(xs) => { let n = 0; for (let at = 0; at < xs.length; at++) n += at; return n; }"]), []);
  assert.deepEqual(names(["(xs) => xs.some((at) => at > 1)"]), []);
});

test("a read of the unit still does, directly and through another unit", () => {
  assert.deepEqual(names(["(xs) => at(xs, 0)"]), ["at"]);
  assert.deepEqual(names(["(items, w, t) => breakLines(items, w, t)"]).sort(), ["INF", "at", "breakLines", "demerits", "isBreak"]);
  assert.deepEqual(names(["(xs, at) => at(xs, 0)"]), [], "the parameter shadows the unit inside its own function");
  assert.deepEqual(names(["(xs, k) => xs + INF + k"]), ["INF"], "a constant read as a plain name");
});

test("a helper with a parameter named at lowers with no L014, in a lambda that never calls the Library's at", () => {
  const low = lowerLayout({ breaks: "(items, width, tol) => pick(items.length, 1)", fns: { pick: "(n, at) => [n + at]" } });
  assert.deepEqual(low.diagnostics.map((/** @type {any} */ d) => `${d.code} ${d.message}`), []);
});

test("a source that does not parse is still scanned by name, so its refusal is not hidden by a missing unit", () => {
  assert.deepEqual(names(["(xs) => at(xs, "]), ["at"]);
});
