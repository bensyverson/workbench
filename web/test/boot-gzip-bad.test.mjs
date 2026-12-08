// A page whose gzipped core cannot be inflated says so in the page, not a blank screen.
import { test } from "node:test";
import assert from "node:assert/strict";
import { El, installDocument } from "./fake-dom.mjs";

const until = async (what, f, ms = 6000) => {
  const t = Date.now();
  while (Date.now() - t < ms) { const v = f(); if (v) return v; await new Promise((r) => setTimeout(r, 20)); }
  assert.fail("timed out waiting for " + what);
};

test("a corrupt gzipped core shows 'The page could not start' in the root", async () => {
  const root = new El("div");
  const wasm = new El("script");
  wasm.textContent = Buffer.from("this is not gzip data at all").toString("base64");
  wasm.setAttribute("data-encoding", "gzip");
  const docs = new El("script");
  docs.textContent = "[]";
  installDocument({ "wb-root": root, "wb-wasm": wasm, "wb-docs": docs });
  globalThis.location = { search: "" };
  globalThis.window = globalThis;
  await import("../boot.js");
  await until("the error", () => String(root.textContent).startsWith("The page could not start"));
});
