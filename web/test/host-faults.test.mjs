// Review probes for the page slice (rev48-page). Each test is a finding's reproduction.
import { test } from "node:test";
import { docArgs } from "./docArgs.mjs";
import assert from "node:assert/strict";
import { instantiateCore, readWasm } from "./wasm.mjs";
import { createHost } from "../host.js";

const bytes = () => {
  const b = readWasm();
  return b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength);
};

import { makeCore } from "../host.js";
import { readFrame } from "../abi.js";

test("a truncated frame is refused, not decoded into an empty one", async () => {
  const { instance } = await instantiateCore();
  const core = makeCore(instance.exports);
  core.run("init", []);
  const buf = core.run("loadTexts", docArgs("a.bench", "bench 1\nfn one() -> int { return 1 }\n", 0)).buf;
  const whole = readFrame(buf);
  assert.ok(whole.windowText.length > 0 && whole.spans.length > 0);
  for (const cut of [4, 40, 400, 1200]) {
    let f = null;
    try { f = readFrame(buf.slice(0, Math.max(0, buf.byteLength - cut))); } catch { continue; }
    assert.fail(`a frame cut by ${cut} bytes decoded: ${f.spans.length} spans, ${f.windowText.length} text units`);
  }
});

test("a call made while the core restarts is answered, not thrown", async () => {
  const host = createHost(bytes(), { onPanic: () => {} });
  await host.start();
  const restarting = host.restart();
  // e.g. the settle timer the old core asked for fires mid-restart
  const r = await host.call("tick", [0]).catch((e) => e);
  await restarting;
  assert.ok(!(r instanceof Error), `call during restart threw: ${r && r.message}`);
});

/** Runs `op` on a host whose core is a stub (inline: node has no Worker), and returns what the page was told. */
async function stubbed(exports) {
  const real = WebAssembly.instantiate;
  WebAssembly.instantiate = async () => ({ instance: { exports } });
  const told = [];
  try {
    const host = createHost(new ArrayBuffer(8), { onPanic: (m) => told.push(m) });
    await host.start();
    const r = await host.call("init", []);
    return { r, told };
  } finally {
    WebAssembly.instantiate = real;
  }
}

test("a malformed frame is a core fault: reported to the page, not thrown", async () => {
  const memory = { buffer: new ArrayBuffer(256) };
  const { r, told } = await stubbed({ memory, init: () => 40, frame_ptr: () => 0, panic_len: () => 0 });
  assert.equal(r.code, -99);
  assert.equal(told.length, 1);
  assert.match(told[0], /malformed frame|frame version/);
});

test("a RangeError is a depth trap only when the call stack ran out", async () => {
  const stub = (message) => ({ memory: { buffer: new ArrayBuffer(8) }, init: () => { throw new RangeError(message); }, panic_len: () => 0 });
  const other = await stubbed(stub("Invalid array length"));
  assert.ok(!/depth trap/.test(other.told[0]), other.told[0]);
  assert.match(other.told[0], /Invalid array length/);
  const deep = await stubbed(stub("Maximum call stack size exceeded"));
  assert.match(deep.told[0], /depth trap/);
});

test("a run the old core asked for is cancelled when the core restarts under it, not failed into the new core", async () => {
  // Job numbers restart at 0 with the core, so a `runfailed(job)` for the old core's job would stop
  // the new core's job of the same number. The run worker is made unavailable (every odd Worker
  // fails to construct) so the run falls back to the editor core, whose answer is held.
  const realWorker = globalThis.Worker;
  let made = 0;
  globalThis.Worker = class {
    constructor() {
      if (++made % 2 === 1) throw new Error("no run worker");
      this.dead = false;
    }
    postMessage(m) {
      queueMicrotask(() => { if (!this.dead && m.op === "boot") this.onmessage({ data: { id: m.id, ready: true } }); });
    }
    terminate() { this.dead = true; }
  };
  try {
    const host = createHost(new ArrayBuffer(8), { onPanic: () => {} });
    await host.start();
    const run = host.run(1, new Uint8Array(4));
    await new Promise((r) => setTimeout(r, 5));
    assert.equal(host.pending(), 1, "the job is held in the old core");
    await host.restart();
    assert.deepEqual(await run, { cancelled: true });
  } finally {
    globalThis.Worker = realWorker;
  }
});
