// The whole page's boot over the real wasm and a fake DOM, with the core inline (node has no
// Worker, which is the same fallback a browser without blob workers takes): the chrome appears,
// the document opens, the settle timer fires, the result is drawn, the download button asks the
// core for the file, and a panic restarts the core with the text kept.
import { test } from "node:test";
import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { El, installDocument } from "./fake-dom.mjs";

const wasmPath = fileURLToPath(new URL("../../target/wasm32-unknown-unknown/release/wb_wasm.wasm", import.meta.url));
const demoPath = fileURLToPath(new URL("../../crates/wb-core/tests/fixtures/demo.bench", import.meta.url));
const skip = existsSync(wasmPath) ? false : "build the wasm first: cargo build --release --target wasm32-unknown-unknown -p wb-wasm";

const until = async (what, f, ms = 4000) => {
  const t = Date.now();
  while (Date.now() - t < ms) { const v = f(); if (v) return v; await new Promise((r) => setTimeout(r, 20)); }
  assert.fail("timed out waiting for " + what);
};

test("the page boots, plots, offers a download and survives a panic", { skip }, async () => {
  const root = new El("div");
  const wasm = new El("script");
  wasm.textContent = readFileSync(wasmPath).toString("base64");
  const docs = new El("script");
  docs.textContent = JSON.stringify([{ name: "demo.bench", text: readFileSync(demoPath, "utf8") }]);
  const doc = installDocument({ "wb-root": root, "wb-wasm": wasm, "wb-docs": docs });
  const downloads = [];
  globalThis.URL.createObjectURL = (b) => { downloads.push(b); return "blob:fake"; };
  globalThis.location = { search: "?trace" };
  globalThis.window = globalThis;
  await import("../boot.js");

  await until("the chrome", () => root.find("select").length === 1);
  await until("the picker's options", () => root.find("option").length >= 3);
  await until("the plot", () => root.find("path").length === 1 && /Result\s*216 points/.test(root.textContent));
  assert.match(root.textContent, /ok/);

  // The download button asks the core, which asks for the wasm, and the file reaches the browser.
  root.find("button")[0].click();
  const file = await until("a download", () => downloads.find((b) => b.type === "text/html"));
  const html = Buffer.from(await file.arrayBuffer()).toString("utf8");
  assert.ok(html.startsWith("<!doctype html>") && html.includes("spotDiagram"), "the page, with the document as it is now");
  assert.ok(doc.body.children.every((c) => c.tag !== "a"), "the temporary link is removed");

  // A panic: the core traps, the page keeps the text (here with a typo in it), starts a fresh
  // core and says why.
  const ta = root.find("textarea")[0];
  const typed = "bench 1\nfn one() -> int { return 1 }\n// kept";
  ta.value = typed;
  const old = root.find("select")[0];
  await globalThis.wbCrash();
  await until("the notice", () => /The core stopped \([\s\S]*crash_for_test[\s\S]*\) and was restarted/.test(root.textContent));
  assert.notEqual(root.find("select")[0], old, "the page was rebuilt by the new core");
  await until("the text back in the new core", () => root.find("textarea")[0].value === typed);
  await until("its result", () => /Result\s*1/.test(root.textContent));
  // Stop the trace readout's timer: the next tick sees the readout is gone.
  doc.body.children.find((c) => c.tag === "pre")?.remove();
});
