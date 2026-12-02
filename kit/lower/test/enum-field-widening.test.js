// Review probe (reviewer-lower, 2026-12-01): widening a record field's string literal to `str` (widenLiterals, commit c6fba01)
// makes a list of records with an enum-typed field unreturnable. Each of these lowered clean at d5b6fc3. Over the page
// Dialect the tests declare, never a game's vocabulary: an item kind as a declared enum, as a typesetter's items are.
import { test } from "node:test";
import assert from "node:assert/strict";
import { lowerLayout, pageLayout } from "../../define/test/page-layout.js";
import { errorsOf } from "../../define/test/text-layout.js";
import { list, struct, enumOf } from "../../define/index.js";

const ITEM = struct({ kind: enumOf(["box", "glue"]), w: "f64" });
const dialect = (/** @type {any} */ ret) => pageLayout({ slots: { breaks: { params: [list("f64", 512), "f64", "f64"], returns: ret, space: "page", tier: "cpu" } } });

const CASES = /** @type {Array<[string, any, string]>} */ ([
  ["a pushed record literal", list(ITEM, 4), "(a, n, t) => { const xs = []; xs.push({ kind: \"box\", w: 1 }); return xs; }"],
  ["a pushed record literal in a loop", list(ITEM, 4), "(a, n, t) => { const xs = []; for (let i = 0; i < 3; i++) { xs.push({ kind: \"box\", w: i }); } return xs; }"],
  ["a grown list literal of records", list(ITEM, 4), "(a, n, t) => { const xs = [{ kind: \"box\", w: 1 }]; xs.push({ kind: \"box\", w: 2 }); return xs; }"],
  ["a ternary-picked kind", list(ITEM, 4), "(a, n, t) => { const xs = []; xs.push({ kind: n > 1 ? \"box\" : \"glue\", w: 1 }); return xs; }"],
  ["a let-bound record in a record", struct({ r: ITEM }), "(a, n, t) => { let r = { kind: \"box\", w: 1 }; return { r: r }; }"],
]);

for (const [what, ret, src] of CASES) {
  test(`a record's string literal for a declared enum field still returns where that enum is declared: ${what}`, () => {
    assert.deepEqual(errorsOf(lowerLayout({ breaks: src, dialect: dialect(ret) })), []);
  });
}

const NARROW = struct({ kind: enumOf(["box"]), w: "f64" });
const TWO = "(a, n, t) => { const xs = []; xs.push({ kind: \"box\", w: 1 }); xs.push({ kind: \"glue\", w: 2 }); return xs; }";
const L003s = (/** @type {string[]} */ errs) => errs.filter((e) => e.startsWith("L003")).length;

test("a record field takes a second literal, and still returns where the declared enum holds both", () => {
  assert.deepEqual(errorsOf(lowerLayout({ breaks: TWO, dialect: dialect(list(ITEM, 4)) })), []);
});

test("a record field given a second literal no longer returns where the enum lacks it", () => {
  assert.equal(L003s(errorsOf(lowerLayout({ breaks: TWO, dialect: dialect(list(NARROW, 4)) }))), 1);
});

test("a record field given an arbitrary string widens to str: a declared enum refuses it, a str field takes it", () => {
  const src = "(a, n, t) => { const xs = []; xs.push({ kind: \"box\", w: 1 }); let k = \"x\"; k = \"y\"; xs.push({ kind: k, w: 2 }); return xs; }";
  assert.equal(L003s(errorsOf(lowerLayout({ breaks: src, dialect: dialect(list(ITEM, 4)) }))), 1);
  assert.deepEqual(errorsOf(lowerLayout({ breaks: src, dialect: dialect(list(struct({ kind: "str", w: "f64" }), 4)) })), []);
});
