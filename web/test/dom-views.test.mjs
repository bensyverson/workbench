// web/dom.js applies a view's patches and forwards the events a view's nodes ask for. The frames come
// from the Rust diff (fixtures/view-frames.json, kept current by crates/wb-ui/tests/it/golden.rs); the
// rest are hand-made frames for each opcode and each event kind. No browser: view-dom.mjs is a fake.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { EVENT, HOLD_MARK, MODS, OP, PATCH_ARGS, EVENT_WORDS, VERSION, VIEW_NODE_BASE, readFrame } from "../abi.js";
import { createDom } from "../dom.js";
import { installViewDom, markup } from "./view-dom.mjs";

/** A frame holding `ops`, each `[opcode, ...args]` where a string argument goes in the blob. */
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

/** Words of an encoded event, by `EVENT_WORDS` name, and its value text. */
function decodeEvent(bytes) {
  const w = new Uint32Array(bytes.buffer, bytes.byteOffset, bytes.byteLength / 4);
  const f = new Float32Array(bytes.buffer, bytes.byteOffset, bytes.byteLength / 4);
  const len = w[EVENT_WORDS.VALUE_LEN];
  return {
    node: w[EVENT_WORDS.NODE], target: w[EVENT_WORDS.TARGET], kind: w[EVENT_WORDS.KIND], mods: w[EVENT_WORDS.MODS],
    pointer: w[EVENT_WORDS.POINTER], x: f[EVENT_WORDS.X], y: f[EVENT_WORDS.Y], boxW: f[EVENT_WORDS.BOX_W], boxH: f[EVENT_WORDS.BOX_H],
    under: [...w.subarray(EVENT_WORDS.WORDS, EVENT_WORDS.WORDS + w[EVENT_WORDS.UNDER_LEN])],
    value: new TextDecoder().decode(bytes.subarray((EVENT_WORDS.WORDS + w[EVENT_WORDS.UNDER_LEN]) * 4, (EVENT_WORDS.WORDS + w[EVENT_WORDS.UNDER_LEN]) * 4 + len)),
  };
}

function rig() {
  const { doc, root } = installViewDom();
  const events = [];
  const views = [];
  const dom = createDom(root, { event: (...a) => events.push(a), mountEditor() {}, view: (b) => views.push(decodeEvent(b)) });
  return { doc, root, dom, events, views };
}

const A = VIEW_NODE_BASE;
const O = OP;

test("the argument counts are one per opcode, and the new opcodes are in them", () => {
  assert.equal(PATCH_ARGS.length, Object.keys(OP).length);
  assert.ok(OP.CREATE_BEFORE && OP.TEXT_NODE && OP.MOVE && OP.REMOVE_ATTR && OP.PROP && OP.MARK_BOX);
  assert.equal(VERSION, 18);
});

test("the Rust diff's frames rebuild the same DOM, state after state", () => {
  const golden = JSON.parse(readFileSync(new URL("./fixtures/view-frames.json", import.meta.url), "utf8"));
  assert.equal(golden.version, VERSION);
  for (const sc of golden.scenarios) {
    const { root, dom } = rig();
    let made = 0;
    for (const step of sc.steps) {
      const b = Buffer.from(step.frame, "base64");
      const f = readFrame(b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength));
      dom.apply(f);
      assert.equal(root.childNodes.map(markup).join(""), step.markup, `${sc.name}: after ${step.fn}`);
      made = dom.count();
    }
    assert.ok(made > 1, sc.name);
  }
});

test("a second state sends only the changed patches, and the page's nodes are the same objects", () => {
  const golden = JSON.parse(readFileSync(new URL("./fixtures/view-frames.json", import.meta.url), "utf8"));
  const sc = golden.scenarios[0];
  const { root, dom } = rig();
  const read = (s) => { const b = Buffer.from(s, "base64"); return readFrame(b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength)); };
  const first = read(sc.steps[0].frame);
  dom.apply(first);
  const ul = root.childNodes[0];
  const second = read(sc.steps[1].frame);
  assert.ok(second.patches.length < first.patches.length / 2);
  dom.apply(second);
  assert.equal(root.childNodes[0], ul, "the root node is the one the first state made");
  assert.equal(root.childNodes.map(markup).join(""), sc.steps[1].markup);
});

test("an element is made before a sibling, a text node is a node of its own, and a node can move", () => {
  const { root, dom } = rig();
  dom.apply(frame([[O.CREATE, A, 0, 0, "ul"], [O.CREATE, A + 1, A, 0, "li"], [O.CREATE, A + 2, A, 0, "li"]]));
  dom.apply(frame([[O.CREATE_BEFORE, A + 3, A, A + 2, 0, "li"], [O.TEXT_NODE, A + 4, A + 3, 0, "x"], [O.TEXT_NODE, A + 5, A, A + 1, "head "]]));
  assert.equal(markup(root.childNodes[0]), "<ul>head <li></li><li>x</li><li></li></ul>");
  dom.apply(frame([[O.MOVE, A + 2, A, A + 3], [O.TEXT, A + 4, "y"]]));
  assert.equal(markup(root.childNodes[0]), "<ul>head <li></li><li></li><li>y</li></ul>");
  dom.apply(frame([[O.MOVE, A + 1, A, 0]]));
  assert.equal(markup(root.childNodes[0]), "<ul>head <li></li><li>y</li><li></li></ul>");
});

