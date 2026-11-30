// @ts-nocheck: a stand-in DOM, which TypeScript cannot follow here.
// A tool's view on the page (tool-views.js): its panel's `layout` in the kit's panel element, handed the facts it reads
// whenever they differ, its acts sent to the Core, and a failure that never takes the diagnostics from a person or
// loops. The tool is a lesson's errors list, which no game has.
import { test } from "node:test";
import assert from "node:assert/strict";
import { defineTool } from "../../../define/index.js";

class FakeNode {
  constructor(tag) { this.tag = tag; this.attrs = {}; this.children = []; this.style = { setProperty() {} }; this.listeners = {}; this.parentNode = null; this.classList = { toggle() {} }; this.textContent = ""; }
  setAttribute(k, v) { this.attrs[k] = v; }
  append(...c) { for (const x of c) { this.children.push(x); if (x instanceof FakeNode) x.parentNode = this; } }
  replaceChildren(...c) { for (const x of this.children) if (x instanceof FakeNode) x.parentNode = null; this.children = []; this.append(...c); }
  addEventListener(type, fn) { (this.listeners[type] ??= []).push(fn); }
  dispatch(type, detail) { for (const fn of this.listeners[type] ?? []) fn({ detail }); }
}
class FakePanel extends FakeNode {
  constructor() { super("wb-panel"); this.given = []; }
  set snapshot(s) { this.given.push(s); this.layout(s); }
}
globalThis.Node = FakeNode;
globalThis.document = { createElement: (tag) => (tag === "wb-panel" ? new FakePanel() : new FakeNode(tag)), createTextNode: (text) => Object.assign(new FakeNode("#text"), { textContent: text }) };
globalThis.customElements = { get: () => true };
const { createToolViews } = await import("../tool-views.js");
const { createViewStage } = await import("../view-stage.js");

const errors = defineTool("errors", { reads: ["diagnostics"], acts: ["reveal"], views: { list: { panel: "./list.js", label: "Errors" } } });
const LEAF = { kind: "tool", tool: "errors", view: "list", label: "Errors", panel: "./list.js" };
const all = (n) => (n instanceof FakeNode ? [n, ...n.children.flatMap(all)] : []);
const text = (n) => all(n).map((x) => x.textContent).join(" ");
const tick = () => new Promise((r) => setTimeout(r, 0));

/** One tool view placed, over a stand-in Core: `list` is its diagnostics, which `listed` appends to as the Core would. */
async function placed(mod, o = {}) {
  const list = [], acted = [], frames = [];
  let reported = 0;
  const views = createToolViews({
    facts: (reads) => Object.fromEntries(reads.map((r) => [r, [...list]])),
    toolOf: o.toolOf ?? (() => errors),
    moduleUrl: () => ({ url: "x" }),
    importModule: async () => mod,
    act: (...args) => acted.push(args),
    // the Core lists a text once, and tells of a list that differs: so does this
    listed: (ds) => { for (const d of ds) if (!list.some((x) => x.message === d.message)) { list.push(d); reported++; views.update(); } },
    frame: (fn) => frames.push(fn),
    live: o.live ?? (() => true),
  });
  const slot = views.place(LEAF);
  await tick();
  /** Runs the frames asked for, at most `n`: a loop would never run out. */
  const settle = (n = 20) => { let i = 0; while (frames.length && i < n) { frames.shift()(); i++; } return frames.length; };
  return { views, slot, list, acted, frames, settle, panel: () => all(slot).find((x) => x.tag === "wb-panel"), reported: () => reported };
}

test("the tool's layout is set on the kit's panel element, which is handed the facts it reads", async () => {
  const layout = () => null;
  const t = await placed({ layout });
  t.settle();
  const el = t.panel();
  assert.ok(el, "mounted");
  assert.equal(el.layout, layout);
  assert.deepEqual(el.given, [{ diagnostics: [] }]);
  t.list.push({ message: "m" });
  t.views.update();
  t.views.update();
  assert.equal(t.frames.length, 1, "asked once, however often the facts differ within a frame");
  t.settle();
  assert.deepEqual(el.given.map((s) => s.diagnostics.length), [0, 1]);
});

