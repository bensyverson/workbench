// @ts-nocheck: a stand-in page, which TypeScript cannot follow here.
// The shell's wiring of a pointer, over the least of a page it needs: a drag press whose release never reaches the page
// (a menu or a dialog took it) must not carry into the next press, and a click sends only for what its press began
// on. The case is a card on a board.
import { test } from "node:test";
import assert from "node:assert/strict";

/** Listeners by type and phase, as the DOM keeps them: enough to dispatch to a view and then its document. */
class Target {
  listeners = [];
  addEventListener(type, fn, capture = false) { this.listeners.push({ type, fn, capture }); }
  removeEventListener(type, fn, capture = false) { this.listeners = this.listeners.filter((l) => !(l.type === type && l.fn === fn && l.capture === capture)); }
  fire(ev, capture) { for (const l of this.listeners.filter((x) => x.type === ev.type && (capture === undefined || x.capture === capture))) l.fn(ev); }
}

const page = Object.assign(new Target(), { head: { appendChild() {} }, getElementById: () => ({}), elementsFromPoint: () => [] });
let Shell;
globalThis.Element = class extends Target {};
globalThis.HTMLElement = class extends Element {
  ownerDocument = page;
  events = [];
  contains() { return true; }
  querySelectorAll() { return []; }
  setPointerCapture() {}
  hasPointerCapture() { return false; }
  setAttribute() {}
  removeAttribute() {}
  dispatchEvent(ev) { this.events.push(ev.detail); return true; }
};
globalThis.customElements = { get: () => undefined, define: (_tag, c) => { Shell = c; } };
await import("../shell.js");

/** A drag handle in the view. */
function handle(card) {
  const attrs = { "wb-drag": "move", "wb-value": `{"card":${card}}` };
  const el = new Element();
  Object.assign(el, { localName: "div", getAttributeNames: () => Object.keys(attrs), getAttribute: (k) => attrs[k] ?? null });
  el.closest = (selector) => (selector.includes("wb-drag") ? el : null);
  return el;
}

/** One pointer event on `target`, in the page's order: the document's capture, the view, the document's bubble. */
function fire(view, type, target, x, pointerId = 1) {
  const ev = { type, target, pointerId, button: 0, clientX: x, clientY: 0, timeStamp: x, preventDefault() {} };
  page.fire(ev, true);
  view.fire(ev);
  page.fire(ev, false);
}

test("a new press by a held pointer says its release was lost: the old drag is let go, and the press is the new one", () => {
  const view = new Shell();
  view.connectedCallback();
  fire(view, "pointerdown", handle(1), 0);
  const second = handle(2);
  fire(view, "pointerdown", second, 100);
  fire(view, "pointermove", second, 140);
  fire(view, "pointerup", second, 140);
  assert.deepEqual(view.events, [{ control: "move", value: { card: 2 }, phase: "commit", time: 140 }]);
  assert.deepEqual(page.listeners.filter((l) => l.type.startsWith("pointer") && !l.capture), [], "no listener is left on the page");
});

test("another pointer's press leaves a held drag as it is", () => {
  const view = new Shell();
  view.connectedCallback();
  const first = handle(1);
  fire(view, "pointerdown", first, 0);
  fire(view, "pointermove", first, 40);
  fire(view, "pointerdown", handle(2), 100, 2);
  fire(view, "pointerup", first, 40);
  assert.deepEqual(view.events.map((d) => d.value), [{ card: 1 }]);
});

/** An element that sends on a click, and what a press inside it targets. */
function sender(card) {
  const attrs = { "wb-control": "star", "wb-value": `{"card":${card}}` };
  const el = new Element();
  Object.assign(el, { localName: "div", attrs, getAttributeNames: () => Object.keys(attrs), getAttribute: (k) => attrs[k] ?? null });
  el.closest = (selector) => (selector.startsWith("[wb-control]") ? el : null);
  const child = Object.assign(new Element(), { closest: (selector) => el.closest(selector) });
  return { el, child, attrs };
}
const nowhere = () => Object.assign(new Element(), { closest: () => null });

function clicks() {
  const view = new Shell();
  view.connectedCallback();
  const fireOn = (type, target, more = {}) => view.fire({ type, target, pointerId: 1, button: 0, isPrimary: true, detail: 1, clientX: 0, clientY: 0, timeStamp: 5, preventDefault() {}, ...more });
  return { view, press: (t, more) => fireOn("pointerdown", t, more), click: (t, detail = 1) => fireOn("click", t, { detail }), cancel: (t) => fireOn("pointercancel", t), sent: () => view.events.map((d) => d.value.card) };
}

test("a click sends for the element its press began on, between its children too, and not for one it moved to", () => {
  const r = clicks(), a = sender(1), around = sender(9);
  r.press(a.el); r.click(a.el);
  // the pointer moved from the child to the element's own ground: the browser clicks the element
  r.press(a.child); r.click(a.el);
  assert.deepEqual(r.sent(), [1, 1]);
  // pressed on a card, released outside it: the browser clicks what holds both, which sends too
  r.press(a.el); r.click(around.el);
  // pressed on nothing that sends, and a patch put a sender under the pointer
  r.press(nowhere()); r.click(a.el);
  assert.deepEqual(r.sent(), [1, 1]);
});

test("a click sends what was read at the press: a patch that gave the element another item changes nothing", () => {
  const r = clicks(), a = sender(1);
  r.press(a.child);
  a.attrs["wb-value"] = '{"card":2}';
  r.click(a.el);
  assert.deepEqual(r.sent(), [1]);
});

test("a key's click or el.click() sends the element as it is, and another button's press is not what a click began on", () => {
  const r = clicks(), a = sender(1), b = sender(2);
  r.click(a.el, 0);
  r.press(b.el); r.click(a.el, 0);
  assert.deepEqual(r.sent(), [1, 1]);
  r.press(a.el); r.press(b.el, { button: 2 }); r.press(b.el, { isPrimary: false, pointerId: 2 }); r.click(a.el);
  assert.deepEqual(r.sent(), [1, 1, 1]);
  r.press(b.el); r.cancel(b.el); r.click(a.el);
  assert.deepEqual(r.sent(), [1, 1, 1, 1]);
});

test("a handle with a click and a drag still clicks when pressed and let go in place", () => {
  const r = clicks(), a = sender(3);
  Object.assign(a.attrs, { "wb-drag": "move" });
  a.el.closest = (selector) => (selector.startsWith("[wb-control]") || selector.includes("wb-drag") ? a.el : null);
  r.press(a.el);
  fire(r.view, "pointerup", a.el, 0);
  r.click(a.el);
  assert.deepEqual(r.sent(), [3]);
});
