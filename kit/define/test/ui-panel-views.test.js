// @ts-nocheck: UI lambdas name state the Dialect declares, which TypeScript cannot see.
// A view as a panel (project/2026-11-30-layout-preview-draft.md, "The shape"), on the lens bench, not a founding
// example: `panel: "./<file>.js"` is the third kind of view, boxes and text the kit lays out itself.
import { test } from "node:test";
import assert from "node:assert/strict";
import { defineUI, DefinitionError, split, stack } from "../index.js";
import { lens } from "../fixtures/controls-dialects.js";

/** @param {unknown} decl @param {any} [options] */
function said(decl, options) {
  try { defineUI(lens(), /** @type {any} */ (decl), options); return ""; } catch (e) {
    assert.ok(e instanceof DefinitionError, String(e));
    return e.diagnostics.map((d) => `${d.code} ${d.message} | ${d.tip}`).join("\n");
  }
}

test("a view may declare panel, with a label and reads", () => {
  const ui = defineUI(lens(), { views: { list: { panel: "./list.js", label: "List", reads: { handles: (s) => s.handles } }, bench: { render: "./bench.js" } } });
  assert.equal(ui.views.list.panel, "./list.js");
  assert.equal("element" in ui.views.list, false);
  assert.equal(ui.views.bench.render, "./bench.js", "a render view beside it stays as it was");
});

test("U021: a view is drawn one way, and a panel is not also a render file or a custom element", () => {
  assert.match(said({ views: { v: { panel: "./v.js", render: "./r.js" } } }), /^U021 the view 'v' has panel and render/);
  assert.match(said({ views: { v: { panel: "./v.js", element: "lens-v", module: "./v.js" } } }), /^U021 the view 'v' has panel and element/);
  assert.match(said({ views: { v: { panel: "./v.js", module: "./v.js" } } }), /^U021 the view 'v' has panel and module/);
  assert.match(said({ views: { v: { panel: "../v.js" } } }), /^U021 .*panel.*is not one of the package's files/);
  assert.match(said({ views: { v: { label: "V" } } }), /^U021 the view 'v' has neither render nor element.*panel/);
});

test("U021: a panel has no frame, so frame, fit and hits are refused", () => {
  for (const [key, value] of [["frame", "px"], ["fit", "width"], ["hits", "all"]]) {
    const all = said({ views: { v: { panel: "./v.js", [key]: value } } });
    assert.match(all, new RegExp(`^U021 the view 'v' is a panel and has ${key}`), key);
    assert.equal(all.split("\n").length, 1, "one mistake is said once");
  }
});

test("U021: with the package's files at hand, the panel file must be there and export layout", () => {
  const text = (/** @type {string} */ p) => ({
    "./good.js": "export function layout(snapshot, ui) { return ui.col({}); }\nexport const previews = {};",
    "./named.js": "const layout = (s, ui) => ui.col({});\nexport { layout };",
    "./render.js": "export function render() { return 'export function layout'; }",
  }[p] ?? null);
  for (const file of ["./good.js", "./named.js"]) assert.equal(said({ views: { v: { panel: file } } }, { moduleText: text }), "", file);
  assert.match(said({ views: { v: { panel: "./render.js" } } }, { moduleText: text }), /^U021 '\.\/render\.js' does not export layout.*export function layout\(snapshot, ui\)/);
  assert.match(said({ views: { v: { panel: "./gone.js" } } }, { moduleText: text }), /^U021 the panel file '\.\/gone\.js' is not a readable file/);
});

test("U022: a panel is placed in tabs and splits, and cannot be stacked", () => {
  const views = { list: { panel: "./list.js" }, bench: { render: "./bench.js", frame: "px" } };
  assert.equal(said({ views, layout: split("row", [1, 1], "list", "bench") }), "");
  assert.match(said({ views, layout: stack("bench", "list") }), /^U022 the view 'list' is a panel.*cannot be stacked/);
});
