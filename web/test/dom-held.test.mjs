// web/dom.js places the dialog that holds a write and reports facts of it: shown modal over the page with the focus on
// itself, painted at a time, a press with its event's time, Escape as a press. The core decides what each means.
import { test } from "node:test";
import assert from "node:assert/strict";
import { EVENT, EVENT_WORDS, HELD_MARK, OP, VIEW_NODE_BASE } from "../abi.js";
import { createDom } from "../dom.js";
import { El_, installViewDom } from "./view-dom.mjs";

const HOST = 28;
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

function decode(bytes) {
  const w = new Uint32Array(bytes.buffer, bytes.byteOffset, bytes.byteLength / 4);
  const len = w[EVENT_WORDS.VALUE_LEN];
  const at = (EVENT_WORDS.WORDS + w[EVENT_WORDS.UNDER_LEN]) * 4;
  return { node: w[EVENT_WORDS.NODE], kind: w[EVENT_WORDS.KIND], value: new TextDecoder().decode(bytes.subarray(at, at + len)) };
}

/** What a browser's dialog and focus do, as far as dom.js asks. */
const calls = [];
Object.assign(El_.prototype, {
  showModal() { this._open = true; calls.push(["modal", this.getAttribute(HELD_MARK.SHOWN)]); },
  focus() { calls.push(["focus", this.localName]); },
  click() { this.dispatch("click", { timeStamp: 77 }); },
});

function rig() {
  calls.length = 0;
  const frames = [];
  globalThis.requestAnimationFrame = (f) => { frames.push(f); };
  const { root } = installViewDom();
  const views = [];
  const dom = createDom(root, { event() {}, mountEditor() {}, view: (b) => views.push(decode(b)) });
  const paint = () => { while (frames.length) frames.shift()(0); };
  return { dom, views, paint, root };
}

/** The host, and in it the dialog of write `serial` with its two buttons; `host` the host's class. */
function dialog(serial, host = HELD_MARK.HOST) {
  return [
    [OP.CREATE, HOST, 0, 0, "div"],
    [OP.ATTR, HOST, "class", host],
    [OP.CREATE, A, HOST, 0, "dialog"],
    [OP.ATTR, A, HELD_MARK.SHOWN, serial],
    [OP.CREATE, A + 1, A, 0, "button"],
    [OP.ATTR, A + 1, HELD_MARK.ESCAPE, ""],
    [OP.ATTR, A + 1, HELD_MARK.TIMED, ""],
    [OP.LISTEN, A + 1, EVENT.ACTIVATE],
    [OP.CREATE, A + 2, A, 0, "button"],
    [OP.LISTEN, A + 2, EVENT.ACTIVATE],
  ];
}

test("the dialog is shown modal with the focus on itself, and says when it was painted", () => {
  const { dom, views, paint } = rig();
  dom.apply(frame(dialog("3")));
  assert.deepEqual(calls, [["modal", "3"], ["focus", "dialog"]]);
  assert.deepEqual(views, [], "not painted yet");
  paint();
  assert.equal(views.length, 1);
  assert.equal(views[0].node, A);
  assert.equal(views[0].kind, EVENT.CHANGE_VALUE);
  assert.match(views[0].value, /^3 \d+(\.\d+)?$/);
});

test("a dialog anywhere else is a node like any other", () => {
  const { dom, views, paint } = rig();
  dom.apply(frame(dialog("3", "wb-pane")));
  paint();
  assert.deepEqual(calls, []);
  assert.deepEqual(views, []);
});

test("a timed button's press carries the event's time, and another's none", () => {
  const { dom, views, root } = rig();
  dom.apply(frame(dialog("1")));
  const [, el] = [0, root.childNodes[0].childNodes[0]];
  el.childNodes[0].dispatch("click", { timeStamp: 1234.5 });
  el.childNodes[1].dispatch("click", { timeStamp: 1234.5 });
  assert.deepEqual(views.map((v) => [v.node, v.value]), [[A + 1, "1234.5"], [A + 2, ""]]);
});

