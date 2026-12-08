// A page whose inlined core is gzipped (`<script id="wb-wasm" data-encoding="gzip">`) inflates it with
// DecompressionStream before it instantiates: the chrome appears over the same core as an uncompressed page.
import { test } from "node:test";
import assert from "node:assert/strict";
import { gzipSync } from "node:zlib";
import { readWasm } from "./wasm.mjs";
import { El, installDocument } from "./fake-dom.mjs";

const until = async (what, f, ms = 6000) => {
  const t = Date.now();
  while (Date.now() - t < ms) { const v = f(); if (v) return v; await new Promise((r) => setTimeout(r, 20)); }
  assert.fail("timed out waiting for " + what);
};

test("a gzipped inlined core is inflated and the page boots", async () => {
  const root = new El("div");
  const wasm = new El("script");
  wasm.textContent = gzipSync(readWasm()).toString("base64");
  wasm.setAttribute("data-encoding", "gzip");
  const docs = new El("script");
  docs.textContent = JSON.stringify([{ name: "a.bench", text: "bench 1\n// my work\n" }]);
  installDocument({ "wb-root": root, "wb-wasm": wasm, "wb-docs": docs });
  globalThis.location = { search: "" };
  globalThis.window = globalThis;
  await import("../boot.js");
  await until("the chrome", () => root.find("textarea").length >= 1);
  assert.equal(root.find("textarea")[0].value, "bench 1\n// my work\n");
});
