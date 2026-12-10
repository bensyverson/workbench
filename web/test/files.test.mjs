// The page's picker and drop (bench/HOST.md [host.file-control], [host.gestures]): the picker opens inside the
// person's click, drops are taken by elements that say so and refused (by cursor) elsewhere, and what was read goes
// to the core with the element's id and the Control's name.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createFiles } from "../files.js";

function element(attrs, parent = null) {
  const el = {
    attrs,
    parent,
    getAttribute: (k) => (k in attrs ? attrs[k] : null),
    hasAttribute: (k) => k in attrs,
    closest(sel) {
      const name = sel.slice(1, -1);
      for (let n = el; n; n = n.parent) if (name in n.attrs) return n;
      return null;
    },
  };
  return el;
}

function rig() {
  const listeners = {};
  const inputs = [];
  const doc = {
    addEventListener: (k, f) => { (listeners[k] ||= []).push(f); },
    body: { appendChild: () => {} },
    createElement: () => {
      const i = { attrs: {}, clicked: 0, removed: false, listeners: {}, files: [], style: {},
        setAttribute: (k, v) => { i.attrs[k] = v; },
        addEventListener: (k, f) => { (i.listeners[k] ||= []).push(f); },
        click: () => { i.clicked++; },
        remove: () => { i.removed = true; } };
      inputs.push(i);
      return i;
    },
  };
  const given = [];
  const said = [];
  const ids = new Map();
  createFiles(doc, { idOf: (el) => ids.get(el), give: (node, control, files) => given.push({ node, control, files }), say: (t) => said.push(t) });
  const fire = (type, ev) => { const e = { preventDefault() { e.prevented = true; }, ...ev }; for (const f of listeners[type] || []) f(e); return e; };
  return { fire, inputs, given, said, ids };
}

const file = (name, type, text) => ({ name, type, arrayBuffer: async () => new TextEncoder().encode(text).buffer });
const settled = () => new Promise((r) => setTimeout(r, 0));
const VIEW = 1 << 24;

test("a click on a picker element opens a native input inside the click, filtered as the Control says", async () => {
  const r = rig();
  const row = element({ "data-wb-pick": "sheet", "data-wb-accept": ".csv", "data-wb-multiple": "" });
  const inner = element({}, row);
  r.ids.set(row, VIEW + 5);
  r.fire("click", { target: inner });
  assert.equal(r.inputs.length, 1);
  const [input] = r.inputs;
  assert.equal(input.clicked, 1, "opened synchronously");
  assert.equal(input.type, "file");
  assert.equal(input.accept, ".csv");
  assert.equal(input.multiple, true);
  input.files = [file("a.csv", "text/csv", "1\n"), file("b.csv", "", "")];
  for (const f of input.listeners.change) f({});
  await settled();
  assert.equal(r.given.length, 1);
  assert.equal(r.given[0].node, VIEW + 5);
  assert.equal(r.given[0].control, "sheet");
  assert.deepEqual(r.given[0].files.map((f) => [f.name, f.type, new TextDecoder().decode(f.bytes)]), [["a.csv", "text/csv", "1\n"], ["b.csv", "", ""]]);
  assert.ok(input.removed);
});

test("a click that no picker takes, and one on a sender inside a picker, open nothing", () => {
  const r = rig();
  const picker = element({ "data-wb-pick": "sheet" });
  const sender = element({ "data-wb-pick": "" }, picker);
  r.ids.set(picker, VIEW);
  r.ids.set(sender, VIEW + 1);
  r.fire("click", { target: sender });
  r.fire("click", { target: element({}) });
  assert.equal(r.inputs.length, 0);
});

test("choosing nothing gives nothing", async () => {
  const r = rig();
  const el = element({ "data-wb-pick": "sheet" });
  r.ids.set(el, VIEW);
  r.fire("click", { target: el });
  for (const f of r.inputs[0].listeners.change) f({});
  await settled();
  assert.equal(r.given.length, 0);
});

test("files dropped on a drop target are given; a drag elsewhere says no drop, and a drop elsewhere does not leave the page", async () => {
  const r = rig();
  const zone = element({ "data-wb-drop": "photos" });
  r.ids.set(zone, VIEW + 2);
  const transfer = (files) => ({ types: ["Files"], files, dropEffect: "" });
  const over = r.fire("dragover", { target: zone, dataTransfer: transfer([]) });
  assert.ok(over.prevented);
  assert.equal(over.dataTransfer.dropEffect, "copy");
  const elsewhere = r.fire("dragover", { target: element({}), dataTransfer: transfer([]) });
  assert.ok(elsewhere.prevented, "the page takes the drag so a drop cannot open the file");
  assert.equal(elsewhere.dataTransfer.dropEffect, "none");
  const lost = r.fire("drop", { target: element({}), dataTransfer: transfer([file("x.png", "image/png", "x")]) });
  assert.ok(lost.prevented);
  r.fire("drop", { target: zone, dataTransfer: transfer([file("p.png", "image/png", "px")]) });
  await settled();
  assert.equal(r.given.length, 1);
  assert.equal(r.given[0].control, "photos");
  assert.equal(r.given[0].files[0].bytes.length, 2);
});

test("a drag that carries no file is the page's own business", () => {
  const r = rig();
  const e = r.fire("dragover", { target: element({}), dataTransfer: { types: ["text/plain"] } });
  assert.ok(!e.prevented);
});

test("a file that cannot be read is said, and nothing is given", async () => {
  const r = rig();
  const zone = element({ "data-wb-drop": "photos" });
  r.ids.set(zone, VIEW);
  const bad = { name: "folder", type: "", arrayBuffer: async () => { throw new Error("no"); } };
  r.fire("drop", { target: zone, dataTransfer: { types: ["Files"], files: [bad] } });
  await settled();
  assert.equal(r.given.length, 0);
  assert.match(r.said[0], /folder/);
});

test("the editor's own chrome takes no file", () => {
  const r = rig();
  const el = element({ "data-wb-pick": "sheet" });
  r.ids.set(el, 5);
  r.fire("click", { target: el });
  assert.equal(r.inputs.length, 0);
});
