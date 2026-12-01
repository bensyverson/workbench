// @ts-nocheck: a stand-in DOM, which TypeScript cannot follow here.
// Which element the stage says a release is still inside the view in (kit/view's AREA_ATTR, ruling of 2026-12-01,
// issue vIWE0W): the whole stack for a stacked view, the whole cell's slot for a view of its own.
import { test } from "node:test";
import assert from "node:assert/strict";
import { AREA_ATTR } from "../../../view/tag.js";

class FakeNode {
  constructor(tag) { this.tag = tag; this.attrs = {}; this.children = []; this.style = { setProperty() {} }; this.listeners = {}; this.parentNode = null; this.classList = { toggle() {} }; }
  setAttribute(k, v) { this.attrs[k] = v; }
  append(...c) { for (const x of c) { this.children.push(x); if (x instanceof FakeNode) x.parentNode = this; } }
  replaceChildren() { this.children = []; }
  addEventListener(type, fn) { (this.listeners[type] ??= []).push(fn); }
}
globalThis.Node = FakeNode;
globalThis.document = { createElement: (tag) => new FakeNode(tag), createTextNode: (text) => Object.assign(new FakeNode("#text"), { text }) };
globalThis.customElements = { get: () => true };
const { createViewStage } = await import("../view-stage.js");

/** The classes (or, for a view's slot, `slot:<view>`) of the elements marked as an area, for a layout. */
function areas(layout) {
  const session = { viewInstant: () => [], viewSnapshot: () => null, recordOf: () => ({}), partText: () => "", viewEvent: () => [], stack: () => ({ ok: false, message: "unplanned" }) };
  const box = new FakeNode("div");
  createViewStage({ box, layout, session, moduleUrl: () => ({ url: null }), importModule: async () => ({}), listed: () => {}, generated: () => null, live: () => true });
  const all = box.children.flatMap(function find(n) { return n instanceof FakeNode ? [n, ...n.children.flatMap(find)] : []; });
  return all.filter((n) => AREA_ATTR in n.attrs).map((n) => (n.attrs["data-view"] ? `slot:${n.attrs["data-view"]}` : n.attrs.class));
}
const view = (name) => ({ kind: "view", part: name, view: "v", label: name, element: "x-view", module: "view.js" });

test("a view of its own is held by its slot, which is its whole cell when it has no frame", () => {
  assert.deepEqual(areas({ kind: "split", direction: "row", fractions: [1, 1], items: [view("a"), view("b")] }), ["slot:a.view.v", "slot:b.view.v"]);
  assert.deepEqual(areas({ kind: "tabs", items: [view("a")] }), ["slot:a.view.v"]);
});

test("a stack's views are held by the whole stack, not each by its own layer", () => {
  assert.deepEqual(areas({ kind: "stack", items: [view("a"), view("b")] }), ["view-stack"]);
});
