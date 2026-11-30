// @ts-nocheck: a stand-in DOM, which TypeScript cannot follow here.
// A placed panel view on the page: its module's `layout` in the kit's element, <wb-panel>, which is handed snapshots
// and listened to as any view's element is; a failure reads as a view's failure does (H015 and the part's text).
import { test } from "node:test";
import assert from "node:assert/strict";

class FakeNode {
  constructor(tag) { this.tag = tag; this.attrs = {}; this.children = []; this.style = { setProperty() {} }; this.listeners = {}; this.parentNode = null; this.classList = { toggle() {} }; this.textContent = ""; }
  setAttribute(k, v) { this.attrs[k] = v; }
  append(...c) { for (const x of c) { this.children.push(x); if (x instanceof FakeNode) x.parentNode = this; } }
  replaceChildren(...c) { for (const x of this.children) if (x instanceof FakeNode) x.parentNode = null; this.children = []; this.append(...c); }
  addEventListener(type, fn) { (this.listeners[type] ??= []).push(fn); }
}
/** The element a panel is mounted in, as the stage meets it: what it was given, and a snapshot setter that may throw. */
class FakePanel extends FakeNode {
  constructor() { super("wb-panel"); this.given = []; }
  set snapshot(s) { this.given.push(s); this.layout(s); }
}
globalThis.Node = FakeNode;
globalThis.document = { createElement: (tag) => (tag === "wb-panel" ? new FakePanel() : new FakeNode(tag)), createTextNode: (text) => Object.assign(new FakeNode("#text"), { textContent: text }) };
globalThis.customElements = { get: () => true };
globalThis.requestAnimationFrame = (fn) => fn();
const { createViewStage } = await import("../view-stage.js");

const leaf = { kind: "view", part: "log", view: "list", label: "List", element: null, module: "./panel.js", panel: "./panel.js", frame: null };
const all = (n) => (n instanceof FakeNode ? [n, ...n.children.flatMap(all)] : []);

async function mount(mod) {
  const listed = [], events = [];
  let snapshot = { T: 0 };
  let instant = 0;
  const session = { viewInstant: () => [instant], viewSnapshot: () => snapshot, recordOf: () => "record", partText: () => "found 3", viewEvent: (...args) => { events.push(args); return [{ code: "N012", severity: "error", message: "no" }]; } };
  const box = new FakeNode("div");
  const stage = createViewStage({ box, layout: leaf, session, moduleUrl: () => ({ url: "x" }), importModule: async () => mod, listed: (r) => listed.push(...r), generated: () => null, live: () => true });
  await new Promise((r) => setTimeout(r, 0));
  return { box, stage, listed, events, next: (s) => { snapshot = s; instant++; stage.frame(); } };
}
const panelIn = (box) => all(box).find((n) => n.tag === "wb-panel");

test("a panel's layout is set on the kit's panel element, which is handed each snapshot", async () => {
  const layout = () => null;
  const { box, listed, next } = await mount({ layout });
  const el = panelIn(box);
  assert.ok(el, "mounted");
  assert.equal(el.layout, layout);
  next({ T: 1 });
  assert.deepEqual(el.given.map((s) => s.T), [0, 1]);
  assert.deepEqual(listed, []);
});

test("a panel's events reach the session for its part and view, and a refusal is listed as a view's is", async () => {
  const { box, events, listed } = await mount({ layout: () => null });
  for (const fn of panelIn(box).listeners["wb-param"]) fn({ detail: { param: "reach", value: 3 } });
  assert.deepEqual(events, [["log", "wb-param", { param: "reach", value: 3 }, "list"]]);
  assert.deepEqual(listed.map((d) => d.code), ["N012"]);
});

test("a layout that fails on a snapshot: H015 with its own fix, and the part's text in the panel's place", async () => {
  const { box, listed, next } = await mount({ layout: (s) => { if (s.T) throw Object.assign(new Error("its layout threw: boom"), { fix: "guard it" }); } });
  next({ T: 1 });
  assert.equal(listed.length, 1);
  assert.equal(listed[0].code, "H015");
  assert.match(listed[0].message, /log\.view\.list .*its layout threw: boom.*shown by its text/);
  assert.equal(listed[0].fix, "guard it");
  assert.ok(all(box).some((n) => n.textContent === "found 3"));
  assert.equal(panelIn(box), undefined);
});

test("a panel module with no layout function is a view that failed", async () => {
  const { box, stage, listed } = await mount({ layout: 3 });
  stage.frame();
  assert.equal(listed.length, 1);
  assert.match(listed[0].message, /log\.view\.list has a panel file, \.\/panel\.js, that exports no layout function/);
  assert.ok(listed[0].fix);
  assert.ok(all(box).some((n) => n.textContent === "found 3"));
});
