// Review probes for web/dom.js (review of 4293c8d): a checked attribute written into a control the
// person is in, and an event on a node that was removed.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { EVENT, MODS, OP, VIEW_NODE_BASE, EVENT_WORDS, encodeEvent } from "../abi.js";
import { createDom } from "../dom.js";
import { installViewDom } from "./view-dom.mjs";

function frame(ops) {
  const enc = new TextEncoder();
  const chunks = [];
  let at = 0;
  const words = [];
  for (const [op, ...args] of ops) {
    words.push(op);
    for (const a of args) {
      if (typeof a === "string") {
        const b = enc.encode(a);
        words.push(at, b.length);
        chunks.push(b);
        at += b.length;
      } else words.push(a);
    }
  }
  const blob = new Uint8Array(at);
  let o = 0;
  for (const c of chunks) { blob.set(c, o); o += c.length; }
  const dec = new TextDecoder();
  return { patches: Uint32Array.from(words), str: (off, len) => dec.decode(blob.subarray(off, off + len)) };
}

function rig() {
  const { doc, root } = installViewDom();
  const views = [];
  const dom = createDom(root, { event: () => {}, mountEditor() {}, view: (b) => views.push(new Uint32Array(b.buffer, b.byteOffset, 4)[EVENT_WORDS.KIND]) });
  return { doc, root, dom, views };
}

const A = VIEW_NODE_BASE;

test("a checked attribute is not written into a checkbox the person is in", () => {
  const { doc, root, dom } = rig();
  dom.apply(frame([[OP.CREATE, A, 0, 0, "input"], [OP.ATTR, A, "type", "checkbox"], [OP.PROP, A, "checked", "false"]]));
  const box = root.childNodes[0];
  doc.activeElement = box;
  const before = box.writes.length;
  // the view now says it is checked: the lowering sends the attribute, then the property
  dom.apply(frame([[OP.ATTR, A, "checked", ""], [OP.PROP, A, "checked", "true"]]));
  assert.deepEqual(box.writes.slice(before), [], "nothing is written into the control they are in");
  doc.activeElement = null;
  box.dispatch("blur");
  assert.equal(box.checked, true, "the page's state arrives when they leave");
});

test("encodeEvent writes the bytes the core's Event::decode is tested against", () => {
  const bytes = encodeEvent({ node: 12, target: 15, kind: EVENT.INPUT, mods: MODS.ALT | MODS.SHIFT, pointer: 3, x: 12.5, y: -4.25, boxW: 640, boxH: 360, value: "café 0.5", under: [7, 3, 3] });
  const hex = [...bytes].map((b) => b.toString(16).padStart(2, "0")).join("");
  assert.equal(hex, readFileSync(new URL("./fixtures/event-bytes.hex", import.meta.url), "utf8").trim());
  // a value with a lone surrogate is written as the replacement character, never as invalid UTF-8
  const odd = encodeEvent({ node: 1, target: 1, kind: EVENT.INPUT, value: "a\ud800" });
  assert.equal(new TextDecoder("utf-8", { fatal: true }).decode(odd.subarray(EVENT_WORDS.WORDS * 4, EVENT_WORDS.WORDS * 4 + 4)), "a�");
});

test("an event on a node that was removed is not forwarded under its old id", () => {
  const { root, dom, views } = rig();
  dom.apply(frame([[OP.CREATE, A, 0, 0, "div"], [OP.LISTEN, A, EVENT.POINTER_DOWN]]));
  const el = root.childNodes[0];
  dom.apply(frame([[OP.REMOVE, A]]));
  // the id is made again for another node, as a restarted view does
  dom.apply(frame([[OP.CREATE, A, 0, 0, "span"]]));
  el.dispatch("pointerdown", { clientX: 1, clientY: 1 });
  assert.deepEqual(views, [], "the removed node's listener names an id that is now another node's");
});