test("an attribute is removed, a property is set, and a removed node's id is forgotten with its children", () => {
  const { root, dom } = rig();
  dom.apply(frame([[O.CREATE, A, 0, 0, "div"], [O.ATTR, A, "class", "k"], [O.ATTR, A, "title", "t"], [O.CREATE, A + 1, A, 0, "input"]]));
  dom.apply(frame([[O.REMOVE_ATTR, A, "class"], [O.PROP, A + 1, "value", "3.5"], [O.PROP, A + 1, "checked", "true"]]));
  assert.equal(markup(root.childNodes[0]), '<div title="t"><input></input></div>');
  const input = root.childNodes[0].childNodes[0];
  assert.equal(input.value, "3.5");
  assert.equal(input.checked, true);
  dom.apply(frame([[O.PROP, A + 1, "checked", "false"]]));
  assert.equal(input.checked, false);
  dom.apply(frame([[O.REMOVE, A]]));
  assert.equal(root.childNodes.length, 0);
  assert.equal(dom.count(), 1);
  assert.throws(() => dom.apply(frame([[O.PROP, A + 1, "value", "x"]])), /node \d+, which does not exist/);
});

test("the control a person is in keeps its value, and gets the page's back when they leave it", () => {
  const { doc, root, dom } = rig();
  dom.apply(frame([[O.CREATE, A, 0, 0, "input"]]));
  const input = root.childNodes[0];
  dom.apply(frame([[O.PROP, A, "value", "1"]]));
  assert.deepEqual(input.writes, [["value", "1"]]);
  doc.activeElement = input;
  dom.apply(frame([[O.PROP, A, "value", "2"]]));
  assert.deepEqual(input.writes, [["value", "1"]], "not written into the focused control");
  // the other attributes are still patched
  dom.apply(frame([[O.ATTR, A, "min", "0"]]));
  assert.equal(input.getAttribute("min"), "0");
  doc.activeElement = null;
  input.dispatch("blur");
  assert.deepEqual(input.writes, [["value", "1"], ["value", "2"]], "put back once they leave");
});

test("a control between its first input and its change keeps its value though it was never focused", () => {
  const { doc, root, dom, views } = rig();
  dom.apply(frame([[O.CREATE, A, 0, 0, "input"], [O.ATTR, A, "type", "range"], [O.LISTEN, A, EVENT.INPUT], [O.LISTEN, A, EVENT.CHANGE_VALUE]]));
  const el = root.childNodes[0];
  el.value = "5";
  el.dispatch("input");
  assert.equal(views.at(-1).kind, EVENT.INPUT);
  assert.equal(views.at(-1).value, "5");
  dom.apply(frame([[O.PROP, A, "value", "9"]]));
  assert.equal(el.value, "5", "a range being dragged is not overwritten");
  el.dispatch("change");
  assert.equal(views.at(-1).kind, EVENT.CHANGE_VALUE);
  assert.equal(el.value, "9", "the page's value is put back when the move ends");
  // let go with no change: a pointer release anywhere ends it
  el.value = "6";
  el.dispatch("input");
  dom.apply(frame([[O.PROP, A, "value", "1"]]));
  assert.equal(el.value, "6");
  doc.fire("pointerup", {});
  assert.equal(el.value, "1");
});

test("a pointer event is forwarded with its node, its target, its modifiers and its point in the marked box", () => {
  const { root, dom, views } = rig();
  dom.apply(frame([
    [O.CREATE, A, 0, 1, "svg"], [O.MARK_BOX, A],
    [O.CREATE, A + 1, A, 1, "g"], [O.CREATE, A + 2, A + 1, 1, "circle"],
    [O.LISTEN, A + 1, EVENT.POINTER_DOWN], [O.LISTEN, A + 1, EVENT.POINTER_MOVE],
    [O.LISTEN, A + 1, EVENT.POINTER_UP], [O.LISTEN, A + 1, EVENT.POINTER_CANCEL],
  ]));
  const svg = root.childNodes[0];
  svg.box = { left: 100, top: 40, width: 640, height: 360 };
  const circle = svg.childNodes[0].childNodes[0];
  circle.dispatch("pointerdown", { pointerId: 3, clientX: 130, clientY: 60, altKey: true, shiftKey: true });
  circle.dispatch("pointermove", { pointerId: 3, clientX: 131.5, clientY: 61 });
  circle.dispatch("pointerup", { pointerId: 3, clientX: 131.5, clientY: 61, ctrlKey: true, metaKey: true });
  circle.dispatch("pointercancel", { pointerId: 3, clientX: 0, clientY: 0 });
  assert.deepEqual(views.map((v) => v.kind), [EVENT.POINTER_DOWN, EVENT.POINTER_MOVE, EVENT.POINTER_UP, EVENT.POINTER_CANCEL]);
  assert.deepEqual(views[0], { node: A + 1, target: A + 2, kind: EVENT.POINTER_DOWN, mods: MODS.ALT | MODS.SHIFT, pointer: 3, x: 30, y: 20, boxW: 640, boxH: 360, value: "", under: [] });
  assert.equal(views[1].x, 31.5);
  assert.equal(views[2].mods, MODS.CTRL | MODS.META);
});

