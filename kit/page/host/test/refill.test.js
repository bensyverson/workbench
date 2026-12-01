// @ts-nocheck: a stand-in page, which TypeScript cannot follow here.
// What is redrawn while a person can press it keeps its elements: a button replaced between press and release gets no
// click (Safari). A part's tiles are redrawn every frame, the Tests row on every progress report. The case is a
// pantry's tile with a sweep, and its tests.
import { test } from "node:test";
import assert from "node:assert/strict";
import { h, refill } from "../dom.js";
import { componentView, testRow } from "../views.js";

globalThis.Node = class {};
class Text extends Node {
  nodeType = 3;
  writes = 0;
  #value;
  constructor(value) { super(); this.#value = value; }
  get nodeValue() { return this.#value; }
  set nodeValue(v) { this.writes++; this.#value = v; }
}
class El extends Node {
  nodeType = 1;
  childNodes = [];
  attrs = new Map();
  constructor(tag) { super(); this.tagName = tag.toUpperCase(); }
  setAttribute(k, v) { this.attrs.set(k, String(v)); }
  getAttribute(k) { return this.attrs.get(k) ?? null; }
  getAttributeNames() { return [...this.attrs.keys()]; }
  removeAttribute(k) { this.attrs.delete(k); }
  append(...nodes) { for (const n of nodes) this.appendChild(n); }
  appendChild(n) { n.parent?.removeChild(n); n.parent = this; this.childNodes.push(n); return n; }
  removeChild(n) { this.childNodes.splice(this.childNodes.indexOf(n), 1); n.parent = null; return n; }
  replaceChild(next, old) { next.parent?.removeChild(next); this.childNodes[this.childNodes.indexOf(old)] = next; next.parent = this; old.parent = null; return old; }
  getContext() { return null; }
  get textContent() { return this.childNodes.map((c) => (c.nodeType === 3 ? c.nodeValue : c.textContent)).join(""); }
}
globalThis.document = { createElement: (tag) => new El(tag), createTextNode: (text) => new Text(text) };

const find = (el, tag) => el.childNodes.flatMap((c) => (c.nodeType !== 1 ? [] : [...(c.tagName === tag ? [c] : []), ...find(c, tag)]));

/** The tile as panels() draws it: a live stat beside a sweep. */
function pantry() {
  const box = new El("div");
  const done = [];
  const draw = (stock, state) => {
    const spec = { stock };
    const io = { series: () => [], sweep: () => state, runSweep: (c) => done.push(["run", c.spec.stock]), cancelSweep: (c) => done.push(["cancel", c.spec.stock]), element: () => null };
    const runs = { kind: "runs", label: "Restock", spec: { param: "par", ...spec } };
    refill(box, [h("div", { class: "tile" }, h("h4", null, "Shelf"), componentView({ kind: "stat", label: "jars", text: String(stock) }, io), componentView(runs, io))]);
  };
  return { box, draw, done, button: () => find(box, "BUTTON")[0] };
}
const running = (progress) => ({ running: true, progress, result: null });

test("a tile redrawn with live values keeps the button under a press, and writes no label that has not changed", () => {
  const p = pantry();
  p.draw(3, null);
  const button = p.button(), label = button.childNodes[0];
  p.draw(4, null);
  p.draw(5, null);
  assert.equal(p.button(), button);
  assert.equal(button.childNodes[0], label);
  assert.equal(label.writes, 0);
  assert.match(p.box.textContent, /jars5/);
  button.onclick();
  assert.deepEqual(p.done, [["run", 5]], "it does what the newest drawing says");
});

test("a sweep's progress is written into the Cancel button's own text", () => {
  const p = pantry();
  p.draw(3, running(0.1));
  const button = p.button(), label = button.childNodes[0];
  p.draw(3, running(0.6));
  assert.equal(p.button(), button);
  assert.equal(button.childNodes[0], label);
  assert.equal(label.nodeValue, "Cancel (60%)");
  button.onclick();
  assert.deepEqual(p.done, [["cancel", 3]]);
});

test("a button that comes to do another thing is another element, so a press on the old one does not do it", () => {
  const p = pantry();
  p.draw(3, running(0.9));
  const cancel = p.button();
  p.draw(3, { running: false, progress: 1, result: { points: [{ x: 1, y: 2 }] } });
  assert.notEqual(p.button(), cancel);
  assert.equal(p.button().textContent, "Rerun");
});

test("a patch adds and removes what the drawing gains and loses, and takes back attributes and handlers", () => {
  const box = new El("div");
  refill(box, h("p", { class: "a", title: "t", onclick: () => 1 }, "one"), h("p", null, "two"));
  const first = box.childNodes[0], chart = h("canvas");
  refill(box, h("p", { class: "b" }, "one"));
  assert.equal(box.childNodes.length, 1);
  assert.equal(box.childNodes[0], first);
  assert.deepEqual([first.getAttribute("class"), first.getAttribute("title"), first.onclick], ["b", null, null]);
  refill(box, chart, "words", null, false);
  const drawing = h("canvas");
  refill(box, drawing, "words");
  assert.deepEqual([box.childNodes[0] === drawing, box.childNodes.length], [true, true && 2], "a canvas holds its own drawing, so the new one takes its place");
});

test("the Tests row keeps its Cancel button as progress is reported, and offers Open on a failure", () => {
  const box = new El("div");
  const done = [];
  const io = { run: () => done.push("run"), cancel: () => done.push("cancel"), open: (pkg, r, at) => done.push(["open", pkg, r.name, at]) };
  const draw = (tests) => refill(box, testRow(tests, io));
  draw({ running: true, progress: 0.2, packages: [] });
  const cancel = box.childNodes[0];
  draw({ running: true, progress: 0.5, packages: [] });
  assert.equal(box.childNodes[0], cancel);
  assert.equal(cancel.textContent, "Cancel (50%)");
  cancel.onclick();
  draw({ running: false, progress: 1, packages: [{ package: "pantry", results: [
    { name: "stocks", ok: true, diagnostics: [], log: [] },
    { name: "spoils", ok: false, log: [], T: 9, diagnostics: [{ at: 4 }] },
  ] }] });
  assert.notEqual(box.childNodes[0], cancel);
  assert.equal(box.childNodes[0].textContent, "Run tests");
  assert.match(box.textContent, /pass pantry\/stocks .*fail pantry\/spoils Open/);
  box.childNodes[0].onclick();
  find(box, "BUTTON")[1].onclick();
  assert.deepEqual(done, ["cancel", "run", ["open", "pantry", "spoils", 4]]);
});
