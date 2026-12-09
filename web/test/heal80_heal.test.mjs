// A heal step is for one box (leaf rQcIK5): the editor core runs in a worker, so a second edit can be typed
// before the first one's reply lands, and a refused edit's reply can arrive during an IME composition.
// The page applies a step only when applying it makes the box the core's text (the frame's length and
// hash), and otherwise sends the whole box. No browser: a fake box, as in editor.test.mjs.
import { test } from "node:test";
import assert from "node:assert/strict";
import { hashUnits } from "../abi.js";
import { createEditor } from "../text-input.js";

function setup(core) {
  const listeners = {};
  const ta = {
    value: "", selectionStart: 0, selectionEnd: 0, scrollTop: 0, scrollLeft: 0, clientHeight: 400,
    addEventListener(k, f) { (listeners[k] ||= []).push(f); },
    setSelectionRange(a, b) { this.selectionStart = a; this.selectionEnd = b; },
    setRangeText(t, a, b, mode) { this.value = this.value.slice(0, a) + t + this.value.slice(b); if (mode === "end") this.selectionStart = this.selectionEnd = a + t.length; },
    focus() {},
  };
  const code = { innerHTML: "", parentElement: { style: {} } };
  const host = { classList: { add() {} }, set innerHTML(_) {}, querySelector: (s) => (s === "code" ? code : ta) };
  const fire = (k, e = {}) => { for (const f of listeners[k] || []) f({ preventDefault() {}, timeStamp: 0, ...e }); };
  const calls = [];
  const hooks = {
    edit: async () => 1,
    replace: async (t, caret) => { calls.push(["replace", t, caret]); },
    undo: async () => {}, redo: async () => {}, compose: async () => {}, window: async () => {},
    idle: () => true,
  };
  const editor = createEditor(/** @type {any} */ (host), hooks);
  editor.setText(core);
  return { ta, fire, calls, editor };
}

/** The frame that heals a box holding `boxed` to `core`: a refused character typed at `at`. */
const heal = (core, at, ch) => ({
  hasEdit: true, editStart: at, editDel: ch.length, editText: "", caret: at,
  textLen: core.length, textHash: hashUnits(core),
});

test("a heal for the box as it was sent is applied", () => {
  const { ta, calls, editor } = setup("hello world");
  ta.value = "hell\0o world";
  editor.applyStep(heal("hello world", 4, "\0"));
  assert.equal(ta.value, "hello world");
  assert.deepEqual(calls, []);
});

test("a heal whose box has moved since the edit was sent is not applied: the whole box goes to the core", () => {
  const { ta, calls, editor } = setup("hello world");
  // two refused characters typed before the first reply: the first heal deletes at 4, but the box holds two
  ta.value = "hell\0\0o world";
  ta.setSelectionRange(6, 6);
  editor.applyStep(heal("hello world", 4, "\0"));
  assert.equal(ta.value, "hell\0\0o world", "the box is not changed by a step meant for another box");
  assert.deepEqual(calls, [["replace", "hell\0\0o world", 6]]);
});

test("the second heal, arriving after the box is back, is the core's text already: no step to apply wrongly", () => {
  const { ta, calls, editor } = setup("hello world");
  ta.value = "hell\0\0o world";
  editor.applyStep(heal("hello world", 4, "\0")); // sends the whole box
  // the core's reply to that replace is the one heal that fits the box that was sent
  editor.applyStep({ hasEdit: true, editStart: 4, editDel: 2, editText: "", caret: 4, textLen: 11, textHash: hashUnits("hello world") });
  assert.equal(ta.value, "hello world");
  assert.equal(calls.length, 1);
});

test("a heal that arrives during a composition waits for compositionend", async () => {
  const { ta, fire, calls, editor } = setup("hello world");
  fire("compositionstart");
  ta.value = "hell\0o world";
  editor.applyStep(heal("hello world", 4, "\0"));
  assert.equal(ta.value, "hell\0o world", "the box is the IME's while it composes");
  assert.deepEqual(calls, []);
  fire("compositionend");
  await new Promise((r) => setTimeout(r, 10));
  assert.equal(ta.value, "hello world");
  assert.deepEqual(calls, []);
});

test("a deferred heal whose box changed during the composition sends the whole box instead", async () => {
  const { ta, fire, calls, editor } = setup("hello world");
  fire("compositionstart");
  ta.value = "hell\0o world";
  editor.applyStep(heal("hello world", 4, "\0"));
  ta.value = "hell\0o worldか";
  ta.setSelectionRange(13, 13);
  fire("compositionend");
  await new Promise((r) => setTimeout(r, 10));
  assert.equal(ta.value, "hell\0o worldか");
  assert.deepEqual(calls, [["replace", "hell\0o worldか", 13]]);
});
