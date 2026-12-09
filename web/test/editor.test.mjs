// The editor's event handling over a fake textarea: which edits it derives from the selection
// (no read of the whole text), which it hands to the core as a whole, and that the box's own
// undo is cancelled. No browser: this checks the logic, not layout or IME.
import { test } from "node:test";
import assert from "node:assert/strict";
import { hashUnits } from "../abi.js";
import { createEditor } from "../text-input.js";

function fakeBox() {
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
  const fire = (k, e = {}) => { const ev = { preventDefault() { ev.prevented = true; }, timeStamp: 0, ...e }; for (const f of listeners[k] || []) f(ev); return ev; };
  /** Types like a browser: beforeinput sees the old selection, then the value changes, then input. */
  const type = (inputType, data, next, caret) => {
    fire("beforeinput", { inputType, data });
    ta.value = next;
    ta.selectionStart = ta.selectionEnd = caret;
    fire("input", { inputType, data, isComposing: false });
  };
  return { host, ta, fire, type };
}

function setup() {
  const calls = [];
  const hooks = {
    edit: async (...a) => { calls.push(["edit", ...a.slice(0, 3)]); return 1; },
    replace: async (t, caret) => { calls.push(["replace", t, caret]); },
    undo: async () => { calls.push(["undo"]); },
    redo: async () => { calls.push(["redo"]); },
    compose: async (on) => { calls.push(["compose", on]); },
    window: async (lo, hi) => { calls.push(["window", lo, hi]); },
    idle: () => true,
  };
  const box = fakeBox();
  const editor = createEditor(/** @type {any} */ (box.host), hooks);
  editor.setText("hello world");
  return { calls, box, editor };
}

test("a typed character is an edit at the selection, with no read of the text", () => {
  const { calls, box } = setup();
  box.ta.setSelectionRange(5, 5);
  // A getter that throws proves the fast path never reads the value.
  const text = "hello, world";
  box.fire("beforeinput", { inputType: "insertText", data: "," });
  Object.defineProperty(box.ta, "value", { get() { throw new Error("read the whole text"); }, set() {}, configurable: true });
  box.ta.selectionStart = box.ta.selectionEnd = 6;
  box.fire("input", { inputType: "insertText", data: ",", isComposing: false });
  assert.deepEqual(calls, [["edit", 5, 5, ","]]);
  // Put a plain value back: the idle check reads it later.
  Object.defineProperty(box.ta, "value", { value: text, writable: true, configurable: true });
});

test("typing over a selection, backspace, a line break and a cut are edits too", () => {
  const { calls, box } = setup();
  box.ta.setSelectionRange(0, 5);
  box.type("insertText", "J", "J world", 1);
  box.ta.setSelectionRange(7, 7);
  box.type("deleteContentBackward", null, "J worl", 6);
  box.ta.setSelectionRange(2, 2);
  box.type("insertLineBreak", null, "J\n worl", 3);
  box.ta.setSelectionRange(0, 2);
  box.type("deleteByCut", null, " worl", 0);
  assert.deepEqual(calls, [["edit", 0, 5, "J"], ["edit", 6, 7, ""], ["edit", 2, 2, "\n"], ["edit", 0, 2, ""]]);
});

test("a paste, a forward delete and an unexpected caret hand the whole text to the core", () => {
  const { calls, box } = setup();
  box.ta.setSelectionRange(0, 0);
  box.type("insertFromPaste", null, "PASTED hello world", 6);
  box.ta.setSelectionRange(0, 0);
  box.type("deleteContentForward", null, "ASTED hello world", 0);
  box.ta.setSelectionRange(0, 0);
  box.type("insertText", "q", "qASTED hello world", 5); // the caret is not where an insert would leave it
  assert.deepEqual(calls.map((c) => c[0]), ["replace", "replace", "replace"]);
  assert.equal(calls[0][1], "PASTED hello world");
  assert.equal(calls[2][2], 5);
});