test("with no marked box above it a node reports its own", () => {
  const { root, dom, views } = rig();
  dom.apply(frame([[O.CREATE, A, 0, 0, "div"], [O.LISTEN, A, EVENT.ACTIVATE]]));
  const el = root.childNodes[0];
  el.box = { left: 10, top: 10, width: 50, height: 20 };
  el.dispatch("click", { clientX: 15, clientY: 12 });
  assert.deepEqual([views[0].x, views[0].y, views[0].boxW, views[0].boxH, views[0].node, views[0].target], [5, 2, 50, 20, A, A]);
});

test("a click is forwarded once, by the node nearest the target, though the ones around it listen too", () => {
  const { root, dom, views } = rig();
  dom.apply(frame([
    [O.CREATE, A, 0, 0, "li"], [O.CREATE, A + 1, A, 0, "span"], [O.CREATE, A + 2, A + 1, 0, "b"],
    [O.LISTEN, A, EVENT.ACTIVATE], [O.LISTEN, A + 1, EVENT.ACTIVATE],
  ]));
  root.childNodes[0].childNodes[0].childNodes[0].dispatch("click", { clientX: 0, clientY: 0 });
  assert.equal(views.length, 1);
  assert.deepEqual([views[0].node, views[0].target], [A + 1, A + 2]);
  // a click on the outer row, outside the span, is the row's
  root.childNodes[0].dispatch("click", { clientX: 0, clientY: 0 });
  assert.deepEqual(views.map((v) => v.node), [A + 1, A]);
});

test("a checkbox's value is its checked state, and a select's is its value", () => {
  const { root, dom, views } = rig();
  dom.apply(frame([
    [O.CREATE, A, 0, 0, "input"], [O.ATTR, A, "type", "checkbox"], [O.LISTEN, A, EVENT.CHANGE_VALUE],
    [O.CREATE, A + 1, 0, 0, "select"], [O.LISTEN, A + 1, EVENT.CHANGE_VALUE],
  ]));
  const [box, sel] = root.childNodes;
  box.checked = true;
  box.dispatch("change");
  sel.value = "member";
  sel.dispatch("change");
  assert.deepEqual(views.map((v) => v.value), ["true", "member"]);
});

test("the chrome's click and change still arrive as three numbers", () => {
  const { root, dom, events, views } = rig();
  dom.apply(frame([[O.CREATE, A, 0, 0, "button"], [O.LISTEN, A, EVENT.CLICK], [O.CREATE, A + 1, 0, 0, "select"], [O.LISTEN, A + 1, EVENT.CHANGE]]));
  const [button, select] = root.childNodes;
  button.dispatch("click");
  select.selectedIndex = 2;
  select.dispatch("change");
  assert.deepEqual(events, [[A, EVENT.CLICK, 0], [A + 1, EVENT.CHANGE, 2]]);
  assert.equal(views.length, 0);
});

test("a marked box reports its size when it is first measured and each time it changes", () => {
  const { root, dom, views } = rig();
  let observer;
  const observed = [];
  globalThis.ResizeObserver = class {
    constructor(cb) { this.cb = cb; observer = this; }
    observe(el) { observed.push(el); }
    unobserve(el) { observed.splice(observed.indexOf(el), 1); }
  };
  try {
    dom.apply(frame([[O.CREATE, A, 0, 0, "svg"], [O.MARK_BOX, A]]));
    const svg = root.childNodes[0];
    assert.deepEqual(observed, [svg]);
    observer.cb([{ target: svg, contentRect: { width: 300, height: 150 } }]);
    observer.cb([{ target: svg, contentRect: { width: 301, height: 150 } }]);
    assert.deepEqual(views.map((v) => [v.kind, v.node, v.boxW, v.boxH]), [[EVENT.RESIZE, A, 300, 150], [EVENT.RESIZE, A, 301, 150]]);
    dom.apply(frame([[O.REMOVE, A]]));
    assert.deepEqual(observed, [], "a removed box is no longer watched");
  } finally {
    delete globalThis.ResizeObserver;
  }
});

test("a canvas box reports its size in device pixels, the drawing's own grid, and any other box in CSS pixels", () => {
  const { root, dom, views } = rig();
  let observer;
  globalThis.ResizeObserver = class {
    constructor(cb) { observer = this; this.cb = cb; }
    observe() {}
    unobserve() {}
  };
  globalThis.devicePixelRatio = 2;
  try {
    dom.apply(frame([[O.CREATE, A, 0, 0, "canvas"], [O.MARK_BOX, A], [O.CREATE, A + 1, 0, 0, "div"], [O.MARK_BOX, A + 1]]));
    const [canvas, div] = root.childNodes;
    // a browser that measures the device pixels says so
    observer.cb([{ target: canvas, contentRect: { width: 300, height: 150 }, devicePixelContentBoxSize: [{ inlineSize: 601, blockSize: 299 }] }]);
    // one that does not is scaled by the page's ratio
    observer.cb([{ target: canvas, contentRect: { width: 300.4, height: 150 } }]);
    observer.cb([{ target: div, contentRect: { width: 300, height: 150 }, devicePixelContentBoxSize: [{ inlineSize: 601, blockSize: 299 }] }]);
    assert.deepEqual(views.map((v) => [v.node, v.boxW, v.boxH]), [[A, 601, 299], [A, 601, 300], [A + 1, 300, 150]]);
  } finally {
    delete globalThis.ResizeObserver;
    delete globalThis.devicePixelRatio;
  }
});

