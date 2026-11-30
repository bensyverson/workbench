// @ts-nocheck: a stand-in DOM, which TypeScript cannot follow here.
// A placed panel view on the page, which does not draw panels yet (leaf F6ChOu): it takes the fallback a failed view
// takes, its part's text, with a diagnostic that says so, and its module is not imported.
import { test } from "node:test";
import assert from "node:assert/strict";

class FakeNode {
  constructor(tag) { this.tag = tag; this.attrs = {}; this.children = []; this.style = { setProperty() {} }; this.listeners = {}; this.parentNode = null; this.classList = { toggle() {} }; this.textContent = ""; }
  setAttribute(k, v) { this.attrs[k] = v; }
  append(...c) { for (const x of c) { this.children.push(x); if (x instanceof FakeNode) x.parentNode = this; } }
  replaceChildren(...c) { this.children = []; this.append(...c); }
  addEventListener(type, fn) { (this.listeners[type] ??= []).push(fn); }
}
globalThis.Node = FakeNode;
globalThis.document = { createElement: (tag) => new FakeNode(tag), createTextNode: (text) => Object.assign(new FakeNode("#text"), { textContent: text }) };
globalThis.customElements = { get: () => true };
const { createViewStage } = await import("../view-stage.js");

test("a placed panel shows its part's text and says it is not drawn yet", () => {
  const listed = [];
  let imported = 0;
  const session = { viewInstant: () => [], viewSnapshot: () => ({}), recordOf: () => "record", partText: () => "found 3", viewEvent: () => [] };
  const box = new FakeNode("div");
  const leaf = { kind: "view", part: "log", view: "list", label: "List", element: null, module: "./panel.js", panel: "./panel.js", frame: null };
  const stage = createViewStage({ box, layout: leaf, session, moduleUrl: () => ({ url: "x" }), importModule: async () => { imported++; return {}; }, listed: (r) => listed.push(...r), generated: () => null, live: () => true });
  stage.frame();
  stage.frame();
  assert.equal(imported, 0);
  assert.equal(listed.length, 1, "said once");
  assert.equal(listed[0].code, "H015");
  assert.match(listed[0].message, /log\.view\.list is a panel, which the page does not draw yet.*shown by its text/);
  assert.ok(listed[0].fix);
  const all = (n) => (n instanceof FakeNode ? [n, ...n.children.flatMap(all)] : []);
  assert.ok(all(box).some((n) => n.textContent === "found 3"), "the part's text is where the view would be");
});
