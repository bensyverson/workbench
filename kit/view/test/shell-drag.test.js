// @ts-nocheck: a stand-in page, which TypeScript cannot follow here.
// The shell's wiring of a pointer, over the least of a page it needs: a drag press whose release never reaches the page
// (a menu or a dialog took it) must not carry into the next press, and a click sends only for what its press began
// on, and a release outside the view cancels. The case is a card on a board.
import { test } from "node:test";
import assert from "node:assert/strict";

/** Listeners by type and phase, as the DOM keeps them: enough to dispatch to a view and then its document. */
class Target {
  listeners = [];
  addEventListener(type, fn, capture = false) { this.listeners.push({ type, fn, capture }); }
  removeEventListener(type, fn, capture = false) { this.listeners = this.listeners.filter((l) => !(l.type === type && l.fn === fn && l.capture === capture)); }
  fire(ev, capture) { for (const l of this.listeners.filter((x) => x.type === ev.type && (capture === undefined || x.capture === capture))) l.fn(ev); }
}

const page = Object.assign(new Target(), { head: { appendChild() {} }, getElementById: () => ({}), elementsFromPoint: () => [], body: {}, documentElement: { clientWidth: 2000, clientHeight: 2000 }, defaultView: { getComputedStyle: () => ({ overflowX: "visible", overflowY: "visible" }) } });
const frames = [];
globalThis.requestAnimationFrame = (fn) => frames.push(fn);
const nextFrame = () => frames.splice(0).forEach((fn) => fn());
globalThis.getComputedStyle = () => ({ getPropertyValue: () => "" });
let Shell;
globalThis.Element = class extends Target {};
globalThis.HTMLElement = class extends Element {
  ownerDocument = page;
  events = [];
  contains() { return true; }
  // the view's box on the page: every test releases in it unless it says otherwise
  parentElement = null;
  offsetWidth = 1000;
  offsetHeight = 100;
  scrollWidth = 1000;
  scrollHeight = 100;
  getBoundingClientRect() { return { left: 0, top: 0, width: 1000, height: 100, right: 1000, bottom: 100 }; }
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

function shown(attrs) {
  const view = new Shell();
  view.connectedCallback();
  const el = new Element();
  Object.assign(el, { localName: "div", getAttributeNames: () => Object.keys(attrs), getAttribute: (k) => attrs[k] ?? null });
  el.closest = (selector) => (Object.keys(attrs).some((k) => selector.includes(`[${k}]`)) ? el : null);
  return { view, el };
}

test("a drag released outside the view cancels as Escape does: previews go on out there, and no commit follows", () => {
  const { view, el } = shown({ "wb-drag": "move", "wb-value": '{"card":1}', "wb-phase": "phase" });
  fire(view, "pointerdown", el, 10);
  fire(view, "pointermove", el, 40);
  nextFrame();
  fire(view, "pointermove", el, 1500);
  nextFrame();
  fire(view, "pointerup", el, 1500);
  assert.deepEqual(view.events.map((d) => [d.value.phase, d.phase]), [["preview", "preview"], ["cancel", "commit"]]);
});

test("a drag that left the view and came back commits, and one with no phase released outside sends nothing", () => {
  const back = shown({ "wb-drag": "move", "wb-value": '{"card":1}' });
  fire(back.view, "pointerdown", back.el, 10);
  fire(back.view, "pointermove", back.el, 1500);
  fire(back.view, "pointerup", back.el, 60);
  assert.deepEqual(back.view.events.map((d) => d.phase), ["commit"]);
  const out = shown({ "wb-drag": "move", "wb-value": '{"card":1}' });
  fire(out.view, "pointerdown", out.el, 10);
  fire(out.view, "pointermove", out.el, 1500);
  fire(out.view, "pointerup", out.el, 1500);
  assert.deepEqual(out.view.events, []);
});

function gripped() {
  const r = shown({ "wb-grip": "end" });
  r.view.snapshot = { grips: [{ id: "end", index: 0 }], frame: { extent: { min: [0, 0], max: [100, 10] } } };
  return r;
}

test("a Grip released outside the view cancels, and one that came back commits", () => {
  const out = gripped();
  fire(out.view, "pointerdown", out.el, 500);
  fire(out.view, "pointermove", out.el, 1500);
  fire(out.view, "pointerup", out.el, 1500);
  assert.deepEqual(out.view.events.map((d) => d.phase), ["preview", "preview", "cancel"]);
  const back = gripped();
  fire(back.view, "pointerdown", back.el, 500);
  fire(back.view, "pointermove", back.el, 1500);
  fire(back.view, "pointerup", back.el, 600);
  assert.deepEqual(back.view.events.map((d) => d.phase), ["preview", "preview", "commit"]);
});

test("a click on a handle that overhangs the view still commits", () => {
  const { view, el } = gripped();
  fire(view, "pointerdown", el, 1002);
  fire(view, "pointerup", el, 1002);
  assert.deepEqual(view.events.map((d) => d.phase), ["preview", "commit"]);
});

test("a bound range input released outside the view is put back, and its change is not sent", () => {
  const attrs = { "wb-param": "gain" };
  const view = new Shell();
  view.connectedCallback();
  const el = Object.assign(new Element(), { localName: "input", type: "range", value: "2", min: "0", max: "10", getAttributeNames: () => Object.keys(attrs), getAttribute: (k) => attrs[k] ?? null });
  el.closest = (s) => (s.includes("[wb-param]") || s.startsWith("input") ? el : null);
  const on = (type) => view.fire({ type, target: el, timeStamp: 5 });
  fire(view, "pointerdown", el, 10);
  el.value = "7";
  on("input");
  fire(view, "pointerup", el, 1500);
  on("change");
  assert.deepEqual(view.events.map((d) => [d.value, d.phase]), [[7, "preview"], [2, "preview"]]);
  assert.equal(el.value, "2");
});

/**
 * `<div wb-control="star"><label>words <input/></label></div>` and what the browser does on it: a click on the words is
 * followed by one on the input, with detail 0, and by the input's change.
 */
function labeled(boxAttrs = {}, type = "checkbox") {
  const view = new Shell();
  view.connectedCallback();
  const row = sender(7);
  const box = Object.assign(new Element(), { localName: "input", type, value: "on", checked: true, getAttributeNames: () => Object.keys(boxAttrs), getAttribute: (k) => boxAttrs[k] ?? null, matches: () => false });
  box.contains = (x) => x === box;
  const label = Object.assign(new Element(), { localName: "label", control: box, contains: (x) => x === label || x === box });
  const find = (own) => (selector) => {
    if (selector.startsWith("[wb-control]")) return own === box && Object.keys(boxAttrs).some((k) => selector.includes(`[${k}]`)) ? box : row.el;
    if (selector.split(", ").includes("label")) return own === box ? box : label;
    return null;
  };
  label.closest = find(label);
  box.closest = find(box);
  const click = (target, detail) => view.fire({ type: "click", target, detail, timeStamp: 5 });
  const press = (target) => view.fire({ type: "pointerdown", target, pointerId: 1, button: 0, isPrimary: true, clientX: 0, clientY: 0, timeStamp: 5, preventDefault() {} });
  const change = () => view.fire({ type: "change", target: box, timeStamp: 5 });
  return {
    view,
    words: () => { press(label); click(label, 1); click(box, 0); change(); },
    itself: () => { press(box); click(box, 1); change(); },
    key: () => { click(box, 0); change(); },
  };
}

test("one click on a label's words sends the element around them once, as a click on the box itself and a key do", () => {
  for (const gesture of ["words", "itself", "key"]) {
    const r = labeled();
    r[gesture]();
    assert.deepEqual(r.view.events.map((d) => d.value), [{ card: 7 }], gesture);
  }
});

test("one click on the words of a bound checkbox sends the checkbox's own change and nothing else", () => {
  for (const gesture of ["words", "itself", "key"]) {
    const r = labeled({ "wb-param": "on" });
    r[gesture]();
    assert.deepEqual(r.view.events.map((d) => [d.param, d.value]), [["on", true]], gesture);
  }
});

test("the words of a bound text input's label still send the element around them, once", () => {
  const r = labeled({ "wb-param": "name" }, "text");
  r.words();
  assert.deepEqual(r.view.events.map((d) => d.param ?? d.value.card), [7, "name"]);
});

/**
 * A stand-in element tree whose `closest` walks up and matches the selectors the shell asks (tags, `[attr]`,
 * `tag[attr]`), so a sender can sit inside a label, or be a label's control, as well as around one.
 */
function tree(tag, attrs = {}, children = [], more = {}) {
  const el = Object.assign(new Element(), { localName: tag, parent: null, getAttributeNames: () => Object.keys(attrs), getAttribute: (k) => attrs[k] ?? null, matches: () => false }, more);
  const is = (node, part) => {
    const [, name, attr] = /^([a-z]*)(?:\[([a-z-]+)\])?/.exec(part.trim());
    return (!name || node.localName === name) && (!attr || node.getAttribute(attr) !== null);
  };
  el.closest = (selector) => { for (let n = el; n; n = n.parent) if (selector.split(",").some((p) => is(n, p))) return n; return null; };
  el.contains = (x) => { for (let n = x; n; n = n.parent) if (n === el) return true; return false; };
  for (const child of children) child.parent = el;
  return el;
}

/** A view, and what a person's pointer click does on it in a browser. */
function pointer() {
  const view = new Shell();
  view.connectedCallback();
  let prevented = false;
  const press = (target) => view.fire({ type: "pointerdown", target, pointerId: 1, button: 0, isPrimary: true, clientX: 0, clientY: 0, timeStamp: 5, preventDefault() {} });
  const click = (target, detail) => view.fire({ type: "click", target, detail, timeStamp: 5, preventDefault() { prevented = true; } });
  /** A click on `target`: unless cancelled, a label then clicks `control`, which changes a checkbox. */
  const person = (target, control = null) => {
    prevented = false;
    press(target);
    click(target, 1);
    if (prevented || !control) return { toggled: false };
    click(control, 0);
    if (control.type !== "checkbox") return { toggled: false };
    view.fire({ type: "change", target: control, timeStamp: 5 });
    return { toggled: true };
  };
  return { view, press, click, person, sent: () => view.events.map((d) => d.control ?? d.param) };
}

for (const [what, bind] of [["a bound", { "wb-control": "done" }], ["an unbound", {}]]) {
  test(`a sender inside the label of ${what} checkbox sends its own click only, and the box does not toggle`, () => {
    const box = tree("input", bind, [], { type: "checkbox", value: "on", checked: true });
    const word = tree("b");
    const remove = tree("span", { "wb-control": "remove", "wb-value": "{}" }, [word]);
    const text = tree("em");
    tree("label", {}, [box, text, remove], { control: box });
    for (const target of [remove, word]) {
      const p = pointer();
      assert.equal(p.person(target, box).toggled, false);
      assert.deepEqual(p.sent(), ["remove"]);
    }
    // the words beside it still change the box
    const p = pointer();
    assert.equal(p.person(text, box).toggled, true);
    assert.deepEqual(p.sent(), bind["wb-control"] ? ["done"] : []);
  });
}

/** `<li wb-control=open><label for=d><em>Delete</em></label><button id=d wb-control=del>`, with the label's own attributes. */
function labelBeside(labelAttrs = {}, buttonAttrs = { "wb-control": "del", "wb-value": '{"card":1}' }) {
  const button = tree("button", buttonAttrs);
  const words = tree("em");
  const label = tree("label", labelAttrs, [words], { control: button });
  tree("li", { "wb-control": "open", "wb-value": "{}" }, [label, button]);
  return { button, words, attrs: buttonAttrs };
}

test("the words of a label whose button sends stand for the button, not for what is around them", () => {
  const p = pointer(), r = labelBeside();
  p.person(r.words, r.button);
  assert.deepEqual(p.sent(), ["del"]);
  p.person(r.button);
  assert.deepEqual(p.sent(), ["del", "del"]);
});

test("a labelled button's click from its words sends what the button said at the press", () => {
  const p = pointer(), r = labelBeside();
  p.press(r.words);
  r.attrs["wb-value"] = '{"card":2}';
  p.click(r.words, 1);
  p.click(r.button, 0);
  assert.deepEqual(p.view.events.map((d) => d.value), [{ card: 1 }]);
});

test("a label that sends is nearer the click than its button, and a button that sends nothing leaves the click to what is around", () => {
  const own = pointer(), a = labelBeside({ "wb-control": "help", "wb-value": "{}" });
  own.person(a.words, a.button);
  assert.deepEqual(own.sent(), ["help"]);
  const plain = pointer(), b = labelBeside({}, {});
  plain.person(b.words, b.button);
  assert.deepEqual(plain.sent(), ["open"]);
});

function slid() {
  const attrs = { "wb-param": "gain" };
  const view = new Shell();
  view.connectedCallback();
  const el = Object.assign(new Element(), { localName: "input", type: "range", value: "2", min: "0", max: "10", getAttributeNames: () => Object.keys(attrs), getAttribute: (k) => attrs[k] ?? null });
  el.closest = (s) => (s.includes("[wb-param]") || s.startsWith("input") ? el : null);
  fire(view, "pointerdown", el, 10);
  el.value = "7";
  view.fire({ type: "input", target: el, timeStamp: 5 });
  return { view, el };
}

test("a slider whose pointerup is lost is forgotten at the next press anywhere: a later release writes nothing", () => {
  const { view, el } = slid();
  // a press elsewhere on the page, then let go outside the view
  const elsewhere = { type: "pointerdown", pointerId: 1, button: 0, isPrimary: true, clientX: 1500, clientY: 0 };
  page.fire(elsewhere, true);
  page.fire({ ...elsewhere, type: "pointerup" }, true);
  assert.deepEqual(view.events.map((d) => d.value), [7]);
  assert.equal(el.value, "7");
  view.disconnectedCallback();
});

// isPrimary is per pointer type: a mouse or pen beside a finger is primary too
test("a primary pointer of another type, pressing here or elsewhere, leaves a held slider held", () => {
  for (const target of ["elsewhere on the page", "in the view"]) {
    const { view, el } = slid();
    const mouse = { pointerId: 2, pointerType: "mouse", button: 0, isPrimary: true, clientX: 500, clientY: 0, preventDefault() {} };
    const here = Object.assign(new Element(), { closest: () => null });
    for (const type of ["pointerdown", "pointerup", "pointercancel"]) {
      const ev = { ...mouse, type, target: here };
      page.fire(ev, true);
      if (target === "in the view") view.fire(ev);
    }
    // still the person's: the snapshot does not take it back from under the finger
    nextFrame(); nextFrame();
    fire(view, "pointerup", el, 1500);
    assert.deepEqual(view.events.map((d) => d.value), [7, 2], target);
    view.disconnectedCallback();
  }
});

test("a second finger's press leaves a held slider held", () => {
  const { view, el } = slid();
  page.fire({ type: "pointerdown", pointerId: 2, button: 0, isPrimary: false, clientX: 1500, clientY: 0 }, true);
  fire(view, "pointerup", el, 1500);
  assert.deepEqual(view.events.map((d) => d.value), [7, 2]);
  view.disconnectedCallback();
});
