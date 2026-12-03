// @ts-nocheck: a stand-in DOM, which TypeScript cannot follow here.
// The editor showing the Core's selection (a tool's reveal): the line is marked behind the textarea (or on its line in
// the read-only view) and scrolled into view, the textarea is not focused (it would take the run's keys), and the mark
// goes when the text moves, since the line may then be another's.
import { test } from "node:test";
import assert from "node:assert/strict";

const scrolled = [], focused = [];
class FakeNode {
  constructor(tag) { this.tag = tag; this.attrs = {}; this.children = []; this.own = ""; this.classList = { names: new Set(), toggle: (n, on) => { if (on) this.classList.names.add(n); else this.classList.names.delete(n); } }; }
  setAttribute(k, v) { this.attrs[k] = v; }
  append(...c) { this.children.push(...c); }
  replaceChildren(...c) { this.children = [...c]; this.own = ""; }
  get textContent() { return this.own + this.children.map((c) => c.textContent).join(""); }
  set textContent(t) { this.children = []; this.own = t; }
  scrollIntoView(o) { scrolled.push([this, o]); }
  focus() { focused.push(this); }
}
globalThis.Node = FakeNode;
globalThis.document = { createElement: (tag) => new FakeNode(tag), createTextNode: (text) => Object.assign(new FakeNode("#text"), { own: text }) };
const { createEditorPanel } = await import("../editor-panel.js");

const all = (n) => [n, ...n.children.flatMap(all)];
const SOURCE = "one\ntwo\n\nfour";

function panel(text = SOURCE) {
  scrolled.length = 0;
  focused.length = 0;
  const box = new FakeNode("div");
  const core = { opened: 1, loaded: { source: SOURCE, sourceName: "lesson.js" }, text, canUndo: false, canRedo: false, apply: async () => {}, undo: async () => {}, redo: async () => {}, packageFiles: () => [] };
  const p = createEditorPanel({ box: () => box, core });
  p.build();
  const find = (tag) => all(box).find((n) => n.tag === tag);
  return { p, box, core, find, marks: () => all(box).filter((n) => n.tag === "mark"), mirror: () => find("pre"), lines: () => all(box).filter((n) => n.attrs.class === "ln") };
}
const at = (line) => ({ file: "lesson.js", line });

test("reveal marks the line in the mirror and scrolls it into view, without taking the focus", () => {
  const t = panel();
  t.p.reveal(at(2));
  const [mark] = t.marks();
  assert.equal(mark.textContent, "two");
  assert.equal(t.mirror().children[0].textContent, "one\n", "what is before it keeps the mark on its own line");
  assert.deepEqual(scrolled.map(([n, o]) => [n, o.block]), [[mark, "center"]]);
  assert.deepEqual(focused, []);
});

test("another reveal moves the one mark, the same one scrolls again, and an empty line can be marked", () => {
  const t = panel();
  t.p.reveal(at(2));
  t.p.reveal(at(3));
  assert.deepEqual(t.marks().map((m) => m.textContent), [" "]);
  t.p.reveal(at(4));
  t.p.reveal(at(4));
  assert.deepEqual(t.marks().map((m) => m.textContent), ["four"]);
  assert.equal(scrolled.length, 4);
});

test("no selection takes the mark away and leaves the mirror as the text", () => {
  const t = panel();
  t.p.reveal(at(1));
  t.p.reveal(null);
  assert.deepEqual(t.marks(), []);
  assert.equal(t.mirror().textContent, SOURCE + "\n");
});

test("typing takes the mark away, since the line may now be another's, and so does a write", () => {
  const t = panel();
  t.p.reveal(at(2));
  const area = t.find("textarea");
  area.value = "zero\n" + SOURCE;
  area.oninput();
  assert.deepEqual(t.marks(), []);
  assert.equal(t.mirror().textContent, area.value + "\n");
  t.p.reveal(at(2));
  t.core.text = "written";
  t.p.show(true);
  assert.deepEqual(t.marks(), []);
  assert.equal(t.mirror().textContent, "written\n");
});

test("a line of a draft that has fewer lines marks nothing", () => {
  const t = panel("only");
  t.p.reveal(at(3));
  assert.deepEqual(t.marks(), []);
  assert.deepEqual(scrolled, []);
});

test("the read-only view marks its own line, one at a time", () => {
  const t = panel(null);
  t.p.reveal(at(2));
  const marked = () => t.lines().map((l) => l.classList.names.has("revealed"));
  assert.deepEqual(marked(), [false, true, false, false]);
  assert.equal(scrolled[0][0], t.lines()[1]);
  t.p.reveal(at(4));
  assert.deepEqual(marked(), [false, false, false, true]);
  t.p.reveal(null);
  assert.deepEqual(marked(), [false, false, false, false]);
});

test("a view built for an earlier workbench is not marked", () => {
  const t = panel();
  t.core.opened = 2;
  t.p.reveal(at(2));
  assert.deepEqual(t.marks(), []);
});
