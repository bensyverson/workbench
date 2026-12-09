// web/dom.js acts on two marks a node may carry, by their words alone: `data-wb-enter="submit"` (Return in the box sends its
// value as an ACTIVATE; Shift+Return stays a line break) and `data-wb-scroll="end"` (a scrolling box keeps its end in view as
// it grows, unless the person scrolled up). No browser: view-dom.mjs is a fake.
import { test } from "node:test";
import assert from "node:assert/strict";
import { CLEAR_MARK, ENTER_MARK, EVENT, EVENT_WORDS, OP, REVEAL_MARK, SCROLL_MARK, VIEW_NODE_BASE } from "../abi.js";
import { createDom } from "../dom.js";
import { installViewDom } from "./view-dom.mjs";

const A = VIEW_NODE_BASE;
const O = OP;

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

function decode(bytes) {
  const w = new Uint32Array(bytes.buffer, bytes.byteOffset, bytes.byteLength / 4);
  const len = w[EVENT_WORDS.VALUE_LEN];
  const at = (EVENT_WORDS.WORDS + w[EVENT_WORDS.UNDER_LEN]) * 4;
  return { node: w[EVENT_WORDS.NODE], kind: w[EVENT_WORDS.KIND], value: new TextDecoder().decode(bytes.subarray(at, at + len)) };
}

function rig() {
  const { doc, root } = installViewDom();
  const views = [];
  const dom = createDom(root, { event() {}, mountEditor() {}, view: (b) => views.push(decode(b)) });
  const press = (el, init) => {
    const ev = { type: "keydown", target: el, prevented: false, preventDefault() { ev.prevented = true; }, ...init };
    for (const l of [...(doc.listeners.keydown || [])]) l.f(ev);
    return ev;
  };
  return { doc, root, dom, views, press };
}

const enter = { code: "Enter", key: "Enter", keyCode: 13 };

test("Return in a box marked to submit sends its value as an ACTIVATE and stops the line break", () => {
  const { root, dom, views, press } = rig();
  dom.apply(frame([[O.CREATE, A, 0, 0, "textarea"], [O.ATTR, A, ENTER_MARK.ATTR, ENTER_MARK.SUBMIT]]));
  const box = root.childNodes[0];
  box.value = "make it two\nplease";
  const ev = press(box, enter);
  assert.ok(ev.prevented);
  assert.deepEqual(views, [{ node: A, kind: EVENT.ACTIVATE, value: "make it two\nplease" }]);
});

test("Shift+Return, a composition's Return and any other modified Return are the browser's", () => {
  const { root, dom, views, press } = rig();
  dom.apply(frame([[O.CREATE, A, 0, 0, "textarea"], [O.ATTR, A, ENTER_MARK.ATTR, ENTER_MARK.SUBMIT]]));
  const box = root.childNodes[0];
  box.value = "x";
  for (const init of [{ shiftKey: true }, { isComposing: true }, { keyCode: 229 }, { altKey: true }, { ctrlKey: true }, { metaKey: true }]) {
    assert.ok(!press(box, { ...enter, ...init }).prevented, JSON.stringify(init));
  }
  assert.ok(!press(box, { code: "KeyA", key: "a" }).prevented, "another key");
  assert.deepEqual(views, []);
});

test("Return in a box with no mark, or with another value, is the browser's", () => {
  const { root, dom, views, press } = rig();
  dom.apply(frame([
    [O.CREATE, A, 0, 0, "textarea"],
    [O.CREATE, A + 1, 0, 0, "textarea"], [O.ATTR, A + 1, ENTER_MARK.ATTR, "other"],
  ]));
  for (const box of root.childNodes) {
    box.value = "x";
    assert.ok(!press(box, enter).prevented);
  }
  assert.deepEqual(views, []);
});

test("a box the core did not make sends nothing", () => {
  const { doc, root, views, press } = rig();
  const stray = doc.createElement("textarea");
  stray.setAttribute(ENTER_MARK.ATTR, ENTER_MARK.SUBMIT);
  root.appendChild(stray);
  assert.ok(!press(stray, enter).prevented);
  assert.deepEqual(views, []);
});

