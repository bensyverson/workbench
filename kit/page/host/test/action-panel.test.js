// @ts-nocheck: a stand-in page, which TypeScript cannot follow here.
// Leaf I60Amu: a declared action has a button in its part's own panel (Parts view) as well as in the Run view's Actions
// section, so a person working on a part finds it where the part's params are. Both rows are one action: one state
// (running, Cancel, the line it said), and a part with none has no row.
import { test } from "node:test";
import { readFileSync } from "node:fs";
import assert from "node:assert/strict";

globalThis.Node = class {};
class Text extends Node {
  nodeType = 3;
  #value;
  constructor(value) { super(); this.#value = value; }
  get nodeValue() { return this.#value; }
  set nodeValue(v) { this.#value = v; }
}
class El extends Node {
  nodeType = 1;
  childNodes = [];
  attrs = new Map();
  hidden = false;
  constructor(tag) { super(); this.tagName = tag.toUpperCase(); }
  setAttribute(k, v) { this.attrs.set(k, String(v)); }
  getAttribute(k) { return this.attrs.get(k) ?? null; }
  getAttributeNames() { return [...this.attrs.keys()]; }
  removeAttribute(k) { this.attrs.delete(k); }
  append(...nodes) { for (const n of nodes) this.appendChild(n); }
  appendChild(n) { n.parent?.removeChild(n); n.parent = this; this.childNodes.push(n); return n; }
  removeChild(n) { this.childNodes.splice(this.childNodes.indexOf(n), 1); n.parent = null; return n; }
  replaceChild(next, old) { next.parent?.removeChild(next); this.childNodes[this.childNodes.indexOf(old)] = next; next.parent = this; old.parent = null; return old; }
  get textContent() { return this.childNodes.map((c) => (c.nodeType === 3 ? c.nodeValue : c.textContent)).join(""); }
}
globalThis.document = { createElement: (tag) => new El(tag), createTextNode: (text) => new Text(text) };
const { createActionPanel } = await import("../action-panel.js");

const MANIFEST = readFileSync(new URL("../../../../examples/lens/wb-package.json", import.meta.url), "utf8");
const pkg = (name, actions) => ({ name, label: name, files: { "wb-package.json": MANIFEST }, urls: new Map([["lens-bench.js", `mem:${name}/lens-bench.js`]]), loaded: { ui: { actions }, data: {} } });
const bytes = new Uint8Array([1, 2, 3]);

const find = (el, tag) => el.childNodes.flatMap((c) => (c.nodeType !== 1 ? [] : [...(c.tagName === tag ? [c] : []), ...find(c, tag)]));
const buttons = (el) => find(el, "BUTTON");

function page() {
  const loaded = {
    composed: { parts: [{ name: "voice", dialect: "synth" }, { name: "bed", dialect: "plain" }] },
    packages: [pkg("synth", { render: { gives: "file", module: "./lens-bench.js", export: "wav" } }), pkg("plain", {})],
  };
  const session = { recordOf: () => ({}), page: { run: { state: () => ({}), params: () => ({}) } } };
  const core = { loaded, run: session, opened: 1 };
  const box = new El("div"), list = new El("div");
  const mine = { voice: new El("div"), bed: new El("div") };
  const linked = [];
  const panel = createActionPanel({ box, list, core, importModule: async () => ({ wav: async () => ({ name: "v.wav", type: "audio/wav", bytes }) }), link: (f) => linked.push(f.name), partBox: (part) => mine[part] ?? null });
  return { panel, box, list, mine, linked };
}

test("a part's panel holds a button for each of its declared actions, beside the Run view's, and none for a part with none", async () => {
  const p = page();
  p.panel.update();
  assert.equal(p.box.hidden, false);
  assert.deepEqual(buttons(p.list).map((b) => b.textContent), ["synth: render"]);
  assert.deepEqual(buttons(p.mine.voice).map((b) => b.textContent), ["synth: render"]);
  assert.deepEqual(buttons(p.mine.bed), []);
  assert.equal(p.mine.bed.hidden, true);
  assert.equal(p.mine.voice.hidden, false);
  buttons(p.mine.voice)[0].onclick();
  await new Promise((r) => setTimeout(r, 10));
  assert.deepEqual(p.linked, ["v.wav"]);
  const said = (el) => el.textContent;
  assert.match(said(p.mine.voice), /downloaded v\.wav \(3 bytes\)/);
  assert.match(said(p.list), /downloaded v\.wav \(3 bytes\)/, "one action, one line, in both places");
});
