// @ts-nocheck: a stand-in DOM, which TypeScript cannot follow here.
// The request panel (ask-panel.js) over a stand-in DOM and a stand-in `sample`: where it exists, what it shows of a
// request, and what keys and buttons do. The request's own rules are kit/agent's (test/ask.test.js).
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { ENV, opened } from "../../../agent/test/fixture.js";

class FakeNode {
  constructor(tag) {
    this.tagName = tag.toUpperCase(); this.attrs = {}; this.childNodes = []; this.hidden = false; this.disabled = false; this.value = ""; this.text = "";
    this.scrollTop = 0; this.scrollHeight = 0; this.clientHeight = 0; this.offsetHeight = 100;
    const vars = {};
    this.style = { setProperty: (k, v) => { vars[k] = v; }, vars };
  }
  setAttribute(k, v) { this.attrs[k] = v; }
  getAttribute(k) { return this.attrs[k] ?? null; }
  append(...c) { this.childNodes.push(...c); }
  replaceChildren(...c) { this.childNodes = c; this.text = ""; }
  remove() {}
  get textContent() { return this.text + this.childNodes.map((c) => c.textContent).join(""); }
  set textContent(v) { this.childNodes = []; this.text = String(v); }
  set innerHTML(_) { throw new Error("model text must not be markup"); }
}
globalThis.Node = FakeNode;
globalThis.document = {
  createElement: (tag) => new FakeNode(tag),
  createTextNode: (text) => Object.assign(new FakeNode("#text"), { text }),
  documentElement: new FakeNode("html"),
};
const { findSample, mountAsk } = await import("../ask-panel.js");

const README = await readFile(new URL("../../../workbench/README.md", import.meta.url), "utf8");
const settle = (ms = 30) => new Promise((r) => setTimeout(r, ms));
const EDIT = `return await wb.edit('"reach", { value: 6', '"reach", { value: 7');`;

const room = () => globalThis.document.documentElement.style.vars["--ask-room"];
const all = (el) => [el, ...el.childNodes.flatMap(all)];
const find = (el, cls) => all(el).find((n) => (n.attrs.class ?? "").split(" ").includes(cls));
const findAll = (el, cls) => all(el).filter((n) => (n.attrs.class ?? "").split(" ").includes(cls));
const shownText = (el) => (el.hidden ? "" : el.text + el.childNodes.map(shownText).join(""));

/** A `sample` whose calls the test settles by hand. */
function manual({ limits = { maxPromptBytes: 262144, tools: { maxCount: 16 } } } = {}) {
  const calls = [];
  const sample = (input, options) => new Promise((resolve, reject) => {
    const call = {
      input, options, resolve, reject,
      evaluate: (code) => options.tools[0].execute({ code }, { signal: options.signal }),
      say: (text) => options.onText({ text, delta: text }),
    };
    options.signal.addEventListener("abort", () => reject({ code: "cancelled", message: "stopped" }));
    calls.push(call);
  });
  sample.limits = async () => limits;
  return { sample, calls, claude: { use: async (name) => (name === "sample" ? sample : null) } };
}

async function panel(m = manual()) {
  const b = await opened();
  const parent = new FakeNode("body");
  const ask = await mountAsk({ claude: m.claude, parent, core: b.core, env: ENV, readme: async () => README });
  const root = parent.childNodes[0];
  const box = all(root).find((n) => n.tagName === "TEXTAREA");
  const press = (key, extra = {}) => {
    let prevented = false;
    box.onkeydown({ key, shiftKey: false, isComposing: false, preventDefault: () => { prevented = true; }, ...extra });
    return prevented;
  };
  const type = async (words) => { box.value = words; press("Enter"); await settle(); };
  return { b, m, ask, parent, root, box, press, type, el: (cls) => find(root, cls) };
}