/** Gives `el` the geometry of a scroller: `top` scrolled, `height` of content, `view` of it showing. */
function scroller(el, { top, height, view }) {
  el.scrollTop = top;
  el.scrollHeight = height;
  el.clientHeight = view;
}

test("a marked box that was at its end stays at its end as its content grows", () => {
  const { root, dom } = rig();
  dom.apply(frame([[O.CREATE, A, 0, 0, "div"], [O.ATTR, A, SCROLL_MARK.ATTR, SCROLL_MARK.END]]));
  const log = root.childNodes[0];
  scroller(log, { top: 100, height: 200, view: 100 });
  // the patch grows the content: the fake makes the new text taller
  dom.apply(frame([[O.CREATE, A + 1, A, 0, "p"]]));
  assert.equal(log.scrollTop, log.scrollHeight, "pinned");
});

test("a person who scrolled up keeps their place", () => {
  const { root, dom } = rig();
  dom.apply(frame([[O.CREATE, A, 0, 0, "div"], [O.ATTR, A, SCROLL_MARK.ATTR, SCROLL_MARK.END]]));
  const log = root.childNodes[0];
  scroller(log, { top: 20, height: 200, view: 100 });
  dom.apply(frame([[O.CREATE, A + 1, A, 0, "p"]]));
  assert.equal(log.scrollTop, 20);
});

test("a box with no mark is left where it is", () => {
  const { root, dom } = rig();
  dom.apply(frame([[O.CREATE, A, 0, 0, "div"]]));
  const log = root.childNodes[0];
  scroller(log, { top: 100, height: 200, view: 100 });
  dom.apply(frame([[O.CREATE, A + 1, A, 0, "p"]]));
  assert.equal(log.scrollTop, 100);
});

test("a changed clear mark empties the box even where a person is in it; its first value empties nothing", () => {
  const { doc, root, dom } = rig();
  dom.apply(frame([[O.CREATE, A, 0, 0, "textarea"], [O.ATTR, A, CLEAR_MARK.ATTR, "0"]]));
  const box = root.childNodes[0];
  box.value = "typed before the first mark was seen";
  doc.activeElement = box;
  dom.apply(frame([[O.ATTR, A, CLEAR_MARK.ATTR, "0"]]));
  assert.equal(box.value, "typed before the first mark was seen", "the same value empties nothing");
  dom.apply(frame([[O.ATTR, A, CLEAR_MARK.ATTR, "1"]]));
  assert.equal(box.value, "", "emptied while focused");
  box.value = "the next words";
  dom.apply(frame([[O.PROP, A, "value", "something the page holds"]]));
  assert.equal(box.value, "the next words", "a value is still not written under a person's typing");
});

test("a node whose reveal mark is set or changes is scrolled into view once the frame's patches are all in, and a removed mark does nothing", () => {
  const { doc, root, dom } = rig();
  const seen = [];
  const create = doc.createElement.bind(doc);
  doc.createElement = (t) => {
    const e = create(t);
    e.scrollIntoView = (opts) => seen.push([e, root.childNodes.length, opts]);
    return e;
  };
  dom.apply(frame([[O.CREATE, A, 0, 0, "h2"], [O.ATTR, A, REVEAL_MARK.ATTR, "1"], [O.CREATE, A + 1, 0, 0, "p"]]));
  assert.equal(seen.length, 1);
  assert.equal(seen[0][0], root.childNodes[0]);
  assert.equal(seen[0][1], 2, "the later sibling was in before the scroll");
  assert.deepEqual(seen[0][2], { block: "start" });
  dom.apply(frame([[O.ATTR, A, REVEAL_MARK.ATTR, "2"]]));
  assert.equal(seen.length, 2, "a new value asks again");
  dom.apply(frame([[O.REMOVE_ATTR, A, REVEAL_MARK.ATTR]]));
  assert.equal(seen.length, 2, "taking the mark off scrolls nothing");
});

test("a box made with the clear mark is not emptied by it", () => {
  const { root, dom } = rig();
  dom.apply(frame([[O.CREATE, A, 0, 0, "textarea"], [O.PROP, A, "value", "kept"], [O.ATTR, A, CLEAR_MARK.ATTR, "3"]]));
  assert.equal(root.childNodes[0].value, "kept");
});
