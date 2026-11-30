// @ts-nocheck: a stand-in DOM, which TypeScript cannot follow here.
// The host's diagnostics panel (diagnostics-panel.js), over a stand-in DOM: it draws the list it is given. Which
// entries the list holds, and when it is told, are kit/core's (kit/core/test).
import { test } from "node:test";
import assert from "node:assert/strict";
import { listedDiagnostic } from "../../../core/diagnostics.js";

class FakeNode {
  constructor(tag) { this.tag = tag; this.attrs = {}; this.children = []; this.textContent = ""; this.className = ""; }
  setAttribute(k, v) { this.attrs[k] = v; }
  append(...c) { this.children.push(...c); }
  replaceChildren() { this.children = []; }
}
globalThis.Node = FakeNode;
globalThis.document = { createElement: (tag) => new FakeNode(tag), createTextNode: (text) => Object.assign(new FakeNode("#text"), { textContent: text }) };
const { drawDiagnostics } = await import("../diagnostics-panel.js");

const d = (source, message, severity = "error") => listedDiagnostic(source, { code: "LOAD", severity, message });

function page() {
  const els = { diag: new FakeNode("div"), "diag-count": new FakeNode("span") };
  const draw = (list) => drawDiagnostics((id) => { assert.ok(Object.hasOwn(els, id), `the page has #${id}`); return els[id]; }, list);
  const rows = (n) => (n.tag === "pre" ? [n.children[0].textContent] : n.children.flatMap(rows));
  const groups = (n) => (n.tag === "h4" ? [n.children[0].textContent] : n.children.flatMap(groups));
  return { els, draw, rows: () => rows(els.diag), groups: () => groups(els.diag), count: () => els["diag-count"].textContent, tag: () => els["diag-count"].className };
}

test("nothing to list says so", () => {
  const h = page();
  h.draw([]);
  assert.equal(h.els.diag.children[0].children[0].textContent, "No diagnostics.");
  assert.deepEqual([h.count(), h.tag()], ["0", "tag"]);
});

test("the list is drawn grouped by source, in its order, with the count tagged bad when any is an error", () => {
  const h = page();
  h.draw([d("host", "reported"), d("file", "a warning", "warning")]);
  assert.deepEqual(h.rows(), ["LOAD reported", "LOAD a warning"]);
  assert.deepEqual(h.groups(), ["host", "file"]);
  assert.deepEqual([h.count(), h.tag()], ["2", "tag bad"]);
  h.draw([d("file", "a warning", "warning")]);
  assert.deepEqual(h.rows(), ["LOAD a warning"]);
  assert.deepEqual([h.count(), h.tag()], ["1", "tag"]);
});
