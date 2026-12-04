// @ts-nocheck: a stand-in DOM, which TypeScript cannot follow here.
// A page defines a custom element once, so a view whose element another module defined first (a package opened again
// with a changed element module) says so and what to do, and one whose own module defined it mounts again in silence.
// Over a stand-in DOM and element registry; a ledger's custom table.
import { test } from "node:test";
import assert from "node:assert/strict";

class FakeNode {
  constructor(tag) { this.tag = tag; this.attrs = {}; this.children = []; this.own = ""; this.style = { setProperty() {} }; this.parentNode = null; this.classList = { toggle() {} }; }
  setAttribute(k, v) { this.attrs[k] = v; }
  append(...c) { for (const x of c) { this.children.push(x); if (x instanceof FakeNode) x.parentNode = this; } }
  replaceChildren(...c) { this.children = []; this.own = ""; this.append(...c); }
  addEventListener() {}
  get textContent() { return this.own + this.children.map((c) => c.textContent ?? c).join(""); }
  set textContent(t) { this.children = []; this.own = t; }
}
const defined = new Set();
globalThis.Node = FakeNode;
globalThis.document = { createElement: (tag) => new FakeNode(tag), createTextNode: (text) => Object.assign(new FakeNode("#text"), { own: text }) };
globalThis.HTMLElement = class {};
globalThis.customElements = { get: (tag) => (defined.has(tag) ? class {} : undefined), define: (tag) => defined.add(tag) };
const { createViewStage } = await import("../view-stage.js");

/** A page's modules: one imported is not run again; one that `guards` leaves a tag already defined, another throws. */
const modules = new Map();
const importer = (guards = false) => (url) => {
  if (!modules.has(url)) modules.set(url, (async () => {
    const tag = url.split(":")[0];
    if (!defined.has(tag)) defined.add(tag);
    else if (!guards) throw new Error("Cannot define multiple custom elements with the same tag name");
    return {};
  })());
  return modules.get(url);
};

async function mount(tag, url, o = {}) {
  const session = { viewInstant: () => [], viewSnapshot: () => null, recordOf: () => ({}), partText: () => "the ledger as text", viewEvent: () => [] };
  const box = new FakeNode("div");
  const listed = [];
  const leaf = { kind: "view", part: "books", view: "sheet", label: "Sheet", element: tag, module: "./sheet.js" };
  const stage = createViewStage({ box, layout: leaf, session, moduleUrl: () => ({ url }), importModule: importer(o.guards), listed: (ds) => listed.push(...ds), generated: () => null, live: () => true });
  await new Promise((r) => setTimeout(r, 0));
  stage.frame();
  return { box, listed, text: () => box.textContent };
}

test("the module that defined a view's element mounts it again, in silence", async () => {
  assert.deepEqual((await mount("ledger-sheet", "ledger-sheet:1")).listed, []);
  assert.deepEqual((await mount("ledger-sheet", "ledger-sheet:1")).listed, []);
});

test("another module for a defined element fails its view with what happened and what to do, not the engine's error alone", async () => {
  await mount("ledger-chart", "ledger-chart:1");
  const d = await mount("ledger-chart", "ledger-chart:2");
  assert.equal(d.listed.length, 1);
  assert.equal(d.listed[0].code, "H015");
  assert.match(d.listed[0].message, /sheet\.js.*already defined <ledger-chart>.*once/s);
  assert.match(`${d.listed[0].message} ${d.listed[0].fix}`, /load the page afresh/);
  assert.match(d.listed[0].message, /Cannot define multiple custom elements/);
  assert.match(d.text(), /the ledger as text/);
});

test("another module that leaves the first definition in place is said to, once", async () => {
  await mount("ledger-total", "ledger-total:1", { guards: true });
  const d = await mount("ledger-total", "ledger-total:2", { guards: true });
  assert.equal(d.listed.length, 1);
  assert.deepEqual([d.listed[0].code, d.listed[0].severity], ["H015", "warning"]);
  assert.match(d.listed[0].message, /<ledger-total>.*first definition/s);
  assert.match(d.listed[0].fix, /load the page afresh/);
  assert.deepEqual((await mount("ledger-total", "ledger-total:2", { guards: true })).listed, []);
});

test("a module that does not load, its element defined by nobody, says only why", async () => {
  const box = await mount("ledger-note", "ledger-note:1");
  assert.deepEqual(box.listed, []);
  modules.set("ledger-gone:1", Promise.reject(new Error("no such file")));
  modules.get("ledger-gone:1").catch(() => {});
  const d = await mount("ledger-gone", "ledger-gone:1");
  assert.equal(d.listed.length, 1);
  assert.match(d.listed[0].message, /did not load: no such file/);
  assert.doesNotMatch(d.listed[0].message, /already defined/);
});
