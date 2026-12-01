// Sibling of the let rule (a let of a string literal is `str`, kit/lower/stmt.js): a list literal the lambda grows is no
// list of the one literal it starts with, or `[""]` then `push(<str>)` would be L003 where `[0]` then `push(<f64>)` is not.
import { test } from "node:test";
import assert from "node:assert/strict";
import { lowerLayout } from "../../define/test/page-layout.js";

const errors = (/** @type {any} */ low) => low.diagnostics.filter((/** @type {any} */ d) => d.severity === "error").map((/** @type {any} */ d) => `${d.code} ${d.message}`);

test("a record field's first string literal does not type the field, in a grown list literal or a let that is assigned again", () => {
  const list = lowerLayout({ breaks: "(items, width, tol) => { const nodes = [{ name: \"\", k: 1 }]; nodes.push({ name: \"a\" + width, k: 2 }); return [nodes.length]; }" });
  assert.deepEqual(errors(list), []);
  const first = lowerLayout({ breaks: "(items, width, tol) => { const nodes = []; nodes.push({ name: \"\", k: 1 }); nodes.push({ name: \"a\" + width, k: 2 }); return [nodes.length]; }" });
  assert.deepEqual(errors(first), []);
  const bound = lowerLayout({ breaks: "(items, width, tol) => { let r = { name: \"\", k: 1 }; r = { name: \"a\" + width, k: 2 }; return [r.k]; }" });
  assert.deepEqual(errors(bound), []);
});

test("a string list literal the lambda grows takes any string", () => {
  const grown = lowerLayout({ breaks: "(items, width, tol) => { const names = [\"\"]; names.push(\"a\" + width); let t = [\"x\"]; t.push(\"y\"); return [names.length + t.length]; }" });
  assert.deepEqual(errors(grown), []);
});

test("a string let still takes any string, and a literal list nothing grows still reads as its literals", () => {
  const low = lowerLayout({ breaks: "(items, width, tol) => { let s = \"\"; s = \"undefined name \" + width; const names = [\"a\", \"b\"]; return [names.length + (s === \"\" ? 1 : 0)]; }" });
  assert.deepEqual(errors(low), []);
});
