// Undo after an IME commit, replayed in the order WebKit sends the events (Editor::setComposition
// in WebCore/editing/Editor.cpp): each update is beforeinput/input `insertCompositionText`; a
// commit deletes the pending text (`deleteCompositionText`), inserts the final text
// (`insertFromComposition`), and only then fires `compositionend`; the key that committed
// arrives after it, with keyCode 229. Every input event in a composition has isComposing true.
// No browser and no IME here: the page code over a fake box, and the real core.
import { test, mock } from "node:test";
import assert from "node:assert/strict";
import { readWasm, skip } from "./wasm.mjs";
import { FLAGS, readFrame } from "../abi.js";
import { makeCore } from "../host.js";
import { createEditor } from "../text-input.js";
import { El } from "./fake-dom.mjs";

async function page(start = "a") {
  const { instance } = await WebAssembly.instantiate(readWasm(), {});
  const core = makeCore(instance.exports);
  let clock = 1000;
  /** @type {string[]} */
  const calls = [];
  const call = (op, ...args) => {
    calls.push(op);
    const r = core.run(op, args);
    return typeof r.buf === "number" ? { code: r.buf, frame: null } : { code: r.buf.byteLength, frame: op === "text" ? null : readFrame(r.buf), raw: r.buf };
  };
  const text = () => new TextDecoder("utf-16le").decode(new Uint8Array(call("text").raw));
  call("init");
  let last = call("load", "a.bench", start, 0).frame;
  const host = new El("div");
  let ed;
  const answered = async (op, ...args) => {
    const r = call(op, ...args);
    if (r.frame) { last = r.frame; ed.applyStep(r.frame); ed.paint(r.frame); }
    return r;
  };
  /** @type {string[]} */
  const lines = [];
  const hooks = {
    edit: async (s, e, x) => (await answered("edit", s, e, x, (clock += 10))).code,
    replace: (x, c) => answered("replace", x, c, (clock += 10)),
    undo: () => answered("undo", (clock += 10)),
    redo: () => answered("redo", (clock += 10)),
    compose: (on) => answered("compose", on ? 1 : 0, (clock += 10)),
    window: () => answered("window", 0, 120),
    idle: () => true,
    log: (/** @type {string} */ l) => { lines.push(l); },
  };
  ed = createEditor(host, hooks);
  const ta = host.box;
  ed.setText(start);
  ed.paint(last);
  ta.setSelectionRange(start.length, start.length);
  const fire = (k, e = {}) => {
    const ev = { preventDefault() { ev.prevented = true; }, timeStamp: 0, ...e };
    for (const f of ta.listeners[k] || []) f(ev);
    return ev;
  };
  const at = start.length;
  /** WebKit's composition update: the composed text replaces the last one, selected while `input` fires. */
  const update = (s) => {
    fire("beforeinput", { inputType: "insertCompositionText", data: s, isComposing: true });
    ta.value = start + s;
    ta.setSelectionRange(at, at + s.length);
    fire("input", { inputType: "insertCompositionText", data: s, isComposing: true });
  };
  /** Romaji "nihongo", converted with Space. */
  const compose = () => {
    fire("keydown", { key: "n", code: "KeyN", keyCode: 229, isComposing: false });
    fire("compositionstart", { data: "" });
    for (const s of ["n", "に", "にh", "にほ", "にほn", "にほん", "にほんg", "にほんご", "日本語"]) update(s);
  };
  /** WebKit's commit with Return, without compositionend when `end` is false. */
  const commit = (word, end = true) => {
    fire("beforeinput", { inputType: "deleteCompositionText", data: null, isComposing: true });
    ta.value = start;
    ta.setSelectionRange(at, at);
    fire("input", { inputType: "deleteCompositionText", data: null, isComposing: true });
    fire("beforeinput", { inputType: "insertFromComposition", data: word, isComposing: true });
    ta.value = start + word;
    ta.setSelectionRange(at + word.length, at + word.length);
    fire("input", { inputType: "insertFromComposition", data: word, isComposing: true });
    if (end) fire("compositionend", { data: word });
    fire("keydown", { key: "Enter", code: "Enter", keyCode: 229, isComposing: false });
  };
  const settle = () => new Promise((r) => setTimeout(r, 5));
  return { ta, fire, compose, commit, settle, text, calls, lines, depth: () => [last.undoDepth, last.redoDepth], composing: () => (last.flags & FLAGS.COMPOSING) !== 0 };
}

