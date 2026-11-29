// @ts-nocheck: a stand-in DOM, which TypeScript cannot follow here.
// A view's events reach the session for the view's own part and its own name (leaf 3epoOL, the review of 9e35c53: the
// view's name is what the session looks its Controls up by in the composed record's viewControls, and nothing tested
// that the stage passes it). Over a stand-in DOM that records elements, since the stage builds them.
import { test } from "node:test";
import assert from "node:assert/strict";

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

/** Mounts one view of `part`, named `view`, and hands back the calls the session got. */
async function mount(part, view) {
  const calls = [];
  const session = {
    viewInstant: () => [], viewSnapshot: () => null, recordOf: () => ({}), partText: () => "",
    viewEvent: (...args) => { calls.push(args); return []; },
  };
  const box = new FakeNode("div");
  const leaf = { kind: "view", part, view, label: `${part} ${view}`, element: "x-view", module: "view.js" };
  createViewStage({ box, layout: leaf, session, moduleUrl: () => ({ url: "x" }), importModule: async () => ({}), listed: () => {}, generated: () => null, live: () => true });
  await new Promise((r) => setTimeout(r, 0));
  const el = box.children.flatMap(function find(n) { return n instanceof FakeNode ? [n, ...n.children.flatMap(find)] : []; }).find((n) => n.listeners["wb-control"]);
  assert.ok(el, "the view's element is mounted with its listeners");
  return { calls, el };
}

test("a view's event reaches the session with its part, the event's type and detail, and the view's own name", async () => {
  const { calls, el } = await mount("voice", "face");
  const detail = { control: "depth", value: { value: 3 } };
  for (const fn of el.listeners["wb-control"]) fn({ detail });
  assert.deepEqual(calls, [["voice", "wb-control", detail, "face"]]);
});

test("each of the four events carries the view's name, so a part with two views is told apart", async () => {
  const { calls, el } = await mount("voice", "scope");
  for (const type of ["wb-control", "wb-param", "wb-edit", "wb-grip"]) for (const fn of el.listeners[type]) fn({ detail: { type } });
  assert.deepEqual(calls.map((c) => [c[1], c[3]]), [["wb-control", "scope"], ["wb-param", "scope"], ["wb-edit", "scope"], ["wb-grip", "scope"]]);
});
