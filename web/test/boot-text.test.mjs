// The document the page carries is opened as the box holds it: LF line ends and no unpaired
// surrogate, so the core and the textarea count the same characters from the first key.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readWasm } from "./wasm.mjs";
import { El, installDocument } from "./fake-dom.mjs";


const until = async (what, f, ms = 20000) => {
  const t = Date.now();
  while (Date.now() - t < ms) { const v = f(); if (v) return v; await new Promise((r) => setTimeout(r, 20)); }
  assert.fail("timed out waiting for " + what);
};

test("a CRLF or CR document with a lone surrogate opens as LF text the core holds the same way", async () => {
  const root = new El("div");
  const wasm = new El("script");
  wasm.textContent = readWasm().toString("base64");
  const docs = new El("script");
  docs.textContent = JSON.stringify([{ name: "a.bench", text: "bench 1\r\n// one\rfn one() -> int { return 1 }\r\n// \ud800\r\n" }]);
  const doc = installDocument({ "wb-root": root, "wb-wasm": wasm, "wb-docs": docs });
  const downloads = [];
  globalThis.URL.createObjectURL = (b) => { downloads.push(b); return "blob:fake"; };
  globalThis.location = { search: "" };
  globalThis.window = globalThis;
  await import("../boot.js");
  await until("the picker", () => root.find("option").length >= 1);
  const box = root.find("textarea")[0];
  assert.ok(!doc.body.children.some((c) => c.id === "wb-events"), "no event log unless asked for");
  for (const f of box.listeners.keydown) f({ key: "q", code: "KeyQ", keyCode: 81, isComposing: false, preventDefault() {} });
  assert.equal(globalThis.wbEvents, undefined, "and no log kept");
  assert.equal(box.value, "bench 1\n// one\nfn one() -> int { return 1 }\n// �\n");
  // What the core holds is what the download carries.
  root.find("button").find((b) => b.textContent === "Download page").click();
  const file = await until("a download", () => downloads.find((b) => b.type === "text/html"));
  const html = Buffer.from(await file.arrayBuffer()).toString("utf8");
  assert.ok(html.includes("bench 1\\n// one\\nfn one()"), "the core's text has LF line ends");
  assert.ok(!html.includes("bench 1\\r") && !html.includes("// one\\r"),"no carriage return reached the core");
});