test("WebKit's commit (delete pending, insert final, then compositionend) is one undo step, and redo restores it", { skip }, async () => {
  const p = await page();
  p.compose();
  p.commit("日本語");
  await p.settle();
  assert.equal(p.text(), "a日本語");
  assert.deepEqual(p.depth(), [1, 0], "the emptied group is popped and the final insert is the step");
  const undo = p.fire("keydown", { key: "z", code: "KeyZ", keyCode: 90, metaKey: true, isComposing: false });
  assert.ok(undo.prevented);
  await p.settle();
  assert.equal(p.ta.value, "a");
  assert.equal(p.text(), "a");
  p.fire("keydown", { key: "z", code: "KeyZ", keyCode: 90, metaKey: true, shiftKey: true, isComposing: false });
  await p.settle();
  assert.equal(p.ta.value, "a日本語");
  assert.equal(p.text(), "a日本語");
});

test("a composition the browser ended without compositionend does not swallow Cmd+Z", { skip }, async () => {
  const p = await page();
  p.compose();
  p.commit("日本語", false);
  await p.settle();
  // The browser says no composition is open (isComposing false); the page's flag is stale.
  const undo = p.fire("keydown", { key: "z", code: "KeyZ", keyCode: 229, metaKey: true, isComposing: false });
  assert.ok(undo.prevented);
  await p.settle();
  assert.equal(p.ta.value, "a", "one Cmd+Z removes the committed word");
  assert.equal(p.text(), "a");
  p.fire("keydown", { key: "z", code: "KeyZ", keyCode: 90, metaKey: true, shiftKey: true, isComposing: false });
  await p.settle();
  assert.equal(p.ta.value, "a日本語");
});

test("the Edit menu's undo (beforeinput historyUndo) also ends a composition the browser already ended", { skip }, async () => {
  const p = await page();
  p.compose();
  p.commit("日本語", false);
  await p.settle();
  const undo = p.fire("beforeinput", { inputType: "historyUndo", data: null, isComposing: false });
  assert.ok(undo.prevented);
  await p.settle();
  assert.equal(p.ta.value, "a");
  assert.equal(p.text(), "a");
});

test("Cmd+Z while the browser still composes stays the IME's: the box's undo is cancelled, the core's history is not stepped", { skip }, async () => {
  const p = await page();
  p.compose();
  await p.settle();
  const undo = p.fire("keydown", { key: "z", code: "KeyZ", keyCode: 229, metaKey: true, isComposing: true });
  assert.ok(undo.prevented, "the box's own undo must not run under the IME");
  await p.settle();
  assert.ok(!p.calls.includes("undo"));
  assert.equal(p.ta.value, "a日本語");
});

test("a lost compositionend is healed by the next plain key, so typing after it is its own step", { skip }, async () => {
  const p = await page();
  p.compose();
  p.commit("日本語", false);
  await p.settle();
  p.fire("keydown", { key: "x", code: "KeyX", keyCode: 88, isComposing: false });
  p.fire("beforeinput", { inputType: "insertText", data: "x", isComposing: false });
  p.ta.value = "a日本語x";
  p.ta.setSelectionRange(5, 5);
  p.fire("input", { inputType: "insertText", data: "x", isComposing: false });
  await p.settle();
  assert.deepEqual(p.depth(), [2, 0], "the word and the letter are two steps");
  p.fire("keydown", { key: "z", code: "KeyZ", keyCode: 90, metaKey: true, isComposing: false });
  await p.settle();
  assert.equal(p.ta.value, "a日本語");
});

