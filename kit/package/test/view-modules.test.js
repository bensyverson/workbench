// A view's module is a trusted module the UI names, as a tile's is (the view contract, leaf hGVLvu): the
// manifest's "modules" must list it (K015), and listing it is not K016.
import { test } from "node:test";
import assert from "node:assert/strict";
import { uiModules } from "../index.js";
import { checkModules } from "../elements.js";

test("uiModules lists each view's module, from the UI module's folder", () => {
  const ui = { views: { a: { element: "p-a", module: "./a.js" }, b: { element: "p-b", module: "./views/b.js" }, c: { element: "p-c", module: "./c.js" } } };
  assert.deepEqual(uiModules(ui), ["a.js", "c.js", "views/b.js"]);
  assert.deepEqual(checkModules(["a.js", "c.js", "views/b.js"], ui).map((d) => d.code), []);
  assert.deepEqual(checkModules(["c.js"], ui).map((d) => d.code), ["K015", "K015"]);
});

test("a render view's file is a trusted module too: uiModules lists it, and the manifest must", () => {
  const ui = { views: { a: { render: "./a.js" }, b: { element: "p-b", module: "./b.js" } } };
  assert.deepEqual(uiModules(ui), ["a.js", "b.js"]);
  assert.deepEqual(checkModules(["b.js"], ui).map((d) => d.code), ["K015"]);
});

test("K015 and K016 name a render view's file among the trusted modules", () => {
  const [missing] = checkModules([], { views: { a: { render: "./a.js" } } });
  assert.match(missing.message, /render view/);
  const [extra] = checkModules(["z.js"], { views: {} });
  assert.match(extra.message, /render view/);
  assert.match(extra.fix, /render/);
});

test("a panel's file is a trusted module too, and K015 and K016 name it", () => {
  const ui = { views: { a: { panel: "./a.js" }, b: { render: "./b.js" } } };
  assert.deepEqual(uiModules(ui), ["a.js", "b.js"]);
  const [missing] = checkModules(["b.js"], ui);
  assert.equal(missing.code, "K015");
  assert.match(missing.message, /panel/);
  const [extra] = checkModules(["z.js"], { views: {} });
  assert.match(extra.message, /panel/);
  assert.match(extra.fix, /panel/);
});

test("uiModules reads a UI's tiles, views and actions: the retired stage key names no module", () => {
  assert.deepEqual(uiModules({ stage: { element: "p-stage", module: "./stage.js" } }), []);
});