test("an IME composition is told to the core and its updates are whole-text replacements", () => {
  const { calls, box } = setup();
  box.fire("compositionstart");
  box.fire("beforeinput", { inputType: "insertCompositionText", data: "k" });
  box.ta.value = "kello world";
  box.ta.selectionStart = box.ta.selectionEnd = 1;
  box.fire("input", { inputType: "insertCompositionText", data: "k", isComposing: true });
  assert.deepEqual(calls.map((c) => c[0]), ["compose", "replace"]);
});

test("the box's own undo and redo are cancelled and sent to the core", () => {
  const { calls, box } = setup();
  const a = box.fire("keydown", { key: "z", metaKey: true });
  const b = box.fire("keydown", { key: "Z", metaKey: true, shiftKey: true });
  const c = box.fire("keydown", { key: "y", ctrlKey: true });
  const d = box.fire("beforeinput", { inputType: "historyUndo" });
  assert.ok(a.prevented && b.prevented && c.prevented && d.prevented);
  assert.deepEqual(calls.map((x) => x[0]), ["undo", "redo", "redo", "undo"]);
});

test("a step from the core is applied to the box with the caret where the core says", () => {
  const { box, editor } = setup();
  editor.applyStep({ hasEdit: true, editText: "HELLO", editStart: 0, editDel: 5, caret: 5, textLen: 11, textHash: hashUnits("HELLO world") });
  assert.equal(box.ta.value, "HELLO world");
  assert.equal(box.ta.selectionStart, 5);
});

test("another file chosen in the picker replaces the box's text, drops its selection and scrolls to the top", () => {
  const { box, editor } = setup();
  box.ta.setSelectionRange(2, 8);
  box.ta.scrollTop = 500;
  const text = "bench 1\nlet pi = 3\n";
  editor.applyStep({ hasEdit: true, editText: text, editStart: 0, editDel: 11, caret: 0, textLen: text.length, textHash: hashUnits(text) });
  assert.equal(box.ta.value, text, "copy reads the box: it holds the shown file");
  assert.deepEqual([box.ta.selectionStart, box.ta.selectionEnd], [0, 0], "no selection of the old file's text");
  assert.equal(box.ta.scrollTop, 0);
});

test("an idle box whose length differs from the core's is healed with the whole text", async () => {
  const { calls, box, editor } = setup();
  editor.paint({ windowText: "hello world", lineStarts: [0, 11], spans: [], diags: [], winLo: 0, winHi: 1, nlines: 1, textLen: 11, str: () => "" });
  box.ta.value = "hello world!!"; // a change the page never reported
  box.fire("input", { inputType: "insertText", data: null, isComposing: false });
  await new Promise((r) => setTimeout(r, 600));
  assert.ok(calls.some((c) => c[0] === "replace" && c[1] === "hello world!!"), JSON.stringify(calls));
});

test("scrolling past the painted window asks the core for the lines now in view", async () => {
  const { calls, box, editor } = setup();
  editor.paint({ windowText: "x\n", lineStarts: [0, 2], spans: [], diags: [], winLo: 0, winHi: 120, nlines: 5000, textLen: 2, str: () => "" });
  calls.length = 0;
  box.ta.scrollTop = 20 * 3000;
  globalThis.requestAnimationFrame = (f) => f();
  box.fire("scroll");
  await new Promise((r) => setTimeout(r, 20));
  const w = calls.find((c) => c[0] === "window");
  assert.ok(w, JSON.stringify(calls));
  assert.deepEqual(w.slice(1), [3000 - 60, 3000 + 20 + 60]);
});

test("a lone surrogate or a CR is replaced in the box too, so the box and the core read the same characters", () => {
  const { calls, box, editor } = setup();
  editor.setText("a\ud800b\r\nc");
  assert.equal(box.ta.value, "a�b\nc");
  box.ta.setSelectionRange(0, 0);
  box.fire("beforeinput", { inputType: "insertFromPaste", data: null });
  box.ta.value = "x\udc00y";
  box.ta.selectionStart = box.ta.selectionEnd = 3;
  box.fire("input", { inputType: "insertFromPaste", data: null, isComposing: false });
  assert.equal(box.ta.value, "x�y", "the box is what the core will hold");
  assert.deepEqual(calls.at(-1), ["replace", "x�y", 3]);
  assert.equal(box.ta.selectionEnd, 3, "the caret stays");
});