test("a composition that starts in the same task as the last one ends stays open", { skip }, async () => {
  const p = await page();
  p.compose();
  // A commit by typing on: compositionend, then at once compositionstart for the next word.
  p.commit("日本語");
  p.fire("compositionstart", { data: "" });
  await p.settle();
  // The page's own flag: a step now is the IME's, so nothing is undone.
  p.fire("keydown", { key: "z", code: "KeyZ", keyCode: 229, metaKey: true, isComposing: true });
  await p.settle();
  assert.ok(!p.calls.includes("undo"), "the second composition is still open");
  assert.ok(p.composing(), "the core still holds a composition");
});

test("Cmd+Z and Cmd+Y are found by their physical key when the layout names them otherwise", { skip }, async () => {
  const p = await page("ab");
  p.fire("beforeinput", { inputType: "insertText", data: "c", isComposing: false });
  p.ta.value = "abc";
  p.ta.setSelectionRange(3, 3);
  p.fire("input", { inputType: "insertText", data: "c", isComposing: false });
  await p.settle();
  const undo = p.fire("keydown", { key: "я", code: "KeyZ", keyCode: 90, metaKey: true, isComposing: false });
  assert.ok(undo.prevented);
  await p.settle();
  assert.equal(p.ta.value, "ab");
  p.fire("keydown", { key: "н", code: "KeyY", keyCode: 89, ctrlKey: true, isComposing: false });
  await p.settle();
  assert.equal(p.ta.value, "abc");
  // A letter key that is a Z elsewhere is not undo when the layout's own letter is plain Latin.
  const q = p.fire("keydown", { key: "w", code: "KeyZ", keyCode: 87, metaKey: true, isComposing: false });
  assert.ok(!q.prevented, "AZERTY's Cmd+W is not undo");
});

test("the event log lists each event with its inputType, isComposing and data, and the undo depth after it", { skip }, async () => {
  const p = await page();
  p.compose();
  p.commit("日本語");
  await p.settle();
  p.fire("keydown", { key: "z", code: "KeyZ", keyCode: 90, metaKey: true, isComposing: false });
  await p.settle();
  const log = p.lines.join("\n");
  assert.match(log, /compositionstart/);
  assert.match(log, /beforeinput insertCompositionText isComposing=true data="に"/);
  assert.match(log, /input deleteCompositionText isComposing=true data=null/);
  assert.match(log, /input insertFromComposition isComposing=true data="日本語"/);
  assert.match(log, /compositionend data="日本語"/);
  assert.match(log, /keydown key=z code=KeyZ keyCode=90 isComposing=false meta → undo/);
  assert.match(log, /undo=1 redo=0/);
  assert.match(log, /undo=0 redo=1/);
});

test("with no log hook the editor logs nothing and still works", async () => {
  mock.method(console, "log");
  const listeners = {};
  const ta = {
    value: "", selectionStart: 0, selectionEnd: 0, scrollTop: 0, scrollLeft: 0, clientHeight: 400,
    addEventListener(k, f) { (listeners[k] ||= []).push(f); },
    setSelectionRange(a, b) { this.selectionStart = a; this.selectionEnd = b; },
  };
  const code = { innerHTML: "", parentElement: { style: {} } };
  const host = { classList: { add() {} }, set innerHTML(_) {}, querySelector: (s) => (s === "code" ? code : ta) };
  const calls = [];
  createEditor(/** @type {any} */ (host), {
    edit: async () => 1, replace: async () => {}, undo: async () => { calls.push("undo"); }, redo: async () => {},
    compose: async () => {}, window: async () => {}, idle: () => true,
  });
  for (const f of listeners.keydown) f({ key: "z", code: "KeyZ", metaKey: true, isComposing: false, preventDefault() {} });
  assert.deepEqual(calls, ["undo"]);
  assert.equal(/** @type {any} */ (console.log).mock.callCount(), 0);
  mock.restoreAll();
});
