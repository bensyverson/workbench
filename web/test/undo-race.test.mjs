// The box and the core must hold the same text. Typing between pressing undo and the undo's
// reply used to land at offsets from the pre-undo box (equal length, so the length check never
// healed it); now input is refused while a step is in flight, and the idle check compares a
// hash of the content, so any divergence heals. Runs the real core for the hash parity.
import { test, mock } from "node:test";
import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { hashUnits, readFrame } from "../abi.js";
import { makeCore } from "../host.js";
import { createEditor } from "../text-input.js";
import { El } from "./fake-dom.mjs";

const wasmPath = fileURLToPath(new URL("../../target/wasm32-unknown-unknown/release/wb_wasm.wasm", import.meta.url));
const skip = existsSync(wasmPath) ? false : "build the wasm first: cargo build --release --target wasm32-unknown-unknown -p wb-wasm";

async function coreOf() {
  const { instance } = await WebAssembly.instantiate(readFileSync(wasmPath), {});
  const core = makeCore(instance.exports);
  const call = (op, ...args) => {
    const r = core.run(op, args);
    return typeof r.buf === "number" ? { code: r.buf } : { code: r.buf.byteLength, frame: op === "text" ? null : readFrame(r.buf), raw: r.buf };
  };
  const text = () => new TextDecoder("utf-16le").decode(new Uint8Array(call("text").raw));
  call("init");
  return { call, text };
}

/** An editor over a fake box whose hooks call the core and apply each frame the way boot.js's send() does. */
function editorOver(call, gate = Promise.resolve()) {
  const host = new El("div");
  let ed;
  const answered = async (op, ...args) => {
    const r = call(op, ...args);
    await gate; // the worker's reply, in flight
    if (r.frame) { ed.applyStep(r.frame); ed.paint(r.frame); }
    return r;
  };
  ed = createEditor(host, {
    edit: async (s, e, t) => (await answered("edit", s, e, t, 2)).code,
    replace: (t, c) => answered("replace", t, c, 2),
    undo: () => answered("undo", 2),
    redo: () => answered("redo", 2),
    compose: () => answered("compose", 1, 2),
    window: () => answered("window", 0, 120),
    idle: () => true,
  });
  const ta = host.box;
  const fire = (k, e = {}) => {
    const ev = { preventDefault() { ev.prevented = true; }, timeStamp: 0, ...e };
    for (const f of ta.listeners[k] || []) f(ev);
    return ev;
  };
  return { ed, ta, fire };
}

test("typing while an undo is in flight is refused, so the box cannot diverge from the core", { skip }, async () => {
  const { call, text } = await coreOf();
  call("load", "a.bench", "ab", 0);
  call("edit", 2, 2, "c", 1);
  let release;
  const gate = new Promise((r) => { release = r; });
  const { ed, ta, fire } = editorOver(call, gate);
  ed.setText("abc");
  ta.setSelectionRange(3, 3);
  const undo = fire("keydown", { key: "z", metaKey: true }); // posted, the reply not yet applied
  assert.ok(undo.prevented);
  ta.setSelectionRange(0, 0);
  const typed = fire("beforeinput", { inputType: "insertText", data: "Z" });
  assert.ok(typed.prevented, "the key must not reach the box while its offsets are about to move");
  release();
  await new Promise((r) => setTimeout(r, 0));
  assert.equal(ta.value, "ab");
  assert.equal(ta.value, text(), "what the person sees is what the core checks and downloads");
  // Once the step has landed, typing is accepted again.
  assert.ok(!fire("beforeinput", { inputType: "insertText", data: "Z" }).prevented);
});

test("a redo in flight refuses input too, and a refused undo (nothing to undo) releases it", { skip }, async () => {
  const { call } = await coreOf();
  call("load", "a.bench", "ab", 0);
  const { ed, fire } = editorOver(call);
  ed.setText("ab");
  fire("keydown", { key: "z", metaKey: true }); // nothing to undo: the core answers with a code, not a frame
  await new Promise((r) => setTimeout(r, 0));
  assert.ok(!fire("beforeinput", { inputType: "insertText", data: "x" }).prevented);
  let release;
  const slow = editorOver(call, new Promise((r) => { release = r; }));
  slow.ed.setText("ab");
  slow.fire("keydown", { key: "y", ctrlKey: true });
  assert.ok(slow.fire("beforeinput", { inputType: "insertText", data: "x" }).prevented);
  release();
});

test("an idle box with the core's length but other content is healed (verify compares a hash)", { skip }, async () => {
  const { call, text } = await coreOf();
  const f = call("load", "a.bench", "abc", 0).frame;
  mock.timers.enable({ apis: ["setTimeout"] });
  try {
    const { ed, ta, fire } = editorOver(call);
    ed.setText("abc");
    ed.paint(f);
    ta.value = "abd"; // same length, never reported
    ta.setSelectionRange(3, 3);
    fire("compositionstart");
    fire("compositionend"); // schedules the idle check, as an input would
    mock.timers.tick(0);
    mock.timers.tick(500);
    await new Promise((r) => setImmediate(r));
    assert.equal(text(), "abd");
  } finally {
    mock.timers.reset();
  }
});

test("the page's hash of a text is the core's hash, astral characters included", { skip }, async () => {
  const { call } = await coreOf();
  for (const t of ["", "a", "bench 1\n", "ab\u{1F600}\nx", "héllo\n".repeat(50)]) {
    const f = call("load", "a.bench", t, 0).frame;
    assert.equal(f.textHash, hashUnits(t), JSON.stringify(t));
  }
  assert.equal(hashUnits("ab\u{1F600}\nx"), 0x4352dda5);
  assert.equal(hashUnits("a\ud800"), hashUnits("a�"), "a lone surrogate hashes as the character the core reads it as");
});
