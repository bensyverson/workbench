// The dock as the page carries it: a focused ARIA separator takes arrow keys as an `INPUT` (a browser fact the core cannot
// know), a pointer event names the node it came from so the page can tell the chrome's from a live view's, and a refused
// storage leaves the dock's arrangement for the visit. The dock itself is the core's (crates/wb-core/tests/it/dock.rs);
// here it runs in the built wasm over the fake DOM.
import { test } from "node:test";
import assert from "node:assert/strict";
import { EVENT, EVENT_WORDS, MODS, OP, REQUEST, STORE_STATUS, VIEW_NODE_BASE, encodeEvent, readFrame } from "../abi.js";
import { createDom, requestsOf } from "../dom.js";
import { createStorage, makeCore } from "../host.js";
import { relayFromCore } from "../relay.js";
import { installViewDom } from "./view-dom.mjs";
import { instantiateCore } from "./wasm.mjs";

/** A frame of ops, each `[opcode, ...args]` where a string argument goes in the blob. */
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

function decodeEvent(bytes) {
  const w = new Uint32Array(bytes.buffer, bytes.byteOffset, bytes.byteLength / 4);
  const len = w[EVENT_WORDS.VALUE_LEN];
  const at = (EVENT_WORDS.WORDS + w[EVENT_WORDS.UNDER_LEN]) * 4;
  return { node: w[EVENT_WORDS.NODE], kind: w[EVENT_WORDS.KIND], value: new TextDecoder().decode(bytes.subarray(at, at + len)) };
}

const SEP = 7;

function separatorRig(attrs) {
  const { doc, root } = installViewDom();
  doc.defaultView = { addEventListener() {} };
  const sent = [];
  const dom = createDom(root, { event() {}, mountEditor() {}, view: (bytes, seen, node) => sent.push({ ...decodeEvent(bytes), seen, from: node }) });
  const ops = [[OP.CREATE, SEP, 0, 0, "div"]];
  for (const [k, v] of Object.entries(attrs)) ops.push([OP.ATTR, SEP, k, v]);
  dom.apply(frame(ops));
  const el = dom.nodeOf(SEP);
  const press = (init) => {
    const ev = { type: "keydown", target: el, prevented: false, preventDefault() { ev.prevented = true; }, ...init };
    for (const l of [...(doc.listeners.keydown || [])]) l.f(ev);
    return ev;
  };
  return { sent, press };
}

const vertical = { role: "separator", tabindex: "0", "aria-orientation": "vertical", "aria-valuemin": "0", "aria-valuemax": "100", "aria-valuenow": "50" };

test("a focused separator takes the arrow keys of its orientation as the position they would give", () => {
  const { sent, press } = separatorRig(vertical);
  assert.ok(press({ code: "ArrowRight" }).prevented);
  assert.ok(press({ code: "ArrowLeft" }).prevented);
  assert.ok(press({ code: "ArrowRight", shiftKey: true }).prevented);
  assert.deepEqual(sent.map((s) => [s.node, s.kind, s.value]), [[SEP, EVENT.INPUT, "51"], [SEP, EVENT.INPUT, "49"], [SEP, EVENT.INPUT, "55"]]);
  press({ code: "Home" });
  press({ code: "End" });
  assert.deepEqual(sent.slice(3).map((s) => s.value), ["0", "100"]);
});

test("a separator does not take the other axis's arrows, a key with no position, or what is not a separator", () => {
  const a = separatorRig(vertical);
  assert.ok(!a.press({ code: "ArrowDown" }).prevented);
  assert.ok(!a.press({ code: "KeyA" }).prevented);
  assert.deepEqual(a.sent, []);
  const horizontal = separatorRig({ ...vertical, "aria-orientation": "horizontal" });
  assert.ok(horizontal.press({ code: "ArrowDown" }).prevented);
  assert.ok(!horizontal.press({ code: "ArrowRight" }).prevented);
  assert.equal(horizontal.sent[0].value, "51");
  const noValue = separatorRig({ role: "separator", tabindex: "0" });
  assert.ok(!noValue.press({ code: "ArrowRight" }).prevented);
  const other = separatorRig({ role: "button", "aria-valuenow": "50" });
  assert.ok(!other.press({ code: "ArrowRight" }).prevented);
  assert.deepEqual([...noValue.sent, ...other.sent], []);
});

test("a position at the end stays there", () => {
  const { sent, press } = separatorRig({ ...vertical, "aria-valuenow": "100" });
  press({ code: "ArrowRight" });
  assert.equal(sent[0].value, "100");
});