test("an unmarked box is no longer watched, and a point in it is reported in the box above", () => {
  const { root, dom, views } = rig();
  let observer;
  const observed = [];
  globalThis.ResizeObserver = class {
    constructor(cb) { this.cb = cb; observer = this; }
    observe(el) { observed.push(el); }
    unobserve(el) { observed.splice(observed.indexOf(el), 1); }
  };
  try {
    dom.apply(frame([
      [O.CREATE, A, 0, 0, "div"], [O.MARK_BOX, A], [O.CREATE, A + 1, A, 0, "div"], [O.MARK_BOX, A + 1],
      [O.LISTEN, A + 1, EVENT.POINTER_DOWN],
    ]));
    const outer = root.childNodes[0];
    const inner = outer.childNodes[0];
    outer.box = { left: 0, top: 0, width: 200, height: 100 };
    inner.box = { left: 50, top: 10, width: 40, height: 20 };
    inner.dispatch("pointerdown", { pointerId: 1, clientX: 60, clientY: 15 });
    assert.deepEqual([views[0].x, views[0].y, views[0].boxW], [10, 5, 40]);
    dom.apply(frame([[O.UNMARK_BOX, A + 1]]));
    assert.deepEqual(observed, [outer]);
    inner.dispatch("pointerdown", { pointerId: 1, clientX: 60, clientY: 15 });
    assert.deepEqual([views[1].x, views[1].y, views[1].boxW], [60, 15, 200]);
    dom.apply(frame([[O.UNMARK_BOX, A + 1]]));
    assert.deepEqual(observed, [outer], "unmarking a node that is not marked changes nothing");
    assert.ok(observer);
  } finally {
    delete globalThis.ResizeObserver;
  }
});

test("with no observer in the page a marked box still works", () => {
  const { root, dom } = rig();
  dom.apply(frame([[O.CREATE, A, 0, 0, "div"], [O.MARK_BOX, A]]));
  assert.equal(root.childNodes.length, 1);
});

test("a node that was cleared takes its children's ids with it", () => {
  const { root, dom } = rig();
  dom.apply(frame([[O.CREATE, A, 0, 0, "div"], [O.CREATE, A + 1, A, 0, "p"], [O.TEXT_NODE, A + 2, A + 1, 0, "t"]]));
  assert.equal(dom.count(), 4);
  dom.apply(frame([[O.CLEAR, 0]]));
  assert.equal(dom.count(), 1);
  assert.equal(root.childNodes.length, 0);
});

const GRIP = [O.LISTEN, A + 1, EVENT.POINTER_DOWN], MOVE = [O.LISTEN, A + 1, EVENT.POINTER_MOVE];

test("a press on a handle that listens to moves holds the pointer there; a plain press does not", () => {
  const { doc, root, dom, views } = rig();
  dom.apply(frame([[O.CREATE, A, 0, 1, "svg"], [O.MARK_BOX, A], [O.CREATE, A + 1, A, 1, "circle"], GRIP, MOVE, [O.LISTEN, A + 1, EVENT.POINTER_UP], [O.CREATE, A + 2, A, 1, "rect"], [O.LISTEN, A + 2, EVENT.POINTER_DOWN]]));
  const svg = root.childNodes[0];
  const [handle, plain] = svg.childNodes;
  const held = [];
  handle.setPointerCapture = (id) => held.push(id);
  plain.setPointerCapture = (id) => held.push(`plain ${id}`);
  handle.dispatch("pointerdown", { pointerId: 4, clientX: 1, clientY: 1 });
  plain.dispatch("pointerdown", { pointerId: 5, clientX: 1, clientY: 1 });
  assert.deepEqual(held, [4], "only the drag's handle captures");
  handle.dispatch("pointerup", { pointerId: 4, clientX: 1, clientY: 1 });
  doc.fire("lostpointercapture", { pointerId: 4 });
  assert.deepEqual(views.map((v) => v.kind), [EVENT.POINTER_DOWN, EVENT.POINTER_DOWN, EVENT.POINTER_UP], "a capture let go after its release is no cancel");
});

test("a press on a sender inside a drag's handle still holds the pointer at the handle", () => {
  const { root, dom } = rig();
  dom.apply(frame([[O.CREATE, A, 0, 1, "svg"], [O.MARK_BOX, A], [O.CREATE, A + 1, A, 1, "g"], GRIP, MOVE, [O.CREATE, A + 2, A + 1, 1, "rect"], [O.LISTEN, A + 2, EVENT.POINTER_DOWN], [O.LISTEN, A + 2, EVENT.CLICK]]));
  const handle = root.childNodes[0].childNodes[0];
  const sender = handle.childNodes[0];
  const held = [];
  handle.setPointerCapture = (id) => held.push(id);
  sender.setPointerCapture = (id) => held.push(`sender ${id}`);
  sender.dispatch("pointerdown", { pointerId: 4, clientX: 1, clientY: 1 });
  assert.deepEqual(held, [4]);
});

