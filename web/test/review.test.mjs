// Review probes for the page slice (rev48-page). Each test is a finding's reproduction.
import { test } from "node:test";
import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { createHost } from "../host.js";

const wasmPath = fileURLToPath(new URL("../../target/wasm32-unknown-unknown/release/wb_wasm.wasm", import.meta.url));
const skip = existsSync(wasmPath) ? false : "build the wasm first: cargo build --release --target wasm32-unknown-unknown -p wb-wasm";
const bytes = () => {
  const b = readFileSync(wasmPath);
  return b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength);
};

import { makeCore } from "../host.js";
import { readFrame } from "../abi.js";

test("a truncated frame is refused, not decoded into an empty one", { skip }, async () => {
  const { instance } = await WebAssembly.instantiate(readFileSync(wasmPath), {});
  const core = makeCore(instance.exports);
  core.run("init", []);
  const buf = core.run("load", ["a.bench", "bench 1\nfn one() -> int { return 1 }\n", 0]).buf;
  const whole = readFrame(buf);
  assert.ok(whole.windowText.length > 0 && whole.spans.length > 0);
  for (const cut of [4, 40, 400, 1200]) {
    let f = null;
    try { f = readFrame(buf.slice(0, Math.max(0, buf.byteLength - cut))); } catch { continue; }
    assert.fail(`a frame cut by ${cut} bytes decoded: ${f.spans.length} spans, ${f.windowText.length} text units`);
  }
});

test("a call made while the core restarts is answered, not thrown", { skip }, async () => {
  const host = createHost(bytes(), { onPanic: () => {} });
  await host.start();
  const restarting = host.restart();
  // e.g. the settle timer the old core asked for fires mid-restart
  const r = await host.call("tick", [0]).catch((e) => e);
  await restarting;
  assert.ok(!(r instanceof Error), `call during restart threw: ${r && r.message}`);
});
