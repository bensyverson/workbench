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

function rig(sealed) {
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
  createFiles(doc, { idOf: (el) => ids.get(el), give: (node, control, files) => given.push({ node, control, files }), say: (t) => said.push(t), sealed });
  const fire = (type, ev) => { const e = { preventDefault() { e.prevented = true; }, ...ev }; for (const f of listeners[type] || []) f(e); return e; };
  return { fire, inputs, given, said, ids };
}

const file = (name, type, text) => ({ name, type, arrayBuffer: async () => new TextEncoder().encode(text).buffer });
const settled = () => new Promise((r) => setTimeout(r, 0));
const VIEW = 1 << 24;

test("a click that is a dialog's opens no picker", () => {
  const r = rig((ev) => ev.type === "click");
  const row = element({ "data-wb-pick": "sheet" });
  r.ids.set(row, VIEW + 5);
  r.fire("click", { target: row, type: "click" });
  assert.equal(r.inputs.length, 0);
});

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

// the caps are the core's (crates/wb-run/src/blobs.rs, N028); the page reads a file's size first so one too big is never
// copied into the page's memory
const MIB = 1024 * 1024;
const unread = (name, size) => ({ name, type: "", size, arrayBuffer: async () => { throw new Error("read a file over the cap"); } });

function pick(r, files) {
  const el = element({ "data-wb-pick": "sheet", "data-wb-multiple": "" });
  r.ids.set(el, VIEW);
  r.fire("click", { target: el });
  const input = r.inputs[r.inputs.length - 1];
  input.files = files;
  for (const f of input.listeners.change) f({});
}

test("the page's caps are the core's numbers", async () => {
  const { readFile } = await import("node:fs/promises");
  const { MAX_BLOB_BYTES, MAX_RECORD_BLOB_BYTES } = await import("../files.js");
  const rust = await readFile(new URL("../../crates/wb-run/src/blobs.rs", import.meta.url), "utf8");
  const num = (name) => Number(rust.match(new RegExp(`pub const ${name}: u64 = (\\d+) \\* 1024 \\* 1024;`))?.[1]) * MIB;
  assert.equal(MAX_BLOB_BYTES, num("MAX_BLOB_BYTES"));
  assert.equal(MAX_RECORD_BLOB_BYTES, num("MAX_RECORD_BLOB_BYTES"));
});

test("a file one byte over the blob cap is said, never read, and nothing is given", async () => {
  const r = rig();
  const { MAX_BLOB_BYTES } = await import("../files.js");
  pick(r, [file("ok.csv", "", "1"), unread("big.csv", MAX_BLOB_BYTES + 1)]);
  await settled();
  assert.equal(r.given.length, 0);
  assert.match(r.said[0], /big\.csv/);
  assert.match(r.said[0], new RegExp(String(MAX_BLOB_BYTES + 1)));
  assert.match(r.said[0], new RegExp(String(MAX_BLOB_BYTES)));
});

test("a file exactly at the blob cap, and an empty one, are read", async () => {
  const r = rig();
  const { MAX_BLOB_BYTES } = await import("../files.js");
  const at = { name: "at.bin", type: "", size: MAX_BLOB_BYTES, arrayBuffer: async () => new ArrayBuffer(0) };
  pick(r, [at, { name: "empty.bin", type: "", size: 0, arrayBuffer: async () => new ArrayBuffer(0) }]);
  await settled();
  assert.equal(r.given.length, 1);
  assert.deepEqual(r.said, []);
});

test("files each under the blob cap that together pass the record cap are said and none is read", async () => {
  const r = rig();
  const { MAX_BLOB_BYTES, MAX_RECORD_BLOB_BYTES } = await import("../files.js");
  const n = Math.ceil(MAX_RECORD_BLOB_BYTES / (MAX_BLOB_BYTES - 1)) + 1;
  pick(r, Array.from({ length: n }, (_, i) => unread(`f${i}.bin`, MAX_BLOB_BYTES - 1)));
  await settled();
  assert.equal(r.given.length, 0);
  assert.match(r.said[0], /together/);
});