test("a held button (press, release, cancel; no moves) holds its pointer too, so its release is never lost", () => {
  const { doc, root, dom, views } = rig();
  dom.apply(frame([[O.CREATE, A, 0, 1, "button"], [O.LISTEN, A, EVENT.POINTER_DOWN], [O.LISTEN, A, EVENT.POINTER_UP], [O.LISTEN, A, EVENT.POINTER_CANCEL]]));
  const button = root.childNodes[0];
  const held = [];
  button.setPointerCapture = (id) => held.push(id);
  button.dispatch("pointerdown", { pointerId: 3 });
  assert.deepEqual(held, [3]);
  doc.fire("lostpointercapture", { pointerId: 3 });
  assert.deepEqual(views.map((v) => v.kind), [EVENT.POINTER_DOWN, EVENT.POINTER_CANCEL]);
});

test("a handle removed mid-drag loses its capture at the document, and that still reaches the core as a cancel", () => {
  const { doc, root, dom, views } = rig();
  dom.apply(frame([[O.CREATE, A, 0, 1, "svg"], [O.MARK_BOX, A], [O.CREATE, A + 1, A, 1, "circle"], GRIP, MOVE]));
  const handle = root.childNodes[0].childNodes[0];
  handle.setPointerCapture = () => {};
  handle.dispatch("pointerdown", { pointerId: 4, clientX: 1, clientY: 1 });
  dom.apply(frame([[O.REMOVE, A + 1]]));
  assert.equal(handle.isConnected, false);
  // a browser fires it at the document, since the element is no longer in the page to bubble from
  doc.fire("lostpointercapture", { pointerId: 4 });
  assert.deepEqual(views.map((v) => [v.kind, v.pointer, v.node]), [[EVENT.POINTER_DOWN, 4, A + 1], [EVENT.POINTER_CANCEL, 4, A + 1]]);
  doc.fire("lostpointercapture", { pointerId: 4 });
  assert.equal(views.length, 2, "once");
});

test("a handle the page moves to another parent mid-drag takes its pointer again, and the loss the move caused is no cancel (leaf NMZEzs)", () => {
  const { doc, root, dom, views } = rig();
  dom.apply(frame([
    [O.CREATE, A, 0, 1, "svg"], [O.MARK_BOX, A], [O.CREATE, A + 1, A, 1, "g"], [O.CREATE, A + 2, A, 1, "g"],
    [O.CREATE, A + 3, A + 1, 1, "circle"], [O.LISTEN, A + 3, EVENT.POINTER_DOWN], [O.LISTEN, A + 3, EVENT.POINTER_MOVE], [O.LISTEN, A + 3, EVENT.POINTER_UP],
  ]));
  const [from, to] = root.childNodes[0].childNodes;
  const handle = from.childNodes[0];
  /** the pointers the browser holds at the handle, as a real browser keeps them: a move out of the page drops one */
  const captures = new Set();
  const calls = [];
  handle.setPointerCapture = (id) => { calls.push(id); captures.add(id); };
  handle.hasPointerCapture = (id) => captures.has(id);
  handle.dispatch("pointerdown", { pointerId: 4, clientX: 1, clientY: 1 });
  dom.apply(frame([[O.MOVE, A + 3, A + 2, 0]]));
  assert.equal(handle.parentNode, to, "the handle is in its new column");
  assert.deepEqual(calls, [4, 4], "the pointer is taken again after the move");
  // the browser reports the capture the move dropped, after the handle holds the pointer again
  doc.fire("lostpointercapture", { pointerId: 4 });
  assert.deepEqual(views.map((v) => v.kind), [EVENT.POINTER_DOWN], "no cancel: the drag goes on");
  handle.dispatch("pointermove", { pointerId: 4, clientX: 5, clientY: 5 });
  handle.dispatch("pointerup", { pointerId: 4, clientX: 5, clientY: 5 });
  assert.deepEqual(views.map((v) => v.kind), [EVENT.POINTER_DOWN, EVENT.POINTER_MOVE, EVENT.POINTER_UP], "its moves and its release still arrive");
});

test("a move of the handle's ancestor, and a move of another node, work the same: only the held handle's pointer is taken again", () => {
  const { root, dom } = rig();
  dom.apply(frame([
    [O.CREATE, A, 0, 1, "svg"], [O.MARK_BOX, A], [O.CREATE, A + 1, A, 1, "g"], [O.CREATE, A + 2, A, 1, "g"],
    [O.CREATE, A + 3, A + 1, 1, "circle"], [O.LISTEN, A + 3, EVENT.POINTER_DOWN], [O.LISTEN, A + 3, EVENT.POINTER_MOVE],
    [O.CREATE, A + 4, A + 2, 1, "rect"],
  ]));
  const handle = root.childNodes[0].childNodes[0].childNodes[0];
  const calls = [];
  handle.setPointerCapture = (id) => calls.push(id);
  handle.dispatch("pointerdown", { pointerId: 4, clientX: 1, clientY: 1 });
  dom.apply(frame([[O.MOVE, A + 4, A + 1, 0]]));
  assert.deepEqual(calls, [4], "a move of a node that holds no pointer takes nothing");
  dom.apply(frame([[O.MOVE, A + 1, A + 2, 0]]));
  assert.deepEqual(calls, [4, 4], "the column the handle is in moved: the pointer is taken again");
});

