// Review probe (rev48-page): typing between pressing undo and the undo's reply.
import { test } from "node:test";
import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { readFrame } from "../abi.js";
import { makeCore } from "../host.js";
import { createEditor } from "../text-input.js";

const wasmPath = fileURLToPath(new URL("../../target/wasm32-unknown-unknown/release/wb_wasm.wasm", import.meta.url));
const skip = existsSync(wasmPath) ? false : "build the wasm first";
const RED = process.env.WB_REVIEW_RED ? false : "to file: undo/typing race, equal length so verify never heals";

test("typing between pressing undo and its reply leaves the box and the core with different text", { skip: skip || RED }, async () => {
  const { instance } = await WebAssembly.instantiate(readFileSync(wasmPath), {});
  const core = makeCore(instance.exports);
  const call = (op, ...args) => {
    const r = core.run(op, args);
    return typeof r.buf === "number" ? { code: r.buf } : { code: r.buf.byteLength, frame: op === "text" ? null : readFrame(r.buf), raw: r.buf };
  };
  const coreText = () => new TextDecoder("utf-16le").decode(new Uint8Array(call("text").raw));
  call("init");
  call("load", "a.bench", "ab", 0);
  call("edit", 2, 2, "c", 1);

  const listeners = {};
  const ta = {
    value: "abc", selectionStart: 3, selectionEnd: 3, scrollTop: 0, scrollLeft: 0, clientHeight: 400,
    addEventListener(k, f) { (listeners[k] ||= []).push(f); },
    setSelectionRange(a, b) { this.selectionStart = a; this.selectionEnd = b; },
    setRangeText(t, a, b, mode) { this.value = this.value.slice(0, a) + t + this.value.slice(b); if (mode === "end") this.selectionStart = this.selectionEnd = a + t.length; },
  };
  const code = { innerHTML: "", parentElement: { style: {} } };
  const host = { classList: { add() {} }, set innerHTML(_) {}, querySelector: (s) => (s === "code" ? code : ta) };
  const replies = []; // frames the page has not applied yet: the worker's reply in flight
  const answer = (op, ...args) => { const r = call(op, ...args); replies.push(r); return Promise.resolve(r); };
  const ed = createEditor(host, {
    edit: async (s, e, t) => (await answer("edit", s, e, t, 2)).code,
    replace: (t, c) => answer("replace", t, c, 2),
    undo: () => answer("undo", 2),
    redo: () => answer("redo", 2),
    compose: () => answer("compose", 1, 2),
    window: () => answer("window", 0, 120),
    idle: () => true,
  });
  const fire = (k, e = {}) => { for (const f of listeners[k] || []) f({ preventDefault() {}, timeStamp: 0, ...e }); };
  fire("keydown", { key: "z", metaKey: true }); // undo is posted, its reply not yet applied
  ta.setSelectionRange(0, 0);
  fire("beforeinput", { inputType: "insertText", data: "Z" });
  ta.value = "Zabc";
  ta.selectionStart = ta.selectionEnd = 1;
  fire("input", { inputType: "insertText", data: "Z", isComposing: false });
  // The replies arrive in order; apply each the way boot.js's handle() does.
  for (const r of replies) if (r.frame) ed.applyStep(r.frame);
  assert.equal(ta.value, coreText(), "what the person sees is what the core checks and downloads");
});