test("a press that acts reaches the Core with the tool, its view and what it may do", async () => {
  const t = await placed({ layout: () => null });
  t.panel().dispatch("wb-act", { act: "reveal", with: { file: "lesson.js", line: 2 } });
  assert.deepEqual(t.acted, [[{ name: "errors", view: "list", acts: ["reveal"] }, "reveal", { file: "lesson.js", line: 2 }]]);
  assert.equal(t.reported(), 0);
});

test("a tool's view has no part: a control, param or edit send is refused, H018", async () => {
  const t = await placed({ layout: () => null });
  t.panel().dispatch("wb-param", { param: "reach", value: 3 });
  assert.deepEqual(t.list.map((d) => d.code), ["H018"]);
  assert.match(t.list[0].message, /errors\.view\.list/);
});

test("a layout that throws is one H015 the tool is handed, and never a loop, whatever the message says each time", async () => {
  let calls = 0;
  const t = await placed({ layout: ({ diagnostics }) => { calls++; throw new Error(`boom ${calls} with ${diagnostics.length}`); } });
  assert.equal(t.settle(50), 0, "the frames run out");
  assert.equal(t.reported(), 1);
  assert.deepEqual(t.list.map((d) => d.code), ["H015"]);
  assert.match(t.list[0].message, /errors\.view\.list.*boom/s);
  assert.match(t.list[0].message, /page's diagnostics/);
  assert.match(text(t.slot), /errors\.view\.list failed/);
  assert.equal(calls, 2, "it is handed its own failure once");
});

test("a tool that failed is shown again when a later list lays out", async () => {
  const t = await placed({ layout: ({ diagnostics }) => { if (!diagnostics.length) throw new Error("no empty state"); } });
  t.settle();
  assert.ok(t.panel(), "its own failure gave it a list it can lay out");
  assert.doesNotMatch(text(t.slot), /failed/);
});

test("a module with no layout, one that does not load, and a tool no package has: said, and its place says so", async () => {
  for (const [mod, o, says] of [
    [{ layout: 3 }, {}, /exports no layout/],
    [null, {}, /did not load|exports no layout/],
    [{ layout: () => null }, { toolOf: () => null }, /no package/],
  ]) {
    const t = await placed(mod, o);
    t.settle();
    assert.deepEqual(t.list.map((d) => d.code), ["H015"]);
    assert.match(t.list[0].message, says);
    assert.match(text(t.slot), /failed/);
  }
});

test("a view whose page has moved on mounts nothing", async () => {
  const t = await placed({ layout: () => null }, { live: () => false });
  t.settle();
  assert.equal(t.panel(), undefined);
});

test("the stage places a tool's leaf by asking for it, and hands it no run snapshot", async () => {
  const box = new FakeNode("div");
  const asked = [];
  const stage = createViewStage({ box, layout: LEAF, session: {}, moduleUrl: () => ({ url: null }), importModule: async () => ({}), listed: () => {}, generated: () => null, live: () => true, tool: (leaf) => { asked.push(leaf); return new FakeNode("section"); } });
  stage.frame();
  assert.deepEqual(asked, [LEAF]);
  assert.ok(all(box).some((n) => n.tag === "section"));
});

test("a part's panel that acts is refused, H018: only a tool's view acts", async () => {
  const listed = [];
  const leaf = { kind: "view", part: "log", view: "list", label: "List", element: null, module: "./p.js", panel: "./p.js", frame: null };
  const box = new FakeNode("div");
  createViewStage({ box, layout: leaf, session: { viewInstant: () => [0], viewSnapshot: () => ({}), recordOf: () => 0, partText: () => "" }, moduleUrl: () => ({ url: "x" }), importModule: async () => ({ layout: () => null }), listed: (ds) => listed.push(...ds), generated: () => null, live: () => true });
  await tick();
  all(box).find((n) => n.tag === "wb-panel").dispatch("wb-act", { act: "reveal", with: {} });
  assert.deepEqual(listed.map((d) => d.code), ["H018"]);
});