test("Escape presses its button once, and the browser does not close the dialog", () => {
  const { dom, views, root } = rig();
  dom.apply(frame(dialog("1")));
  const el = root.childNodes[0].childNodes[0];
  let prevented = 0;
  const preventDefault = () => { prevented++; };
  el.dispatch("keydown", { key: "Escape", preventDefault });
  el.dispatch("keydown", { key: "Escape", repeat: true, preventDefault });
  el.dispatch("keydown", { key: "Enter", preventDefault });
  el.dispatch("cancel", { preventDefault });
  assert.equal(prevented, 3);
  assert.deepEqual(views.map((v) => [v.node, v.kind, v.value]), [[A + 1, EVENT.ACTIVATE, "77"]]);
});

test("a dialog the browser closed is shown again while the core keeps it", () => {
  const { dom, root } = rig();
  dom.apply(frame(dialog("1")));
  const el = root.childNodes[0].childNodes[0];
  calls.length = 0;
  el._open = false;
  el.dispatch("close", {});
  assert.deepEqual(calls[0], ["modal", "1"]);
  calls.length = 0;
  dom.apply(frame([[OP.CLEAR, HOST]]));
  el._open = false;
  el.dispatch("close", {});
  assert.deepEqual(calls, []);
});

test("a busy run worker does not mark the dialog's host stale", () => {
  const { dom, root } = rig();
  dom.apply(frame(dialog("1")));
  dom.updating(true);
  assert.equal(root.childNodes[0].getAttribute("data-wb-updating"), null);
});

/** The box's measures, as a browser lays it out: the tests set them before the dialog is drawn. */
const size = { scroll: 0, client: 0 };
const isBox = (el) => el.hasAttribute(HELD_MARK.BOX);
Object.defineProperty(El_.prototype, "scrollHeight", { get() { return isBox(this) ? size.scroll : 0; }, configurable: true });
Object.defineProperty(El_.prototype, "scrollTop", { get() { return this._top ?? 0; }, set(v) { this._top = v; }, configurable: true });
Object.defineProperty(El_.prototype, "clientHeight", { get() { return isBox(this) ? size.client : 0; }, configurable: true });

/** A dialog with its box and the words that say there is more, drawn with a box `scroll` high that shows `client`. */
function scrolled(scroll, client) {
  Object.assign(size, { scroll, client });
  const r = rig();
  r.dom.apply(frame([
    ...dialog("1"),
    [OP.CREATE, A + 3, A, 0, "span"],
    [OP.ATTR, A + 3, HELD_MARK.MORE, ""],
    [OP.CREATE, A + 4, A, 0, "div"],
    [OP.ATTR, A + 4, HELD_MARK.BOX, ""],
  ]));
  const el = r.root.childNodes[0].childNodes[0];
  const [more, box] = [el.childNodes[2], el.childNodes[3]];
  const scrollTo = (top) => { box.scrollTop = top; box.dispatch("scroll", {}); };
  return { ...r, more, box, scrollTo, below: () => more.hasAttribute(HELD_MARK.BELOW) };
}

test("a box that holds more than it shows says so until its end has been in view", () => {
  const { below, scrollTo, paint } = scrolled(500, 100);
  paint();
  assert.equal(below(), true);
  scrollTo(200);
  assert.equal(below(), true, "not at the end yet");
  scrollTo(400);
  assert.equal(below(), false);
  scrollTo(0);
  assert.equal(below(), false, "the end has been in view");
});

test("a box that shows all it holds says nothing", () => {
  const { below, paint } = scrolled(100, 100);
  paint();
  assert.equal(below(), false);
});

test("a box not yet laid out is measured again once painted", () => {
  const { below, paint } = scrolled(0, 0);
  assert.equal(below(), false);
  Object.assign(size, { scroll: 500, client: 100 });
  paint();
  assert.equal(below(), true);
});