test("a capture lost with no release is forwarded as a cancel, once; a pointer that cannot be captured is left alone", () => {
  const { doc, root, dom, views } = rig();
  dom.apply(frame([[O.CREATE, A, 0, 1, "svg"], [O.MARK_BOX, A], [O.CREATE, A + 1, A, 1, "circle"], GRIP, MOVE]));
  const handle = root.childNodes[0].childNodes[0];
  handle.setPointerCapture = () => {};
  handle.dispatch("pointerdown", { pointerId: 4, clientX: 1, clientY: 1 });
  doc.fire("lostpointercapture", { pointerId: 4, clientX: 2, clientY: 2 });
  doc.fire("lostpointercapture", { pointerId: 4, clientX: 2, clientY: 2 });
  assert.deepEqual(views.map((v) => [v.kind, v.pointer]), [[EVENT.POINTER_DOWN, 4], [EVENT.POINTER_CANCEL, 4]]);
  handle.setPointerCapture = () => { throw new Error("not an active pointer"); };
  handle.dispatch("pointerdown", { pointerId: 9, clientX: 1, clientY: 1 });
  doc.fire("lostpointercapture", { pointerId: 9 });
  assert.equal(views.length, 3, "only the press was forwarded");
});

test("a pointer event's `under` lists the core's elements painted under the pointer, top first, once each", () => {
  const { root, dom, views } = rig();
  dom.apply(frame([
    [O.CREATE, A, 0, 1, "svg"], [O.MARK_BOX, A],
    [O.CREATE, A + 1, A, 1, "g"], [O.CREATE, A + 2, A + 1, 1, "circle"],
    [O.LISTEN, A + 1, EVENT.POINTER_DOWN], [O.LISTEN, A + 1, EVENT.POINTER_MOVE],
    [O.LISTEN, A + 1, EVENT.POINTER_UP], [O.LISTEN, A + 1, EVENT.POINTER_CANCEL],
  ]));
  const svg = root.childNodes[0];
  svg.box = { left: 0, top: 0, width: 100, height: 100 };
  const g = svg.childNodes[0], circle = g.childNodes[0];
  const stranger = { parentNode: null };
  const asked = [];
  circle.ownerDocument = { elementsFromPoint: (x, y) => { asked.push([x, y]); return [circle, circle, g, stranger, svg]; } };
  circle.dispatch("pointerdown", { pointerId: 1, clientX: 10, clientY: 20 });
  circle.dispatch("pointermove", { pointerId: 1, clientX: 11, clientY: 21 });
  circle.dispatch("pointerup", { pointerId: 1, clientX: 12, clientY: 22 });
  circle.dispatch("pointercancel", { pointerId: 1, clientX: 0, clientY: 0 });
  const ids = [A + 2, A + 1, A];
  assert.deepEqual(views.map((v) => v.under), [ids, ids, ids, []], "a lost pointer asks nothing");
  assert.deepEqual(views.map((v) => v.value), ["", "", "", ""]);
  assert.deepEqual(asked, [[10, 20], [11, 21], [12, 22]]);
});

test("a grip handle wears wb-grip-held from its press to its release, cancel or removal; a plain drag handle does not", () => {
  const { doc, root, dom } = rig();
  dom.apply(frame([[O.CREATE, A, 0, 1, "svg"], [O.MARK_BOX, A], [O.CREATE, A + 1, A, 1, "circle"], [O.ATTR, A + 1, "wb-grip", "horizontal"], GRIP, MOVE, [O.LISTEN, A + 1, EVENT.POINTER_UP], [O.CREATE, A + 2, A, 1, "circle"], [O.LISTEN, A + 2, EVENT.POINTER_DOWN], [O.LISTEN, A + 2, EVENT.POINTER_MOVE]]));
  const [grip, plain] = root.childNodes[0].childNodes;
  grip.setPointerCapture = () => {};
  plain.setPointerCapture = () => {};
  grip.dispatch("pointerdown", { pointerId: 4, clientX: 1, clientY: 1 });
  plain.dispatch("pointerdown", { pointerId: 5, clientX: 1, clientY: 1 });
  assert.equal(grip.hasAttribute("wb-grip-held"), true, "held while the drag lasts");
  assert.equal(plain.hasAttribute("wb-grip-held"), false, "only a grip is marked");
  grip.dispatch("pointerup", { pointerId: 4, clientX: 1, clientY: 1 });
  assert.equal(grip.hasAttribute("wb-grip-held"), false, "let go");
  grip.dispatch("pointerdown", { pointerId: 6, clientX: 1, clientY: 1 });
  assert.equal(grip.hasAttribute("wb-grip-held"), true);
  doc.fire("lostpointercapture", { pointerId: 6 });
  assert.equal(grip.hasAttribute("wb-grip-held"), false, "a lost capture ends it too");
});

