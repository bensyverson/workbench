// A core that fails on every load is restarted twice and then left alone: the page says so,
// keeps the text in a read-only box, and stops (it used to restart forever).
import { test } from "node:test";
import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { El, installDocument } from "./fake-dom.mjs";

const wasmPath = fileURLToPath(new URL("../../target/wasm32-unknown-unknown/release/wb_wasm.wasm", import.meta.url));
const skip = existsSync(wasmPath) ? false : "build the wasm first: cargo build --release --target wasm32-unknown-unknown -p wb-wasm";

const until = async (what, f, ms = 4000) => {
  const t = Date.now();
  while (Date.now() - t < ms) { const v = f(); if (v) return v; await new Promise((r) => setTimeout(r, 20)); }
  assert.fail("timed out waiting for " + what);
};

test("a core that fails on every load is restarted twice, then the notice shows and the text is kept", { skip }, async () => {
  const root = new El("div");
  const wasm = new El("script");
  wasm.textContent = readFileSync(wasmPath).toString("base64");
  const docs = new El("script");
  docs.textContent = JSON.stringify([{ name: "a.bench", text: "bench 1\n// my work\n" }]);
  installDocument({ "wb-root": root, "wb-wasm": wasm, "wb-docs": docs });
  globalThis.location = { search: "" };
  globalThis.window = globalThis;
  let loads = 0;
  const real = WebAssembly.instantiate;
  WebAssembly.instantiate = async (...a) => {
    const r = await real(...a);
    const x = r.instance.exports;
    return { instance: { exports: { ...x, load: () => { loads++; throw new Error("deterministic failure"); } } } };
  };
  await import("../boot.js");
  await until("the notice", () => /keeps failing[\s\S]*deterministic failure/.test(root.textContent));
  await new Promise((r) => setTimeout(r, 300));
  assert.equal(loads, 3, "the first try and two restarts, then no more");
  const box = root.find("textarea")[0];
  assert.equal(box.value, "bench 1\n// my work\n");
  assert.equal(box.readOnly, true);
});