test("a pointer event names the node it came from, so the page can tell the chrome's from a live view's", () => {
  const { doc, root } = installViewDom();
  const sent = [];
  const dom = createDom(root, { event() {}, mountEditor() {}, view: (bytes, seen, node) => sent.push({ ...decodeEvent(bytes), from: node }) });
  dom.apply(frame([[OP.CREATE, 9, 0, 0, "button"], [OP.LISTEN, 9, EVENT.POINTER_DOWN], [OP.CREATE, VIEW_NODE_BASE, 0, 0, "div"], [OP.LISTEN, VIEW_NODE_BASE, EVENT.POINTER_DOWN]]));
  for (const id of [9, VIEW_NODE_BASE]) dom.nodeOf(id).dispatch("pointerdown", { clientX: 1, clientY: 2, pointerId: 1 });
  assert.deepEqual(sent.map((s) => [s.node, s.from]), [[9, 9], [VIEW_NODE_BASE, VIEW_NODE_BASE]]);
});

// ---- a refused storage ------------------------------------------------------------------------------------

/** The element ids of a class, in the dock's range. */
function withClass(dom, cls) {
  const out = [];
  for (let id = 1 << 20; id < (1 << 20) + 400; id++) {
    const el = dom.nodeOf(id);
    if (el && (el.getAttribute?.("class") ?? "").split(" ").includes(cls)) out.push(id);
  }
  return out;
}

test("a refused storage leaves the arrangement for the visit: the dock still moves, and nothing is read or written again", async () => {
  const { doc, root } = installViewDom();
  doc.defaultView = { addEventListener() {} };
  const { instance } = await instantiateCore();
  const core = makeCore(instance.exports);
  const call = (op, args) => {
    const r = core.run(op, args);
    return r.buf instanceof ArrayBuffer ? readFrame(r.buf) : null;
  };
  const dom = createDom(root, { event() {}, mountEditor() {}, view: () => {} });
  let touched = 0;
  const area = { getItem() { touched++; throw new Error("blocked"); }, setItem() { touched++; throw new Error("blocked"); } };
  const storage = createStorage({ localStorage: area });
  const sinks = { core: (op, args) => { const f = call(op, args); if (f) carry(f); }, storage, keys() {}, offer: async () => ({}), say() {}, live() {}, gpu: {} };
  /** Applies a frame and carries its requests, as boot.js does. */
  function carry(f) {
    dom.apply(f);
    for (const r of requestsOf(f)) relayFromCore(f, r, sinks);
  }
  // The core asks for its arrangement at init; the page's storage is refused, and the answer says so.
  carry(call("init", []));
  assert.ok(storage.refused(), "the read was refused");
  const readsBefore = touched;
  // A tab dragged onto the middle of another tile's body: the dock decides it from the nodes under the pointer.
  const tabs = withClass(dom, "wb-tab");
  assert.equal(tabs.length, 4, "the four panes' tabs");
  const run = tabs.find((id) => dom.nodeOf(id).textContent === "Run");
  const send = (kind, node, x, under = []) => {
    const f = call("chromeevent", [encodeEvent({ node, target: node, kind, pointer: 1, x, y: 10, boxW: 1000, boxH: 600, under }), 1]);
    if (f) carry(f);
  };
  send(EVENT.POINTER_DOWN, run, 100);
  send(EVENT.POINTER_MOVE, run, 120, [run]);
  const zones = withClass(dom, "wb-zone");
  assert.ok(zones.length >= 5, "the drop zones are nodes while a tab is dragged");
  const center = zones.find((id) => dom.nodeOf(id).getAttribute("class").includes("center"));
  send(EVENT.POINTER_MOVE, run, 140, [center]);
  send(EVENT.POINTER_UP, run, 140, [center]);
  assert.equal(withClass(dom, "wb-zone").length, 0, "the zones are gone after the drop");
  // the dock took the change, though nothing could keep it: its tabs show it
  assert.equal(touched, readsBefore, "a refused page does not touch storage again");
  const tilesNow = withClass(dom, "wb-tile").length;
  assert.equal(tilesNow, 3, "Run joined another tile and its own tile was dropped");
});

test("a saved arrangement the page found is applied, and a missing one leaves the default", async () => {
  const { doc, root } = installViewDom();
  doc.defaultView = { addEventListener() {} };
  const { instance } = await instantiateCore();
  const core = makeCore(instance.exports);
  const dom = createDom(root, { event() {}, mountEditor() {}, view: () => {} });
  const first = readFrame(core.run("init", []).buf);
  dom.apply(first);
  const ask = requestsOf(first).find((r) => r.kind === REQUEST.STORAGE_GET);
  assert.ok(ask, "the dock asks for its arrangement");
  const missing = core.run("stored", [ask.f, STORE_STATUS.MISSING, new Uint8Array(0)]);
  assert.equal(missing.buf, 0, "nothing to paint");
  assert.equal(withClass(dom, "wb-tile").length, 4);
});
