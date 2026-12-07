// The page's viewport at a release travels with the release's pointer-up, so the core can decide a
// release off the page cancels (crates/wb-abi `Seen`): the bytes, and the call that carries them.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { EVENT, OP, SEEN_WORDS, VIEW_NODE_BASE, encodeSeen } from "../abi.js";
import { createDom } from "../dom.js";
import { installViewDom } from "./view-dom.mjs";

const A = VIEW_NODE_BASE;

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

const box = (left, top, right, bottom) => ({ left, top, right, bottom });

test("encodeSeen writes the bytes the core's Seen::decode is tested against", () => {
  const bytes = encodeSeen({ viewport: box(-100, -50.5, 900, 450) });
  const hex = [...bytes].map((b) => b.toString(16).padStart(2, "0")).join("");
  assert.equal(hex, readFileSync(new URL("./fixtures/seen-bytes.hex", import.meta.url), "utf8").trim());
  assert.equal(bytes.length, SEEN_WORDS.WORDS * 4);
});

function rig() {
  const { doc, root } = installViewDom();
  doc.documentElement = { clientWidth: 1000, clientHeight: 500 };
  doc.body = doc.createElement("body");
  doc.defaultView = { getComputedStyle: () => ({ overflowX: "visible", overflowY: "visible" }) };
  const sent = [];
  const dom = createDom(root, { event() {}, mountEditor() {}, view: (bytes, seen) => sent.push({ bytes, seen }) });
  return { doc, root, dom, sent };
}

const HANDLE = [[OP.CREATE, A, 0, 1, "svg"], [OP.MARK_BOX, A], [OP.CREATE, A + 1, A, 1, "circle"]];

test("a pointer-up carries the page's viewport in the box's own space; the rest of a gesture carries none", () => {
  const { root, dom, sent } = rig();
  dom.apply(frame([...HANDLE, [OP.LISTEN, A + 1, EVENT.POINTER_DOWN], [OP.LISTEN, A + 1, EVENT.POINTER_UP]]));
  const svg = root.childNodes[0];
  svg.box = { left: 100, top: 50, width: 300, height: 200 };
  const handle = svg.childNodes[0];
  handle.setPointerCapture = () => {};
  handle.dispatch("pointerdown", { pointerId: 1, clientX: 150, clientY: 80 });
  handle.dispatch("pointerup", { pointerId: 1, clientX: 900, clientY: 80 });
  assert.equal(sent.length, 2);
  assert.equal(sent[0].seen, undefined, "a press has nothing to judge");
  const w = new Float32Array(sent[1].seen.buffer, sent[1].seen.byteOffset, SEEN_WORDS.WORDS);
  assert.deepEqual([...w.subarray(SEEN_WORDS.VIEWPORT, SEEN_WORDS.VIEWPORT + 4)], [-100, -50, 900, 450], "the document's visible area (1000 by 500), from the box's corner");
});

test("the viewport is the page's whole visible area: neither clipping elements around the view nor a host's marked area cut it", () => {
  const { doc, root, dom, sent } = rig();
  dom.apply(frame([...HANDLE, [OP.LISTEN, A + 1, EVENT.POINTER_UP]]));
  const svg = root.childNodes[0];
  svg.box = { left: 100, top: 50, width: 300, height: 200 };
  root.box = { left: 0, top: 0, width: 350, height: 150 };
  root.setAttribute("data-wb-area", "");
  doc.defaultView = { getComputedStyle: () => ({ overflowX: "hidden", overflowY: "hidden" }) };
  const handle = svg.childNodes[0];
  handle.dispatch("pointerup", { pointerId: 1, clientX: 900, clientY: 80 });
  const w = new Float32Array(sent[0].seen.buffer, sent[0].seen.byteOffset, SEEN_WORDS.WORDS);
  assert.deepEqual([...w], [-100, -50, 900, 450]);
});

test("a document that reports no size sends no viewport, and the release is still sent", () => {
  const { doc, root, dom, sent } = rig();
  doc.documentElement = {};
  dom.apply(frame([...HANDLE, [OP.LISTEN, A + 1, EVENT.POINTER_UP]]));
  root.childNodes[0].childNodes[0].dispatch("pointerup", { pointerId: 1, clientX: 5, clientY: 5 });
  assert.equal(sent.length, 1);
  assert.equal(sent[0].seen, undefined);
});

test("a classic scrollbar is inside the page: the viewport is the window's inner size, which counts it", () => {
  const { doc, root, dom, sent } = rig();
  // the document's client area stops short of a 15-pixel scrollbar; the window's inner size does not
  doc.documentElement = { clientWidth: 985, clientHeight: 500 };
  doc.defaultView = { innerWidth: 1000, innerHeight: 500, getComputedStyle: () => ({ overflowX: "visible", overflowY: "visible" }) };
  dom.apply(frame([...HANDLE, [OP.LISTEN, A + 1, EVENT.POINTER_UP]]));
  const svg = root.childNodes[0];
  svg.box = { left: 100, top: 50, width: 300, height: 200 };
  svg.childNodes[0].dispatch("pointerup", { pointerId: 1, clientX: 990, clientY: 80 });
  const w = new Float32Array(sent[0].seen.buffer, sent[0].seen.byteOffset, SEEN_WORDS.WORDS);
  assert.deepEqual([...w.subarray(SEEN_WORDS.VIEWPORT, SEEN_WORDS.VIEWPORT + 4)], [-100, -50, 900, 450]);
});
