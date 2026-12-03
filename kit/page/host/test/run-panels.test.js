// @ts-nocheck: a stand-in DOM, which TypeScript cannot follow here.
// What a run puts on the page and what is taken back when nothing runs (run-panels.js), over a stand-in DOM: after an
// Apply onto a text that cannot run, the page keeps no control, text, key, column or part of the load before it, and
// lists the new text's diagnostics (issue 78lfSX). And a part's param editors are those of the record in force, so a
// text that renames a param shows the new one (issue 09sxTq).
import { test } from "node:test";
import assert from "node:assert/strict";

class FakeNode {
  constructor(tag) {
    this.tag = tag; this.tagName = tag.toUpperCase(); this.attrs = {}; this.children = []; this.parentElement = null; this.hidden = false; this.textContent = "";
    const names = new Set();
    this.classList = { toggle: (n, on) => { if (on) names.add(n); else names.delete(n); }, contains: (n) => names.has(n) };
  }
  setAttribute(k, v) { this.attrs[k] = v; }
  append(...c) { for (const x of c) x.parentElement = this; this.children.push(...c); }
  replaceChildren() { this.children = []; }
  /** Moves `node` next to this one, `offset` places on, as the DOM's before and after do. */
  place(node, offset) {
    const from = node.parentElement;
    if (from) from.children.splice(from.children.indexOf(node), 1);
    const to = this.parentElement;
    to.children.splice(to.children.indexOf(this) + offset, 0, node);
    node.parentElement = to;
  }
  before(node) { this.place(node, 0); }
  after(node) { this.place(node, 1); }
}
globalThis.Node = FakeNode;
globalThis.document = { createElement: (tag) => new FakeNode(tag), createTextNode: (text) => Object.assign(new FakeNode("#text"), { textContent: text }) };
const { placeLayout, showNothing, fillParams, fillControls } = await import("../run-panels.js");

/** The page's elements these touch, by id, with the lock where index.html puts it: in the bezel, before the text. */
function page() {
  const ids = ["app", "viewcol", "views", "bezel", "lock", "textstage", "parts", "controls", "keys", "why", "pause", "scrub", "status", "diag-head", "code-head", "viewbox"];
  const els = Object.fromEntries(ids.map((id) => [id, new FakeNode("div")]));
  els.viewbox.append(els.views);
  els.bezel.append(els.lock, els.textstage);
  const $ = (id) => { assert.ok(Object.hasOwn(els, id), `the page has #${id}`); return els[id]; };
  return { els, $ };
}
/** A page as a running load with a layout of views leaves it. */
function running() {
  const p = page();
  placeLayout(p.$, { kind: "split", items: [{ kind: "generated", name: "diagnostics" }, { kind: "generated", name: "editor" }] });
  for (const id of ["parts", "controls", "textstage"]) p.els[id].append(new FakeNode("div"));
  p.els.keys.textContent = "Pad: [\"ArrowUp\"]";
  p.els.why.textContent = "rebuilt level";
  p.els.pause.textContent = "Resume";
  p.els.scrub.max = "4"; p.els.scrub.value = "3";
  p.els.lock.hidden = false;
  return p;
}

test("a layout of views takes the page: the column, the lock over the views, and the placed views' headings put away", () => {
  const { els, $ } = page();
  placeLayout($, { kind: "generated", name: "editor" });
  assert.equal(els.viewcol.hidden, false);
  assert.ok(els.app.classList.contains("has-views"));
  assert.deepEqual(els.viewbox.children, [els.views, els.lock]);
  assert.equal(els["code-head"].hidden, true);
  assert.equal(els["diag-head"].hidden, false);
  placeLayout($, null);
  assert.equal(els.viewcol.hidden, true);
  assert.ok(!els.app.classList.contains("has-views"));
  assert.deepEqual(els.bezel.children, [els.lock, els.textstage]);
  assert.equal(els["code-head"].hidden, false);
});