test("sample is there only where claude.use gives it and its limits report tools", async () => {
  const m = manual();
  assert.equal(await findSample(m.claude), m.sample);
  assert.equal(await findSample(undefined), null);
  assert.equal(await findSample({}), null);
  assert.equal(await findSample({ use: async () => null }), null);
  assert.equal(await findSample({ use: async () => { throw new Error("no"); } }), null);
  assert.equal(await findSample(manual({ limits: { maxPromptBytes: 262144 } }).claude), null);
  const failing = manual();
  failing.sample.limits = async () => { throw { code: "capability_disabled" }; };
  assert.equal(await findSample(failing.claude), null);
});

test("with no claude, or no sample, the page gets no box", async () => {
  const b = await opened();
  for (const claude of [undefined, { use: async () => null }, manual({ limits: {} }).claude]) {
    const parent = new FakeNode("body");
    assert.equal(await mountAsk({ claude, parent, core: b.core, env: ENV, readme: async () => README }), null);
    assert.deepEqual(parent.childNodes, []);
  }
});

test("the box is shown with a workbench file open, keeps its keys, and leaves room for itself", async () => {
  const { root, el } = await panel();
  assert.equal(root.hidden, false);
  assert.equal(root.attrs["data-own-keys"], "");
  assert.ok(root.attrs["aria-label"]);
  assert.equal(el("ask-log").hidden, true);
  assert.equal(el("ask-stop").hidden, true);
  assert.equal(el("ask-state").hidden, true);
  assert.equal(el("ask-go").disabled, false);
  assert.equal(room(), "100px");
});

test("a preset hides the box and gives its room back", async () => {
  const { b, root } = await panel();
  await b.core.openPreset("rover", "examples/scout.js");
  assert.equal(root.hidden, true);
  assert.equal(room(), "0px");
});

test("Enter asks; Shift+Enter and a composing Enter are the box's", async () => {
  const { m, box, press } = await panel();
  box.value = "x";
  assert.equal(press("Enter", { shiftKey: true }), false);
  assert.equal(press("Enter", { isComposing: true }), false);
  // Safari's Enter that ends a composition comes after it, with isComposing false
  assert.equal(press("Enter", { isComposing: false, keyCode: 229 }), false);
  assert.equal(press("a"), false);
  await settle();
  assert.equal(m.calls.length, 0);
  assert.equal(press("Enter"), true);
  await settle();
  assert.equal(m.calls.length, 1);
});

// a refused request keeps the words, so an Enter still held down would send them again and again
test("an Enter that repeats because it is held asks nothing", async () => {
  const { m, box, press } = await panel();
  box.value = "x";
  assert.equal(press("Enter"), true);
  await settle();
  m.calls[0].reject({ code: "rate_limited", message: "dev" });
  await settle();
  assert.equal(press("Enter", { repeat: true }), true, "and puts no newline in the box");
  await settle();
  assert.equal(m.calls.length, 1);
  press("Enter");
  await settle();
  assert.equal(m.calls.length, 2, "a new press asks");
});

test("the Ask button asks, and Stop stops and says nothing", async () => {
  const { m, box, el } = await panel();
  box.value = "make it faster";
  el("ask-go").onclick();
  await settle();
  assert.equal(m.calls.length, 1);
  assert.equal(el("ask-stop").hidden, false);
  assert.equal(el("ask-state").hidden, false);
  assert.match(el("ask-state").textContent, /Thinking/);
  assert.equal(el("ask-go").disabled, true);
  assert.equal(el("ask-words").textContent, "make it faster");
  el("ask-stop").onclick();
  await settle();
  assert.equal(m.calls[0].options.signal.aborted, true);
  assert.equal(el("ask-stop").hidden, true);
  assert.equal(el("ask-state").hidden, true);
  assert.equal(el("ask-go").disabled, false);
  assert.equal(el("ask-note").hidden, true);
  assert.equal(box.value, "make it faster", "kept, to ask again");
});

