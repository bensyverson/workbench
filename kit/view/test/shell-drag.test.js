// @ts-nocheck: a stand-in page, which TypeScript cannot follow here.
// The shell's hold on a drag's pointer, over the least of a page it needs: a press whose release never reaches the page
// (a menu or a dialog took it) must not carry into the next press. The case is a card on a board.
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