test("nothing runs: no part, control, key, text, why, scrub range, column or lock of the load before is left", () => {
  const { els, $ } = running();
  showNothing($, "built, not run: see the diagnostics", () => {});
  for (const id of ["parts", "controls", "textstage"]) assert.deepEqual(els[id].children, [], id);
  assert.equal(els.textstage.hidden, true);
  assert.equal(els.keys.textContent, "");
  assert.equal(els.why.textContent, "");
  assert.equal(els.pause.textContent, "Pause");
  assert.deepEqual([els.scrub.max, els.scrub.value], ["0", "0"]);
  assert.equal(els.viewcol.hidden, true);
  assert.ok(!els.app.classList.contains("has-views"));
  assert.deepEqual(els.bezel.children, [els.lock, els.textstage]);
  assert.equal(els.lock.hidden, true);
  assert.equal(els["diag-head"].hidden, false);
  assert.equal(els["code-head"].hidden, false);
  assert.equal(els.status.textContent, "built, not run: see the diagnostics");
});

test("nothing runs: the diagnostics are listed, once the page is cleared", () => {
  const { els, $ } = running();
  const listed = [];
  showNothing($, "did not build", () => listed.push(els.status.textContent));
  assert.deepEqual(listed, ["did not build"]);
});

/** A session whose record in force declares `params`. */
const sessionOf = (params) => ({ recordOf: () => ({ params }), paramAnnotation: () => ({}) });
const all = (n) => [n, ...n.children.flatMap(all)];
const names = (box) => all(box).filter((n) => n.attrs.class === "k").map((n) => n.children[0].textContent);

test("a part's param editors are the record in force's, with the run's values, and an edit goes to the part's param", () => {
  const section = new FakeNode("details"), box = new FakeNode("div");
  section.append(box);
  const edits = [];
  fillParams(box, sessionOf({ focus: { value: 5 } }), { part: "bench", params: { focus: 8 }, state: {} }, (name, v) => edits.push([name, v]));
  assert.deepEqual(names(box), ["focus"]);
  const input = all(box).find((n) => n.tag === "input");
  assert.equal(input.value, "8");
  input.oninput({ target: { value: "9" } });
  assert.deepEqual(edits, [["focus", 9]]);
  fillParams(box, sessionOf({ zoom: { value: 5 } }), { part: "bench", params: { zoom: 5 }, state: {} }, () => {});
  assert.deepEqual(names(box), ["zoom"], "a renamed param: the old editor is gone");
  assert.equal(section.hidden, false);
  fillParams(box, sessionOf(undefined), { part: "bench", params: {}, state: {} }, () => {});
  assert.deepEqual(names(box), []);
  assert.equal(section.hidden, true, "a part with no params shows no Params section");
});

test("the controls view is drawn again when the session's forms differ, and left alone (and its focus) when they do not", () => {
  const box = new FakeNode("div");
  let forms = [{ name: "bench.focus", to: "param.focus" }];
  const released = [];
  const page = { focus: (name) => released.push(name) };
  const session = { forms: () => forms, page };
  const draw = (f) => new FakeNode(f.disabled ? "off" : "on");
  assert.equal(fillControls(box, session, draw), true);
  const first = box.children[0];
  assert.equal(fillControls(box, session, draw), false);
  assert.equal(box.children[0], first);
  assert.deepEqual(released, [null], "only a drawing releases the keys a focused field held");
  forms = [{ name: "bench.focus", to: "param.focus", disabled: { code: "H011", message: "no call is at param.focus" } }];
  assert.equal(fillControls(box, session, draw), true, "the session now reports it H011");
  assert.deepEqual(box.children.map((n) => n.tag), ["off"]);
  assert.equal(fillControls(box, { forms: () => forms, page }, draw), true, "a new session's forms are drawn: their sends go to it");
  box.replaceChildren();
  assert.equal(fillControls(box, session, draw), true, "an emptied view is drawn");
});

test("the keys line names the part of a part's own Control, so two parts' Controls of one label read apart", async () => {
  const { keysText } = await import("../run-panels.js");
  const forms = [
    { name: "bells.kick", part: "bells", label: "Kick", keys: { kick: ["Space"] } },
    { name: "drums.kick", part: "drums", label: "Kick", keys: { kick: ["Enter"] } },
    { name: "pad", keys: ["KeyA"] },
    { name: "fm.spare", part: "fm", keys: ["KeyU"] },
    { name: "tune", label: "Tune" },
    { name: "hush", label: "Hush", part: "bells", sharedBy: ["bells", "drums"], keys: ["KeyH"] },
  ];
  assert.equal(keysText(forms), 'bells Kick: {"kick":["Space"]} · drums Kick: {"kick":["Enter"]} · pad: ["KeyA"] · fm.spare: ["KeyU"] · bells + drums Hush: ["KeyH"]');
});
