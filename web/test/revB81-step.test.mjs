// revB81 probes. A heal step is for one box (leaf rQcIK5): the editor core runs in a worker, so a second edit can be typed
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


const step = (core, start, del, text, caret = 0) => ({ hasEdit: true, editStart: start, editDel: del, editText: text, caret, textLen: core.length, textHash: hashUnits(core) });
const tick = () => new Promise((r) => setTimeout(r, 10));

test("two steps in one composition keep both", async () => {
  const { ta, fire, calls, editor } = setup("hello world");
  fire("compositionstart");
  ta.value = "hell\0\0o world";
  // first heal: core text after it is "hell\0o world"; second: "hello world"
  editor.applyStep(step("hell\0o world", 4, 1, ""));
  editor.applyStep(step("hello world", 4, 1, ""));
  fire("compositionend");
  await tick();
  assert.equal(ta.value, "hello world");
  assert.deepEqual(calls, []);
});

test("a file switch step takes the box whole when a key was typed meanwhile", async () => {
  const { ta, calls, editor } = setup("old file");
  ta.value = "old filex"; // a key typed while the switch was in flight
  editor.applyStep(step("new file", 0, 8, "new file"));
  assert.deepEqual(calls, [], "the old file's text must not be sent into the new file");
  assert.equal(ta.value, "new file");
});

test("a file switch step deferred by a composition takes the box whole too", async () => {
  const { ta, fire, calls, editor } = setup("old file");
  fire("compositionstart");
  editor.applyStep(step("new file", 0, 8, "new file"));
  ta.value = "old filex";
  fire("compositionend");
  await tick();
  assert.deepEqual(calls, []);
  assert.equal(ta.value, "new file");
});

test("a step waiting during a composition is dropped by a file load", async () => {
  const { ta, fire, calls, editor } = setup("hello world");
  fire("compositionstart");
  editor.applyStep(step("other", 0, 11, "other"));
  editor.setText("other");
  fire("compositionend");
  await tick();
  assert.equal(ta.value, "other");
  assert.deepEqual(calls, []);
});
