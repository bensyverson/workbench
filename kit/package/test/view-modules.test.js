// A view's module is a trusted module the UI names, as a stage's and a tile's are (the view contract, leaf hGVLvu): the
// manifest's "modules" must list it (K015), and listing it is not K016.
import { test } from "node:test";
import assert from "node:assert/strict";
import { uiModules } from "../index.js";
import { checkModules } from "../elements.js";

test("uiModules lists each view's module, from the UI module's folder", () => {
  const ui = { views: { a: { element: "p-a", module: "./a.js" }, b: { element: "p-b", module: "./views/b.js" } }, stage: { element: "p-stage", module: "./stage.js" } };
  assert.deepEqual(uiModules(ui), ["a.js", "stage.js", "views/b.js"]);
  assert.deepEqual(checkModules(["a.js", "stage.js", "views/b.js"], ui).map((d) => d.code), []);
  assert.deepEqual(checkModules(["stage.js"], ui).map((d) => d.code), ["K015", "K015"]);
});

test("a render view's file is a trusted module too: uiModules lists it, and the manifest must", () => {
  const ui = { views: { a: { render: "./a.js" }, b: { element: "p-b", module: "./b.js" } } };
  assert.deepEqual(uiModules(ui), ["a.js", "b.js"]);
  assert.deepEqual(checkModules(["b.js"], ui).map((d) => d.code), ["K015"]);
});