test("only a grip's pointer moves, and any range's input, are sent as replacing the last", () => {
  const { root, dom } = rig2();
  dom.apply(frame([[O.CREATE, A, 0, 1, "svg"], [O.MARK_BOX, A], [O.CREATE, A + 1, A, 1, "circle"], [O.ATTR, A + 1, "wb-grip", "free"], GRIP, MOVE, [O.CREATE, A + 2, A, 1, "circle"], [O.LISTEN, A + 2, EVENT.POINTER_DOWN], [O.LISTEN, A + 2, EVENT.POINTER_MOVE], [O.CREATE, A + 3, 0, 0, "input"], [O.ATTR, A + 3, "type", "range"], [O.LISTEN, A + 3, EVENT.INPUT]]));
  const [grip, plain] = root.childNodes[0].childNodes;
  const range = root.childNodes[1];
  grip.dispatch("pointermove", { pointerId: 4, clientX: 1, clientY: 1 });
  plain.dispatch("pointermove", { pointerId: 5, clientX: 1, clientY: 1 });
  range.value = "3";
  range.dispatch("input", {});
  assert.deepEqual(calls.map(([kind, node, replaces]) => [kind, node, replaces]), [[EVENT.POINTER_MOVE, A + 1, true], [EVENT.POINTER_MOVE, A + 2, false], [EVENT.INPUT, A + 3, true]]);
});

const calls = [];
function rig2() {
  calls.length = 0;
  const { root } = installViewDom();
  const dom = createDom(root, { event: () => {}, mountEditor() {}, view: (b, _seen, node, kind, replaces) => calls.push([kind, node, replaces]) });
  return { root, dom };
}

test("a box's resize reports are sent as replacing the last one waiting", () => {
  const saved = globalThis.ResizeObserver;
  let cb;
  globalThis.ResizeObserver = class { constructor(f) { cb = f; } observe() {} disconnect() {} };
  const sent = [];
  try {
    const { root } = installViewDom();
    const d = createDom(root, { event: () => {}, mountEditor() {}, view: (_b, _s, _node, kind, replaces) => sent.push([kind, replaces]) });
    d.apply(frame([[O.CREATE, A, 0, 1, "div"], [O.MARK_BOX, A]]));
    cb([{ target: root.childNodes[0], contentRect: { width: 10, height: 5 } }]);
  } finally {
    globalThis.ResizeObserver = saved;
  }
  assert.deepEqual(sent, [[EVENT.RESIZE, true]]);
});

// ---- a hold (`on: hold(...)`, VIEWS.md [gesture.hold]) ----

/** A hold element made as the core makes it: marked, listening to the press, the slide, the release and a lost pointer. */
function holdKey(id, tag = "div") {
  return [
    [O.CREATE, id, A, 1, tag], [O.ATTR, id, HOLD_MARK.ATTR, ""],
    [O.LISTEN, id, EVENT.POINTER_DOWN], [O.LISTEN, id, EVENT.POINTER_MOVE], [O.LISTEN, id, EVENT.POINTER_UP], [O.LISTEN, id, EVENT.POINTER_CANCEL],
  ];
}

function holdRig() {
  const r = rig();
  r.dom.apply(frame([[O.CREATE, A, 0, 1, "div"], ...holdKey(A + 1), ...holdKey(A + 2)]));
  const [one, two] = r.root.childNodes[0].childNodes;
  const held = [];
  for (const k of [one, two]) {
    k.setPointerCapture = (id) => held.push(id);
    k.releasePointerCapture = (id) => held.push(`released ${id}`);
  }
  return { ...r, one, two, held };
}

test("a pointer held on a hold element sends its moves, which carry what is under it; a hover sends none", () => {
  const { doc, views, one, two } = holdRig();
  one.dispatch("pointermove", { pointerId: 2, clientX: 1, clientY: 1 });
  assert.deepEqual(views, [], "no pointer is held: a hover is nothing");
  one.dispatch("pointerdown", { pointerId: 2, clientX: 1, clientY: 1 });
  doc.elementsFromPoint = () => [two, one];
  one.dispatch("pointermove", { pointerId: 2, clientX: 9, clientY: 1 });
  assert.deepEqual(views.map((v) => [v.kind, v.node]), [[EVENT.POINTER_DOWN, A + 1], [EVENT.POINTER_MOVE, A + 1]]);
  assert.deepEqual(views[1].under, [A + 2, A + 1], "the core finds the element it slid onto in the list");
});

test("Escape lets go of every hold the pointers hold, once each, as a cancel the core takes for the up", () => {
  const { doc, views, one, two, held } = holdRig();
  one.dispatch("pointerdown", { pointerId: 2, clientX: 1, clientY: 1 });
  two.dispatch("pointerdown", { pointerId: 3, clientX: 1, clientY: 1 });
  doc.fire("keydown", { key: "Escape", code: "Escape" });
  assert.deepEqual(views.map((v) => [v.kind, v.pointer, v.node]), [
    [EVENT.POINTER_DOWN, 2, A + 1], [EVENT.POINTER_DOWN, 3, A + 2], [EVENT.POINTER_CANCEL, 2, A + 1], [EVENT.POINTER_CANCEL, 3, A + 2],
  ]);
  assert.deepEqual(held, [2, 3, "released 2", "released 3"], "the capture is let go with it");
  doc.fire("lostpointercapture", { pointerId: 2 });
  doc.fire("keydown", { key: "Escape", code: "Escape" });
  assert.equal(views.length, 4, "a lost capture after Escape and a second Escape send nothing more");
});