test("each step is closed, with its code, its answer and whether it changed the text; model text is only text", async () => {
  const { b, m, box, root, el, type } = await panel();
  await type("reach 7");
  const call = m.calls[0];
  await call.evaluate("return '<img src=x>';");
  await call.evaluate(EDIT);
  await call.evaluate("throw new Error('no');");
  await settle();
  const steps = findAll(root, "ask-step");
  assert.deepEqual(steps.map((s) => s.tagName), ["DETAILS", "DETAILS", "DETAILS"]);
  assert.ok(steps.every((s) => !("open" in s.attrs)));
  const summaries = steps.map((s) => s.childNodes.find((n) => n.tagName === "SUMMARY").textContent);
  assert.deepEqual(summaries, ["Step 1: no change to the text", "Step 2: changed the text", "Step 3: error, no change to the text"]);
  assert.ok(steps[0].textContent.includes("return '<img src=x>';"));
  assert.ok(steps[0].textContent.includes("<img src=x>"));
  assert.equal(all(root).some((n) => n.tagName === "IMG"), false);
  assert.equal(el("ask-undo").hidden, true, "not while it runs");
  call.say("I set the <b>reach</b>");
  assert.equal(el("ask-answer").textContent, "I set the <b>reach</b>");
  call.resolve({ text: "I set the reach to 7.", truncated: false });
  await settle();
  assert.equal(el("ask-answer").textContent, "I set the reach to 7.");
  assert.equal(findAll(root, "ask-step").length, 3);
  assert.equal(box.value, "", "cleared once answered");
  assert.equal(el("ask-undo").hidden, false);
  el("ask-undo-button").onclick();
  await settle(300);
  assert.equal(b.core.text, b.text);
  assert.equal(el("ask-undo-button").hidden, true);
  assert.match(shownText(el("ask-undo")), /Undone/);
});

test("a refused undo says why and keeps the button", async () => {
  const { b, m, el, type } = await panel();
  await type("reach 7");
  await m.calls[0].evaluate(EDIT);
  m.calls[0].resolve({ text: "Done.", truncated: false });
  await settle();
  await b.core.apply(String(b.core.text).replace('"speed", { value: 30', '"speed", { value: 44'));
  el("ask-undo-button").onclick();
  await settle(300);
  assert.match(el("ask-why").textContent, /changed since/);
  assert.equal(el("ask-undo-button").hidden, false);
  assert.equal(el("ask-undo-button").disabled, false);
});

test("a new request starts a new log, and a typed draft is not cleared", async () => {
  const { m, box, root, el, type } = await panel();
  await type("one");
  await m.calls[0].evaluate("return 1;");
  box.value = "two, typed while one runs";
  m.calls[0].resolve({ text: "One.", truncated: true });
  await settle();
  assert.equal(box.value, "two, typed while one runs");
  assert.match(el("ask-note").textContent, /cut short/);
  await type("two");
  assert.equal(findAll(root, "ask-step").length, 0);
  assert.equal(el("ask-answer").textContent, "");
  assert.equal(el("ask-note").hidden, true);
  assert.equal(el("ask-words").textContent, "two");
});

test("an error the person is told of shows its words", async () => {
  const { m, el, type } = await panel();
  await type("x");
  m.calls[0].reject({ code: "rate_limited", message: "dev", text: "Partly" });
  await settle();
  assert.equal(el("ask-note").hidden, false);
  assert.match(el("ask-note").textContent, /Try again later/);
  assert.equal(el("ask-answer").textContent, "Partly");
});

test("a code that hides the feature after a change leaves the log and its Undo, and no box or Ask", async () => {
  const { b, m, root, el, type } = await panel();
  await type("reach 7");
  assert.equal(el("ask-form").hidden, false);
  await m.calls[0].evaluate(EDIT);
  m.calls[0].reject({ code: "not_granted", message: "dev" });
  await settle();
  assert.equal(root.hidden, false);
  assert.equal(el("ask-form").hidden, true);
  assert.match(el("ask-note").textContent, /no longer available/);
  assert.equal(el("ask-undo").hidden, false);
  el("ask-undo-button").onclick();
  await settle(300);
  assert.equal(b.core.text, b.text);
  assert.equal(root.hidden, false);
  assert.match(shownText(el("ask-undo")), /Undone/);
});

test("a code that hides the feature takes the box away", async () => {
  const { m, root, type } = await panel();
  await type("x");
  m.calls[0].reject({ code: "not_granted", message: "dev" });
  await settle();
  assert.equal(root.hidden, true);
  assert.equal(room(), "0px");
});
