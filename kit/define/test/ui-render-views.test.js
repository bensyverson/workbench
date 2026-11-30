// @ts-nocheck: UI lambdas name state the Dialect declares, which TypeScript cannot see.
// A view as a pure render function (project/2026-11-29-view-contract-draft.md, "The next iteration", leaf X7ckxu), on
// the lens bench, not a founding example: a view declares `render: "./<file>.js"` in place of `element` and `module`,
// and `fit: "width"` asks to fill the width of its cell and scroll. The custom element stays as it was.
import { test } from "node:test";
import assert from "node:assert/strict";
import { defineUI, DefinitionError, SHELL_TAG, VIEW_FITS, VIEW_HITS } from "../index.js";
import { lens } from "../fixtures/controls-dialects.js";

/** @param {unknown} decl @param {any} [options] */
function refused(decl, options) {
  try { defineUI(lens(), /** @type {any} */ (decl), options); return []; } catch (e) {
    assert.ok(e instanceof DefinitionError, String(e));
    return e.diagnostics;
  }
}
const said = (/** @type {unknown} */ decl, /** @type {any} */ o) => refused(decl, o).map((d) => `${d.code} ${d.message}`).join("\n");

test("a view may declare render in place of element and module, with the same label, frame and reads", () => {
  const ui = defineUI(lens(), { views: { bench: { render: "./bench.js", label: "Bench", frame: "px", reads: { handles: (s) => s.handles } }, old: { element: "lens-old", module: "./old.js" } } });
  assert.equal(ui.views.bench.render, "./bench.js");
  assert.equal("element" in ui.views.bench, false);
  assert.equal(ui.views.old.element, "lens-old", "the custom element stays, as it was");
  assert.equal(SHELL_TAG, "wb-view");
});

test("U021: a view is drawn one way, by a render file or by a custom element", () => {
  assert.match(said({ views: { v: { label: "V" } } }), /^U021 the view 'v' has neither render nor element/);
  assert.match(said({ views: { v: { render: "./v.js", element: "lens-v", module: "./v.js" } } }), /^U021 the view 'v' has both render and element/);
  assert.match(said({ views: { v: { render: "./v.js", module: "./v.js" } } }), /^U021 the view 'v' has render and module/);
  assert.match(said({ views: { v: { render: "../v.js" } } }), /^U021 .*render.*is not one of the package's files/);
  assert.match(said({ views: { v: { render: 3 } } }), /^U021 .*render.*is not one of the package's files/);
});

test("U021: with the package's files at hand, the render file must be there and export render", () => {
  const text = (/** @type {string} */ p) => ({
    "./good.js": "const k = 1;\nexport function render(snapshot) { return `<p/>`; }",
    "./const.js": "export const render = (s) => `<p/>`;",
    "./named.js": "function render(s) { return ''; }\nexport { render };",
    "./none.js": "// export function render() {}\nexport function draw(s) { return 'export function render'; }",
  }[p] ?? null);
  for (const file of ["./good.js", "./const.js", "./named.js"]) assert.equal(said({ views: { v: { render: file } } }, { moduleText: text }), "", file);
  assert.match(said({ views: { v: { render: "./none.js" } } }, { moduleText: text }), /^U021 '\.\/none\.js' does not export render/);
  assert.match(said({ views: { v: { render: "./gone.js" } } }, { moduleText: text }), /^U021 the render file '\.\/gone\.js' is not a readable file in the package/);
});

test("fit says how a framed view takes its cell: whole (the default) or its width, scrolling", () => {
  assert.deepEqual(VIEW_FITS, ["cell", "width"]);
  const ui = defineUI(lens(), { views: { a: { render: "./a.js", frame: "px", fit: "width" }, b: { element: "lens-b", module: "./b.js", frame: "px", fit: "cell" }, c: { render: "./c.js" } } });
  assert.equal(ui.views.a.fit, "width");
  assert.equal(ui.views.c.fit, undefined, "the default is not written in");
  assert.match(said({ views: { a: { render: "./a.js", frame: "px", fit: "scroll" } } }), /^U021 the view 'a' has fit "scroll".*"cell".*"width"/);
});

test("hits says what a view takes of the pointer in a stack, and is written only where declared", () => {
  assert.deepEqual(VIEW_HITS, ["marked", "all", "none"]);
  const ui = defineUI(lens(), { views: { a: { render: "./a.js", frame: "px", hits: "all" }, b: { element: "lens-b", module: "./b.js", frame: "px", hits: "none" }, c: { render: "./c.js", hits: "marked" }, d: { render: "./d.js" } } });
  assert.deepEqual([ui.views.a.hits, ui.views.b.hits, ui.views.c.hits, "hits" in ui.views.d], ["all", "none", "marked", false]);
  assert.match(said({ views: { a: { render: "./a.js", hits: "opaque" } } }), /^U021 the view 'a' has hits "opaque".*"marked".*"all".*"none"/);
  assert.match(said({ views: { a: { render: "./a.js", hits: true } } }), /^U021 the view 'a' has hits true/);
});