test("Escape cancels a held drag handle too, as it lets go of a hold: a cancel the core takes for the drag's cancel", () => {
  const { doc, root, dom, views } = rig();
  dom.apply(frame([[O.CREATE, A, 0, 1, "svg"], [O.MARK_BOX, A], [O.CREATE, A + 1, A, 1, "circle"], GRIP, MOVE, [O.LISTEN, A + 1, EVENT.POINTER_UP]]));
  const handle = root.childNodes[0].childNodes[0];
  const released = [];
  handle.setPointerCapture = () => {};
  handle.releasePointerCapture = (id) => released.push(id);
  handle.dispatch("pointerdown", { pointerId: 4, clientX: 1, clientY: 1 });
  doc.fire("keydown", { key: "Escape", code: "Escape" });
  assert.deepEqual(views.map((v) => [v.kind, v.pointer, v.node]), [
    [EVENT.POINTER_DOWN, 4, A + 1], [EVENT.POINTER_CANCEL, 4, A + 1],
  ]);
  assert.deepEqual(released, [4], "the capture is let go with it");
  doc.fire("keydown", { key: "Escape", code: "Escape" });
  assert.equal(views.length, 2, "once: the drag is gone and a second Escape has nothing to cancel");
});

test("a hold element removed under its pointer is let go as a cancel that names it, so the core still sends the up", () => {
  const { doc, dom, views, one } = holdRig();
  one.dispatch("pointerdown", { pointerId: 2, clientX: 1, clientY: 1 });
  dom.apply(frame([[O.REMOVE, A + 1]]));
  doc.fire("lostpointercapture", { pointerId: 2 });
  assert.deepEqual(views.map((v) => [v.kind, v.pointer, v.node]), [[EVENT.POINTER_DOWN, 2, A + 1], [EVENT.POINTER_CANCEL, 2, A + 1]]);
});

// ---- review probes (rev68d): a hold's pointer is let go when the window loses focus or the tab is hidden ----

function windowed(rigged) {
  const win = { listeners: {}, addEventListener(k, f) { (this.listeners[k] ||= []).push(f); } };
  rigged.doc.defaultView = win;
  return win;
}

test("a window that loses focus lets go of every hold the pointers hold, as Escape does", () => {
  const rigged = holdRig();
  const win = windowed(rigged);
  const { views, one, two, held } = rigged;
  one.dispatch("pointerdown", { pointerId: 2, clientX: 1, clientY: 1 });
  two.dispatch("pointerdown", { pointerId: 3, clientX: 1, clientY: 1 });
  for (const f of win.listeners.blur ?? []) f({});
  assert.deepEqual(views.map((v) => [v.kind, v.pointer, v.node]), [
    [EVENT.POINTER_DOWN, 2, A + 1], [EVENT.POINTER_DOWN, 3, A + 2], [EVENT.POINTER_CANCEL, 2, A + 1], [EVENT.POINTER_CANCEL, 3, A + 2],
  ]);
  assert.deepEqual(held, [2, 3, "released 2", "released 3"]);
});

test("a tab that is hidden lets go of every hold the pointers hold", () => {
  const rigged = holdRig();
  windowed(rigged);
  const { doc, views, one } = rigged;
  one.dispatch("pointerdown", { pointerId: 2, clientX: 1, clientY: 1 });
  doc.visibilityState = "hidden";
  doc.fire("visibilitychange");
  assert.deepEqual(views.map((v) => [v.kind, v.pointer, v.node]), [[EVENT.POINTER_DOWN, 2, A + 1], [EVENT.POINTER_CANCEL, 2, A + 1]]);
  doc.visibilityState = "visible";
  doc.fire("visibilitychange");
  assert.equal(views.length, 2, "showing the tab sends nothing");
});

test("a context menu on a hold element is refused, so a right-click or ctrl-click cannot strand the note", () => {
  const { one } = holdRig();
  let refused = 0;
  one.dispatch("contextmenu", { pointerId: 1, preventDefault() { refused += 1; } });
  assert.equal(refused, 1);
});

test("a press captures its handle even when the same pointer's last release was never heard", () => {
  const { root, dom } = rig();
  dom.apply(frame([[O.CREATE, A, 0, 1, "svg"], [O.MARK_BOX, A], [O.CREATE, A + 1, A, 1, "circle"], GRIP, MOVE, [O.CREATE, A + 2, A, 1, "circle"], [O.LISTEN, A + 2, EVENT.POINTER_DOWN], [O.LISTEN, A + 2, EVENT.POINTER_MOVE]]));
  const [first, second] = root.childNodes[0].childNodes;
  const captures = [];
  first.setPointerCapture = () => captures.push("first");
  second.setPointerCapture = () => captures.push("second");
  first.dispatch("pointerdown", { pointerId: 1, clientX: 1, clientY: 1 });
  second.dispatch("pointerdown", { pointerId: 1, clientX: 1, clientY: 1 });
  assert.deepEqual(captures, ["first", "second"]);
});
