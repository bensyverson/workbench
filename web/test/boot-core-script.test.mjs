// A page whose core arrived as a script (the CDN loader's core.js assigns `globalThis.wbCoreBase64`) boots from it: no
// `#wb-wasm` element and no fetch, which a published artifact's policy would block.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readWasm } from "./wasm.mjs";
import { El, installDocument } from "./fake-dom.mjs";

const until = async (what, f, ms = 6000) => {
  const t = Date.now();
  while (Date.now() - t < ms) { const v = f(); if (v) return v; await new Promise((r) => setTimeout(r, 20)); }
  assert.fail("timed out waiting for " + what);
};

test("a core handed over by a script is used, with no #wb-wasm element and no fetch", async () => {
  const root = new El("div");
  const docs = new El("script");
  docs.textContent = JSON.stringify([{ name: "a.bench", text: "bench 1\n// from a script\n" }]);
  installDocument({ "wb-root": root, "wb-docs": docs });
  globalThis.wbCoreBase64 = readWasm().toString("base64");
  globalThis.fetch = () => assert.fail("the core must not be fetched");
  globalThis.location = { search: "" };
  globalThis.window = globalThis;
  await import("../boot.js");
  await until("the chrome", () => root.find("textarea").length >= 1);
  assert.equal(root.find("textarea")[0].value, "bench 1\n// from a script\n");
});
