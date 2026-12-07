// Undo and redo outside the editor (leaf syFrqf): after a drag the focus is in the view, not the editor's textarea, so a
// Cmd/Ctrl+Z there must reach the editor core's history. The core publishes the keys (`KEYS`), dom.js matches them, and the
// core's `chrome_event` undoes or redoes and answers with the step the textarea applies. Real wasm, a fake DOM.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readWasm } from "./wasm.mjs";
import { El, installDocument } from "./fake-dom.mjs";

const until = async (what, f, ms = 4000) => {
  const t = Date.now();
  while (Date.now() - t < ms) { const v = f(); if (v) return v; await new Promise((r) => setTimeout(r, 20)); }
  assert.fail("timed out waiting for " + what);
};

test("Cmd+Z and Cmd+Shift+Z with focus outside the editor undo and redo the core's history", async () => {
  const root = new El("div");
  const wasm = new El("script");
  wasm.textContent = readWasm().toString("base64");
  const docs = new El("script");
  docs.textContent = JSON.stringify([{ name: "a.bench", text: "bench 1\nfn one() -> int { return 1 }\n" }]);
  const doc = installDocument({ "wb-root": root, "wb-wasm": wasm, "wb-docs": docs });
  globalThis.location = { search: "" };
  globalThis.window = globalThis;
  await import("../boot.js");
  await until("the picker", () => root.find("option").length >= 1);
  const box = root.find("textarea")[0];
  box.tagName = "TEXTAREA"; // the fake element has a tag, not a tagName
  const before = box.value;

  // a person types one character into the editor, as the browser reports it
  box.setSelectionRange(8, 8);
  for (const f of box.listeners.beforeinput) f({ inputType: "insertText", data: "q", isComposing: false, preventDefault() {} });
  box.setRangeText("q", 8, 8, "end");
  for (const f of box.listeners.input) f({ inputType: "insertText", data: "q", isComposing: false, timeStamp: 0 });
  const typed = box.value;
  assert.notEqual(typed, before);

  // the core's table has arrived: a key on nothing the editor owns (the focus is in the view) is routed to the core
  const undoKey = { code: "KeyZ", key: "z", metaKey: true };
  const first = await until("the table to be known and the key to be taken", () => {
    const k = doc.key(undoKey);
    return k.prevented ? k : null;
  });
  assert.ok(first.prevented, "the browser's own action is stopped");
  await until("the undo", () => box.value === before);

  const redo = doc.key({ code: "KeyZ", key: "Z", metaKey: true, shiftKey: true });
  assert.ok(redo.prevented);
  await until("the redo", () => box.value === typed);

  // Ctrl is the same key on other systems
  assert.ok(doc.key({ code: "KeyZ", key: "z", ctrlKey: true }).prevented);
  await until("Ctrl+Z", () => box.value === before);

  // a key typed in the editor is the editor's own: the page leaves it alone
  assert.ok(!doc.key({ ...undoKey, target: box }).prevented, "inside a typing element");
  // and other keys are nobody's
  assert.ok(!doc.key({ code: "KeyQ", key: "q" }).prevented);
});
